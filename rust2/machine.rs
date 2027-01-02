// Copyright (C) 2026 Eugenio BAYE

// From the code of code.rs to RISC-V. Each instruction reads its values, computes in
// registers, and writes the result.
//
// A place is in the frame, or it is a register that temporaries.rs chose (s2 to s11). a0 to a7
// are free for the work inside one instruction. registers.rs removes the reads of a value that
// is still in a register.
//
// Frame of a function, from sp: result and arguments of the calls that it makes, its
// places, ra. Then its own result and arguments, in the frame of the function that
// called it.
//
// Example: with b in the frame and the results in s2 and s3, "x = b + 1; y = x * x" is
//     ld a0, 40(sp); li a1, 1; add s2, a0, a1
//     mul s3, s2, s2

// Bytes that a jump and a branch can go forward or back
const LONGEST_JUMP: i64 = 0x100000;
const LONGEST_BRANCH: i64 = 0x1000;
// And AUIPC with the instruction after it
const LONGEST_DISTANCE: i64 = 0x7ffff000;
// This bit changes a branch to the opposite one: BEQ and BNE, BLT and BGE
const OPPOSITE: u32 = 0x1000;
// A jump to a jump goes to the last target, but a loop without an end has no last one
const JUMPS_FOLLOWED: u32 = 8;
const STACK_SIZE: u64 = 0x40000000;
const RETURN_ADDRESS_SIZE: u64 = 8;
// Like a panic of rustc
const PANIC_EXIT: i64 = 101;

struct Machine {
    // Size of the frame, and of its first part
    frame: u64,
    calls_size: u64,
    // The places before are in the frame above
    arguments_end: u32,
    // Place in the text of each Code
    places: *mut u32,
    // The same when the function was made the first time, or null if it is the first time.
    // The second code is never longer, so a target that was near is still near
    first_places: *mut u32,
    // Number of the Code that is made
    current: usize,
    jumps_count: usize,
}

// Jump to a Code whose place is not known, and call of a function that is not made
struct UnfinishedJump {
    jump_place: u32,
    // Number of the Code, or of the instance
    target: u32,
}

static mut UNFINISHED_JUMPS: *mut UnfinishedJump = 0 as *mut UnfinishedJump;
static mut UNFINISHED_CALLS: *mut UnfinishedJump = 0 as *mut UnfinishedJump;
static mut UNFINISHED_CALLS_COUNT: usize = 0;
// Place in the text of each instance, and the ones to make
static mut INSTANCE_PLACES: *mut u32 = 0 as *mut u32;
static mut IS_NEEDED: *mut u8 = 0 as *mut u8;
static mut NEEDED: *mut u32 = 0 as *mut u32;
static mut NEEDED_COUNT: usize = 0;

unsafe fn is_instance_needed(instance: u32) -> bool {
    return *IS_NEEDED.add(instance as usize) != 0;
}

unsafe fn set_is_instance_needed(instance: u32, is_true: bool) {
    *IS_NEEDED.add(instance as usize) = is_true as u8;
}

unsafe fn code_place_of_instance(instance: u32) -> u32 {
    return *INSTANCE_PLACES.add(instance as usize);
}

unsafe fn set_code_place_of_instance(instance: u32, value: u32) {
    *INSTANCE_PLACES.add(instance as usize) = value;
}

// Where a jump to this Code arrives, if the code there is another jump
unsafe fn last_jump_target(first_target: u32) -> u32 {
    let mut target = first_target;
    let mut followed: u32 = 0;
    while followed < JUMPS_FOLLOWED {
        let is_end = target as usize == INLINED_COUNT;
        if is_end || instruction_with_number(target as usize).op != Op::Jump {
            return target;
        }
        target = instruction_with_number(target as usize).target;
        followed += 1;
    }
    return target;
}

// Write the distance in AUIPC and JALR, the two instructions of a call or of a long jump
unsafe fn finish_long_jump(jump_place: usize, distance: i64) {
    *instruction_at(jump_place) |= high_20_bits(distance);
    let second_instruction = instruction_at(jump_place + INSTRUCTION_SIZE);
    *second_instruction |= (low_12_bits(distance) as u32) << NUMBER_BIT;
}

// Functions that are written by hand
static mut COPY_FUNCTION: usize = 0;
static mut SET_FUNCTION: usize = 0;
static mut COMPARE_FUNCTION: usize = 0;
static mut STOP_FUNCTION: usize = 0;

unsafe fn mark_instance_needed(instance: u32) {
    if is_instance_needed(instance) {
        return;
    }
    set_is_instance_needed(instance, true);
    *NEEDED.add(NEEDED_COUNT) = instance;
    NEEDED_COUNT += 1;
}

unsafe fn put_call_to_place(function_place: usize) {
    let distance = function_place as i64 - CODE_SIZE as i64;
    put_instruction_bits(AUIPC | (RA << TO_REGISTER_BIT) | high_20_bits(distance));
    put_instruction_with_number(JALR, RA, RA, low_12_bits(distance));
}

fn load_instruction(size: u64, is_signed: bool) -> u32 {
    return match size {
        1 => {
            if is_signed {
                LB
            } else {
                LBU
            }
        }
        2 => {
            if is_signed {
                LH
            } else {
                LHU
            }
        }
        4 => {
            if is_signed {
                LW
            } else {
                LWU
            }
        }
        _ => LD,
    };
}

fn store_instruction(size: u64) -> u32 {
    return match size {
        1 => SB,
        2 => SH,
        4 => SW,
        _ => SD,
    };
}

fn size_bits(size: u64) -> u32 {
    return match size {
        1 => 0,
        2 => 1,
        4 => 2,
        _ => 3,
    };
}

