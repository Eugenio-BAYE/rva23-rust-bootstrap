// Copyright (C) 2026 Eugenio BAYE

// Code for the values: operators, literals, blocks, if, loops, casts and automatic changes of
// type

const NO_PART: u32 = 0xffffffff;

unsafe fn parts_count(type_id: u32) -> u32 {
    return if type_(type_id).kind == TypeKind::Array {
        constant_number(type_part(type_id, ARRAY_COUNT)) as u32
    } else {
        shape_of(type_id, 0).count
    };
}

unsafe fn first_place(list: u32) -> u32 {
    let has_name = tree(list).kind == Node::Call || tree(list).kind == Node::StructValue;
    return if has_name {
        tree(tree(list).first).next
    } else {
        tree(list).first
    };
}

// The place in x: place, or the place itself
unsafe fn written_place(value_tree: u32) -> u32 {
    return if tree(value_tree).kind == Node::StructField {
        tree(value_tree).first
    } else {
        value_tree
    };
}

// Number of the part that goes to this place of a list. In (a, .., b), b has the last one
unsafe fn part_of_place(list: u32, place: u32, total: u32) -> u32 {
    if tree(place).kind == Node::StructField {
        return field_place_number(used_by_tree(list), tree(place).value);
    }
    let is_no_part = is_rest_place(place) || tree(place).kind == Node::Nothing;
    if is_no_part {
        return NO_PART;
    }
    let mut number: u32 = 0;
    let mut current = first_place(list);
    while current != place {
        if is_rest_place(current) {
            return total - places_count(place);
        }
        number += 1;
        current = tree(current).next;
    }
    return number;
}

// The place for a part, 0 if .. skips it
unsafe fn place_of_part(list: u32, number: u32, total: u32) -> u32 {
    let mut current = first_place(list);
    while current != 0 {
        if part_of_place(list, current, total) == number {
            return written_place(current);
        }
        current = tree(current).next;
    }
    return 0;
}

// (a, b), [a, b], Name(a, b) or Name { x: a } at the left of =
unsafe fn is_place_list(value_tree: u32) -> bool {
    return match tree(value_tree).kind {
        Node::Paren => is_place_list(tree(value_tree).first),
        Node::Tuple | Node::Array | Node::Call | Node::StructValue => true,
        _ => false,
    };
}

// The statement that gives the value of a block, or 0
unsafe fn last_value(block_tree: u32) -> u32 {
    let mut last: u32 = 0;
    let mut statement = tree(block_tree).first;
    while statement != 0 {
        let kind = tree(statement).kind;
        let has_no_code =
            kind == Node::StatementItem || kind == Node::Items || kind == Node::Nothing;
        if kind == Node::StatementValue {
            last = statement;
        } else if !has_no_code {
            last = 0;
        }
        statement = tree(statement).next;
    }
    return last;
}

unsafe fn is_super_let(statement: u32) -> bool {
    return tree(statement).kind == Node::Let && tree(statement).flags & FLAG_SUPER != 0;
}

// asm!("pause"), with lines that start with .option before and after
unsafe fn is_pause(assembly: u32) -> bool {
    let mut has_pause = false;
    let mut line = tree(assembly).first;
    while line != 0 {
        let is_settings = tree(line).value == K_OPTIONS;
        if !is_settings {
            let first = tree(line).first;
            let text = token_text(token(tree(first).token as usize));
            let is_this_line = same_text(text, b"\"pause\"");
            let is_allowed = is_this_line || starts_with(text, b"\".option ");
            if !is_allowed {
                return false;
            }
            has_pause |= is_this_line;
        }
        line = tree(line).next;
    }
    return has_pause;
}

// The instruction for an operator between two numbers. a > b is b < a
unsafe fn operator_code(operator: u32) -> Op {
    if operator == operator_made_of(b'+', 0, 0) {
        return Op::Add;
    }
    if operator == operator_made_of(b'-', 0, 0) {
        return Op::Sub;
    }
    if operator == operator_made_of(b'*', 0, 0) {
        return Op::Mul;
    }
    if operator == operator_made_of(b'/', 0, 0) {
        return Op::Div;
    }
    if operator == operator_made_of(b'%', 0, 0) {
        return Op::Rem;
    }
    if operator == operator_made_of(b'&', 0, 0) {
        return Op::And;
    }
    if operator == operator_made_of(b'|', 0, 0) {
        return Op::Or;
    }
    if operator == operator_made_of(b'^', 0, 0) {
        return Op::Xor;
    }
    if operator == operator_made_of(b'<', b'<', 0) {
        return Op::ShiftLeft;
    }
    if operator == operator_made_of(b'>', b'>', 0) {
        return Op::ShiftRight;
    }
    if operator == operator_made_of(b'!', b'=', 0) {
        return Op::NotEqual;
    }
    let is_less =
        operator == operator_made_of(b'<', 0, 0) || operator == operator_made_of(b'>', 0, 0);
    if is_less {
        return Op::Less;
    }
    let is_less_or_equal =
        operator == operator_made_of(b'<', b'=', 0) || operator == operator_made_of(b'>', b'=', 0);
    if is_less_or_equal {
        return Op::LessEqual;
    }
    return Op::Equal;
}

impl Builder {
    // Write the value in the frame, with its last type
    unsafe fn write_value(&mut self, value_tree: u32, target_place: u32) {
        MAKING_TREE = value_tree;
        let borrow = borrow_type_of(value_tree);
        let change = changed_type_of(value_tree);
        let is_as_written = borrow == 0 && derefs_count_of(value_tree) == 0;
        if is_as_written {
            if change == 0 {
                self.write_plain_value(value_tree, target_place);
                return;
            }
            let type_id = self.type_before_changes(value_tree);
            let source_place = self.reserve_for_type(type_id);
            self.write_plain_value(value_tree, source_place);
            self.write_changed_value(
                source_place,
                type_id,
                target_place,
                self.concrete_type(change),
            );
            return;
        }
        if borrow == 0 {
            let slot = self.place_behind(value_tree, false);
            self.write_load(&slot, target_place);
            self.move_out(&slot);
            return;
        }
        let type_id = self.concrete_type(borrow);
        let slot = self.place_behind(
            value_tree,
            type_(type_id).subject != 0 && type_(type_id).kind != TypeKind::Pointer
                || type_(type_id).subject != 0,
        );
        if change == 0 {
            self.write_address(&slot, target_place);
            return;
        }
        let source_place = self.reserve_for_type(type_id);
        self.write_address(&slot, source_place);
        self.write_changed_value(
            source_place,
            type_id,
            target_place,
            self.concrete_type(change),
        );
    }

    unsafe fn new_value(&mut self, value_tree: u32) -> u32 {
        let type_id = self.type_after_changes(value_tree);
        let target_place = self.reserve_for_type(type_id);
        self.write_value(value_tree, target_place);
        return target_place;
    }

    unsafe fn write_plain_value(&mut self, value_tree: u32, target_place: u32) {
        let outside = self.site;
        self.site = value_tree;
        self.write_value_of_any_kind(value_tree, target_place);
        self.site = outside;
    }

