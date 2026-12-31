// Copyright (C) 2026 Eugenio BAYE

// Intrinsics of core about integers and floats

impl Builder {
    // The largest number of a type, or the smallest one if the sign bit of source_place is set
    unsafe fn limit(&mut self, target_place: u32, source_place: u32, size: u64) {
        let count = self.reserve_in_frame(16, 16);
        let largest = self.reserve_in_frame(16, 16);
        self.write_number_at(count, size * 8 - 1, 16);
        self.emit_instruction(
            Op::ShiftRight,
            size,
            WITH_SIGN,
            target_place,
            source_place,
            count,
        );
        self.write_number_at(largest, 0, 16);
        self.emit_instruction(Op::Not, size, 0, largest, largest, 0);
        let one = self.reserve_in_frame(16, 16);
        self.write_number_at(one, 1, 16);
        self.emit_instruction(Op::ShiftRight, size, 0, largest, largest, one);
        self.emit_instruction(Op::Xor, size, 0, target_place, target_place, largest);
    }

    unsafe fn integer_operation(
        &mut self,
        operation: Op,
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
    ) {
        let mut second_at = second;
        let is_shift = operation == Op::ShiftLeft || operation == Op::ShiftRight;
        if is_shift {
            // The count can have another type. Its first byte is enough
            second_at = self.reserve_in_frame(16, 16);
            self.write_number_at(second_at, 0, 16);
            self.write_copy(second_at, second, 1);
        }
        self.emit_instruction(
            operation,
            layout_of(type_id).size,
            flag_of(type_id),
            target_place,
            first,
            second_at,
        );
    }

    // to = first * second + third, for floats
    unsafe fn multiply_then_add(
        &mut self,
        first: u32,
        second: u32,
        third: u32,
        target_place: u32,
        size: u64,
    ) {
        let all = self.reserve_in_frame(size * 3, size);
        self.write_copy(all, first, size);
        self.write_copy(all + size as u32, second, size);
        self.write_copy(all + size as u32 * 2, third, size);
        self.emit_instruction(Op::MulAdd, size, WITH_FLOAT, target_place, all, 0);
    }

    // add_with_overflow and the others: the result, then a bool
    unsafe fn with_overflow(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) {
        let mut operation = Op::Mul;
        let mut overflow = Op::MulOverflow;
        if starts_with(name, b"add_") {
            operation = Op::Add;
            overflow = Op::AddOverflow;
        }
        if starts_with(name, b"sub_") {
            operation = Op::Sub;
            overflow = Op::SubOverflow;
        }
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        let number = place_of_field(target_place, result, 0, 0);
        let overflow_answer_place = place_of_field(target_place, result, 0, 1);
        self.emit_instruction(operation, size, flag, number, first, second);
        self.emit_instruction(overflow, size, flag, overflow_answer_place, first, second);
    }

    // saturating_add and saturating_sub: the limit of the type if the result is too large
    unsafe fn saturating(
        &mut self,
        is_add: bool,
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
    ) {
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        let overflow_answer_place = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        let operation = if is_add { Op::Add } else { Op::Sub };
        let overflow = if is_add {
            Op::AddOverflow
        } else {
            Op::SubOverflow
        };
        self.emit_instruction(operation, size, flag, target_place, first, second);
        self.emit_instruction(overflow, size, flag, overflow_answer_place, first, second);
        self.jump_if_zero(overflow_answer_place, end);
        if flag == WITH_SIGN {
            self.limit(target_place, first, size);
        } else {
            self.write_number_at(target_place, 0, size);
            if is_add {
                self.emit_instruction(Op::Not, size, 0, target_place, target_place, 0);
            }
        }
        self.place_label(end);
    }

    unsafe fn float_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        if starts_with(name, b"sqrtf") {
            self.emit_instruction(
                Op::Root,
                layout_of(result).size,
                WITH_FLOAT,
                target_place,
                first,
                0,
            );
            return true;
        }
        let how = rounding_of(name);
        if how != NO_ROUNDING {
            self.emit_instruction(
                Op::Round,
                layout_of(result).size,
                WITH_FLOAT,
                target_place,
                first,
                how,
            );
            return true;
        }
        let code = float_operation_of(name);
        if code != NO_OPERATION {
            self.emit_instruction(
                code,
                layout_of(type_id).size,
                WITH_FLOAT,
                target_place,
                first,
                second,
            );
            return true;
        }
        if same_text(name, b"float_to_int_unchecked") {
            let sign = if flag_of(result) == WITH_SIGN {
                TO_SIGNED
            } else {
                0
            };
            let how = layout_of(result).size as u32 | sign;
            self.emit_instruction(
                Op::Convert,
                layout_of(type_id).size,
                WITH_FLOAT,
                target_place,
                first,
                how,
            );
            return true;
        }
        return false;
    }

    // Intrinsics about integers and floats
    unsafe fn number_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        let can_overflow = same_text(name, b"add_with_overflow")
            || same_text(name, b"sub_with_overflow")
            || same_text(name, b"mul_with_overflow");
        if can_overflow {
            self.with_overflow(name, type_id, first, second, target_place, result);
            return true;
        }
        if starts_with(name, b"saturating_") {
            let is_add = same_text(name, b"saturating_add");
            self.saturating(is_add, type_id, first, second, target_place);
            return true;
        }
        if same_text(name, b"three_way_compare") {
            let less_answer_place = self.reserve_in_frame(1, 1);
            let more_answer_place = self.reserve_in_frame(1, 1);
            self.emit_instruction(
                Op::Less,
                layout_of(type_id).size,
                flag_of(type_id),
                less_answer_place,
                first,
                second,
            );
            self.emit_instruction(
                Op::Less,
                layout_of(type_id).size,
                flag_of(type_id),
                more_answer_place,
                second,
                first,
            );
            self.emit_instruction(
                Op::Sub,
                1,
                0,
                target_place,
                more_answer_place,
                less_answer_place,
            );
            return true;
        }
        return self.float_intrinsic(name, type_id, first, second, target_place, result);
    }
}