// Copy up to 64 bytes between two addresses in registers
unsafe fn put_short_memory_copy(
    to_register: u32,
    to_distance: i64,
    from_register: u32,
    from_distance: i64,
    size: u64,
) {
    let mut copied_size: u64 = 0;
    while copied_size < size {
        let remaining_size = size - copied_size;
        let part_size = if remaining_size >= 8 {
            8
        } else if remaining_size >= 4 {
            4
        } else if remaining_size >= 2 {
            2
        } else {
            1
        };
        put_instruction_with_number(
            load_instruction(part_size, false),
            A0,
            from_register,
            from_distance + copied_size as i64,
        );
        put_store(
            store_instruction(part_size),
            A0,
            to_register,
            to_distance + copied_size as i64,
        );
        copied_size += part_size;
    }
}

// The new value a7, from the old one a6 and the argument a2
unsafe fn put_atomic_change(change: u8) {
    match change {
        FETCH_ADD => put_instruction_with_registers(ADD, A7, A6, A2),
        FETCH_AND => put_instruction_with_registers(AND, A7, A6, A2),
        FETCH_OR => put_instruction_with_registers(OR, A7, A6, A2),
        FETCH_XOR => put_instruction_with_registers(XOR, A7, A6, A2),
        FETCH_NAND => {
            put_instruction_with_registers(AND, A7, A6, A2);
            put_instruction_with_number(XORI, A7, A7, -1);
        }
        FETCH_MAX => put_instruction_with_registers(MAX, A7, A6, A2),
        FETCH_MIN => put_instruction_with_registers(MIN, A7, A6, A2),
        FETCH_UMAX => put_instruction_with_registers(MAXU, A7, A6, A2),
        FETCH_UMIN => put_instruction_with_registers(MINU, A7, A6, A2),
        _ => move_register(A7, A2),
    }
}

// result = left op right. The first instruction reads both numbers, so result can be the
// register of one of them
unsafe fn put_two_values_operation(instruction: &Code, result: u32, left: u32, right: u32) {
    let is_signed = instruction.flag & WITH_SIGN != 0;
    let is_i32 = instruction.size == 4 && is_signed;
    let less_instruction = if is_signed { SLT } else { SLTU };
    match instruction.op {
        // The result is then an i32 with its sign, for registers.rs
        Op::Add if is_i32 => put_instruction_with_registers(ADDW, result, left, right),
        Op::Sub if is_i32 => put_instruction_with_registers(SUBW, result, left, right),
        Op::Mul if is_i32 => put_instruction_with_registers(MULW, result, left, right),
        Op::Add => put_instruction_with_registers(ADD, result, left, right),
        Op::Sub => put_instruction_with_registers(SUB, result, left, right),
        Op::Mul => put_instruction_with_registers(MUL, result, left, right),
        Op::Div => {
            let divide = if is_signed { DIV } else { DIVU };
            put_instruction_with_registers(divide, result, left, right);
        }
        Op::Rem => {
            let remainder = if is_signed { REM } else { REMU };
            put_instruction_with_registers(remainder, result, left, right);
        }
        Op::And => put_instruction_with_registers(AND, result, left, right),
        Op::Or => put_instruction_with_registers(OR, result, left, right),
        Op::Xor => put_instruction_with_registers(XOR, result, left, right),
        Op::ShiftLeft => {
            let distance = shift_distance(right, instruction.size as i64);
            put_instruction_with_registers(SLL, result, left, distance);
        }
        Op::ShiftRight => {
            let distance = shift_distance(right, instruction.size as i64);
            let shift_right = if is_signed { SRA } else { SRL };
            put_instruction_with_registers(shift_right, result, left, distance);
        }
        Op::Equal => {
            put_instruction_with_registers(XOR, result, left, right);
            put_instruction_with_number(SLTIU, result, result, 1);
        }
        Op::NotEqual => {
            put_instruction_with_registers(XOR, result, left, right);
            put_instruction_with_registers(SLTU, result, ZERO, result);
        }
        Op::Less => put_instruction_with_registers(less_instruction, result, left, right),
        _ => {
            // left <= right is not right < left
            put_instruction_with_registers(less_instruction, result, right, left);
            put_instruction_with_number(XORI, result, result, 1);
        }
    }
}

// A processor uses the last 6 bits of a distance, but a small number has fewer bits
unsafe fn shift_distance(register: u32, size: i64) -> u32 {
    if size == 8 {
        return register;
    }
    put_instruction_with_number(ANDI, A1, register, size * 8 - 1);
    return A1;
}

// Only the first `size` bytes of the register are the value. Make the other ones 0, or the
// sign: what a load does
unsafe fn make_longer(register: u32, size: u64, is_signed: bool) {
    let known_size = if is_signed {
        SIGNED_SIZE[register as usize]
    } else {
        UNSIGNED_SIZE[register as usize]
    };
    let is_done = size == 8 || known_size as u64 <= size;
    if is_done {
        return;
    }
    match size {
        1 if is_signed => put_instruction_with_number(SEXT_B, register, register, 0),
        2 if is_signed => put_instruction_with_number(SEXT_H, register, register, 0),
        4 if is_signed => put_instruction_with_number(ADDIW, register, register, 0),
        1 => put_instruction_with_number(ANDI, register, register, 255),
        2 => put_instruction_with_registers(ZEXT_H, register, register, ZERO),
        _ => put_instruction_with_registers(ADD_UW, register, register, ZERO),
    }
    let size = size as u8;
    if is_signed {
        remember_sizes(register, 8, size);
    } else {
        remember_sizes(register, size, size_with_sign(size));
    }
}

