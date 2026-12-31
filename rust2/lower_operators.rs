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

// The method of PartialEq or of PartialOrd
fn comparison_name(operator: u32) -> &'static [u8] {
    if operator == operator_made_of(b'=', b'=', 0) {
        return b"eq";
    }
    if operator == operator_made_of(b'!', b'=', 0) {
        return b"ne";
    }
    if operator == operator_made_of(b'<', 0, 0) {
        return b"lt";
    }
    if operator == operator_made_of(b'>', 0, 0) {
        return b"gt";
    }
    if operator == operator_made_of(b'<', b'=', 0) {
        return b"le";
    }
    return b"ge";
}

impl Builder {
    unsafe fn write_unary(&mut self, value_tree: u32, target_place: u32) {
        let operator = tree(value_tree).value as u8;
        let operand = tree(value_tree).first;
        if operator == b'*' {
            self.write_value_of_place(value_tree, target_place);
            return;
        }
        let type_id = self.type_after_changes(operand);
        let operand_place = self.new_value(operand);
        if type_(type_id).kind == TypeKind::Primitive {
            self.write_simple_unary(operator, type_id, operand_place, target_place);
            return;
        }
        if type_id == NEVER {
            return;
        }
        let is_negation = operator == b'-';
        let used_trait = if is_negation { C_NEG } else { C_NOT };
        let name: &[u8] = if is_negation { b"neg" } else { b"not" };
        let start = begin_arguments();
        push_argument(operand_place, type_id);
        let trait_use_id = trait_use_of(CORE[used_trait], type_id, 0);
        let result = self.type_before_changes(value_tree);
        self.call_method(trait_use_id, name, start, target_place, result);
    }

    // -a or !a, for a number or a bool
    unsafe fn write_simple_unary(
        &mut self,
        operator: u8,
        type_id: u32,
        operand_place: u32,
        target_place: u32,
    ) {
        let size = layout_of(type_id).size;
        if operator == b'-' {
            let flag = flag_of(type_id);
            self.emit_instruction(Op::Negate, size, flag, target_place, operand_place, 0);
        } else if is_primitive(type_id, K_BOOL) {
            // Op::Not changes all the bits, but a bool has only one
            let one = self.reserve_in_frame(1, 1);
            self.write_number_at(one, 1, 1);
            self.emit_instruction(Op::Xor, 1, 0, target_place, operand_place, one);
        } else {
            self.emit_instruction(Op::Not, size, 0, target_place, operand_place, 0);
        }
    }

    unsafe fn write_binary(&mut self, value_tree: u32, target_place: u32) {
        let operator = tree(value_tree).value;
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let node = tree(value_tree);
        let is_and_or_or = is_and(node) || is_or(node);
        if is_and_or_or {
            self.write_condition_value(value_tree, target_place);
            return;
        }
        let left_type = self.type_after_changes(left);
        let right_type = self.type_after_changes(right);
        let is_on_numbers = is_simple_number(left_type)
            && is_simple_number(right_type)
            && layout_of(left_type).size != 0;
        if is_on_numbers {
            let left_place = self.new_value(left);
            let right_place = self.new_value(right);
            self.write_simple_binary(value_tree, left_type, left_place, right_place, target_place);
            return;
        }
        let is_comparison = operator_trait(operator) >= C_PARTIAL_EQ;
        if !is_comparison {
            self.call_operator(value_tree, target_place);
            return;
        }
        // == and < take references, so the values do not move
        let left_slot = self.changed_place(left, false);
        let right_slot = self.changed_place(right, false);
        self.write_compare(operator, &left_slot, &right_slot, target_place);
    }

    // a + b for a type with its own Add: a.add(b)
    unsafe fn call_operator(&mut self, value_tree: u32, target_place: u32) {
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let left_type = self.type_after_changes(left);
        let right_type = self.type_after_changes(right);
        let mark = self.owned_count;
        let left_place = self.new_value(left);
        self.drop_part_with_scope(left, left_place, right);
        let right_place = self.new_value(right);
        self.forget_parts(mark);
        let start = begin_arguments();
        push_argument(left_place, left_type);
        push_argument(right_place, right_type);
        let used_trait = operator_trait(tree(value_tree).value);
        let trait_use_id = trait_use_of(CORE[used_trait], left_type, right_type);
        let result = self.type_before_changes(value_tree);
        self.call_method(
            trait_use_id,
            operator_name(used_trait),
            start,
            target_place,
            result,
        );
    }

