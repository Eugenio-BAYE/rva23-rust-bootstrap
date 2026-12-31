// Copyright (C) 2026 Eugenio BAYE

// Numbers of 128 bits. A value uses two registers: the low half is in the first one, and the high
// half in the next one. So a0 and a1 have the first number, and a2 and a3 the second one.
//
// RISC-V only adds 64 bits at a time. For a + b, the low halves are added first. If their sum is
// smaller than one of them, it did not fit in 64 bits, and the high half gets 1 more.

impl Machine {
    unsafe fn read_pair(&self, low: u32, place: u32) {
        self.read_from_frame(low, place, 8, false);
        self.read_from_frame(low + 1, place + 8, 8, false);
    }

    unsafe fn write_pair(&self, low: u32, place: u32) {
        self.write_in_frame(low, place, 8);
        self.write_in_frame(low + 1, place + 8, 8);
    }

    unsafe fn put_wide_one_value_operation(&self, instruction: &Code) {
        self.read_pair(A0, instruction.source);
        match instruction.op {
            Op::Not => {
                put_instruction_with_number(XORI, A0, A0, -1);
                put_instruction_with_number(XORI, A1, A1, -1);
            }
            Op::Negate => {
                put_instruction_with_registers(SLTU, A2, ZERO, A0);
                put_instruction_with_registers(SUB, A0, ZERO, A0);
                put_instruction_with_registers(SUB, A1, ZERO, A1);
                put_instruction_with_registers(SUB, A1, A1, A2);
            }
            Op::SwapBytes | Op::ReverseBits => {
                if instruction.op == Op::ReverseBits {
                    self.put_reverse_bits(A0);
                    self.put_reverse_bits(A1);
                } else {
                    put_instruction_with_number(REV8, A0, A0, 0);
                    put_instruction_with_number(REV8, A1, A1, 0);
                }
                self.write_in_frame(A1, instruction.target, 8);
                self.write_in_frame(A0, instruction.target + 8, 8);
                return;
            }
            Op::CountOnes => {
                put_instruction_with_number(CPOP, A0, A0, 0);
                put_instruction_with_number(CPOP, A1, A1, 0);
                put_instruction_with_registers(ADD, A0, A0, A1);
                self.write_in_frame(A0, instruction.target, 4);
                return;
            }
            _ => {
                // The half that is looked at first
                let is_leading = instruction.op == Op::LeadingZeros;
                let code = if is_leading { CLZ } else { CTZ };
                let first_half = if is_leading { A1 } else { A0 };
                let second_half = if is_leading { A0 } else { A1 };
                put_instruction_with_number(code, A2, first_half, 0);
                let end = branch(BNE, first_half, ZERO, UNKNOWN_PLACE);
                put_instruction_with_number(code, A2, second_half, 0);
                put_instruction_with_number(ADDI, A2, A2, 64);
                finish_branch(end);
                self.write_in_frame(A2, instruction.target, 4);
                return;
            }
        }
        self.write_pair(A0, instruction.target);
    }