// An address of the program. AUIPC starts from the place of the instruction, so an address needs
// two instructions and not four
unsafe fn load_address(to_register: u32, address: u64) {
    let here = PROGRAM_START + TEXT_PLACE + CODE_SIZE as u64;
    let distance = address as i64 - here as i64;
    let is_near = -LONGEST_DISTANCE <= distance && distance < LONGEST_DISTANCE;
    if !is_near {
        load_number(to_register, address as i64);
        return;
    }
    put_instruction_bits(AUIPC | (to_register << TO_REGISTER_BIT) | high_20_bits(distance));
    put_instruction_with_number(ADDI, to_register, to_register, low_12_bits(distance));
}

impl Machine {
    unsafe fn place_of_code(&self, number: usize) -> u32 {
        return *self.places.add(number);
    }

    unsafe fn first_place_of_code(&self, number: usize) -> u32 {
        return *self.first_places.add(number);
    }

    // The RISC-V instructions of this Code start here
    unsafe fn note_place_of_code(&self, number: usize) {
        *self.places.add(number) = CODE_SIZE as u32;
    }

    // Distance of a place from sp
    fn distance_from_sp(&self, place: u32) -> i64 {
        if place < self.arguments_end {
            return (self.frame + place as u64) as i64;
        }
        return (self.calls_size + place as u64 - (self.arguments_end & 0xfffffff0) as u64) as i64;
    }

    unsafe fn put_address(&self, to_register: u32, sp_distance: i64) {
        if fits_in_instruction(sp_distance) {
            put_instruction_with_number(ADDI, to_register, SP, sp_distance);
            return;
        }
        load_number(to_register, sp_distance);
        put_instruction_with_registers(ADD, to_register, to_register, SP);
    }

    unsafe fn read_with(&self, code: u32, to_register: u32, sp_distance: i64) {
        if fits_in_instruction(sp_distance) {
            put_instruction_with_number(code, to_register, SP, sp_distance);
            return;
        }
        self.put_address(T6, sp_distance);
        put_instruction_with_number(code, to_register, T6, 0);
    }

    unsafe fn write_with(&self, code: u32, from_register: u32, sp_distance: i64) {
        if fits_in_instruction(sp_distance) {
            put_store(code, from_register, SP, sp_distance);
            return;
        }
        self.put_address(T6, sp_distance);
        put_store(code, from_register, T6, 0);
    }

    unsafe fn read_from_frame(&self, to_register: u32, place: u32, size: u64, is_signed: bool) {
        self.read_with(
            load_instruction(size, is_signed),
            to_register,
            self.distance_from_sp(place),
        );
    }

    unsafe fn write_in_frame(&self, from_register: u32, place: u32, size: u64) {
        self.write_with(
            store_instruction(size),
            from_register,
            self.distance_from_sp(place),
        );
    }

    // A register that has the value of a place: its own one, or the free register `free` after
    // a load. The caller must not write in another register before it uses this one
    unsafe fn register_with_value(
        &self,
        free_register: u32,
        place: u32,
        size: u64,
        is_signed: bool,
    ) -> u32 {
        if is_register_place(place) {
            let register = register_of_place(place);
            make_longer(register, size, is_signed);
            return register;
        }
        let load = load_instruction(size, is_signed);
        let known_register = register_with_place(self.distance_from_sp(place), load, free_register);
        // a0 and a1 can change before the instruction that uses this value
        let can_use_known =
            known_register != NO_REGISTER && known_register != A0 && known_register != A1;
        if can_use_known {
            return known_register;
        }
        self.read_from_frame(free_register, place, size, is_signed);
        return free_register;
    }

    // Where to compute the value of a place: its own register, or `free` before keep_value
    fn register_for_result(&self, free_register: u32, place: u32) -> u32 {
        if is_register_place(place) {
            return register_of_place(place);
        }
        return free_register;
    }

    // The value of a place in this register
    unsafe fn read_value(&self, register: u32, place: u32, size: u64, is_signed: bool) {
        let source = self.register_with_value(register, place, size, is_signed);
        if source != register {
            move_register(register, source);
        }
    }

    unsafe fn keep_value(&self, register: u32, place: u32, size: u64) {
        if !is_register_place(place) {
            self.write_in_frame(register, place, size);
            return;
        }
        if register != register_of_place(place) {
            move_register(register_of_place(place), register);
        }
    }

    // Copy between two addresses: register + distance
    unsafe fn put_memory_copy(
        &self,
        to_register: u32,
        to_distance: i64,
        from_register: u32,
        from_distance: i64,
        size: u64,
    ) {
        if size == 0 {
            return;
        }
        if size > 64 {
            // The registers of the bases are SP, A3 or A4
            self.put_add_number(A0, to_register, to_distance);
            self.put_add_number(A1, from_register, from_distance);
            load_number(A2, size as i64);
            put_call_to_place(COPY_FUNCTION);
            return;
        }
        let mut target = to_register;
        let mut source = from_register;
        let mut target_place = to_distance;
        let mut source_place = from_distance;
        if !fits_in_instruction(target_place + 64) {
            self.put_add_number(T5, to_register, target_place);
            target = T5;
            target_place = 0;
        }
        if !fits_in_instruction(source_place + 64) {
            self.put_add_number(T6, from_register, source_place);
            source = T6;
            source_place = 0;
        }
        put_short_memory_copy(target, target_place, source, source_place, size);
    }

    unsafe fn put_add_number(&self, to_register: u32, base: u32, number: i64) {
        if fits_in_instruction(number) {
            put_instruction_with_number(ADDI, to_register, base, number);
            return;
        }
        load_number(to_register, number);
        put_instruction_with_registers(ADD, to_register, to_register, base);
    }