    // a < b for a type with its own PartialOrd: PartialOrd::lt(&a, &b)
    unsafe fn write_compare(
        &mut self,
        operator: u32,
        left: &Slot,
        right: &Slot,
        target_place: u32,
    ) {
        let left_type = type_of(TypeKind::Reference, 0, left.type_id);
        let right_type = type_of(TypeKind::Reference, 0, right.type_id);
        let left_place = self.reserve_for_type(left_type);
        let right_place = self.reserve_for_type(right_type);
        self.write_address(left, left_place);
        self.write_address(right, right_place);
        let start = begin_arguments();
        push_argument(left_place, left_type);
        push_argument(right_place, right_type);
        let used_trait = CORE[operator_trait(operator)];
        let trait_use_id = trait_use_of(used_trait, left.type_id, right.type_id);
        let name = comparison_name(operator);
        let result = primitive_type(K_BOOL);
        self.call_method(trait_use_id, name, start, target_place, result);
    }

    // Both sides are numbers
    unsafe fn write_simple_binary(
        &mut self,
        value_tree: u32,
        type_id: u32,
        left: u32,
        right: u32,
        target_place: u32,
    ) {
        let mut operator = tree(value_tree).value;
        if tree(value_tree).kind == Node::AssignOperator {
            operator = without_equal(operator);
        }
        let op = operator_code(operator);
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        // There is no instruction for a > b, so it is b < a
        let is_swapped =
            operator == operator_made_of(b'>', 0, 0) || operator == operator_made_of(b'>', b'=', 0);
        if is_swapped {
            self.emit_instruction(op, size, flag, target_place, right, left);
            return;
        }
        let is_shift = op == Op::ShiftLeft || op == Op::ShiftRight;
        if is_shift {
            // The count can have another size: only its low bits are used
            let count = self.reserve_in_frame(16, 16);
            self.write_number_at(count, 0, 16);
            self.write_copy(count, right, 1);
            self.emit_instruction(op, size, flag, target_place, left, count);
            return;
        }
        let can_fail = (op == Op::Div || op == Op::Rem) && flag != WITH_FLOAT;
        if can_fail {
            let is_division = op == Op::Div;
            self.check_zero(right, size, is_division);
            if flag & WITH_SIGN != 0 {
                self.check_lowest(left, right, size, is_division);
            }
        }
        self.emit_instruction(op, size, flag, target_place, left, right);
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
        let sign_bit = 1 << ((half * 8) - 1);
        self.write_number_at(lowest + high, sign_bit, half);
        self.write_number_at(minus_one + high, !0, half);
        let is_same = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.emit_instruction(Op::Equal, size, 0, is_same, left, lowest);
        self.jump_if_zero(is_same, end);
        self.emit_instruction(Op::Equal, size, 0, is_same, right, minus_one);
        self.jump_if_zero(is_same, end);
        let panic_name: &[u8] = if is_division {
            b"panic_const_div_overflow"
        } else {
            b"panic_const_rem_overflow"
        };
        self.call_panic(panic_name);
        self.place_label(end);
    }

    // A number divided by 0: Rust always stops there
    unsafe fn check_zero(&mut self, divisor: u32, size: u64, is_division: bool) {
        let zero = self.reserve_in_frame(size, size);
        let answer_place = self.reserve_in_frame(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.write_number_at(zero, 0, size);
        self.emit_instruction(Op::NotEqual, size, 0, answer_place, divisor, zero);
        self.jump_if_zero(answer_place, wrong);
        self.write_jump(end);
        self.place_label(wrong);
        let panic_name: &[u8] = if is_division {
            b"panic_const_div_by_zero"
        } else {
            b"panic_const_rem_by_zero"
        };
        self.call_panic(panic_name);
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
            let right_place = self.new_value(right);
            let slot = self.changed_place(left, true);
            let left_place = self.reserve_for_type(left_type);
            self.write_load(&slot, left_place);
            self.write_simple_binary(value_tree, left_type, left_place, right_place, left_place);
            self.write_store(&slot, left_place);
            return;
        }
        let slot = self.changed_place(left, true);
        let own = type_of(TypeKind::Reference, 1, slot.type_id);
        let left_place = self.reserve_for_type(own);
        self.write_address(&slot, left_place);
        let right_place = self.new_value(right);
        let start = begin_arguments();
        push_argument(left_place, own);
        push_argument(right_place, right_type);
        let used_trait = operator_trait(without_equal(tree(value_tree).value));
        let assign_trait = CORE[used_trait + C_ADD_ASSIGN];
        let nothing = self.reserve_in_frame(0, 1);
        let trait_use_id = trait_use_of(assign_trait, slot.type_id, right_type);
        self.call_method(trait_use_id, assign_name(used_trait), start, nothing, UNIT);
    }
}
