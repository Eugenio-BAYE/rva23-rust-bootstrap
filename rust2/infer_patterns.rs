// Copyright (C) 2026 Eugenio BAYE

// Types of the patterns, like Some(x) in "if let Some(x) = v"
//
// infer_pattern(pattern, type_id, mode) gives this type to the pattern, and a type to each name in
// it. With BY_VALUE, a name has the type of its part. If the value is behind a & and the pattern
// does not say it, the names are references: BY_REFERENCE for &, BY_MUT for &mut.

// None in a pattern is also a value: make the tree of this value
unsafe fn value_of_path_pattern(pattern: u32) -> u32 {
    let value_tree = new_tree(Node::ValuePath, tree(pattern).start);
    tree(value_tree).first = tree(pattern).first;
    tree(value_tree).other = tree(pattern).other;
    return value_tree;
}

// If a value is "a", b"a" or c"a", which are references
unsafe fn is_text_literal(value_tree: u32) -> bool {
    let mut literal = value_tree;
    while tree(literal).kind == Node::Paren {
        literal = tree(literal).first;
    }
    if tree(literal).kind != Node::Literal {
        return false;
    }
    let kind = token(tree(literal).value as usize).kind;
    return kind == TokenKind::Text || kind == TokenKind::ByteText || kind == TokenKind::CText;
}

// name @ ..
unsafe fn is_named_rest(pattern: u32) -> bool {
    return tree(pattern).kind == Node::PatternName
        && tree(tree(pattern).first).kind == Node::PatternRest;
}