    unsafe fn put_call(&self, instance: u32) {
        mark_instance_needed(instance);
        *UNFINISHED_CALLS.add(UNFINISHED_CALLS_COUNT) = UnfinishedJump {
            jump_place: CODE_SIZE as u32,
            target: instance,
        };
        UNFINISHED_CALLS_COUNT += 1;
        put_instruction_bits(AUIPC | (RA << TO_REGISTER_BIT));
        put_instruction_with_number(JALR, RA, RA, 0);
    }

    unsafe fn put_call_with_arguments(&self, instruction: &Code) {
        let result = passed_with_number(instruction.source as usize);
        let mut argument_place = result.size as u64;
        let mut argument_number = instruction.source as usize + 1;
        while passed_with_number(argument_number).align != 0 {
            let argument = passed_with_number(argument_number);
            argument_place = round_up(argument_place, argument.align as u64);
            self.put_memory_copy(
                SP,
                argument_place as i64,
                SP,
                self.distance_from_sp(argument.place),
                argument.size as u64,
            );
            argument_place += argument.size as u64;
            argument_number += 1;
        }
        if instruction.op == Op::Call {
            self.put_call(instruction.target);
        } else {
            self.read_from_frame(T6, instruction.target, 8, false);
            put_instruction_with_number(JALR, RA, T6, 0);
        }
        self.put_memory_copy(
            SP,
            self.distance_from_sp(result.place),
            SP,
            0,
            result.size as u64,
        );
    }

    // Bytes from the current Code to another one, or more. The first time, it is not known
    unsafe fn longest_distance(&self, target: u32) -> i64 {
        if self.first_places as u64 == 0 {
            return LONGEST_DISTANCE;
        }
        let place = self.first_place_of_code(target as usize) as i64;
        let start = self.first_place_of_code(self.current) as i64;
        let end = self.first_place_of_code(self.current + 1) as i64;
        if place > start {
            return place - start;
        }
        return end - place;
    }

    // All the instructions of the function, with jumps that are not finished
    unsafe fn make_function(&mut self, count: usize) {
        note_arrival();
        self.jumps_count = 0;
        let frame = self.frame as i64;
        if fits_in_instruction(-frame) {
            put_instruction_with_number(ADDI, SP, SP, -frame);
        } else {
            load_number(T6, self.frame as i64);
            put_instruction_with_registers(SUB, SP, SP, T6);
        }
        self.write_with(SD, RA, frame - 8);
        self.current = 0;
        while self.current < count {
            if is_jump_target(self.current) {
                note_arrival();
            }
            self.note_place_of_code(self.current);
            let instruction = instruction_with_number(self.current);
            if self.is_for_next_jump(instruction) {
                self.current += 1;
                self.note_place_of_code(self.current);
                let target = instruction_with_number(self.current).target;
                self.put_comparison_and_jump(instruction, target);
            } else {
                self.translate_instruction(instruction);
            }
            self.current += 1;
        }
        self.note_place_of_code(count);
    }

    unsafe fn note_unfinished_jump(&mut self, target: u32) {
        *UNFINISHED_JUMPS.add(self.jumps_count) = UnfinishedJump {
            jump_place: CODE_SIZE as u32,
            target,
        };
        self.jumps_count += 1;
    }

    unsafe fn put_jump(&mut self, first_target: u32) {
        let target = last_jump_target(first_target);
        let is_second_time = self.first_places as u64 != 0;
        let next = self.current + 1;
        let is_to_next = is_second_time
            && self.first_place_of_code(target as usize) == self.first_place_of_code(next);
        if is_to_next {
            return;
        }
        self.put_jump_to(target);
    }

    unsafe fn put_jump_to(&mut self, target: u32) {
        let distance = self.longest_distance(target);
        self.note_unfinished_jump(target);
        if distance < LONGEST_JUMP {
            put_instruction_bits(JAL);
        } else {
            put_instruction_bits(AUIPC | (T6 << TO_REGISTER_BIT));
            put_instruction_with_number(JALR, ZERO, T6, 0);
        }
    }

    // Jump if the condition of this branch is false. "beqz s2, target" can only go to a near
    // target. For the other ones it is "bnez s2, over the jump" and a jump
    unsafe fn put_jump_if_not(&mut self, code: u32, left: u32, right: u32, first_target: u32) {
        let target = last_jump_target(first_target);
        if self.longest_distance(target) < LONGEST_BRANCH {
            self.note_unfinished_jump(target);
            branch(code ^ OPPOSITE, left, right, UNKNOWN_PLACE);
            return;
        }
        let branch_over_jump = branch(code, left, right, UNKNOWN_PLACE);
        IS_LEAVING = true;
        self.put_jump_to(target);
        finish_branch(branch_over_jump);
        IS_LEAVING = false;
    }

    // Write the distance in a jump, now that the place of its target is known
    unsafe fn finish_function_jump(&self, jump: &UnfinishedJump) {
        let jump_place = jump.jump_place as usize;
        let target_place = self.place_of_code(jump.target as usize);
        let distance = target_place as i64 - jump_place as i64;
        let operation = *instruction_at(jump_place) & OPERATION_BITS;
        if operation == AUIPC {
            finish_long_jump(jump_place, distance);
            return;
        }
        let is_branch = operation == BRANCH;
        let longest_distance = if is_branch {
            LONGEST_BRANCH
        } else {
            LONGEST_JUMP
        };
        let is_near = -longest_distance <= distance && distance < longest_distance;
        if !is_near {
            stop_with_message(b"a jump is too long");
        }
        *instruction_at(jump_place) |= if is_branch {
            branch_bits(distance)
        } else {
            jump_bits(distance)
        };
    }