    // Choose the function for each kind of value
    unsafe fn write_value_of_any_kind(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        match node.kind {
            Node::Paren => self.write_value(node.first, target_place),
            Node::Literal => self.write_literal(value_tree, target_place),
            Node::ValuePath => self.write_path(value_tree, target_place),
            Node::FieldValue | Node::TupleField | Node::Index => {
                let slot = self.place(value_tree, false);
                self.write_load(&slot, target_place);
                self.move_out(&slot);
            }
            Node::Unary => self.write_unary(value_tree, target_place),
            Node::Binary => self.write_binary(value_tree, target_place),
            Node::Assign => {
                if tree(node.first).kind == Node::AnyPlace {
                    self.changed_place(child(value_tree, RIGHT_VALUE), false);
                    return;
                }
                self.write_assign(node.first, child(value_tree, RIGHT_VALUE));
            }
            Node::AssignOperator => self.write_assign_operator(value_tree),
            Node::Reference => {
                let slot = self.changed_place(node.first, node.flags & FLAG_MUT != 0);
                self.write_address(&slot, target_place);
            }
            Node::Cast => {
                let source_place = self.new_value(node.first);
                self.write_cast(
                    source_place,
                    self.type_after_changes(node.first),
                    target_place,
                    self.type_before_changes(value_tree),
                );
            }
            Node::Range => self.write_range(value_tree, target_place),
            Node::Call => self.write_call(value_tree, target_place),
            Node::MethodCall => self.write_method_call(value_tree, target_place),
            Node::Tuple | Node::Array => self.write_list_value(value_tree, target_place),
            Node::Repeat => self.write_repeat(value_tree, target_place),
            Node::StructValue => self.write_struct_value(value_tree, target_place),
            Node::BlockValue => self.write_block_as_value(value_tree, target_place),
            Node::ConstBlock => self.write_block_value(node.first, target_place),
            Node::If => self.write_if(value_tree, target_place),
            Node::LetCondition => {
                self.write_condition_value(value_tree, target_place);
            }
            Node::While => self.write_while(value_tree, target_place),
            Node::Loop => self.write_loop(value_tree, target_place),
            Node::For => self.write_for(value_tree),
            Node::Match => self.write_match(value_tree, target_place),
            Node::Closure => self.write_closure_value(value_tree, target_place),
            Node::Return => {
                if tree(node.first).kind != Node::Nothing {
                    self.write_value(node.first, self.result);
                }
                self.leave_scopes(0);
                self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
            }
            Node::Break => self.write_break(value_tree),
            Node::Continue => {
                let exit = self.find_exit(node.value);
                self.leave_scopes((*self.exits.add(exit)).mark);
                self.write_jump((*self.exits.add(exit)).next);
            }
            Node::Try => self.try_code(value_tree, target_place),
            Node::Yeet => self.write_yeet(value_tree),
            Node::TryBlock => self.try_block(value_tree, target_place),
            Node::FormatArguments => self.write_format(value_tree, target_place),
            Node::BuiltinValue => self.write_builtin(value_tree, target_place),
            // The processor can ignore pause: it only says that a loop waits
            Node::Assembly if is_pause(value_tree) => {}
            Node::Assembly => self.stop_here(b"asm is not done"),
            Node::AnyPlace => {}
            _ => self.fail(value_tree, b"this value is not done"),
        }
    }

    unsafe fn write_list_value(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let type_id = self.type_before_changes(value_tree);
        let mut current = node.first;
        let mut index: u32 = 0;
        let mark = self.owned_count;
        let step = if node.kind == Node::Array {
            layout_of(type_part(type_id, INSIDE_TYPE)).size as u32
        } else {
            0
        };
        while current != 0 {
            let offset = if node.kind == Node::Array {
                index * step
            } else {
                field_offset(type_id, 0, index) as u32
            };
            self.write_value(current, target_place + offset);
            index += 1;
            let next = tree(current).next;
            self.drop_part_with_scope(current, target_place + offset, next);
            current = next;
        }
        self.forget_parts(mark);
    }

    unsafe fn write_block_as_value(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        if node.value == 0 {
            self.keep_block(node.first, target_place);
            return;
        }
        let mark = self.owned_count;
        let mut end = self.new_label();
        self.open_exit(value_tree, 0, end, target_place);
        self.keep_block(node.first, target_place);
        self.exits_count -= 1;
        end = self.join_branches(mark, end);
        self.place_label(end);
    }

    unsafe fn write_if(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let condition = node.first;
        let other = self.new_label();
        let mut end = self.new_label();
        // With the old editions, the value of if let lives until the end of the statement
        let keeps_value = tree(condition).kind == Node::LetCondition && keeps_temporary(value_tree);
        let mut top = self.top;
        let mut mark = self.owned_count;
        let mut outside = self.depths;
        if keeps_value {
            let pattern = tree(condition).first;
            let value = child(condition, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(pattern));
            top = self.top;
            mark = self.owned_count;
            outside = self.enter_scope();
            self.write_pattern(pattern, &slot, other);
            self.bind_pattern(pattern, &slot);
        } else {
            outside = self.enter_scope();
            self.write_condition(condition, other);
        }
        self.keep_block(child(value_tree, IF_BLOCK), target_place);
        end = self.end_branch(mark, end);
        self.depths = outside;
        self.place_label(other);
        self.mark_as_absent(mark);
        self.free_frame_after(top);
        let other_mark = self.owned_count;
        let has_else = tree(child(value_tree, IF_ELSE)).kind != Node::Nothing;
        self.enter_scope();
        if has_else {
            self.write_value(child(value_tree, IF_ELSE), target_place);
        }
        end = self.end_branch(other_mark, end);
        self.depths = outside;
        self.place_label(end);
        self.free_frame_after(top);
    }