    // Operations on 128 bits. The low half is in a0 and a2, the high half in a1 and a3.
    // The long ones call a function of compiler_builtins, like __divti3
    unsafe fn put_wide_operation(&mut self, instruction: &Code) {
        let is_signed = instruction.flag & WITH_SIGN != 0;
        match instruction.op {
            Op::Div => {
                let name: &[u8] = if is_signed { b"__divti3" } else { b"__udivti3" };
                return self.put_wide_call(name, instruction);
            }
            Op::Rem => {
                let name: &[u8] = if is_signed { b"__modti3" } else { b"__umodti3" };
                return self.put_wide_call(name, instruction);
            }
            Op::MulOverflow => {
                let signed_name: &[u8] = b"__rust_i128_mulo";
                let name: &[u8] = if is_signed {
                    signed_name
                } else {
                    b"__rust_u128_mulo"
                };
                return self.put_wide_call(name, instruction);
            }
            _ => {}
        }
        self.read_pair(A0, instruction.source);
        self.read_pair(A2, instruction.other);
        match instruction.op {
            Op::Add => {
                put_instruction_with_registers(ADD, A0, A0, A2);
                put_instruction_with_registers(SLTU, A4, A0, A2);
                put_instruction_with_registers(ADD, A1, A1, A3);
                put_instruction_with_registers(ADD, A1, A1, A4);
            }
            Op::Sub => self.put_wide_subtract(),
            Op::Mul => {
                put_instruction_with_registers(MULHU, A4, A0, A2);
                put_instruction_with_registers(MUL, A5, A0, A3);
                put_instruction_with_registers(MUL, A1, A1, A2);
                put_instruction_with_registers(ADD, A1, A1, A4);
                put_instruction_with_registers(ADD, A1, A1, A5);
                put_instruction_with_registers(MUL, A0, A0, A2);
            }
            Op::And | Op::Or | Op::Xor => {
                let code = if instruction.op == Op::And {
                    AND
                } else if instruction.op == Op::Or {
                    OR
                } else {
                    XOR
                };
                put_instruction_with_registers(code, A0, A0, A2);
                put_instruction_with_registers(code, A1, A1, A3);
            }
            Op::ShiftLeft => self.put_wide_shift(A0, A1, SLL, SRL, false),
            Op::ShiftRight => {
                let shift_right = if is_signed { SRA } else { SRL };
                self.put_wide_shift(A1, A0, shift_right, SLL, is_signed);
            }
            _ => {
                self.put_wide_test(instruction.op, is_signed);
                self.write_in_frame(A0, instruction.target, 1);
                return;
            }
        }
        self.write_pair(A0, instruction.target);
    }

    unsafe fn put_wide_subtract(&self) {
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(SUB, A0, A0, A2);
        put_instruction_with_registers(SUB, A1, A1, A3);
        put_instruction_with_registers(SUB, A1, A1, A4);
    }

    // The bits go from one register to the other. The count is in a2
    unsafe fn put_wide_shift(
        &self,
        from_register: u32,
        to_register: u32,
        code: u32,
        back: u32,
        is_signed: bool,
    ) {
        put_instruction_with_number(ANDI, A4, A2, 64);
        let small = branch(BEQ, A4, ZERO, UNKNOWN_PLACE);
        put_instruction_with_registers(code, to_register, from_register, A2);
        if is_signed {
            put_instruction_with_number(SRAI, from_register, from_register, 63);
        } else {
            load_number(from_register, 0);
        }
        let end = jump_to(UNKNOWN_PLACE);
        finish_branch(small);
        // The bits that change of register: 1, then 63 - count
        let shift_back_by_one = if back == SRL { SRLI } else { SLLI };
        put_instruction_with_number(shift_back_by_one, A5, from_register, 1);
        put_instruction_with_number(XORI, A6, A2, -1);
        put_instruction_with_registers(back, A5, A5, A6);
        let shift_other_half = if back == SRL { SLL } else { SRL };
        put_instruction_with_registers(shift_other_half, to_register, to_register, A2);
        put_instruction_with_registers(OR, to_register, to_register, A5);
        put_instruction_with_registers(code, from_register, from_register, A2);
        finish_jump(end);
    }

    // a0 = a0 a1 < a2 a3
    unsafe fn put_wide_less(&self, is_signed: bool) {
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(XOR, A5, A1, A3);
        let less_instruction = if is_signed { SLT } else { SLTU };
        put_instruction_with_registers(less_instruction, A0, A1, A3);
        let end = branch(BNE, A5, ZERO, UNKNOWN_PLACE);
        move_register(A0, A4);
        finish_branch(end);
    }

