// Copyright (C) 2026 Eugenio BAYE

// Types of the values: infer_value chooses the function for each kind of value

// &T to T
unsafe fn without_reference(type_id: u32) -> u32 {
    if type_(type_id).kind == TypeKind::Reference {
        return known_after_work(type_part(type_id, INSIDE_TYPE));
    }
    return type_id;
}

// What is known about the wanted type, or 0 if there is none
unsafe fn resolve_wanted(wanted_type: u32) -> u32 {
    if wanted_type == 0 {
        return 0;
    }
    return resolve_variable(wanted_type);
}

// If an optional part is in the source, like the value of return
unsafe fn is_written(tree_id: u32) -> bool {
    return tree(tree_id).kind != Node::Nothing;
}

impl Body {
    // wanted_type is only a hope, or 0
    unsafe fn infer_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let type_id = self.value_type(value_tree, wanted_type);
        if resolve_variable(type_id) == NEVER {
            IS_LOST = true;
        }
        return self.save(value_tree, type_id);
    }

    // Choose the function for each kind of value
    unsafe fn value_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        match node.kind {
            Node::Paren => return self.infer_value(node.first, wanted_type),
            Node::Literal => return self.literal_type(node.value, wanted_type),
            Node::ValuePath => return self.path_use(value_tree, value_tree),
            Node::Binary => return self.infer_binary(value_tree),
            Node::Assign => return self.assign_type(value_tree),
            Node::AnyPlace => return new_variable(ANY),
            Node::AssignOperator => {
                let left_type = self.infer_value(node.first, 0);
                let right = child(value_tree, RIGHT_VALUE);
                self.infer_operator(value_tree, left_type, right, C_ADD_ASSIGN);
                return UNIT;
            }
            Node::Unary => return self.infer_unary(value_tree, wanted_type),
            Node::Reference => return self.reference_type(value_tree, wanted_type),
            Node::Cast => return self.cast_type(value_tree),
            Node::Range => return self.infer_range(value_tree, wanted_type),
            Node::Call => return self.infer_call(value_tree, wanted_type),
            Node::MethodCall => return self.infer_method_call(value_tree, wanted_type),
            Node::FieldValue => {
                let type_id = self.infer_value(node.first, 0);
                return self.infer_field(node.first, type_id, node.value, 0);
            }
            Node::TupleField => return self.infer_tuple_field(value_tree),
            Node::Index => return self.infer_index(value_tree),
            Node::Try => return self.try_type(value_tree),
            Node::Await => {
                let type_id = self.infer_value(node.first, 0);
                return name_type(C_INTO_FUTURE, b"Output", type_id, 0);
            }
            Node::Tuple => return self.tuple_type(value_tree, wanted_type),
            Node::Array => return self.array_type(value_tree, wanted_type),
            Node::Repeat => return self.repeat_type(value_tree, wanted_type),
            Node::StructValue => return self.infer_struct_value(value_tree, wanted_type),
            Node::BlockValue => return self.block_type(value_tree, wanted_type),
            Node::ConstBlock => return self.infer_block(node.first, wanted_type),
            Node::TryBlock => return self.try_block_type(value_tree, wanted_type),
            Node::If => return self.infer_if_value(value_tree, wanted_type),
            Node::LetCondition => {
                let type_id = self.infer_value(child(value_tree, LET_CONDITION_VALUE), 0);
                self.infer_pattern(node.first, type_id, BY_VALUE);
                return primitive_type(K_BOOL);
            }
            Node::While => return self.while_type(value_tree),
            Node::For => return self.for_type(value_tree),
            Node::Loop => return self.loop_type(value_tree, wanted_type),
            Node::Match => return self.infer_match_value(value_tree, wanted_type),
            Node::Closure => return self.infer_closure(value_tree, wanted_type),
            Node::Return => return self.return_type(value_tree),
            Node::Yeet => return self.yeet_type(value_tree),
            Node::Break => return self.break_type(value_tree),
            Node::Continue => return NEVER,
            Node::Become => {
                self.infer_value_as(node.first, self.result);
                return NEVER;
            }
            Node::FormatArguments => return self.format_type(value_tree),
            Node::Assembly => return self.assembly_type(value_tree),
            Node::BuiltinValue => return self.builtin_type(value_tree),
            _ => return new_variable(ANY),
        }
    }

    unsafe fn reference_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let wanted_inside = self.wanted_behind_address(node.first, wanted_type);
        let type_id = self.infer_value(node.first, wanted_inside);
        let is_raw = node.flags & FLAG_RAW != 0;
        let type_kind = if is_raw {
            TypeKind::Pointer
        } else {
            TypeKind::Reference
        };
        return type_of(type_kind, node.flags & FLAG_MUT, type_id);
    }

    // The type that value_tree can have in &value, or 0 if the reference changes later: &[1, 2] can
    // become a slice, but [1, 2] is an array
    unsafe fn wanted_behind_address(&self, value_tree: u32, wanted_type: u32) -> u32 {
        let wanted = resolve_wanted(wanted_type);
        let wants_address = wanted != 0 && is_address(type_(wanted));
        if !wants_address {
            return 0;
        }
        let inside = resolve_variable(type_part(wanted, INSIDE_TYPE));
        let value_kind = tree(value_tree).kind;
        let is_block =
            value_kind == Node::If || value_kind == Node::Match || value_kind == Node::Block;
        let inside_kind = type_(inside).kind;
        let will_change_later = inside_kind == TypeKind::Slice && is_block
            || inside_kind == TypeKind::Dyn && value_kind != Node::Closure
            || inside_kind == TypeKind::Named && !has_size(last_part(inside))
            || is_primitive(inside, K_STR);
        if will_change_later {
            return 0;
        }
        return inside;
    }

    unsafe fn cast_type(&mut self, value_tree: u32) -> u32 {
        let value = tree(value_tree).first;
        let type_id = self.type_in(child(value_tree, CAST_TYPE));
        let hope = if is_type_useful(value) { type_id } else { 0 };
        let value_type = self.infer_value(value, hope);
        *cast_with_number(CASTS_COUNT) = Wait {
            left: value_type,
            right: type_id,
            tree: value,
            is_done: false,
        };
        CASTS_COUNT += 1;
        return type_id;
    }

    unsafe fn format_type(&mut self, value_tree: u32) -> u32 {
        let mut format = new_format(value_tree);
        let text_tree = tree(value_tree).first;
        let mut index: u32 = 0;
        let mut current = tree(text_tree).next;
        while current != 0 {
            // A width or a precision
            let is_count = format.is_count(index);
            if is_count {
                let count_type = primitive_type(K_USIZE);
                make_types_equal(
                    self.infer_value(value_without_name(current), count_type),
                    count_type,
                );
            } else {
                self.infer_value(value_without_name(current), 0);
            }
            index += 1;
            current = tree(current).next;
        }
        return named_type(CORE[C_ARGUMENTS], 0);
    }

    unsafe fn assembly_type(&mut self, value_tree: u32) -> u32 {
        let mut operand = tree(value_tree).first;
        while operand != 0 {
            let has_values = tree(operand).value != 0;
            if has_values {
                self.infer_values(tree(operand).first);
            }
            operand = tree(operand).next;
        }
        return UNIT;
    }

    // The value first and the ones after it, when nothing says their types
    unsafe fn infer_values(&mut self, first: u32) {
        let mut current = first;
        while current != 0 {
            self.infer_value(current, 0);
            current = tree(current).next;
        }
    }

    unsafe fn builtin_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            let type_id = self.type_in(child(value_tree, ASCRIBED_TYPE));
            self.infer_value_as(node.first, type_id);
            return type_id;
        }
        if node.value == K_OFFSET_OF {
            return primitive_type(K_USIZE);
        }
        return new_variable(ANY);
    }
}