    unsafe fn write_while(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.place_label(next);
        self.open_exit(value_tree, next, end, target_place);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.write_condition(node.first, end);
        let nothing = self.reserve_in_frame(0, 1);
        self.keep_block(child(value_tree, WHILE_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
        self.top = top;
    }

    unsafe fn write_loop(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.place_label(next);
        self.open_exit(value_tree, next, end, target_place);
        let nothing = self.reserve_in_frame(0, 1);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.keep_block(node.first, nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
        self.top = top;
    }

    unsafe fn write_break(&mut self, value_tree: u32) {
        let node = tree(value_tree);
        let exit = self.find_exit(node.value);
        let place = (*self.exits.add(exit)).to;
        let end = (*self.exits.add(exit)).end;
        if tree(node.first).kind != Node::Nothing {
            self.write_value(node.first, place);
        }
        self.leave_scopes((*self.exits.add(exit)).mark);
        self.write_jump(end);
    }

    // left = right. In (a, _) = right, the parts without a place are dropped first
    unsafe fn write_assign(&mut self, left: u32, right: u32) {
        let mark = self.owned_count;
        let source_place = self.new_value(right);
        let type_id = self.type_after_changes(right);
        let is_one_place = !is_place_list(left);
        if is_one_place {
            let parts = self.owned_count;
            self.drop_part_with_scope(right, source_place, left);
            self.write_assign_place(left, source_place, type_id);
            self.forget_parts(parts);
            return;
        }
        self.drop_unused_parts(left, source_place, type_id);
        self.end_temporary(mark);
        self.write_assign_parts(left, source_place, type_id);
    }

    unsafe fn write_assign_place(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        let slot = self.changed_place(value_tree, true);
        self.drop_tracked(&slot);
        self.write_store(&slot, source_place);
        if slot.path != 0 {
            self.reset_flags(slot.path);
        }
    }

    // Field or item of the value at from
    unsafe fn value_part(&self, number: u32, source_place: u32, type_id: u32) -> Slot {
        if type_(type_id).kind == TypeKind::Array {
            let item = type_part(type_id, INSIDE_TYPE);
            let offset = number as u64 * layout_of(item).size;
            return new_place(false, source_place + offset as u32, item);
        }
        let offset = field_offset(type_id, 0, number);
        return new_place(
            false,
            source_place + offset as u32,
            type_of_variant_field(type_id, 0, number),
        );
    }

    // For (a, _) = value: drop the parts for _ and .. because they have no new owner
    unsafe fn drop_unused_parts(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        if tree(value_tree).kind == Node::Paren {
            self.drop_unused_parts(tree(value_tree).first, source_place, type_id);
            return;
        }
        let is_unused = value_tree == 0 || tree(value_tree).kind == Node::AnyPlace;
        if is_unused {
            self.drop_place(&new_place(false, source_place, type_id));
            return;
        }
        if !is_place_list(value_tree) {
            return;
        }
        let total = parts_count(type_id);
        let mut number: u32 = 0;
        while number < total {
            let one = self.value_part(number, source_place, type_id);
            let place = place_of_part(value_tree, number, total);
            self.drop_unused_parts(place, one.frame_place, one.type_id);
            number += 1;
        }
    }

    // Give each part of the value at from to its place at the left of =
    unsafe fn write_assign_parts(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        if tree(value_tree).kind == Node::AnyPlace {
            return;
        }
        if tree(value_tree).kind == Node::Paren {
            self.write_assign_parts(tree(value_tree).first, source_place, type_id);
            return;
        }
        if !is_place_list(value_tree) {
            self.write_assign_place(value_tree, source_place, type_id);
            return;
        }
        let total = parts_count(type_id);
        let mut current = first_place(value_tree);
        while current != 0 {
            let number = part_of_place(value_tree, current, total);
            if number != NO_PART {
                let one = self.value_part(number, source_place, type_id);
                self.write_assign_parts(written_place(current), one.frame_place, one.type_id);
            }
            current = tree(current).next;
        }
    }

    unsafe fn write_literal(&mut self, value_tree: u32, target_place: u32) {
        let token_info = token(tree(value_tree).value as usize);
        let text = token_text(token_info);
        let type_id = self.type_before_changes(value_tree);
        let size = layout_of(type_id).size;
        match token_info.kind {
            TokenKind::Integer => {
                if flag_of(type_id) == WITH_FLOAT {
                    self.write_float_literal(text, size, target_place);
                    return;
                }
                let number_info = integer_value(text);
                self.write_number_at(target_place, number_info.low, size);
                if size == 16 {
                    self.write_number_at(target_place + 8, number_info.high, 8);
                }
            }
            TokenKind::Float => self.write_float_literal(text, size, target_place),
            TokenKind::Character => {
                self.write_number_at(target_place, character_value(text, 1).value as u64, 4)
            }
            TokenKind::Byte => {
                self.write_number_at(target_place, character_value(text, 2).value as u64, 1)
            }
            TokenKind::Text | TokenKind::ByteText | TokenKind::CText => {
                let value = text_value(token_info.kind, text);
                let memory = new_memory(value.len() as u64 + 1, 1);
                copy_bytes(memory, value.as_ptr() as *mut u8, value.len() as u64);
                self.emit_instruction(
                    Op::Memory,
                    8,
                    0,
                    target_place,
                    memory as u64 as u32,
                    (memory as u64 >> 32) as u32,
                );
                if size == 16 {
                    self.write_number_at(
                        target_place + 8,
                        value.len() as u64 + (token_info.kind == TokenKind::CText) as u64,
                        8,
                    );
                }
            }
            _ => self.write_number_at(target_place, (token_info.value == K_TRUE) as u64, 1),
        }
    }

    unsafe fn write_float_literal(&mut self, text: &[u8], size: u64, target_place: u32) {
        let wide = real_bits(&float_value(text), size);
        self.write_number_at(target_place, wide.low, size);
        if size == 16 {
            self.write_number_at(target_place + 8, wide.high, 8);
        }
    }

    unsafe fn write_path(&mut self, value_tree: u32, target_place: u32) {
        let path_tree = tree(tree(value_tree).first);
        let has_a_place = is_variable_path(path_tree) || is_path_to(path_tree, Def::Static);
        if has_a_place {
            let from = self.place(value_tree, false);
            self.write_load(&from, target_place);
            self.move_out(&from);
            return;
        }
        if is_parameter_path(path_tree) {
            // Constant that is a parameter
            let constant = self.concrete_type(parameter_as_type(path_tree.other));
            let size = layout_of(self.type_before_changes(value_tree)).size;
            self.write_number_at(target_place, constant_number(constant), size);
            if size == 16 {
                self.write_number_at(target_place + 8, upper_value(finish_type(constant)), 8);
            }
            return;
        }
        let used = used_by_tree(value_tree);
        if used == 0 {
            return;
        }
        self.use_item(
            self.concrete_type(used),
            target_place,
            self.type_before_changes(value_tree),
        );
    }

    // Value of a constant, or of a struct or variant without fields
    unsafe fn use_item(&mut self, used: u32, target_place: u32, type_id: u32) {
        if is_constructor(type_(used)) {
            if type_(type_id).kind == TypeKind::Named {
                let variant = variant_number(type_id, fields_of(type_(used).subject));
                self.set_variant(target_place, type_id, variant);
            }
            return;
        }
        let is_not_constant = tree(type_(used).subject).kind != Node::Constant;
        if is_not_constant {
            return;
        }
        choose_function(used);
        self.load_constant(CALLED_ITEM, CALLED_ARGUMENTS, target_place, type_id);
    }

    unsafe fn load_constant(&mut self, item: u32, arguments: u32, target_place: u32, type_id: u32) {
        let size = layout_of(type_id).size;
        let memory = value_address(instance(VALUE, item, arguments));
        if size == 0 {
            return;
        }
        let frame_place = self.reserve_in_frame(8, 8);
        self.emit_instruction(
            Op::Memory,
            8,
            0,
            frame_place,
            memory as u32,
            (memory >> 32) as u32,
        );
        self.emit_instruction(Op::Load, 0, 0, target_place, frame_place, size as u32);
    }

    // Write the tag of a variant, after its fields
    unsafe fn set_variant(&mut self, target_place: u32, type_id: u32, variant: u32) {
        let own_layout = layout_of(type_id);
        let has_no_tag = !is_named(type_(type_id), Def::Enum)
            || own_layout.tag_size == 0
            || own_layout.data_variant == variant;
        if has_no_tag {
            return;
        }
        self.write_number_at(
            target_place + own_layout.tag_offset as u32,
            tag_of(type_id, variant),
            own_layout.tag_size,
        );
    }

    // Operators

    unsafe fn write_unary(&mut self, value_tree: u32, target_place: u32) {
        let character = tree(value_tree).value as u8;
        let first = tree(value_tree).first;
        if character == b'*' {
            let slot = self.place(value_tree, false);
            self.write_load(&slot, target_place);
            self.move_out(&slot);
            return;
        }
        let type_id = self.type_after_changes(first);
        let source_place = self.new_value(first);
        if type_(type_id).kind == TypeKind::Primitive {
            if character == b'-' {
                self.emit_instruction(
                    Op::Negate,
                    layout_of(type_id).size,
                    flag_of(type_id),
                    target_place,
                    source_place,
                    0,
                );
            } else if is_primitive(type_id, K_BOOL) {
                let one = self.reserve_in_frame(1, 1);
                self.write_number_at(one, 1, 1);
                self.emit_instruction(Op::Xor, 1, 0, target_place, source_place, one);
            } else {
                self.emit_instruction(
                    Op::Not,
                    layout_of(type_id).size,
                    0,
                    target_place,
                    source_place,
                    0,
                );
            }
            return;
        }
        if type_id == NEVER {
            return;
        }
        let start = begin_arguments();
        push_argument(source_place, type_id);
        self.call_method(
            trait_use_of(
                CORE[if character == b'-' { C_NEG } else { C_NOT }],
                type_id,
                0,
            ),
            if character == b'-' { b"neg" } else { b"not" },
            start,
            target_place,
            self.type_before_changes(value_tree),
        );
    }

    unsafe fn write_binary(&mut self, value_tree: u32, target_place: u32) {
        let operator = tree(value_tree).value;
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let is_and_or_or = operator == operator_made_of(b'&', b'&', 0)
            || operator == operator_made_of(b'|', b'|', 0);
        if is_and_or_or {
            self.write_condition_value(value_tree, target_place);
            return;
        }
        let left_type = self.type_after_changes(left);
        let right_type = self.type_after_changes(right);
        let trait_name = operator_trait(operator);
        let is_on_numbers = is_simple_number(left_type)
            && is_simple_number(right_type)
            && layout_of(left_type).size != 0;
        if is_on_numbers {
            let left_slot = self.new_value(left);
            let right_slot = self.new_value(right);
            self.write_simple_binary(value_tree, left_type, left_slot, right_slot, target_place);
            return;
        }
        if trait_name < C_PARTIAL_EQ {
            let mark = self.owned_count;
            let left_slot = self.new_value(left);
            self.drop_part_with_scope(left, left_slot, right);
            let right_slot = self.new_value(right);
            self.forget_parts(mark);
            let start = begin_arguments();
            push_argument(left_slot, left_type);
            push_argument(right_slot, right_type);
            self.call_method(
                trait_use_of(CORE[trait_name], left_type, right_type),
                operator_name(trait_name),
                start,
                target_place,
                self.type_before_changes(value_tree),
            );
            return;
        }
        // == and < take references
        let left_slot = self.changed_place(left, false);
        let right_slot = self.changed_place(right, false);
        self.write_compare(operator, &left_slot, &right_slot, target_place);
    }

    unsafe fn write_compare(
        &mut self,
        operator: u32,
        left: &Slot,
        right: &Slot,
        target_place: u32,
    ) {
        let first = type_of(TypeKind::Reference, 0, left.type_id);
        let second = type_of(TypeKind::Reference, 0, right.type_id);
        let left_place = self.reserve_for_type(first);
        let right_place = self.reserve_for_type(second);
        self.write_address(left, left_place);
        self.write_address(right, right_place);
        let start = begin_arguments();
        push_argument(left_place, first);
        push_argument(right_place, second);
        let name: &[u8] = if operator == operator_made_of(b'=', b'=', 0) {
            b"eq"
        } else if operator == operator_made_of(b'!', b'=', 0) {
            b"ne"
        } else if operator == operator_made_of(b'<', 0, 0) {
            b"lt"
        } else if operator == operator_made_of(b'>', 0, 0) {
            b"gt"
        } else if operator == operator_made_of(b'<', b'=', 0) {
            b"le"
        } else {
            b"ge"
        };
        let trait_use_id =
            trait_use_of(CORE[operator_trait(operator)], left.type_id, right.type_id);
        self.call_method(
            trait_use_id,
            name,
            start,
            target_place,
            primitive_type(K_BOOL),
        );
    }

    // Both sides are numbers
    unsafe fn write_simple_binary(
        &mut self,
        value_tree: u32,
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
    ) {
        let mut operator = tree(value_tree).value;
        if tree(value_tree).kind == Node::AssignOperator {
            operator = without_equal(operator);
        }
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        let mut left_place = first;
        let mut right_place = second;
        let code = operator_code(operator);
        let is_swapped =
            operator == operator_made_of(b'>', 0, 0) || operator == operator_made_of(b'>', b'=', 0);
        if is_swapped {
            left_place = second;
            right_place = first;
        }
        let is_shift = code == Op::ShiftLeft || code == Op::ShiftRight;
        if is_shift {
            // The count can have another size: only its low bits are used
            let count = self.reserve_in_frame(16, 16);
            self.write_number_at(count, 0, 16);
            self.write_copy(count, right_place, 1);
            right_place = count;
        }
        let can_fail = (code == Op::Div || code == Op::Rem) && flag != WITH_FLOAT;
        if can_fail {
            self.check_division(right_place, size, code == Op::Div);
            if flag & WITH_SIGN != 0 {
                self.check_lowest(left_place, right_place, size, code == Op::Div);
            }
        }
        self.emit_instruction(code, size, flag, target_place, left_place, right_place);
    }

    // The lowest number divided by -1 is too large for its type: Rust always stops there
    unsafe fn check_lowest(&mut self, left: u32, right: u32, size: u64, is_division: bool) {
        let lowest = self.reserve_in_frame(size, size);
        let minus_one = self.reserve_in_frame(size, size);
        // A number of 128 bits is written in two halves
        let half = if size == 16 { 8 } else { size };
        if size == 16 {
            self.write_number_at(lowest, 0, 8);
            self.write_number_at(minus_one, !0, 8);
        }
        let high = (size - half) as u32;
        self.write_number_at(lowest + high, 1 << half * 8 - 1, half);
        self.write_number_at(minus_one + high, !0, half);
        let same_answer_place = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.emit_instruction(Op::Equal, size, 0, same_answer_place, left, lowest);
        self.jump_if_zero(same_answer_place, end);
        self.emit_instruction(Op::Equal, size, 0, same_answer_place, right, minus_one);
        self.jump_if_zero(same_answer_place, end);
        self.call_panic(if is_division {
            b"panic_const_div_overflow"
        } else {
            b"panic_const_rem_overflow"
        });
        self.place_label(end);
    }

    unsafe fn check_division(&mut self, divisor: u32, size: u64, is_division: bool) {
        let zero = self.reserve_in_frame(size, size);
        let answer_place = self.reserve_in_frame(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.write_number_at(zero, 0, size);
        self.emit_instruction(Op::NotEqual, size, 0, answer_place, divisor, zero);
        self.jump_if_zero(answer_place, wrong);
        self.write_jump(end);
        self.place_label(wrong);
        self.call_panic(if is_division {
            b"panic_const_div_by_zero"
        } else {
            b"panic_const_rem_by_zero"
        });
        self.place_label(end);
    }

    // a += b. The two values are not read in the same order for numbers and for the trait:
    // this is a rule of Rust
    unsafe fn write_assign_operator(&mut self, value_tree: u32) {
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let left_type = self.type_after_changes(left);
        let right_type = self.type_after_changes(right);
        let is_on_numbers = is_simple_number(left_type) && is_simple_number(right_type);
        if is_on_numbers {
            let right_slot = self.new_value(right);
            let slot = self.changed_place(left, true);
            let left_slot = self.reserve_for_type(left_type);
            self.write_load(&slot, left_slot);
            self.write_simple_binary(value_tree, left_type, left_slot, right_slot, left_slot);
            self.write_store(&slot, left_slot);
            return;
        }
        let slot = self.changed_place(left, true);
        let own = type_of(TypeKind::Reference, 1, slot.type_id);
        let left_slot = self.reserve_for_type(own);
        self.write_address(&slot, left_slot);
        let right_slot = self.new_value(right);
        let start = begin_arguments();
        push_argument(left_slot, own);
        push_argument(right_slot, right_type);
        let operator = without_equal(tree(value_tree).value);
        let trait_name = operator_trait(operator);
        let nothing = self.reserve_in_frame(0, 1);
        self.call_method(
            trait_use_of(CORE[trait_name + C_ADD_ASSIGN], slot.type_id, right_type),
            assign_name(trait_name),
            start,
            nothing,
            UNIT,
        );
    }

    // Jump to other if the condition is false
    unsafe fn write_condition(&mut self, value_tree: u32, other: u32) {
        let outside = self.condition_mark;
        self.condition_mark = self.owned_count;
        self.write_condition_part(value_tree, other);
        self.condition_mark = outside;
    }

    // The code goes on if the condition is true, and jumps to other if not. && and || need
    // no value: they are only jumps
    unsafe fn write_condition_part(&mut self, value_tree: u32, other: u32) {
        let node = tree(value_tree);
        if node.kind == Node::Paren {
            self.write_condition_part(node.first, other);
            return;
        }
        let is_and = node.kind == Node::Binary && node.value == operator_made_of(b'&', b'&', 0);
        if is_and {
            self.write_condition_part(node.first, other);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), other);
            return;
        }
        let is_or = node.kind == Node::Binary && node.value == operator_made_of(b'|', b'|', 0);
        if is_or {
            let second = self.new_label();
            let true_label = self.new_label();
            self.write_condition(node.first, second);
            self.write_jump(true_label);
            self.place_label(second);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), other);
            self.place_label(true_label);
            return;
        }
        let mark = self.owned_count;
        if node.kind == Node::LetCondition {
            let value = child(value_tree, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(node.first));
            if self.owned_count == self.condition_mark {
                self.write_pattern(node.first, &slot, other);
            } else {
                let wrong = self.new_label();
                let good = self.new_label();
                self.write_pattern(node.first, &slot, wrong);
                self.write_jump(good);
                self.place_label(wrong);
                self.drop_from(self.condition_mark);
                self.write_jump(other);
                self.place_label(good);
            }
            self.bind_pattern(node.first, &slot);
            return;
        }
        let frame_place = self.reserve_in_frame(1, 1);
        self.write_value(value_tree, frame_place);
        self.end_scope(mark);
        if self.owned_count == self.condition_mark {
            self.jump_if_zero(frame_place, other);
            return;
        }
        // Values of the let before are dropped too
        let good = self.new_label();
        let wrong = self.new_label();
        self.jump_if_zero(frame_place, wrong);
        self.write_jump(good);
        self.place_label(wrong);
        self.drop_from(self.condition_mark);
        self.write_jump(other);
        self.place_label(good);
    }