    // a0 = 1 if the test is true, and 0 if not
    unsafe fn put_wide_test(&self, op: Op, is_signed: bool) {
        match op {
            Op::Equal | Op::NotEqual => self.put_wide_equality(op),
            Op::Less => self.put_wide_less(is_signed),
            Op::LessEqual => self.put_wide_less_or_equal(is_signed),
            Op::AddOverflow if is_signed => self.put_wide_signed_add_overflow(),
            Op::AddOverflow => self.put_wide_unsigned_add_overflow(),
            Op::SubOverflow if is_signed => self.put_wide_signed_subtract_overflow(),
            // Without a sign, left - right is too small if left < right
            _ => self.put_wide_less(false),
        }
    }

    // Two numbers are equal if no bit is different
    unsafe fn put_wide_equality(&self, op: Op) {
        put_instruction_with_registers(XOR, A0, A0, A2);
        put_instruction_with_registers(XOR, A1, A1, A3);
        put_instruction_with_registers(OR, A0, A0, A1);
        if op == Op::Equal {
            put_instruction_with_number(SLTIU, A0, A0, 1);
        } else {
            put_instruction_with_registers(SLTU, A0, ZERO, A0);
        }
    }

    // left <= right is not right < left, so the two numbers change places
    unsafe fn put_wide_less_or_equal(&self, is_signed: bool) {
        move_register(A6, A0);
        move_register(A7, A1);
        move_register(A0, A2);
        move_register(A1, A3);
        move_register(A2, A6);
        move_register(A3, A7);
        self.put_wide_less(is_signed);
        put_instruction_with_number(XORI, A0, A0, 1);
    }

    // The high half can be too large when the high halves are added, or when the 1 of the low
    // half is added
    unsafe fn put_wide_unsigned_add_overflow(&self) {
        // TO DELETE: nothing reads a7 after this
        move_register(A7, A1);
        put_instruction_with_registers(ADD, A0, A0, A2);
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(ADD, A1, A1, A3);
        put_instruction_with_registers(SLTU, A5, A1, A3);
        put_instruction_with_registers(ADD, A1, A1, A4);
        put_instruction_with_registers(SLTU, A6, A1, A4);
        put_instruction_with_registers(OR, A0, A5, A6);
    }

    // The result does not fit if its sign is not the one of the two numbers
    unsafe fn put_wide_signed_add_overflow(&self) {
        move_register(A7, A1);
        put_instruction_with_registers(ADD, A0, A0, A2);
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(ADD, A1, A1, A3);
        put_instruction_with_registers(ADD, A1, A1, A4);
        put_instruction_with_registers(XOR, A6, A1, A7);
        put_instruction_with_registers(XOR, A7, A1, A3);
        self.put_sign_of_both();
    }

    // The result does not fit if the two numbers have different signs, and the result does not
    // have the sign of the first one
    unsafe fn put_wide_signed_subtract_overflow(&self) {
        move_register(A7, A1);
        self.put_wide_subtract();
        put_instruction_with_registers(XOR, A6, A7, A3);
        put_instruction_with_registers(XOR, A7, A7, A1);
        self.put_sign_of_both();
    }

    // a0 = 1 if a6 and a7 are both negative
    unsafe fn put_sign_of_both(&self) {
        put_instruction_with_registers(AND, A0, A6, A7);
        put_instruction_with_number(SRLI, A0, A0, 63);
    }

    // The two numbers go after the result, like for any call
    unsafe fn put_wide_call(&mut self, name: &[u8], instruction: &Code) {
        self.put_memory_copy(SP, 16, SP, self.distance_from_sp(instruction.source), 16);
        self.put_memory_copy(SP, 32, SP, self.distance_from_sp(instruction.other), 16);
        if instruction.op == Op::MulOverflow {
            put_instruction_with_number(ADDI, A0, SP, 64);
            put_store(SD, A0, SP, 48);
            self.put_call_of_symbol(name);
            put_instruction_with_number(LWU, A0, SP, 64);
            put_instruction_with_registers(SLTU, A0, ZERO, A0);
            self.write_in_frame(A0, instruction.target, 1);
            return;
        }
        self.put_call_of_symbol(name);
        self.put_memory_copy(SP, self.distance_from_sp(instruction.target), SP, 0, 16);
    }
}
