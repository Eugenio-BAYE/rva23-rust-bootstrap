// Copyright (C) 2026 Eugenio BAYE

// Types of the patterns, like Some(x) in "if let Some(x) = v"
//
// infer_pattern(pattern, type_id, mode) gives this type to the pattern, and a type to each name in
// it. With BY_VALUE, a name has the type of its part. If the value is behind a & and the pattern
// does not say it, the names are references: BY_REFERENCE for &, BY_MUT for &mut.

unsafe fn fields_count(fields: u32) -> u32 {
    let mut count: u32 = 0;
    let mut field = tree(fields).first;
    while field != 0 {
        count += 1;
        field = tree(field).next;
    }
    return count;
}

impl Body {
    // a..b, where a and b can be Nothing
    unsafe fn infer_range_pattern(&mut self, first: u32, type_id: u32) {
        let mut current = first;
        while current != 0 {
            if tree(current).kind != Node::Nothing {
                make_types_equal(self.infer_value(current, type_id), type_id);
            }
            current = tree(current).next;
        }
    }

    // mode says if the variables take a reference, because a & was removed
    unsafe fn infer_pattern(&mut self, pattern_tree: u32, given: u32, mode: u32) {
        let node = tree(pattern_tree);
        let mut type_id = given;
        let mut own_mode = mode;
        if self.sees_through(pattern_tree) {
            type_id = known_after_work(type_id);
            while type_(type_id).kind == TypeKind::Reference
                || self.sees_through_pointer(pattern_tree, type_id)
            {
                set_derefs_count_of(pattern_tree, derefs_count_of(pattern_tree) + 1);
                if type_(type_id).kind == TypeKind::Reference {
                    let is_shared = type_(type_id).subject == 0 || own_mode == BY_REFERENCE;
                    own_mode = if is_shared { BY_REFERENCE } else { BY_MUT };
                }
                type_id = type_after_deref(type_id);
            }
        }
        self.save(pattern_tree, type_id);
        match node.kind {
            Node::PatternName => self.infer_name_pattern(pattern_tree, type_id, own_mode),
            Node::PatternParen => self.infer_pattern(node.first, type_id, own_mode),
            Node::PatternOr => self.infer_patterns(node.first, type_id, own_mode),
            Node::PatternPath => {
                let value_tree = new_tree(Node::ValuePath, node.start);
                tree(value_tree).first = node.first;
                tree(value_tree).other = node.other;
                make_types_equal(self.path_use(value_tree, pattern_tree), type_id);
            }
            Node::PatternValue => {
                let found = self.infer_value(node.first, type_id);
                try_unify(found, type_id);
            }
            Node::PatternRange => {
                self.infer_range_pattern(node.first, type_id);
            }
            Node::PatternReference => self.infer_reference_pattern(pattern_tree, type_id),
            Node::PatternTuple => self.infer_pattern_tuple(pattern_tree, type_id, own_mode),
            Node::PatternSlice => self.infer_slice_pattern(pattern_tree, type_id, own_mode),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.infer_variant_pattern(pattern_tree, type_id, own_mode)
            }
            Node::PatternBox => {
                let inside = type_after_deref(type_id);
                if inside != 0 {
                    self.infer_pattern(node.first, inside, own_mode);
                }
            }
            _ => {}
        }
    }

    unsafe fn infer_name_pattern(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let node = tree(pattern);
        // mut a is a copy of its part, also behind a reference
        let is_value = mode == BY_VALUE || node.flags & FLAG_MUT != 0;
        let mut own = if is_value {
            type_id
        } else {
            type_of(TypeKind::Reference, (mode == BY_MUT) as u32, type_id)
        };
        if node.flags & FLAG_REF != 0 {
            own = type_of(TypeKind::Reference, node.flags & FLAG_MUT, type_id);
        }
        if own != type_id {
            keep_type(BORROW.add(pattern as usize), own);
        }
        if node.other == pattern {
            keep_type(VARIABLE_TYPES.add(pattern as usize), own);
        } else {
            make_types_equal(type_of_variable(node.other), own);
        }
        if tree(node.first).kind != Node::Nothing {
            self.infer_pattern(node.first, type_id, mode);
        }
    }

    unsafe fn infer_reference_pattern(&mut self, pattern: u32, type_id: u32) {
        let node = tree(pattern);
        let inside = new_variable(ANY);
        let known_type = known_after_work(type_id);
        if type_(known_type).kind == TypeKind::Reference {
            make_types_equal(inside, type_part(known_type, INSIDE_TYPE));
        } else {
            make_types_equal(
                known_type,
                type_of(TypeKind::Reference, node.flags & FLAG_MUT, inside),
            );
        }
        self.infer_pattern(node.first, inside, BY_VALUE);
    }

    // [a, b, ..]
    unsafe fn infer_slice_pattern(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let node = tree(pattern);
        let mut known_type = known_after_work(type_id);
        if type_(known_type).kind == TypeKind::Variable {
            // let [a, b] = v.try_into().unwrap(): the pattern gives the length
            make_types_equal(known_type, self.any_array());
            known_type = resolve_variable(type_id);
        }
        let is_list =
            type_(known_type).kind == TypeKind::Array || type_(known_type).kind == TypeKind::Slice;
        let one = if is_list {
            type_part(known_type, INSIDE_TYPE)
        } else {
            new_variable(ANY)
        };
        if type_(known_type).kind == TypeKind::Array {
            self.unify_count(node.first, type_part(known_type, ARRAY_COUNT));
        }
        let rest = if type_(known_type).kind == TypeKind::Array {
            self.rest_type(node.first, known_type)
        } else {
            type_of(TypeKind::Slice, 0, one)
        };
        let mut current = node.first;
        while current != 0 {
            // name @ ..
            let is_named_rest = tree(current).kind == Node::PatternName
                && tree(tree(current).first).kind == Node::PatternRest;
            if is_named_rest {
                self.infer_pattern(current, rest, mode);
            } else {
                if tree(current).kind != Node::PatternRest {
                    self.infer_pattern(current, one, mode);
                }
            }
            current = tree(current).next;
        }
    }

    // Name(a, b) and Name { a, b }
    unsafe fn infer_variant_pattern(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let node = tree(pattern);
        let mut fields: u32 = 0;
        if node.kind == Node::PatternStruct {
            fields = self.struct_path(node.first);
        } else {
            let value_tree = new_tree(Node::ValuePath, node.start);
            tree(value_tree).first = node.first;
            let constructor = self.infer_path(value_tree);
            let is_constructor =
                type_(constructor).kind == TypeKind::FunctionItem && type_(constructor).detail == 1;
            if is_constructor {
                fields = fields_of(type_(constructor).subject);
                STRUCT_TYPE = constructor_type(type_(constructor).subject, constructor);
            } else {
                STRUCT_TYPE = constructor;
            }
        }
        let own = STRUCT_TYPE;
        make_types_equal(own, type_id);
        if fields == 0 {
            wrong_type(pattern, type_id, 0);
            return;
        }
        set_used_by_tree(pattern, fields);
        self.infer_pattern_fields(pattern, fields, own, mode);
    }

    // If the pattern is for the inside of a reference
    unsafe fn sees_through(&mut self, pattern: u32) -> bool {
        let node = tree(pattern);
        return match node.kind {
            Node::PatternTuple
            | Node::PatternTupleStruct
            | Node::PatternStruct
            | Node::PatternSlice
            | Node::PatternRange
            | Node::PatternBox => true,
            Node::PatternPath => self.names_constructor(node.first),
            Node::PatternValue => {
                let mut literal = node.first;
                while tree(literal).kind == Node::Paren {
                    literal = tree(literal).first;
                }
                let kind = if tree(literal).kind == Node::Literal {
                    token(tree(literal).value as usize).kind
                } else {
                    TokenKind::Integer
                };
                kind != TokenKind::Text && kind != TokenKind::ByteText && kind != TokenKind::CText
            }
            _ => false,
        };
    }

    // If a path without fields in a pattern is a struct or a variant, and not a constant
    unsafe fn names_constructor(&mut self, own_path: u32) -> bool {
        let path = tree(own_path);
        if path.kind != Node::Path {
            return false;
        }
        let is_self = path.value == MEANS_SELF;
        let is_definition = path.value == MEANS_DEFINITION;
        if path.rest == 0 {
            return is_self || is_definition && definition(path.other).kind == Def::Constructor;
        }
        // Self::Variant, or Name::Variant when Name is another name for the type
        let is_alias = is_definition && definition(path.other).kind == Def::TypeAlias;
        let can_be_variant = path.rest == 1 && (is_self || is_alias);
        if !can_be_variant {
            return false;
        }
        let name = tree(path.last).value;
        let has_fields = self.struct_path(own_path) != 0;
        return has_fields && variant_named(STRUCT_TYPE, name) != 0;
    }

    // If the pattern is written with the type itself, like Some(x) for an Option
    unsafe fn names_type(&self, pattern: u32, type_id: u32) -> bool {
        let node = tree(pattern);
        let has_path = node.kind == Node::PatternTupleStruct
            || node.kind == Node::PatternStruct
            || node.kind == Node::PatternPath;
        if !has_path {
            return false;
        }
        let path = tree(node.first);
        if path.value == MEANS_SELF {
            let own = self_type(outside_item(self.item));
            return type_(own).subject == type_(type_id).subject;
        }
        let mut meaning = path.other;
        if definition(meaning).kind == Def::Constructor {
            meaning = definition(meaning).parent;
        }
        if definition(meaning).kind == Def::Variant {
            meaning = definition(meaning).parent;
        }
        return meaning == type_(type_id).subject || definition(meaning).kind == Def::TypeAlias;
    }

    // If the type is a pointer like Box or Vec and the pattern is for what is behind it, like
    // (a, b)
    // for a Box<(u8, u8)> and [a, b] for a Vec<u8>. The trait DerefPure says which types can
    // do this
    unsafe fn sees_through_pointer(&self, pattern: u32, type_id: u32) -> bool {
        let cannot_be_pointer = type_(type_id).kind != TypeKind::Named
            || tree(pattern).kind == Node::PatternBox
            || self.names_type(pattern, type_id);
        if cannot_be_pointer {
            return false;
        }
        return is_true(use_of(CORE[C_DEREF_PURE], type_id, 0));
    }

    unsafe fn infer_patterns(&mut self, first: u32, type_id: u32, mode: u32) {
        let mut current = first;
        while current != 0 {
            self.infer_pattern(current, type_id, mode);
            current = tree(current).next;
        }
    }

    // [a, b] is a pattern for 2 values
    unsafe fn unify_count(&self, first: u32, count: u32) {
        let mut index: u64 = 0;
        let mut current = first;
        while current != 0 {
            let has_rest = tree(current).kind == Node::PatternRest
                || tree(current).kind == Node::PatternName
                    && tree(tree(current).first).kind == Node::PatternRest;
            if has_rest {
                return;
            }
            index += 1;
            current = tree(current).next;
        }
        make_types_equal(count, number_type(index));
    }

    unsafe fn any_array(&self) -> u32 {
        let start = STACK_COUNT;
        push_type(new_variable(ANY));
        push_type(new_variable(ANY));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    // Type of name @ .. in [a, name @ .., b]
    unsafe fn rest_type(&self, first: u32, type_id: u32) -> u32 {
        let mut index: u64 = 0;
        let mut current = first;
        while current != 0 {
            index += 1;
            current = tree(current).next;
        }
        let count = resolve_variable(type_part(type_id, ARRAY_COUNT));
        let start = STACK_COUNT;
        push_type(type_part(type_id, INSIDE_TYPE));
        push_type(if type_(count).kind == TypeKind::Number {
            number_type(number_value(count) + 1 - index)
        } else {
            new_variable(ANY)
        });
        return new_type(TypeKind::Array, 0, 0, start);
    }

    unsafe fn infer_pattern_tuple(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let known_type = known_after_work(type_id);
        let mut count: u32 = 0;
        let mut has_rest = false;
        let mut current = tree(pattern).first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                has_rest = true;
            } else {
                count += 1;
            }
            current = tree(current).next;
        }
        let is_all_unknown = type_(known_type).kind == TypeKind::Variable && !has_rest;
        if is_all_unknown {
            make_types_equal(known_type, new_arguments(count));
        }
        let own = resolve_variable(known_type);
        if type_(own).kind != TypeKind::Tuple {
            wrong_type(pattern, type_id, 0);
            return;
        }
        let mut index: u32 = 0;
        current = tree(pattern).first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = type_(own).count - (count - index);
            } else {
                if index < type_(own).count {
                    self.infer_pattern(current, type_part(own, index), mode);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // The fields can be in another order than in the struct
    unsafe fn infer_pattern_fields(&mut self, pattern: u32, fields: u32, own: u32, mode: u32) {
        let total = fields_count(fields);
        let mut count: u32 = 0;
        let mut current = tree(tree(pattern).first).next;
        while current != 0 {
            if tree(current).kind != Node::PatternRest {
                count += 1;
            }
            current = tree(current).next;
        }
        let mut index: u32 = 0;
        current = tree(tree(pattern).first).next;
        while current != 0 {
            let kind = tree(current).kind;
            if kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                let one = if kind == Node::PatternField {
                    named_field(fields, tree(current).value, 0)
                } else {
                    named_field(fields, 0, index)
                };
                let inside = if kind == Node::PatternField {
                    tree(current).first
                } else {
                    current
                };
                if one == 0 {
                    wrong_type(pattern, own, 0);
                } else {
                    let field_type = without_trait_names(type_of_field(one, own));
                    self.infer_pattern(inside, field_type, mode);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }
}