    unsafe fn write_condition_value(&mut self, value_tree: u32, target_place: u32) {
        let other = self.new_label();
        let end = self.new_label();
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.write_condition(value_tree, other);
        self.end_scope(mark);
        self.depths = outside;
        self.write_number_at(target_place, 1, 1);
        self.write_jump(end);
        self.place_label(other);
        self.write_number_at(target_place, 0, 1);
        self.place_label(end);
    }

    unsafe fn write_range(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let last = child(value_tree, RANGE_LAST);
        let type_id = self.type_before_changes(value_tree);
        let has_first = tree(first).kind != Node::Nothing;
        let mark = self.owned_count;
        if has_first {
            let frame_place = target_place + field_offset(type_id, 0, 0) as u32;
            self.write_value(first, frame_place);
            self.drop_part_with_scope(first, frame_place, last);
        }
        if tree(last).kind != Node::Nothing {
            self.write_value(
                last,
                target_place + field_offset(type_id, 0, has_first as u32) as u32,
            );
        }
        self.forget_parts(mark);
        // RangeInclusive also says if it is finished
        if shape_of(type_id, 0).count == 3 {
            self.write_number_at(target_place + field_offset(type_id, 0, 2) as u32, 0, 1);
        }
    }

    unsafe fn write_repeat(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let one = type_part(type_id, INSIDE_TYPE);
        let count = constant_number(type_part(type_id, ARRAY_COUNT));
        let size = layout_of(one).size;
        if count == 0 {
            let unused = new_place(false, self.new_value(tree(value_tree).first), one);
            self.drop_place(&unused);
            return;
        }
        self.write_value(tree(value_tree).first, target_place);
        let has_nothing_to_repeat = size == 0 || count == 1;
        if has_nothing_to_repeat {
            return;
        }
        // Copy the first value to the others, with more and more bytes
        let mut done = size;
        while done < size * count {
            let mut index = done;
            if done + index > size * count {
                index = size * count - done;
            }
            self.write_copy(target_place + done as u32, target_place, index);
            done += index;
        }
    }

