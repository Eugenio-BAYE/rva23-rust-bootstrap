// Copyright (C) 2026 Eugenio BAYE

// Intrinsics of core about integers and floats

impl Builder {
    // The largest number of a type, or the smallest one if the number at source_place is negative
    unsafe fn write_limit(&mut self, target_place: u32, source_place: u32, size: u64) {
        let count = self.reserve_in_frame(16, 16);
        let largest = self.reserve_in_frame(16, 16);
        self.write_number_at(count, size * 8 - 1, 16);
        // All the bits become the one of the sign: 0 or -1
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
        // The smallest number has the opposite bits of the largest one
        self.emit_instruction(Op::Xor, size, 0, target_place, target_place, largest);
    }

    unsafe fn integer_operation(&mut self, operation: Op, call: &IntrinsicCall) {
        let size = layout_of(call.type_id).size;
        let flag = flag_of(call.type_id);
        let mut second = call.second;
        let is_shift = operation == Op::ShiftLeft || operation == Op::ShiftRight;
        if is_shift {
            // The count can have another type. Its first byte is enough
            second = self.reserve_in_frame(16, 16);
            self.write_number_at(second, 0, 16);
            self.write_copy(second, call.second, 1);
        }
        self.emit_instruction(operation, size, flag, call.target_place, call.first, second);
    }

    // first * second + third, for floats
    unsafe fn multiply_then_add(&mut self, call: &IntrinsicCall) {
        let size = layout_of(call.result).size;
        // The three numbers, side by side
        let all = self.reserve_in_frame(size * 3, size);
        self.write_copy(all, call.first, size);
        self.write_copy(all + size as u32, call.second, size);
        self.write_copy(all + size as u32 * 2, call.third, size);
        self.emit_instruction(Op::MulAdd, size, WITH_FLOAT, call.target_place, all, 0);
    }

    // add_with_overflow and the others: the result, then a bool
    unsafe fn with_overflow(&mut self, call: &IntrinsicCall) {
        let mut operation = Op::Mul;
        let mut overflow = Op::MulOverflow;
        if starts_with(call.name, b"add_") {
            operation = Op::Add;
            overflow = Op::AddOverflow;
        }
        if starts_with(call.name, b"sub_") {
            operation = Op::Sub;
            overflow = Op::SubOverflow;
        }
        let size = layout_of(call.type_id).size;
        let flag = flag_of(call.type_id);
        let number = place_of_field(call.target_place, call.result, 0, 0);
        let is_too_large = place_of_field(call.target_place, call.result, 0, 1);
        self.emit_instruction(operation, size, flag, number, call.first, call.second);
        self.emit_instruction(overflow, size, flag, is_too_large, call.first, call.second);
    }

    // saturating_add and saturating_sub: the limit of the type if the result is too large
    unsafe fn saturating(&mut self, is_add: bool, call: &IntrinsicCall) {
        let size = layout_of(call.type_id).size;
        let flag = flag_of(call.type_id);
        let is_too_large = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        let operation = if is_add { Op::Add } else { Op::Sub };
        let overflow = if is_add {
            Op::AddOverflow
        } else {
            Op::SubOverflow
        };
        self.emit_instruction(
            operation,
            size,
            flag,
            call.target_place,
            call.first,
            call.second,
        );
        self.emit_instruction(overflow, size, flag, is_too_large, call.first, call.second);
        self.jump_if_zero(is_too_large, end);
        if flag == WITH_SIGN {
            self.write_limit(call.target_place, call.first, size);
        } else {
            self.write_number_at(call.target_place, 0, size);
            if is_add {
                self.emit_instruction(Op::Not, size, 0, call.target_place, call.target_place, 0);
            }
        }
        self.place_label(end);
    }

    unsafe fn float_intrinsic(&mut self, call: &IntrinsicCall) -> bool {
        let first = call.first;
        let target_place = call.target_place;
        if starts_with(call.name, b"sqrtf") {
            let size = layout_of(call.result).size;
            self.emit_instruction(Op::Root, size, WITH_FLOAT, target_place, first, 0);
            return true;
        }
        let rounding = rounding_of(call.name);
        if rounding != NO_ROUNDING {
            let size = layout_of(call.result).size;
            self.emit_instruction(Op::Round, size, WITH_FLOAT, target_place, first, rounding);
            return true;
        }
        let operation = float_operation_of(call.name);
        if operation != NO_OPERATION {
            let size = layout_of(call.type_id).size;
            self.emit_instruction(
                operation,
                size,
                WITH_FLOAT,
                target_place,
                first,
                call.second,
            );
            return true;
        }
        if same_text(call.name, b"float_to_int_unchecked") {
            let mut result = layout_of(call.result).size as u32;
            if flag_of(call.result) == WITH_SIGN {
                result |= TO_SIGNED;
            }
            let size = layout_of(call.type_id).size;
            self.emit_instruction(Op::Convert, size, WITH_FLOAT, target_place, first, result);
            return true;
        }
        return false;
    }

    // Intrinsics about integers and floats
    unsafe fn number_intrinsic(&mut self, call: &IntrinsicCall) -> bool {
        let can_overflow = same_text(call.name, b"add_with_overflow")
            || same_text(call.name, b"sub_with_overflow")
            || same_text(call.name, b"mul_with_overflow");
        if can_overflow {
            self.with_overflow(call);
            return true;
        }
        if starts_with(call.name, b"saturating_") {
            let is_add = same_text(call.name, b"saturating_add");
            self.saturating(is_add, call);
            return true;
        }
        if same_text(call.name, b"three_way_compare") {
            let size = layout_of(call.type_id).size;
            let flag = flag_of(call.type_id);
            // more - less is 1, 0 or -1
            let less = self.reserve_in_frame(1, 1);
            let more = self.reserve_in_frame(1, 1);
            self.emit_instruction(Op::Less, size, flag, less, call.first, call.second);
            self.emit_instruction(Op::Less, size, flag, more, call.second, call.first);
            self.emit_instruction(Op::Sub, 1, 0, call.target_place, more, less);
            return true;
        }
        return self.float_intrinsic(call);
    }
}