    // A comparison whose result is only for the next instruction, a JumpIfZero: one branch
    // does both
    unsafe fn is_for_next_jump(&self, instruction: &Code) -> bool {
        let is_comparison = instruction.op as u32 >= Op::Equal as u32
            && instruction.op as u32 <= Op::LessEqual as u32;
        // Then the value has 8 bytes or less, and no other block reads the result
        let is_temporary = is_register_place(instruction.target);
        if !is_comparison || !is_temporary {
            return false;
        }
        let next = instruction_with_number(self.current + 1);
        return next.op == Op::JumpIfZero && next.source == instruction.target;
    }

    unsafe fn put_comparison_and_jump(&mut self, instruction: &Code, target: u32) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let left = self.register_with_value(A0, instruction.source, size, is_signed);
        let right = self.register_with_value(A1, instruction.other, size, is_signed);
        let less_branch = if is_signed { BLT } else { BLTU };
        let greater_or_equal_branch = if is_signed { BGE } else { BGEU };
        match instruction.op {
            Op::Equal => self.put_jump_if_not(BEQ, left, right, target),
            Op::NotEqual => self.put_jump_if_not(BNE, left, right, target),
            Op::Less => self.put_jump_if_not(less_branch, left, right, target),
            // left <= right is right >= left
            _ => self.put_jump_if_not(greater_or_equal_branch, right, left, target),
        }
    }

    // The function of compiler_builtins with this name
    unsafe fn put_call_of_symbol(&mut self, name: &[u8]) {
        let found = tree_of_symbol(name_number(name));
        if found != 0 {
            self.put_call(instance(PLAIN, found, UNIT));
            return;
        }
        self.put_stop_with_message(name.as_ptr() as *mut u8, name.len());
    }

    unsafe fn put_stop_with_message(&self, text: *mut u8, size: usize) {
        let memory = new_memory(size as u64 + 1, 1);
        copy_bytes(memory, text, size as u64);
        *memory.add(size) = b'\n';
        load_number(A1, memory as i64);
        load_number(A2, size as i64 + 1);
        put_call_to_place(STOP_FUNCTION);
    }

    /// Writes the RISC-V instructions that do the work of one intermediate instruction.
    ///
    /// For `y = x * x`, with x in s2 and y in s3, it writes `mul s3, s2, s2`.
    unsafe fn translate_instruction(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        match instruction.op {
            Op::Number => self.put_number(instruction),
            Op::Copy => self.put_copy(instruction),
            Op::Address => {
                let address = self.register_for_result(A0, instruction.target);
                self.put_address(address, self.distance_from_sp(instruction.source));
                self.keep_value(address, instruction.target, 8);
            }
            Op::Load => self.put_load(instruction),
            Op::Store => self.put_memory_store(instruction),
            Op::Move => {
                let distance = instruction.other as i64;
                let base = self.register_with_value(A0, instruction.source, 8, false);
                // For a far distance, put_add_number writes in the result before it reads the base
                let result = if fits_in_instruction(distance) {
                    self.register_for_result(A1, instruction.target)
                } else {
                    A1
                };
                self.put_add_number(result, base, distance);
                self.keep_value(result, instruction.target, 8);
            }
            Op::Convert => self.put_conversion(instruction),
            Op::Root | Op::Round | Op::MulAdd => self.put_float_operation(instruction),
            Op::Jump => self.put_jump(instruction.target),
            Op::JumpIfZero => {
                let condition = self.register_with_value(A0, instruction.source, 1, false);
                self.put_jump_if_not(BNE, condition, ZERO, instruction.target);
            }
            Op::Call | Op::CallPointer => self.put_call_with_arguments(instruction),
            Op::Function => {
                load_address(A0, address_of(instruction.source));
                self.keep_value(A0, instruction.target, 8);
            }
            Op::Memory => {
                load_address(A0, number_in_two_halves(instruction));
                self.keep_value(A0, instruction.target, 8);
            }
            Op::CopyMemory => {
                self.read_from_frame(A0, instruction.target, 8, false);
                self.read_from_frame(A1, instruction.source, 8, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                put_call_to_place(COPY_FUNCTION);
            }
            Op::SetMemory => {
                self.read_from_frame(A0, instruction.target, 8, false);
                self.read_from_frame(A1, instruction.source, 1, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                put_call_to_place(SET_FUNCTION);
            }
            Op::CompareMemory => {
                self.read_from_frame(A0, instruction.source, 8, false);
                self.read_from_frame(A1, instruction.source + 8, 8, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                put_call_to_place(COMPARE_FUNCTION);
                self.write_in_frame(A0, instruction.target, 4);
            }
            // Only the interpreter computes constants
            Op::IsConstant => self.write_in_frame(ZERO, instruction.target, 1),
            Op::LinuxCall => self.put_linux_call(instruction),
            Op::NewThread => self.put_new_thread(instruction),
            Op::ThreadPointer => self.write_in_frame(TP, instruction.target, 8),
            Op::Atomic | Op::CompareExchange => self.put_atomic(instruction),
            Op::Fence => put_instruction_bits(FENCE),
            Op::Return => self.put_end_of_function(),
            Op::Stop => self.put_stop_with_message(
                number_in_two_halves(instruction) as *mut u8,
                instruction.target as usize,
            ),
            Op::Not
            | Op::Negate
            | Op::CountOnes
            | Op::LeadingZeros
            | Op::TrailingZeros
            | Op::SwapBytes
            | Op::ReverseBits => {
                if instruction.flag & WITH_FLOAT != 0 {
                    self.put_float_operation(instruction);
                } else if size == 16 {
                    self.put_wide_one_value_operation(instruction);
                } else {
                    self.put_one_value_operation(
                        instruction.op,
                        instruction.target,
                        instruction.source,
                        size,
                    );
                }
            }
            _ => self.put_operation(instruction),
        }
    }

    unsafe fn put_copy(&self, instruction: &Code) {
        let size = instruction.other;
        if has_register_size(size) {
            let value = self.register_with_value(A0, instruction.source, size as u64, false);
            self.keep_value(value, instruction.target, size as u64);
            return;
        }
        self.put_memory_copy(
            SP,
            self.distance_from_sp(instruction.target),
            SP,
            self.distance_from_sp(instruction.source),
            size as u64,
        );
    }

    unsafe fn put_load(&self, instruction: &Code) {
        let size = instruction.other as u64;
        let base = self.register_with_value(A3, instruction.source, 8, false);
        if is_register_place(instruction.target) {
            let value = register_of_place(instruction.target);
            put_instruction_with_number(load_instruction(size, false), value, base, 0);
            return;
        }
        self.put_memory_copy(SP, self.distance_from_sp(instruction.target), base, 0, size);
    }

    unsafe fn put_memory_store(&self, instruction: &Code) {
        let size = instruction.other as u64;
        if has_register_size(instruction.other) {
            // The value first: make_longer can change its register, which can also have the
            // address before
            let value = self.register_with_value(A0, instruction.source, size, false);
            // In "let x = *p; *out = p;", the value p is still in a3: out needs another register
            let free_register = if value == A3 { A2 } else { A3 };
            let base = self.register_with_value(free_register, instruction.target, 8, false);
            put_store(store_instruction(size), value, base, 0);
            return;
        }
        let base = self.register_with_value(A3, instruction.target, 8, false);
        self.put_memory_copy(base, 0, SP, self.distance_from_sp(instruction.source), size);
    }

    unsafe fn put_number(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let number = number_in_two_halves(instruction);
        let mut register = ZERO;
        if number != 0 {
            register = self.register_for_result(A0, instruction.target);
            let used_number = if size >= 8 {
                number
            } else {
                with_sign(number, size)
            };
            load_number(register, used_number as i64);
        }
        self.keep_value(register, instruction.target, size);
        if size == 16 {
            self.write_in_frame(ZERO, instruction.target + 8, 8);
        }
    }

    unsafe fn put_linux_call(&mut self, instruction: &Code) {
        self.read_from_frame(A7, instruction.source, 8, false);
        let mut i: u32 = 0;
        while i < 6 {
            self.read_from_frame(A0 + i, instruction.source + 8 + i * 8, 8, false);
            i += 1;
        }
        put_instruction_bits(ECALL);
        self.write_in_frame(A0, instruction.target, 8);
    }

    // Both threads continue after the ecall with the same registers, but for a0, sp and tp.
    // The new one has 0 in a0 and an empty stack, so it cannot read this frame: the address
    // of its function must be in a register
    unsafe fn put_new_thread(&mut self, instruction: &Code) {
        self.read_from_frame(T6, instruction.source, 8, false);
        let mut i: u32 = 0;
        while i < 5 {
            self.read_from_frame(A0 + i, instruction.source + 8 + i * 8, 8, false);
            i += 1;
        }
        load_number(A7, LINUX_CLONE as i64);
        put_instruction_bits(ECALL);
        let first_thread = branch(BNE, A0, ZERO, UNKNOWN_PLACE);
        put_instruction_with_number(JALR, RA, T6, 0);
        finish_branch(first_thread);
        self.write_in_frame(A0, instruction.target, 8);
    }

    unsafe fn put_end_of_function(&mut self) {
        self.read_with(LD, RA, self.frame as i64 - 8);
        if fits_in_instruction(self.frame as i64) {
            put_instruction_with_number(ADDI, SP, SP, self.frame as i64);
        } else {
            load_number(T6, self.frame as i64);
            put_instruction_with_registers(ADD, SP, SP, T6);
        }
        put_return();
    }

    unsafe fn put_operation(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        if instruction.flag & WITH_FLOAT != 0 {
            self.put_float_operation(instruction);
            return;
        }
        if size == 16 {
            self.put_wide_operation(instruction);
            return;
        }
        let written_size = if is_test(instruction.op) { 1 } else { size };
        let is_overflow = instruction.op == Op::AddOverflow
            || instruction.op == Op::SubOverflow
            || instruction.op == Op::MulOverflow;
        if is_overflow {
            self.read_value(A0, instruction.source, size, is_signed);
            self.read_value(A1, instruction.other, size, is_signed);
            self.put_overflow_check(instruction.op, size, is_signed);
            self.keep_value(A2, instruction.target, written_size);
            return;
        }
        let left = self.register_with_value(A0, instruction.source, size, is_signed);
        let right = self.register_with_value(A1, instruction.other, size, is_signed);
        let result = self.register_for_result(A2, instruction.target);
        put_two_values_operation(instruction, result, left, right);
        self.keep_value(result, instruction.target, written_size);
    }

    // a2 = 1 if a0 op a1 does not fit
    unsafe fn put_overflow_check(&self, op: Op, size: u64, is_signed: bool) {
        let code = if op == Op::AddOverflow {
            ADD
        } else if op == Op::SubOverflow {
            SUB
        } else {
            MUL
        };
        put_instruction_with_registers(code, A2, A0, A1);
        if size < 8 {
            // The whole result is there. Is it the same after a cut?
            let shift = 64 - size as i64 * 8;
            put_instruction_with_number(SLLI, A3, A2, shift);
            let shift_right = if is_signed { SRAI } else { SRLI };
            put_instruction_with_number(shift_right, A3, A3, shift);
            put_instruction_with_registers(XOR, A2, A2, A3);
            put_instruction_with_registers(SLTU, A2, ZERO, A2);
            return;
        }
        if op == Op::MulOverflow {
            let multiply_high = if is_signed { MULH } else { MULHU };
            put_instruction_with_registers(multiply_high, A3, A0, A1);
            if is_signed {
                put_instruction_with_number(SRAI, A2, A2, 63);
                put_instruction_with_registers(XOR, A3, A3, A2);
            }
            put_instruction_with_registers(SLTU, A2, ZERO, A3);
            return;
        }
        if !is_signed {
            if op == Op::AddOverflow {
                put_instruction_with_registers(SLTU, A2, A2, A0);
            } else {
                put_instruction_with_registers(SLTU, A2, A0, A1);
            }
            return;
        }
        if op == Op::AddOverflow {
            put_instruction_with_registers(SLT, A3, A2, A0);
        } else {
            put_instruction_with_registers(SLT, A3, A0, A2);
        }
        put_instruction_with_registers(SLT, A4, A1, ZERO);
        put_instruction_with_registers(XOR, A2, A3, A4);
    }

    unsafe fn put_one_value_operation(
        &self,
        op: Op,
        target_place: u32,
        source_place: u32,
        size: u64,
    ) {
        let bits = size as i64 * 8;
        self.read_value(A0, source_place, size, false);
        match op {
            Op::Not => put_instruction_with_number(XORI, A0, A0, -1),
            Op::Negate => put_instruction_with_registers(SUB, A0, ZERO, A0),
            Op::CountOnes => put_instruction_with_number(CPOP, A0, A0, 0),
            Op::LeadingZeros => {
                put_instruction_with_number(CLZ, A0, A0, 0);
                put_instruction_with_number(ADDI, A0, A0, bits - 64);
            }
            Op::TrailingZeros => self.put_trailing_zeros(bits),
            Op::SwapBytes => {
                put_instruction_with_number(REV8, A0, A0, 0);
                put_instruction_with_number(SRLI, A0, A0, 64 - bits);
            }
            _ => {
                self.put_reverse_bits(A0);
                put_instruction_with_number(SRLI, A0, A0, 64 - bits);
            }
        }
        let is_count = op == Op::CountOnes || op == Op::LeadingZeros || op == Op::TrailingZeros;
        let result_size = if is_count { 4 } else { size };
        self.keep_value(A0, target_place, result_size);
    }

    // A bit after the number stops the count
    unsafe fn put_trailing_zeros(&self, bits: i64) {
        if bits < 64 {
            load_number(A1, 1);
            put_instruction_with_number(SLLI, A1, A1, bits);
            put_instruction_with_registers(OR, A0, A0, A1);
        }
        put_instruction_with_number(CTZ, A0, A0, 0);
    }

    // Uses a4 to a6
    unsafe fn put_reverse_bits(&self, register: u32) {
        put_instruction_with_number(REV8, register, register, 0);
        self.put_swap_of_halves(register, 0x0f0f0f0f0f0f0f0f, 4);
        self.put_swap_of_halves(register, 0x3333333333333333, 2);
        self.put_swap_of_halves(register, 0x5555555555555555, 1);
    }

    unsafe fn put_swap_of_halves(&self, register: u32, mask: u64, number: i64) {
        load_number(A4, mask as i64);
        put_instruction_with_number(SRLI, A5, register, number);
        put_instruction_with_registers(AND, A5, A5, A4);
        put_instruction_with_registers(AND, A6, register, A4);
        put_instruction_with_number(SLLI, A6, A6, number);
        put_instruction_with_registers(OR, register, A5, A6);
    }

    /// Writes the instructions of an operation that no other thread can see half done.
    ///
    /// `lr` reads the memory, and `sc` writes it only if no other thread wrote there since. If one
    /// did, the loop starts again. For a `fetch_add` on 8 bytes:
    ///
    /// ```text
    /// again: lr.d a5, (a0)
    ///        mv   a6, a5
    ///        add  a7, a6, a2
    ///        sc.d a7, a7, (a0)    a7 = 0 if the write is done
    ///        bne  a7, zero, again
    /// ```
    ///
    /// a0 is the address, a1 the wanted value of an exchange, a2 the new value or the number to
    /// add, and a6 the old value, which is the result.
    unsafe fn put_atomic(&self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_exchange = instruction.op == Op::CompareExchange;
        let is_signed_change = instruction.flag == FETCH_MAX || instruction.flag == FETCH_MIN;
        let is_signed = size == 4 || (!is_exchange && is_signed_change);
        // lr and sc only exist for 4 and 8 bytes
        let is_small = size < 4;
        let size_field = if size == 8 { ATOMIC_64_BITS } else { 0 };
        self.read_from_frame(A0, instruction.source, 8, false);
        if is_exchange {
            self.read_from_frame(A1, instruction.other, size, is_signed);
        }
        // For an exchange, the wanted value is before the new one
        let new_offset = if is_exchange { size as u32 } else { 0 };
        self.read_from_frame(A2, instruction.other + new_offset, size, is_signed);
        if is_small {
            put_address_of_4_bytes_around();
        }
        let again = CODE_SIZE;
        put_instruction_with_registers(LR | size_field, A5, A0, 0);
        if is_small {
            put_small_value_from_4_bytes(size, is_signed);
        } else {
            move_register(A6, A5);
        }
        let mut stop: usize = 0;
        if is_exchange {
            stop = branch(BNE, A6, A1, UNKNOWN_PLACE);
            move_register(A7, A2);
        } else {
            put_atomic_change(instruction.flag);
        }
        if is_small {
            put_small_value_in_4_bytes(size);
        }
        put_instruction_with_registers(SC | size_field, A7, A0, A7);
        branch(BNE, A7, ZERO, again);
        if is_exchange {
            finish_branch(stop);
        }
        self.write_in_frame(A6, instruction.target, size);
    }
}

// a0 becomes the address of the 4 bytes that have the small value, and a4 the number of bits
// before the value in them
unsafe fn put_address_of_4_bytes_around() {
    put_instruction_with_number(ANDI, A4, A0, 3);
    put_instruction_with_number(SLLI, A4, A4, 3);
    put_instruction_with_number(ANDI, A0, A0, -4);
}

// a6 = the small value in the 4 bytes a5
unsafe fn put_small_value_from_4_bytes(size: u64, is_signed: bool) {
    let unused_bits = 64 - size as i64 * 8;
    let shift_right = if is_signed { SRAI } else { SRLI };
    put_instruction_with_registers(SRL, A6, A5, A4);
    put_instruction_with_number(SLLI, A6, A6, unused_bits);
    put_instruction_with_number(shift_right, A6, A6, unused_bits);
}

// a7 = the 4 bytes a5, where the small value a6 becomes a7. The bits that are different between
// the two values are the only ones that change
unsafe fn put_small_value_in_4_bytes(size: u64) {
    let unused_bits = 64 - size as i64 * 8;
    put_instruction_with_registers(XOR, A7, A7, A6);
    put_instruction_with_number(SLLI, A7, A7, unused_bits);
    put_instruction_with_number(SRLI, A7, A7, unused_bits);
    put_instruction_with_registers(SLL, A7, A7, A4);
    put_instruction_with_registers(XOR, A7, A7, A5);
}

// Bytes for the results and the arguments of the calls
unsafe fn size_for_calls(first: *mut Code, count: usize) -> u64 {
    // For the functions of compiler_builtins
    let mut largest_size: u64 = 0;
    let mut i: usize = 0;
    while i < count {
        let instruction = &*first.add(i);
        let is_wide = instruction.size == 16
            || (instruction.op == Op::Convert && (instruction.other & RESULT_SIZE) == 16);
        let mut call_size: u64 = if is_wide {
            80
        } else if instruction.flag & WITH_FLOAT != 0 {
            32
        } else {
            0
        };
        if is_call(instruction.op) {
            let mut place = instruction.source as usize;
            call_size = passed_with_number(place).size as u64;
            place += 1;
            while passed_with_number(place).align != 0 {
                let passed = passed_with_number(place);
                call_size = round_up(call_size, passed.align as u64) + passed.size as u64;
                place += 1;
            }
        }
        if call_size > largest_size {
            largest_size = call_size;
        }
        i += 1;
    }
    return round_up(largest_size, 16);
}

unsafe fn make_machine_code(number: u32, places: *mut u32) {
    let has_no_code = instance_with_number(number).code as u64 == 0;
    if has_no_code {
        make_code(number);
    }
    inline_small_functions(number);
    let instance_info = instance_with_number(number);
    let count = INLINED_COUNT;
    let calls_size = size_for_calls(INLINED, count);
    let places_size = INLINED_FRAME as u64 - (instance_info.arguments_end & 0xfffffff0) as u64;
    let mut machine = Machine {
        frame: round_up(calls_size + places_size + RETURN_ADDRESS_SIZE, 16),
        calls_size,
        arguments_end: instance_info.arguments_end,
        places,
        first_places: 0 as *mut u32,
        current: 0,
        jumps_count: 0,
    };
    set_code_place_of_instance(number, CODE_SIZE as u32);
    mark_jump_targets();
    // Twice: the first time gives the distances of the jumps, the second time chooses the short
    // ones
    let start = CODE_SIZE;
    let calls_before = UNFINISHED_CALLS_COUNT;
    machine.make_function(count);
    CODE_SIZE = start;
    UNFINISHED_CALLS_COUNT = calls_before;
    machine.first_places = machine.places;
    machine.places = machine.places.add(count + 1);
    machine.make_function(count);
    let mut jump: usize = 0;
    while jump < machine.jumps_count {
        machine.finish_function_jump(&*UNFINISHED_JUMPS.add(jump));
        jump += 1;
    }
}

// The next function can take the place of the intermediate code. make_code makes it again if
// a constant needs this function
unsafe fn forget_code(number: u32) {
    let instance_info = instance_with_number(number);
    let start = ALL_CODE_COUNT - instance_info.code_count as usize;
    let is_the_last_one = ALL_CODE.add(start) as u64 == instance_info.code as u64;
    if is_the_last_one {
        ALL_CODE_COUNT = start;
        instance_info.code = 0 as *mut Code;
    }
}

unsafe fn init_machine() {
    CODE = reserve_large();
    UNFINISHED_JUMPS = reserve_memory() as *mut UnfinishedJump;
    UNFINISHED_CALLS = reserve_memory() as *mut UnfinishedJump;
    INSTANCE_PLACES = reserve_memory() as *mut u32;
    IS_NEEDED = reserve_memory();
    NEEDED = reserve_memory() as *mut u32;
}

// Make the code of the start function, then of each function that this code needs, until
// there is no new one. The calls are completed at the end, when all the addresses are
// known
unsafe fn make_program(entry: u32) {
    let places = reserve_memory() as *mut u32;
    make_start(entry);
    make_copy();
    make_set();
    make_compare();
    make_stop();
    let mut i: usize = 0;
    let mut stubs: u32 = 0;
    // The code of a function can need others, also by their address
    while i < NEEDED_COUNT || stubs < STUBS_COUNT {
        if i < NEEDED_COUNT {
            make_machine_code(*NEEDED.add(i), places);
            i += 1;
        } else {
            mark_instance_needed(instance_of_stub(stubs));
            stubs += 1;
        }
    }
    i = 0;
    while i < UNFINISHED_CALLS_COUNT {
        let unfinished_call = &*UNFINISHED_CALLS.add(i);
        let distance = code_place_of_instance(unfinished_call.target) as i64
            - unfinished_call.jump_place as i64;
        finish_long_jump(unfinished_call.jump_place as usize, distance);
        i += 1;
    }
}