    // ..v in a struct value. done has one bit for each field that is already written
    // a, .. or a, ..base: the fields that are not written come from the base, or from their
    // default values
    unsafe fn load_other_fields(
        &mut self,
        value_tree: u32,
        target_place: u32,
        type_id: u32,
        variant: u32,
    ) {
        let fields = used_by_tree(value_tree);
        let base = tree(value_tree).last;
        let has_base = tree(base).kind != Node::Nothing;
        let base_place = if has_base {
            self.changed_place(base, false)
        } else {
            new_place(false, target_place, type_id)
        };
        let mut field = tree(fields).first;
        let mut number: u32 = 0;
        while field != 0 {
            let frame_place = target_place + field_offset(type_id, variant, number) as u32;
            let is_missing = !has_field_value(value_tree, fields, field);
            let comes_from_base = is_missing && has_base;
            if comes_from_base {
                let one = self.field_place(&base_place, variant, number);
                self.write_load(&one, frame_place);
                self.move_out(&one);
            } else if is_missing {
                self.default_field(value_tree, field, frame_place, type_id);
            }
            field = tree(field).next;
            number += 1;
        }
    }

    unsafe fn default_field(
        &mut self,
        value_tree: u32,
        field: u32,
        target_place: u32,
        type_id: u32,
    ) {
        if constant_value(field) == 0 {
            fail_at(
                tree_file(value_tree),
                tree(value_tree).start as usize,
                b"a field has no value",
            );
        }
        let field_type = finish_type(type_of_field(field, type_id));
        self.load_constant(field, type_id, target_place, field_type);
    }