impl Body {
    // a..b, where a and b can be Nothing
    unsafe fn infer_range_pattern(&mut self, first: u32, type_id: u32) {
        let mut current = first;
        while current != 0 {
            if is_written(current) {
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
                let value_tree = value_of_path_pattern(pattern_tree);
                make_types_equal(self.path_use(value_tree, pattern_tree), type_id);
            }
            Node::PatternValue => {
                let value_type = self.infer_value(node.first, type_id);
                try_unify(value_type, type_id);
            }
            Node::PatternRange => self.infer_range_pattern(node.first, type_id),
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
        let mut name_type = type_id;
        // mut a is a copy of its part, also behind a reference
        let is_reference = mode != BY_VALUE && node.flags & FLAG_MUT == 0;
        if is_reference {
            name_type = type_of(TypeKind::Reference, (mode == BY_MUT) as u32, type_id);
        }
        if node.flags & FLAG_REF != 0 {
            name_type = type_of(TypeKind::Reference, node.flags & FLAG_MUT, type_id);
        }
        if name_type != type_id {
            keep_type(BORROW.add(pattern as usize), name_type);
        }
        // In A(x) | B(x), the second x is the same variable as the first one
        let first_pattern = node.other;
        if first_pattern == pattern {
            keep_type(VARIABLE_TYPES.add(pattern as usize), name_type);
        } else {
            make_types_equal(type_of_variable(first_pattern), name_type);
        }
        // name @ pattern
        if is_written(node.first) {
            self.infer_pattern(node.first, type_id, mode);
        }
    }

    // &pattern
    unsafe fn infer_reference_pattern(&mut self, pattern: u32, type_id: u32) {
        let node = tree(pattern);
        let inside = new_variable(ANY);
        let known_type = known_after_work(type_id);
        if type_(known_type).kind == TypeKind::Reference {
            make_types_equal(inside, type_part(known_type, INSIDE_TYPE));
        } else {
            let reference = type_of(TypeKind::Reference, node.flags & FLAG_MUT, inside);
            make_types_equal(known_type, reference);
        }
        self.infer_pattern(node.first, inside, BY_VALUE);
    }

    // [a, b, ..]
    unsafe fn infer_slice_pattern(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let first = tree(pattern).first;
        let mut known_type = known_after_work(type_id);
        if type_(known_type).kind == TypeKind::Variable {
            // let [a, b] = v.try_into().unwrap(): the pattern gives the length
            make_types_equal(known_type, self.any_array());
            known_type = resolve_variable(type_id);
        }
        let is_array = type_(known_type).kind == TypeKind::Array;
        let is_list = is_array || type_(known_type).kind == TypeKind::Slice;
        let item_type = if is_list {
            type_part(known_type, INSIDE_TYPE)
        } else {
            new_variable(ANY)
        };
        let mut rest_type: u32 = 0;
        if is_array {
            self.unify_count(first, type_part(known_type, ARRAY_COUNT));
            rest_type = self.rest_type(first, known_type);
        } else {
            rest_type = type_of(TypeKind::Slice, 0, item_type);
        }
        let mut current = first;
        while current != 0 {
            if is_named_rest(current) {
                self.infer_pattern(current, rest_type, mode);
            } else if tree(current).kind != Node::PatternRest {
                self.infer_pattern(current, item_type, mode);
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
            let constructor = self.infer_path(value_of_path_pattern(pattern));
            STRUCT_TYPE = constructor;
            if is_constructor(type_(constructor)) {
                let meaning = type_(constructor).subject;
                fields = fields_of(meaning);
                STRUCT_TYPE = constructor_type(meaning, constructor);
            }
        }
        let own_type = STRUCT_TYPE;
        make_types_equal(own_type, type_id);
        if fields == 0 {
            wrong_type(pattern, type_id, 0);
            return;
        }
        set_used_by_tree(pattern, fields);
        self.infer_pattern_fields(pattern, fields, own_type, mode);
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
            Node::PatternValue => !is_text_literal(node.first),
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
    // (a, b) for a Box<(u8, u8)> and [a, b] for a Vec<u8>. The trait DerefPure says which types can
    // do this
    unsafe fn sees_through_pointer(&self, pattern: u32, type_id: u32) -> bool {
        let cannot_be_pointer = type_(type_id).kind != TypeKind::Named
            || tree(pattern).kind == Node::PatternBox
            || self.names_type(pattern, type_id);
        if cannot_be_pointer {
            return false;
        }
        return is_true(trait_use_of(CORE[C_DEREF_PURE], type_id, 0));
    }

    unsafe fn infer_patterns(&mut self, first: u32, type_id: u32, mode: u32) {
        let mut current = first;
        while current != 0 {
            self.infer_pattern(current, type_id, mode);
            current = tree(current).next;
        }
    }

    // The pattern [a, b] is for 2 values. With .., it can be for more
    unsafe fn unify_count(&self, first: u32, count: u32) {
        let mut patterns: u64 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                return;
            }
            patterns += 1;
            current = tree(current).next;
        }
        make_types_equal(count, number_type(patterns));
    }

    unsafe fn any_array(&self) -> u32 {
        let start = STACK_COUNT;
        push_type(new_variable(ANY));
        push_type(new_variable(ANY));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    // Type of name @ .. in [a, name @ .., b]
    unsafe fn rest_type(&self, first: u32, array_type: u32) -> u32 {
        let mut patterns: u64 = 0;
        let mut current = first;
        while current != 0 {
            patterns += 1;
            current = tree(current).next;
        }
        let count = resolve_variable(type_part(array_type, ARRAY_COUNT));
        let rest_count = if type_(count).kind == TypeKind::Number {
            // The pattern name @ .. is not one of the other values
            number_type(number_value(count) - (patterns - 1))
        } else {
            new_variable(ANY)
        };
        let start = STACK_COUNT;
        push_type(type_part(array_type, INSIDE_TYPE));
        push_type(rest_count);
        return new_type(TypeKind::Array, 0, 0, start);
    }

    // (a, .., b)
    unsafe fn infer_pattern_tuple(&mut self, pattern: u32, type_id: u32, mode: u32) {
        let first = tree(pattern).first;
        let count = patterns_count(first);
        let has_rest = count != children_count(pattern);
        let known_type = known_after_work(type_id);
        let gives_type = type_(known_type).kind == TypeKind::Variable && !has_rest;
        if gives_type {
            make_types_equal(known_type, new_arguments(count));
        }
        let tuple_type = resolve_variable(known_type);
        if type_(tuple_type).kind != TypeKind::Tuple {
            wrong_type(pattern, type_id, 0);
            return;
        }
        let total = type_(tuple_type).count;
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                if index < total {
                    self.infer_pattern(current, type_part(tuple_type, index), mode);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // The fields can be in another order than in the struct
    unsafe fn infer_pattern_fields(&mut self, pattern: u32, fields: u32, own: u32, mode: u32) {
        let first = tree(tree(pattern).first).next;
        let total = children_count(fields);
        let count = patterns_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            let kind = tree(current).kind;
            if kind == Node::PatternRest {
                index = total - (count - index);
                current = tree(current).next;
                continue;
            }
            let mut field_pattern = current;
            let mut field: u32 = 0;
            if kind == Node::PatternField {
                // name: pattern
                field = named_field(fields, tree(current).value, 0);
                field_pattern = tree(current).first;
            } else {
                field = named_field(fields, 0, index);
            }
            if field == 0 {
                wrong_type(pattern, own, 0);
            } else {
                let field_type = without_trait_names(type_of_field(field, own));
                self.infer_pattern(field_pattern, field_type, mode);
            }
            index += 1;
            current = tree(current).next;
        }
    }
}
