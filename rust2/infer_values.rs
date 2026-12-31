// Copyright (C) 2026 Eugenio BAYE

// Types of the values: infer_value chooses the function for each kind of value

unsafe fn without_reference(type_id: u32) -> u32 {
    return if type_(type_id).kind == TypeKind::Reference {
        known_after_work(type_part(type_id, INSIDE_TYPE))
    } else {
        type_id
    };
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
        let start = STACK_COUNT;
        match node.kind {
            Node::Paren => return self.infer_value(node.first, wanted_type),
            Node::Literal => return self.literal_type(node.value, wanted_type),
            Node::ValuePath => return self.path_use(value_tree, value_tree),
            Node::Binary => return self.infer_binary(value_tree, wanted_type),
            Node::Assign => return self.assign_type(value_tree),
            Node::AnyPlace => return new_variable(ANY),
            Node::AssignOperator => {
                let left = self.infer_value(node.first, 0);
                self.infer_operator(
                    value_tree,
                    left,
                    child(value_tree, RIGHT_VALUE),
                    C_ADD_ASSIGN,
                );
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
            Node::FormatArguments => return self.format_type(value_tree, wanted_type),
            Node::Assembly => return self.assembly_type(value_tree),
            Node::BuiltinValue => return self.builtin_type(value_tree),
            _ => return new_variable(ANY),
        }
    }

    unsafe fn reference_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let wanted = if wanted_type == 0 {
            0
        } else {
            resolve_variable(wanted_type)
        };
        let mut inside: u32 = 0;
        let wants_address = wanted != 0
            && (type_(wanted).kind == TypeKind::Reference
                || type_(wanted).kind == TypeKind::Pointer);
        if wants_address {
            inside = resolve_variable(type_part(wanted, INSIDE_TYPE));
            // &[1, 2] can become a slice
            let is_block = tree(node.first).kind == Node::If
                || tree(node.first).kind == Node::Match
                || tree(node.first).kind == Node::Block;
            let will_change_later = type_(inside).kind == TypeKind::Slice && is_block
                || type_(inside).kind == TypeKind::Dyn && tree(node.first).kind != Node::Closure
                || type_(inside).kind == TypeKind::Named && !has_size(last_part(inside))
                || is_primitive(inside, K_STR);
            if will_change_later {
                inside = 0;
            }
        }
        let type_id = self.infer_value(node.first, inside);
        let type_kind = if node.flags & FLAG_RAW != 0 {
            TypeKind::Pointer
        } else {
            TypeKind::Reference
        };
        return type_of(type_kind, node.flags & FLAG_MUT, type_id);
    }

    unsafe fn cast_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = self.type_in(child(value_tree, CAST_TYPE));
        let known_type = resolve_variable(type_id);
        let from = self.infer_value(node.first, if is_soft(node.first) { type_id } else { 0 });
        *cast_with_number(CASTS_COUNT) = Wait {
            left: from,
            right: type_id,
            tree: node.first,
            is_done: false,
        };
        CASTS_COUNT += 1;
        return type_id;
    }

    unsafe fn format_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let mut format = new_format(value_tree);
        let mut index: u32 = 0;
        let mut current = tree(node.first).next;
        while current != 0 {
            // A width or a precision
            let wanted_type = if format.is_count(index) {
                primitive_type(K_USIZE)
            } else {
                0
            };
            let type_id = self.infer_value(format_value(current), wanted_type);
            if wanted_type != 0 {
                make_types_equal(type_id, wanted_type);
            }
            index += 1;
            current = tree(current).next;
        }
        return named_type(CORE[C_ARGUMENTS], 0);
    }

    unsafe fn assembly_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let mut operator = node.first;
        while operator != 0 {
            let mut current = tree(operator).first;
            while current != 0 {
                if tree(operator).value != 0 {
                    self.infer_value(current, 0);
                }
                current = tree(current).next;
            }
            operator = tree(operator).next;
        }
        return UNIT;
    }

    unsafe fn builtin_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            let type_id = self.type_in(child(value_tree, ASCRIBED_TYPE));
            self.infer_value_as(node.first, type_id);
            return type_id;
        }
        return if node.value == K_OFFSET_OF {
            primitive_type(K_USIZE)
        } else {
            new_variable(ANY)
        };
    }
}
