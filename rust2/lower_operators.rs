// Copyright (C) 2026 Eugenio BAYE

// Code for the operators, like a + b, -a, a < b and a += b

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
}