    unsafe fn write_struct_value(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let fields = used_by_tree(value_tree);
        let variant = variant_number(type_id, fields);
        let mut field = tree(tree(value_tree).first).next;
        let mark = self.owned_count;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let number = field_place_number(fields, tree(field).value);
                let frame_place = target_place + field_offset(type_id, variant, number) as u32;
                self.write_value(tree(field).first, frame_place);
                self.drop_part_with_scope(tree(field).first, frame_place, tree(field).next);
            }
            field = tree(field).next;
        }
        if tree(value_tree).flags & FLAG_REST != 0 {
            self.load_other_fields(value_tree, target_place, type_id, variant);
        }
        self.forget_parts(mark);
        self.set_variant(target_place, type_id, variant);
    }

    unsafe fn capture_source(&mut self, capture: &Capture) -> Slot {
        let mut slot = self.variable_place(capture.variable);
        let mut step: u32 = 0;
        while step < capture.steps_count {
            let one = capture_step(capture.steps + step);
            slot = if one == STEP_DEREF {
                self.pointed_place(&slot, capture.mode == BY_MUT)
            } else {
                self.field_place(&slot, 0, one)
            };
            step += 1;
        }
        return slot;
    }

    unsafe fn write_closure_value(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let mut capture_number = first_capture_of(value_tree);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = capture_with_number(capture_number);
            let source = self.capture_source(capture);
            let frame_place = target_place + field_offset(type_id, 0, i) as u32;
            if capture.mode == BY_COPY {
                self.write_load(&source, frame_place);
                self.move_out(&source);
            } else {
                self.write_address(&source, frame_place);
            }
            i += 1;
            capture_number = capture.next;
        }
    }

    // Blocks

    unsafe fn write_block_value(&mut self, block: u32, target_place: u32) {
        self.write_any_block(block, target_place, false);
    }

    // With the old editions, the temporary values at the end of a block that is only a
    // value live as long as the ones around
    unsafe fn keep_block(&mut self, block: u32, target_place: u32) {
        self.write_any_block(block, target_place, keeps_temporary(block));
    }

    unsafe fn write_any_block(&mut self, block: u32, target_place: u32, keeps: bool) {
        let is_plain_block = changed_type_of(block) == 0 && borrow_type_of(block) == 0;
        if is_plain_block {
            self.write_block(block, target_place, keeps);
            return;
        }
        let type_id = self.type_before_changes(block);
        let source_place = self.reserve_for_type(type_id);
        self.write_block(block, source_place, keeps);
        let mut last = type_id;
        let mut frame_place = source_place;
        if borrow_type_of(block) != 0 {
            let mut inside = new_place(false, source_place, type_id);
            let mut derefs = derefs_count_of(block);
            while derefs > 0 {
                inside = self.pointed_place(&inside, false);
                derefs -= 1;
            }
            last = self.concrete_type(borrow_type_of(block));
            frame_place = self.reserve_for_type(last);
            self.write_address(&inside, frame_place);
        }
        if changed_type_of(block) != 0 {
            let new_type = self.concrete_type(changed_type_of(block));
            self.write_changed_value(frame_place, last, target_place, new_type);
        } else {
            self.write_copy(target_place, frame_place, layout_of(last).size);
        }
    }

    // With keeps, the temporaries of the last value live as long as the ones around the block
    unsafe fn write_block(&mut self, block_tree: u32, target_place: u32, keeps: bool) {
        // They live longer than the block, so they are before its scope
        let first = self.super_lets(block_tree);
        let top = self.top;
        let mark = self.owned_count;
        let outside = self.enter_scope();
        let last = last_value(block_tree);
        let mut last_mark = NO_MARK;
        let mut statement = first;
        while statement != 0 {
            if statement != last {
                self.write_statement(statement);
                statement = tree(statement).next;
                continue;
            }
            last_mark = self.owned_count;
            if keeps {
                self.depths.temporaries = outside.temporaries;
            }
            self.write_value(tree(statement).first, target_place);
            statement = tree(statement).next;
        }
        self.depths = outside;
        if last_mark == NO_MARK {
            self.end_scope(mark);
            self.free_frame_after(top);
            return;
        }
        if !keeps {
            self.end_inside_let(last_mark);
        }
        self.drop_range(mark, last_mark);
        self.forget_owned(mark, last_mark);
        if !keeps {
            self.free_frame_after(top);
        }
    }

    // The super let at the start of a block: pin!(v) is { super let p = v; &mut p }, and p
    // lives as long as the value of the block. Returns the next statement
    unsafe fn super_lets(&mut self, block_tree: u32) -> u32 {
        let mut statement = tree(block_tree).first;
        while is_super_let(statement) {
            let path = tree(statement).first;
            let value_tree = child(statement, LET_VALUE);
            let is_only_a_name = tree(path).kind == Node::PatternName
                && tree(tree(path).first).kind == Node::Nothing
                && tree(value_tree).kind != Node::Nothing;
            if !is_only_a_name {
                self.stop_here(b"super let with a pattern is not done");
                return 0;
            }
            let mark = self.owned_count;
            extend_life(value_tree);
            let type_id = self.type_after_changes(value_tree);
            let frame_place = self.reserve_for_type(type_id);
            self.write_value(value_tree, frame_place);
            let is_in_let = has_extended_life(block_tree);
            set_has_extended_life(path, is_in_let);
            if !is_in_let {
                self.end_with_statement(mark);
            }
            self.set_variable_place(path, frame_place);
            self.temporary_place(path, frame_place, type_id);
            statement = tree(statement).next;
        }
        return statement;
    }

    // A let, or a value that is not used
    unsafe fn write_statement(&mut self, statement: u32) {
        let kind = tree(statement).kind;
        if is_super_let(statement) {
            self.stop_here(b"super let after another statement is not done");
            return;
        }
        if kind == Node::Let {
            let kept = self.kept_top;
            let extended = self.depths.extended;
            self.depths.extended = self.depths.variables;
            self.write_let(statement);
            self.depths.extended = extended;
            self.kept_top = kept;
            return;
        }
        let has_value = kind == Node::StatementSemicolon || kind == Node::StatementValue;
        if !has_value {
            return;
        }
        let top = self.top;
        let mark = self.owned_count;
        let value_tree = tree(statement).first;
        let result = self.type_after_changes(value_tree);
        let slot = new_place(false, self.reserve_for_type(result), result);
        self.write_value(value_tree, slot.frame_place);
        self.drop_place(&slot);
        self.end_scope(mark);
        self.top = top;
    }

    unsafe fn write_let(&mut self, statement: u32) {
        let path = tree(statement).first;
        let value_tree = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mark = self.owned_count;
        if tree(value_tree).kind == Node::Nothing {
            self.make_variables(path, true);
            return;
        }
        extend_life(value_tree);
        let is_only_a_name = tree(path).kind == Node::PatternName
            && borrow_type_of(path) == 0
            && tree(tree(path).first).kind == Node::Nothing;
        if is_only_a_name {
            let type_id = self.type_after_changes(value_tree);
            let frame_place = self.reserve_for_type(type_id);
            self.write_value(value_tree, frame_place);
            self.set_variable_place(path, frame_place);
            let place = new_place(false, frame_place, type_id);
            self.drop_with_scope(path, &place, Role::Variable);
            self.end_temporary(mark);
            return;
        }
        if has_reference(path) {
            extend_place(value_tree);
        }
        let place = self.changed_place(value_tree, pattern_changes(path));
        if tree(other).kind == Node::Nothing {
            self.write_pattern(path, &place, 0);
        } else {
            let wrong = self.new_label();
            let good = self.new_label();
            self.write_pattern(path, &place, wrong);
            self.write_jump(good);
            self.place_label(wrong);
            self.drop_from(mark);
            self.mark_as_absent(mark);
            let nothing = self.reserve_in_frame(0, 1);
            self.write_block_value(other, nothing);
            self.place_label(good);
        }
        self.bind_pattern(path, &place);
        self.end_temporary(mark);
    }

    // Give a place to the variables of a pattern
    unsafe fn make_variables(&mut self, pattern: u32, is_empty: bool) {
        let is_first_use =
            tree(pattern).kind == Node::PatternName && tree(pattern).other == pattern;
        if is_first_use {
            let type_id = self.concrete_type(type_of_variable(pattern));
            let frame_place = self.reserve_for_type(type_id);
            self.set_variable_place(pattern, frame_place);
            let needs_a_flag = is_empty && needs_drop(type_id);
            if needs_a_flag {
                // Like a value that is moved
                let place = new_place(false, frame_place, type_id);
                let path = self.drop_with_scope(pattern, &place, Role::Variable);
                let flag = (*self.paths.add(path as usize)).flag;
                self.write_number_at(flag, 1, 1);
            }
        }
        if tree(pattern).kind == Node::PatternOr {
            // write_or_pattern gives a new place to the number of the side that matched
            *self.variables.add(pattern as usize) = 0;
        }
        let mut current = tree(pattern).first;
        while current != 0 {
            if is_pattern(tree(current).kind) {
                self.make_variables(current, is_empty);
            }
            current = tree(current).next;
        }
    }

    unsafe fn open_exit(&mut self, value_tree: u32, next: u32, end: u32, target_place: u32) {
        *self.exits.add(self.exits_count) = Exit {
            tree: value_tree,
            label: tree(value_tree).value,
            next,
            end,
            to: target_place,
            mark: self.owned_count,
        };
        self.exits_count += 1;
    }

    unsafe fn find_exit(&self, label: u32) -> usize {
        let mut i = self.exits_count;
        while i > 0 {
            i -= 1;
            let exit = &*self.exits.add(i);
            let is_wanted_exit = label == 0 && tree(exit.tree).kind != Node::BlockValue
                || label != 0 && exit.label == label;
            if is_wanted_exit {
                return i;
            }
        }
        stop_with_message(b"break without a loop");
        return 0;
    }

    // for x in v { } becomes loop { match iterator.next() { Some(x) => { }, None => break
    // } }
    unsafe fn write_for(&mut self, value_tree: u32) {
        let value = child(value_tree, FOR_VALUE);
        let type_id = self.type_after_changes(value);
        let source_place = self.new_value(value);
        let iterator = finish_type(name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0));
        let frame_place = self.reserve_for_type(iterator);
        let whole = new_place(false, frame_place, iterator);
        let start = begin_arguments();
        push_argument(source_place, type_id);
        self.call_method(
            trait_use_of(CORE[C_INTO_ITERATOR], type_id, 0),
            b"into_iter",
            start,
            frame_place,
            iterator,
        );
        self.drop_with_scope(value_tree, &whole, Role::Temporary);
        let own = type_of(TypeKind::Reference, 1, iterator);
        let address = self.reserve_for_type(own);
        let size = layout_of(iterator).size as u32;
        self.emit_instruction(Op::Address, 8, 0, address, frame_place, size);
        let item = finish_type(name_type(C_ITERATOR, b"Item", iterator, 0));
        let option = named_type(core_item(b"option", b"Option"), item);
        let one = self.reserve_for_type(option);
        let next = self.new_label();
        let end = self.new_label();
        self.place_label(next);
        push_argument(address, own);
        self.call_method(
            trait_use_of(CORE[C_ITERATOR], iterator, 0),
            b"next",
            start,
            one,
            option,
        );
        let slot = new_place(false, one, option);
        self.test_variant(&slot, 1, end);
        let mut inside = self.field_place(&slot, 1, 0);
        let nothing = self.reserve_in_frame(0, 1);
        self.open_exit(value_tree, next, end, nothing);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        inside.path = self.drop_with_scope(child(value_tree, FOR_BLOCK), &inside, Role::Variable);
        self.write_pattern(tree(value_tree).first, &inside, 0);
        self.bind_pattern(tree(value_tree).first, &inside);
        self.keep_block(child(value_tree, FOR_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
    }

    // v? calls v.branch(). For Continue(x) the value is x. For Break(r) the function, or
    // the try block around, ends with from_residual(r)
    unsafe fn try_code(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let type_id = self.type_after_changes(first);
        let source_place = self.new_value(first);
        let output = finish_type(name_type(C_TRY, b"Output", type_id, 0));
        let residual = finish_type(name_type(C_TRY, b"Residual", type_id, 0));
        let start = STACK_COUNT;
        push_type(residual);
        push_type(output);
        let flow = new_type(TypeKind::Named, core_item(b"ops", b"ControlFlow"), 0, start);
        let frame_place = self.reserve_for_type(flow);
        let arguments = begin_arguments();
        push_argument(source_place, type_id);
        self.call_method(
            trait_use_of(CORE[C_TRY], type_id, 0),
            b"branch",
            arguments,
            frame_place,
            flow,
        );
        let slot = new_place(false, frame_place, flow);
        let other = self.new_label();
        let end = self.new_label();
        let going = variant_by_name(flow, b"Continue");
        self.test_variant(&slot, going, other);
        let inside = self.field_place(&slot, going, 0);
        self.write_load(&inside, target_place);
        self.write_jump(end);
        self.place_label(other);
        let left = self.field_place(&slot, 1 - going, 0);
        self.leave_with_residual(left.frame_place + left.offset, residual);
        self.place_label(end);
    }

    unsafe fn write_yeet(&mut self, value_tree: u32) {
        let inside = tree(value_tree).first;
        let has_value = tree(inside).kind != Node::Nothing;
        let type_id = if has_value {
            self.type_after_changes(inside)
        } else {
            UNIT
        };
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        // The only field of Yeet is at its start
        let frame_place = self.reserve_for_type(residual);
        if has_value {
            self.write_value(inside, frame_place);
        }
        self.leave_with_residual(frame_place, residual);
    }

    // The end of the function, or of the try block around, with from_residual
    unsafe fn leave_with_residual(&mut self, frame_place: u32, residual: u32) {
        let arguments = begin_arguments();
        push_argument(frame_place, residual);
        let result = if self.try_label != 0 {
            self.try_type
        } else {
            self.result_type()
        };
        let place = if self.try_label != 0 {
            self.try_place
        } else {
            self.result
        };
        self.call_method(
            trait_use_of(CORE[C_FROM_RESIDUAL], result, residual),
            b"from_residual",
            arguments,
            place,
            result,
        );
        if self.try_label != 0 {
            self.leave_scopes(self.try_mark);
            self.write_jump(self.try_label);
        } else {
            self.leave_scopes(0);
            self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
        }
    }

    unsafe fn try_block(&mut self, value_tree: u32, target_place: u32) {
        let label = self.try_label;
        let place = self.try_place;
        let type_id = self.try_type;
        let mark = self.try_mark;
        self.try_mark = self.owned_count;
        self.try_label = self.new_label();
        self.try_place = target_place;
        self.try_type = self.type_before_changes(value_tree);
        let output = finish_type(name_type(C_TRY, b"Output", self.try_type, 0));
        let source_place = self.reserve_for_type(output);
        self.write_block_value(tree(value_tree).first, source_place);
        let start = begin_arguments();
        push_argument(source_place, output);
        self.call_method(
            trait_use_of(CORE[C_TRY], self.try_type, 0),
            b"from_output",
            start,
            target_place,
            self.try_type,
        );
        self.place_label(self.try_label);
        self.try_label = label;
        self.try_mark = mark;
        self.try_place = place;
        self.try_type = type_id;
    }

    unsafe fn result_type(&self) -> u32 {
        if self.closure != 0 {
            return type_part(self.closure_type(), SIGNATURE_RESULT);
        }
        return concrete(written_result(self.item), self.arguments);
    }

    // (Type, a.b), or (Enum, Variant.a)
    unsafe fn offset_of(&self, value_tree: u32) -> u64 {
        let node = tree(value_tree);
        let mut type_id = concrete(type_from(node.first, self.item), self.arguments);
        let end = token(node.other as usize).value as usize;
        let mut i = tree(node.first).token_end as usize;
        let mut offset: u64 = 0;
        // The variant that the name before this one gives, and its fields
        let mut variant: u32 = 0;
        let mut variant_fields: u32 = 0;
        while i < end {
            let kind = token(i).kind;
            let has_text =
                kind == TokenKind::Integer || kind == TokenKind::Name || kind == TokenKind::RawName;
            if kind == TokenKind::Float {
                self.fail(value_tree, b"0.1 in offset_of is not done");
            }
            let is_variant = has_text && variant_fields == 0 && is_named(type_(type_id), Def::Enum);
            if is_variant {
                variant_fields = fields_of_variant(type_id, token(i).value);
                variant = variant_number(type_id, variant_fields);
            } else if has_text {
                let number_info = if kind == TokenKind::Integer {
                    integer_value(token_text(token(i))).low as u32
                } else if variant_fields != 0 {
                    field_place_number(variant_fields, token(i).value)
                } else {
                    field_number(type_id, token(i).value)
                };
                offset += field_offset(type_id, variant, number_info);
                type_id = type_of_variant_field(type_id, variant, number_info);
                variant = 0;
                variant_fields = 0;
            }
            i += 1;
        }
        return offset;
    }

    unsafe fn write_builtin(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            self.write_value(node.first, target_place);
            return;
        }
        if node.value == K_OFFSET_OF {
            let offset = self.offset_of(value_tree);
            self.write_number_at(target_place, offset, 8);
            return;
        }
        self.fail(value_tree, b"this builtin is not done");
    }

    // Change of type

    // Write a value as another type, for a change that the source does not write, like
    // &[T; 3] to &[T]
    unsafe fn write_changed_value(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let type_info = type_(old_type);
        let other_info = type_(new_type);
        let is_same_type = old_type == new_type || old_type == NEVER;
        if is_same_type {
            self.write_copy(target_place, source_place, layout_of(old_type).size);
            return;
        }
        if other_info.kind == TypeKind::FunctionPointer {
            if type_info.kind == TypeKind::FunctionPointer {
                self.write_copy(target_place, source_place, 8);
            } else {
                self.function_address(old_type, target_place);
            }
            return;
        }
        let are_addresses = (type_info.kind == TypeKind::Reference
            || type_info.kind == TypeKind::Pointer)
            && (other_info.kind == TypeKind::Reference || other_info.kind == TypeKind::Pointer);
        if are_addresses {
            self.write_copy(target_place, source_place, 8);
            self.change_extra(
                source_place,
                type_part(old_type, INSIDE_TYPE),
                target_place,
                type_part(new_type, INSIDE_TYPE),
            );
            return;
        }
        let is_same_struct = type_info.kind == TypeKind::Named
            && other_info.kind == TypeKind::Named
            && type_info.subject == other_info.subject;
        if is_same_struct {
            // Box<T> to Box<dyn Trait>
            let count = shape_of(old_type, 0).count;
            let mut i: u32 = 0;
            while i < count {
                self.write_changed_value(
                    source_place + field_offset(old_type, 0, i) as u32,
                    type_of_variant_field(old_type, 0, i),
                    target_place + field_offset(new_type, 0, i) as u32,
                    type_of_variant_field(new_type, 0, i),
                );
                i += 1;
            }
            return;
        }
        let are_patterns =
            type_info.kind == TypeKind::Pattern && other_info.kind == TypeKind::Pattern;
        if are_patterns {
            self.write_changed_value(
                source_place,
                type_part(old_type, INSIDE_TYPE),
                target_place,
                type_part(new_type, INSIDE_TYPE),
            );
            return;
        }
        fail_type(b"change of type that is not done: ", new_type);
    }

    // The second half of a pointer, when a becomes b
    unsafe fn change_extra(
        &mut self,
        source_place: u32,
        left: u32,
        target_place: u32,
        to_type: u32,
    ) {
        if extra_of(to_type) == THIN {
            return;
        }
        let mut from_info = left;
        let mut to_info = to_type;
        while type_(from_info).kind == TypeKind::Named
            && type_(to_info).kind == TypeKind::Named
            && from_info != to_info
        {
            let last = shape_of(from_info, 0).count - 1;
            from_info = type_of_variant_field(from_info, 0, last);
            to_info = type_of_variant_field(to_info, 0, last);
        }
        let has_same_extra = from_info == to_info
            || type_(from_info).kind == type_(to_info).kind
                && type_(from_info).kind != TypeKind::Dyn;
        if has_same_extra {
            self.write_copy(target_place + 8, source_place + 8, 8);
            return;
        }
        if type_(to_info).kind == TypeKind::Slice {
            let count = constant_number(type_part(from_info, ARRAY_COUNT));
            self.write_number_at(target_place + 8, count, 8);
            return;
        }
        let wanted = main_trait(to_info, from_info);
        if type_(from_info).kind != TypeKind::Dyn {
            self.memory_address(target_place + 8, table(wanted));
            return;
        }
        let trait_use_id = main_trait(from_info, from_info);
        let frame_place = if type_(wanted).subject == 0 {
            source_place + 8
        } else {
            self.find_table(source_place + 8, trait_use_id, wanted)
        };
        self.write_copy(target_place + 8, frame_place, 8);
    }

    unsafe fn function_address(&mut self, type_id: u32, target_place: u32) {
        let type_info = type_(type_id);
        let mut index: u32 = 0;
        if type_info.kind == TypeKind::Closure {
            index = instance(
                CLOSURE_POINTER,
                type_info.subject,
                closure_arguments(type_id),
            );
        } else if is_constructor(type_info) {
            index = instance(SHIM, type_id, UNIT);
        } else {
            choose_function(type_id);
            index = found_instance(type_id);
        }
        self.emit_instruction(Op::Function, 8, 0, target_place, index, 0);
    }

    // as

    // The number of the variant, as a number of another type
    unsafe fn cast_enum(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let slot = new_place(false, source_place, old_type);
        let frame_place = self.reserve_in_frame(8, 8);
        self.read_discriminant(&slot, frame_place);
        let repr = repr_of(type_tree(old_type));
        let sign = if is_unsigned_repr(&repr) {
            0
        } else {
            WITH_SIGN
        };
        let new_size = layout_of(new_type).size as u32;
        self.emit_instruction(Op::Convert, 8, sign, target_place, frame_place, new_size);
    }

    // v as T
    unsafe fn write_cast(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let type_info = type_(old_type);
        let other_info = type_(new_type);
        if old_type == NEVER {
            return;
        }
        let is_function =
            type_info.kind == TypeKind::FunctionItem || type_info.kind == TypeKind::Closure;
        if is_function {
            self.function_address(old_type, target_place);
            return;
        }
        let are_structs = type_info.kind == TypeKind::Named && other_info.kind == TypeKind::Named;
        if are_structs {
            // Box<[T; 3]> to Box<[T]>
            self.write_changed_value(source_place, old_type, target_place, new_type);
            return;
        }
        if type_info.kind == TypeKind::Named {
            self.cast_enum(source_place, old_type, target_place, new_type);
            return;
        }
        let size = layout_of(old_type).size;
        let new_size = layout_of(new_type).size;
        let is_pointer =
            type_info.kind == TypeKind::Reference || type_info.kind == TypeKind::Pointer;
        let is_pointer_change = is_pointer
            && (other_info.kind == TypeKind::Reference || other_info.kind == TypeKind::Pointer);
        if is_pointer_change {
            self.write_copy(
                target_place,
                source_place,
                if size < new_size { size } else { new_size },
            );
            return;
        }
        let has_same_bits = flag_of(old_type) == flag_of(new_type) && size == new_size
            || is_pointer && new_size == 8
            || other_info.kind == TypeKind::Pointer && size == 8;
        if has_same_bits {
            self.write_copy(target_place, source_place, new_size);
            return;
        }
        let sign = if flag_of(new_type) == WITH_SIGN {
            TO_SIGNED
        } else {
            0
        };
        let float = if flag_of(new_type) == WITH_FLOAT {
            TO_FLOAT
        } else {
            0
        };
        let used_size = if is_pointer { 8 } else { size };
        self.emit_instruction(
            Op::Convert,
            used_size,
            flag_of(old_type),
            target_place,
            source_place,
            new_size as u32 | sign | float,
        );
    }

    // Number of the variant in the source, on 8 bytes
    unsafe fn read_discriminant(&mut self, slot: &Slot, target_place: u32) {
        let own_layout = layout_of(slot.type_id);
        let size = own_layout.tag_size;
        let has_no_discriminant = type_(slot.type_id).kind != TypeKind::Named
            || own_layout.count == 0
            || definition(type_(slot.type_id).subject).kind != Def::Enum;
        if has_no_discriminant {
            self.write_number_at(target_place, 0, 8);
            return;
        }
        if size == 0 {
            let has_data = own_layout.data_variant != NO_VARIANT;
            let variant = if has_data { own_layout.data_variant } else { 0 };
            self.write_number_at(
                target_place,
                shape_of(slot.type_id, variant).discriminant,
                8,
            );
            return;
        }
        let tag = slot_at(slot, own_layout.tag_offset as u32, size_type(size));
        let frame_place = self.reserve_for_type(tag.type_id);
        self.write_load(&tag, frame_place);
        if own_layout.data_variant == NO_VARIANT {
            let repr = repr_of(type_tree(slot.type_id));
            let is_unsigned = repr.integer != 0 && name_text(repr.integer)[0] == b'u'
                || !has_negative(slot.type_id);
            let sign = if is_unsigned { 0 } else { WITH_SIGN };
            self.emit_instruction(Op::Convert, size, sign, target_place, frame_place, 8);
            return;
        }
        self.discriminant_from_free_tag(slot.type_id, frame_place, target_place);
    }

    // The free values of the tag give the variants without data, in their order. All the other
    // values mean the variant with data
    unsafe fn discriminant_from_free_tag(
        &mut self,
        type_id: u32,
        frame_place: u32,
        target_place: u32,
    ) {
        let own_layout = layout_of(type_id);
        let size = own_layout.tag_size;
        let mut i: u32 = 0;
        let end = self.new_label();
        self.write_number_at(
            target_place,
            shape_of(type_id, own_layout.data_variant).discriminant,
            8,
        );
        while i < own_layout.count {
            let is_tag_of_other =
                i != own_layout.data_variant && i - own_layout.tag_variant < own_layout.tag_count;
            if is_tag_of_other {
                let next = self.new_label();
                let expected = self.reserve_in_frame(size, size);
                let answer_place = self.reserve_in_frame(1, 1);
                self.write_number_at(expected, tag_of(type_id, i), size);
                self.emit_instruction(Op::Equal, size, 0, answer_place, frame_place, expected);
                self.jump_if_zero(answer_place, next);
                self.write_number_at(target_place, shape_of(type_id, i).discriminant, 8);
                self.write_jump(end);
                self.place_label(next);
            }
            i += 1;
        }
        self.place_label(end);
    }
}

// If a struct value gives this field
unsafe fn has_field_value(value_tree: u32, fields: u32, field: u32) -> bool {
    let mut written = tree(tree(value_tree).first).next;
    while written != 0 {
        let is_given = tree(written).kind == Node::StructField
            && named_field(fields, tree(written).value, 0) == field;
        if is_given {
            return true;
        }
        written = tree(written).next;
    }
    return false;
}
