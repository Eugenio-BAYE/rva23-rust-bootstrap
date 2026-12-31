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
// Field of the rounding in a float instruction, 7 is the current one
const ANY_ROUNDING: u32 = 0x7000;
const STACK_SIZE: u64 = 0x40000000;
// Like a panic of rustc
const PANIC_EXIT: i64 = 101;

struct Machine {
    // Size of the frame, and of its first part
    frame: u64,
    out: u64,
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
struct Later32 {
    at: u32,
    to: u32,
}

static mut JUMPS: *mut Later32 = 0 as *mut Later32;
static mut CALLS_LATER: *mut Later32 = 0 as *mut Later32;
static mut CALLS_LATER_COUNT: usize = 0;
// Place in the text of each instance, and the ones to make
static mut MADE_AT: *mut u32 = 0 as *mut u32;
static mut IS_NEEDED: *mut u8 = 0 as *mut u8;
static mut NEEDED: *mut u32 = 0 as *mut u32;
static mut NEEDED_COUNT: usize = 0;

unsafe fn is_instance_needed(instance: u32) -> bool {
    return *IS_NEEDED.add(instance as usize) != 0;
}

unsafe fn set_is_instance_needed(instance: u32, is_true: bool) {
    *IS_NEEDED.add(instance as usize) = is_true as u8;
}

unsafe fn text_place_of_instance(instance: u32) -> u32 {
    return *MADE_AT.add(instance as usize);
}

unsafe fn set_text_place_of_instance(instance: u32, value: u32) {
    *MADE_AT.add(instance as usize) = value;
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
unsafe fn end_long_jump(at: usize, distance: i64) {
    let low = (distance << 52) >> 52;
    *instruction_at(at) |= (distance - low) as u32 & HIGH_20;
    *instruction_at(at + 4) |= (low as u32) << 20;
}

// Functions that are written by hand
static mut COPY_AT: usize = 0;
static mut SET_AT: usize = 0;
static mut COMPARE_AT: usize = 0;
static mut STOP_AT: usize = 0;

unsafe fn need(instance: u32) {
    if is_instance_needed(instance) {
        return;
    }
    set_is_instance_needed(instance, true);
    *NEEDED.add(NEEDED_COUNT) = instance;
    NEEDED_COUNT += 1;
}

unsafe fn call_place(at: usize) {
    let distance = at as i64 - CODE_SIZE as i64;
    let low = (distance << 52) >> 52;
    put_instruction_bits(AUIPC | RA << 7 | (distance - low) as u32 & HIGH_20);
    put_instruction_with_number(JALR, RA, RA, low);
}

fn load_of(size: u64, is_signed: bool) -> u32 {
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

fn store_of(size: u64) -> u32 {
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
unsafe fn copy_near(to_register: u32, to_at: i64, from_register: u32, from_at: i64, size: u64) {
    let mut done: u64 = 0;
    while done < size {
        let left = size - done;
        let one = if left >= 8 {
            8
        } else if left >= 4 {
            4
        } else if left >= 2 {
            2
        } else {
            1
        };
        put_instruction_with_number(
            load_of(one, false),
            A0,
            from_register,
            from_at + done as i64,
        );
        put_store(store_of(one), A0, to_register, to_at + done as i64);
        done += one;
    }
}

// The new value a7, from the old one a6 and the argument a2
unsafe fn atomic_change(change: u8) {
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
unsafe fn binary_code(instruction: &Code, result: u32, left: u32, right: u32) {
    let is_signed = instruction.flag & WITH_SIGN != 0;
    let is_i32 = instruction.size == 4 && is_signed;
    let less = if is_signed { SLT } else { SLTU };
    match instruction.op {
        // The result is then an i32 with its sign, for registers.rs
        Op::Add if is_i32 => put_instruction_with_registers(ADDW, result, left, right),
        Op::Sub if is_i32 => put_instruction_with_registers(SUBW, result, left, right),
        Op::Mul if is_i32 => put_instruction_with_registers(MULW, result, left, right),
        Op::Add => put_instruction_with_registers(ADD, result, left, right),
        Op::Sub => put_instruction_with_registers(SUB, result, left, right),
        Op::Mul => put_instruction_with_registers(MUL, result, left, right),
        Op::Div => {
            put_instruction_with_registers(if is_signed { DIV } else { DIVU }, result, left, right)
        }
        Op::Rem => {
            put_instruction_with_registers(if is_signed { REM } else { REMU }, result, left, right)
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
            put_instruction_with_registers(
                if is_signed { SRA } else { SRL },
                result,
                left,
                distance,
            );
        }
        Op::Equal => {
            put_instruction_with_registers(XOR, result, left, right);
            put_instruction_with_number(SLTIU, result, result, 1);
        }
        Op::NotEqual => {
            put_instruction_with_registers(XOR, result, left, right);
            put_instruction_with_registers(SLTU, result, ZERO, result);
        }
        Op::Less => put_instruction_with_registers(less, result, left, right),
        _ => {
            // left <= right is not right < left
            put_instruction_with_registers(less, result, right, left);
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
    if distance >= LONGEST_DISTANCE || distance < 0 - LONGEST_DISTANCE {
        load_number(to_register, address as i64);
        return;
    }
    let low = (distance << 52) >> 52;
    put_instruction_bits(AUIPC | to_register << 7 | (distance - low) as u32 & HIGH_20);
    put_instruction_with_number(ADDI, to_register, to_register, low);
}

impl Machine {
    // Distance of a place from sp
    fn distance_from_sp(&self, place: u32) -> i64 {
        if place < self.arguments_end {
            return (self.frame + place as u64) as i64;
        }
        return (self.out + place as u64 - (self.arguments_end & 0xfffffff0) as u64) as i64;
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
            load_of(size, is_signed),
            to_register,
            self.distance_from_sp(place),
        );
    }

    unsafe fn write_in_frame(&self, from_register: u32, place: u32, size: u64) {
        self.write_with(store_of(size), from_register, self.distance_from_sp(place));
    }

    // A register that has the value of a place: its own one, or the free register `free` after
    // a load. The caller must not write in another register before it uses this one
    unsafe fn register_with_value(&self, free: u32, place: u32, size: u64, is_signed: bool) -> u32 {
        if is_register_place(place) {
            let register = register_of_place(place);
            make_longer(register, size, is_signed);
            return register;
        }
        let load = load_of(size, is_signed);
        let known = register_with_place(self.distance_from_sp(place), load, free);
        // a0 and a1 can change before the instruction that uses this value
        let can_use_known = known != NO_REGISTER && known != A0 && known != A1;
        if can_use_known {
            return known;
        }
        self.read_from_frame(free, place, size, is_signed);
        return free;
    }

    // Where to compute the value of a place: its own register, or `free` before keep_value
    fn register_for_result(&self, free: u32, place: u32) -> u32 {
        return if is_register_place(place) {
            register_of_place(place)
        } else {
            free
        };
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
    unsafe fn copy_any(
        &self,
        to_register: u32,
        to_at: i64,
        from_register: u32,
        from_at: i64,
        size: u64,
    ) {
        if size == 0 {
            return;
        }
        if size > 64 {
            // The registers of the bases are SP, A3 or A4
            self.add_far(A0, to_register, to_at);
            self.add_far(A1, from_register, from_at);
            load_number(A2, size as i64);
            call_place(COPY_AT);
            return;
        }
        let mut target = to_register;
        let mut source = from_register;
        let mut target_place = to_at;
        let mut source_place = from_at;
        if !fits_in_instruction(target_place + 64) {
            self.add_far(T5, to_register, target_place);
            target = T5;
            target_place = 0;
        }
        if !fits_in_instruction(source_place + 64) {
            self.add_far(T6, from_register, source_place);
            source = T6;
            source_place = 0;
        }
        copy_near(target, target_place, source, source_place, size);
    }

    unsafe fn add_far(&self, to_register: u32, base: u32, number: i64) {
        if fits_in_instruction(number) {
            put_instruction_with_number(ADDI, to_register, base, number);
            return;
        }
        load_number(to_register, number);
        put_instruction_with_registers(ADD, to_register, to_register, base);
    }

    unsafe fn write_call(&self, instance: u32) {
        need(instance);
        *CALLS_LATER.add(CALLS_LATER_COUNT) = Later32 {
            at: CODE_SIZE as u32,
            to: instance,
        };
        CALLS_LATER_COUNT += 1;
        put_instruction_bits(AUIPC | RA << 7);
        put_instruction_with_number(JALR, RA, RA, 0);
    }

    unsafe fn call_with(&self, instruction: &Code) {
        let result = passed_with_number(instruction.source as usize);
        let mut at = result.size as u64;
        let mut place = instruction.source as usize + 1;
        while passed_with_number(place).align != 0 {
            let one = passed_with_number(place);
            at = round_up(at, one.align as u64);
            self.copy_any(
                SP,
                at as i64,
                SP,
                self.distance_from_sp(one.place),
                one.size as u64,
            );
            at += one.size as u64;
            place += 1;
        }
        if instruction.op == Op::Call {
            self.write_call(instruction.target);
        } else {
            self.read_from_frame(T6, instruction.target, 8, false);
            put_instruction_with_number(JALR, RA, T6, 0);
        }
        self.copy_any(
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
        let place = *self.first_places.add(target as usize) as i64;
        let start = *self.first_places.add(self.current) as i64;
        let end = *self.first_places.add(self.current + 1) as i64;
        return if place > start {
            place - start
        } else {
            end - place
        };
    }

    // All the instructions of the function, with jumps that are not finished
    unsafe fn make_function(&mut self, count: usize) {
        note_arrival();
        self.jumps_count = 0;
        let frame = self.frame as i64;
        if fits_in_instruction(0 - frame) {
            put_instruction_with_number(ADDI, SP, SP, 0 - frame);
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
            *self.places.add(self.current) = CODE_SIZE as u32;
            let instruction = instruction_with_number(self.current);
            if self.is_for_next_jump(instruction) {
                self.current += 1;
                *self.places.add(self.current) = CODE_SIZE as u32;
                let target = instruction_with_number(self.current).target;
                self.compare_and_jump(instruction, target);
            } else {
                self.code(instruction);
            }
            self.current += 1;
        }
        *self.places.add(count) = CODE_SIZE as u32;
    }

    unsafe fn finish_later(&mut self, target: u32) {
        *JUMPS.add(self.jumps_count) = Later32 {
            at: CODE_SIZE as u32,
            to: target,
        };
        self.jumps_count += 1;
    }

    unsafe fn jump_code(&mut self, first_target: u32) {
        let target = last_jump_target(first_target);
        let is_second_time = self.first_places as u64 != 0;
        let is_to_next = is_second_time
            && *self.first_places.add(target as usize) == *self.first_places.add(self.current + 1);
        if is_to_next {
            return;
        }
        self.write_jump_to(target);
    }

    unsafe fn write_jump_to(&mut self, target: u32) {
        let distance = self.longest_distance(target);
        self.finish_later(target);
        if distance < LONGEST_JUMP {
            put_instruction_bits(JAL);
        } else {
            put_instruction_bits(AUIPC | T6 << 7);
            put_instruction_with_number(JALR, ZERO, T6, 0);
        }
    }

    // Jump if the condition of this branch is false. "beqz s2, target" can only go to a near
    // target. For the other ones it is "bnez s2, over the jump" and a jump
    unsafe fn jump_if_not(&mut self, code: u32, left: u32, right: u32, first_target: u32) {
        let target = last_jump_target(first_target);
        if self.longest_distance(target) < LONGEST_BRANCH {
            self.finish_later(target);
            branch(code ^ OPPOSITE, left, right, UNKNOWN_PLACE);
            return;
        }
        let over = branch(code, left, right, UNKNOWN_PLACE);
        IS_LEAVING = true;
        self.write_jump_to(target);
        finish_branch(over);
        IS_LEAVING = false;
    }

    // Write the distance in a jump, now that the place of its target is known
    unsafe fn end_code_jump(&self, jump: &Later32) {
        let at = jump.at as usize;
        let distance = *self.places.add(jump.to as usize) as i64 - at as i64;
        let operation = *instruction_at(at) & OPERATION_BITS;
        if operation == AUIPC {
            end_long_jump(at, distance);
            return;
        }
        let is_branch = operation == BRANCH;
        let longest = if is_branch {
            LONGEST_BRANCH
        } else {
            LONGEST_JUMP
        };
        if distance >= longest || distance < 0 - longest {
            stop_with_message(b"a jump is too long");
        }
        *instruction_at(at) |= if is_branch {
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

    unsafe fn compare_and_jump(&mut self, instruction: &Code, target: u32) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let left = self.register_with_value(A0, instruction.source, size, is_signed);
        let right = self.register_with_value(A1, instruction.other, size, is_signed);
        let less = if is_signed { BLT } else { BLTU };
        let greater_or_equal = if is_signed { BGE } else { BGEU };
        match instruction.op {
            Op::Equal => self.jump_if_not(BEQ, left, right, target),
            Op::NotEqual => self.jump_if_not(BNE, left, right, target),
            Op::Less => self.jump_if_not(less, left, right, target),
            // left <= right is right >= left
            _ => self.jump_if_not(greater_or_equal, right, left, target),
        }
    }

    // The function of compiler_builtins with this name
    unsafe fn call_symbol(&mut self, name: &[u8]) {
        let found = tree_of_symbol(name_number(name));
        if found != 0 {
            self.write_call(instance(PLAIN, found, UNIT));
            return;
        }
        self.stop_with(name.as_ptr() as *mut u8, name.len());
    }

    unsafe fn stop_with(&self, text: *mut u8, size: usize) {
        let memory = new_memory(size as u64 + 1, 1);
        copy_bytes(memory, text, size as u64);
        *memory.add(size) = b'\n';
        load_number(A1, memory as i64);
        load_number(A2, size as i64 + 1);
        call_place(STOP_AT);
    }

    // Change one intermediate instruction to RISC-V instructions. No register keeps a
    // value between two instructions: each one reads the frame and writes the frame
    unsafe fn code(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        match instruction.op {
            Op::Number => self.number_code(instruction),
            Op::Copy => self.copy_code(instruction),
            Op::Address => {
                let address = self.register_for_result(A0, instruction.target);
                self.put_address(address, self.distance_from_sp(instruction.source));
                self.keep_value(address, instruction.target, 8);
            }
            Op::Load => self.load_code(instruction),
            Op::Store => self.store_code(instruction),
            Op::Move => {
                let distance = instruction.other as i64;
                let base = self.register_with_value(A0, instruction.source, 8, false);
                // For a far distance, add_far writes in the result before it reads the base
                let result = if fits_in_instruction(distance) {
                    self.register_for_result(A1, instruction.target)
                } else {
                    A1
                };
                self.add_far(result, base, distance);
                self.keep_value(result, instruction.target, 8);
            }
            Op::Convert => self.convert(instruction),
            Op::Root | Op::Round | Op::MulAdd => self.float_code(instruction),
            Op::Jump => self.jump_code(instruction.target),
            Op::JumpIfZero => {
                let condition = self.register_with_value(A0, instruction.source, 1, false);
                self.jump_if_not(BNE, condition, ZERO, instruction.target);
            }
            Op::Call | Op::CallPointer => self.call_with(instruction),
            Op::Function => {
                load_address(A0, address_of(instruction.source));
                self.keep_value(A0, instruction.target, 8);
            }
            Op::Memory => {
                load_address(
                    A0,
                    instruction.source as u64 | (instruction.other as u64) << 32,
                );
                self.keep_value(A0, instruction.target, 8);
            }
            Op::CopyMemory => {
                self.read_from_frame(A0, instruction.target, 8, false);
                self.read_from_frame(A1, instruction.source, 8, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                call_place(COPY_AT);
            }
            Op::SetMemory => {
                self.read_from_frame(A0, instruction.target, 8, false);
                self.read_from_frame(A1, instruction.source, 1, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                call_place(SET_AT);
            }
            Op::CompareMemory => {
                self.read_from_frame(A0, instruction.source, 8, false);
                self.read_from_frame(A1, instruction.source + 8, 8, false);
                self.read_from_frame(A2, instruction.other, 8, false);
                call_place(COMPARE_AT);
                self.write_in_frame(A0, instruction.target, 4);
            }
            // Only the interpreter computes constants
            Op::IsConstant => self.write_in_frame(ZERO, instruction.target, 1),
            Op::LinuxCall => self.linux_code(instruction),
            Op::NewThread => self.new_thread_code(instruction),
            Op::ThreadPointer => self.write_in_frame(TP, instruction.target, 8),
            Op::Atomic | Op::CompareExchange => self.atomic_code(instruction),
            Op::Fence => put_instruction_bits(FENCE),
            Op::Return => self.return_code(),
            Op::Stop => self.stop_with(
                (instruction.source as u64 | (instruction.other as u64) << 32) as *mut u8,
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
                    self.float_code(instruction);
                } else if size == 16 {
                    self.wide_unary(instruction);
                } else {
                    self.unary_code(instruction.op, instruction.target, instruction.source, size);
                }
            }
            _ => self.compute_code(instruction),
        }
    }

    unsafe fn copy_code(&self, instruction: &Code) {
        let size = instruction.other;
        if has_register_size(size) {
            let value = self.register_with_value(A0, instruction.source, size as u64, false);
            self.keep_value(value, instruction.target, size as u64);
            return;
        }
        self.copy_any(
            SP,
            self.distance_from_sp(instruction.target),
            SP,
            self.distance_from_sp(instruction.source),
            size as u64,
        );
    }

    unsafe fn load_code(&self, instruction: &Code) {
        let size = instruction.other as u64;
        let base = self.register_with_value(A3, instruction.source, 8, false);
        if is_register_place(instruction.target) {
            let value = register_of_place(instruction.target);
            put_instruction_with_number(load_of(size, false), value, base, 0);
            return;
        }
        self.copy_any(SP, self.distance_from_sp(instruction.target), base, 0, size);
    }

    unsafe fn store_code(&self, instruction: &Code) {
        let size = instruction.other as u64;
        if has_register_size(instruction.other) {
            // The value first: make_longer can change its register, which can also have the
            // address before
            let value = self.register_with_value(A0, instruction.source, size, false);
            let base = self.register_with_value(A3, instruction.target, 8, false);
            put_store(store_of(size), value, base, 0);
            return;
        }
        let base = self.register_with_value(A3, instruction.target, 8, false);
        self.copy_any(base, 0, SP, self.distance_from_sp(instruction.source), size);
    }

    unsafe fn number_code(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let number = instruction.source as u64 | (instruction.other as u64) << 32;
        let mut from = ZERO;
        if number != 0 {
            from = self.register_for_result(A0, instruction.target);
            let used_number = if size >= 8 {
                number
            } else {
                with_sign(number, size)
            };
            load_number(from, used_number as i64);
        }
        self.keep_value(from, instruction.target, size);
        if size == 16 {
            self.write_in_frame(ZERO, instruction.target + 8, 8);
        }
    }

    unsafe fn linux_code(&mut self, instruction: &Code) {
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
    unsafe fn new_thread_code(&mut self, instruction: &Code) {
        self.read_from_frame(T6, instruction.source, 8, false);
        let mut i: u32 = 0;
        while i < 5 {
            self.read_from_frame(A0 + i, instruction.source + 8 + i * 8, 8, false);
            i += 1;
        }
        put_instruction_with_number(ADDI, A7, ZERO, LINUX_CLONE as i64);
        put_instruction_bits(ECALL);
        let first_thread = branch(BNE, A0, ZERO, UNKNOWN_PLACE);
        put_instruction_with_number(JALR, RA, T6, 0);
        finish_branch(first_thread);
        self.write_in_frame(A0, instruction.target, 8);
    }

    unsafe fn return_code(&mut self) {
        self.read_with(LD, RA, self.frame as i64 - 8);
        if fits_in_instruction(self.frame as i64) {
            put_instruction_with_number(ADDI, SP, SP, self.frame as i64);
        } else {
            load_number(T6, self.frame as i64);
            put_instruction_with_registers(ADD, SP, SP, T6);
        }
        put_instruction_with_number(JALR, ZERO, RA, 0);
    }

    unsafe fn compute_code(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        if instruction.flag & WITH_FLOAT != 0 {
            self.float_code(instruction);
            return;
        }
        if size == 16 {
            self.wide_code(instruction);
            return;
        }
        let written_size = if is_test(instruction.op) { 1 } else { size };
        let is_overflow = instruction.op == Op::AddOverflow
            || instruction.op == Op::SubOverflow
            || instruction.op == Op::MulOverflow;
        if is_overflow {
            self.read_value(A0, instruction.source, size, is_signed);
            self.read_value(A1, instruction.other, size, is_signed);
            self.overflow_code(instruction.op, size, is_signed);
            self.keep_value(A2, instruction.target, written_size);
            return;
        }
        let left = self.register_with_value(A0, instruction.source, size, is_signed);
        let right = self.register_with_value(A1, instruction.other, size, is_signed);
        let result = self.register_for_result(A2, instruction.target);
        binary_code(instruction, result, left, right);
        self.keep_value(result, instruction.target, written_size);
    }

    // a2 = 1 if a0 op a1 does not fit
    unsafe fn overflow_code(&self, op: Op, size: u64, is_signed: bool) {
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
            put_instruction_with_number(if is_signed { SRAI } else { SRLI }, A3, A3, shift);
            put_instruction_with_registers(XOR, A2, A2, A3);
            put_instruction_with_registers(SLTU, A2, ZERO, A2);
            return;
        }
        if op == Op::MulOverflow {
            put_instruction_with_registers(if is_signed { MULH } else { MULHU }, A3, A0, A1);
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

    unsafe fn unary_code(&self, op: Op, target_place: u32, source_place: u32, size: u64) {
        let bits = size as i64 * 8;
        self.read_value(A0, source_place, size, false);
        match op {
            Op::Not => put_instruction_with_number(XORI, A0, A0, -1),
            Op::Negate => put_instruction_with_registers(SUB, A0, ZERO, A0),
            Op::CountOnes => put_instruction_bits(CPOP | A0 << 7 | A0 << 15),
            Op::LeadingZeros => {
                put_instruction_bits(CLZ | A0 << 7 | A0 << 15);
                put_instruction_with_number(ADDI, A0, A0, bits - 64);
            }
            Op::TrailingZeros => self.trailing_zeros(bits),
            Op::SwapBytes => {
                put_instruction_bits(REV8 | A0 << 7 | A0 << 15);
                put_instruction_with_number(SRLI, A0, A0, 64 - bits);
            }
            _ => {
                self.reverse_register(A0);
                put_instruction_with_number(SRLI, A0, A0, 64 - bits);
            }
        }
        let is_count = op == Op::CountOnes || op == Op::LeadingZeros || op == Op::TrailingZeros;
        self.keep_value(A0, target_place, if is_count { 4 } else { size });
    }

    // A bit after the number stops the count
    unsafe fn trailing_zeros(&self, bits: i64) {
        if bits < 64 {
            put_instruction_with_number(ADDI, A1, ZERO, 1);
            put_instruction_with_number(SLLI, A1, A1, bits);
            put_instruction_with_registers(OR, A0, A0, A1);
        }
        put_instruction_bits(CTZ | A0 << 7 | A0 << 15);
    }

    // Uses a4 to a6
    unsafe fn reverse_register(&self, register: u32) {
        put_instruction_bits(REV8 | register << 7 | register << 15);
        self.swap_halves(register, 0x0f0f0f0f0f0f0f0f, 4);
        self.swap_halves(register, 0x3333333333333333, 2);
        self.swap_halves(register, 0x5555555555555555, 1);
    }

    unsafe fn swap_halves(&self, register: u32, mask: u64, number: i64) {
        load_number(A4, mask as i64);
        put_instruction_with_number(SRLI, A5, register, number);
        put_instruction_with_registers(AND, A5, A5, A4);
        put_instruction_with_registers(AND, A6, register, A4);
        put_instruction_with_number(SLLI, A6, A6, number);
        put_instruction_with_registers(OR, register, A5, A6);
    }

    // 128 bits: a0 a1 = a0 a1 op a2 a3

    unsafe fn read_pair(&self, low: u32, place: u32) {
        self.read_from_frame(low, place, 8, false);
        self.read_from_frame(low + 1, place + 8, 8, false);
    }

    unsafe fn write_pair(&self, low: u32, place: u32) {
        self.write_in_frame(low, place, 8);
        self.write_in_frame(low + 1, place + 8, 8);
    }

    unsafe fn wide_unary(&self, instruction: &Code) {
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
                    self.reverse_register(A0);
                    self.reverse_register(A1);
                } else {
                    put_instruction_bits(REV8 | A0 << 7 | A0 << 15);
                    put_instruction_bits(REV8 | A1 << 7 | A1 << 15);
                }
                self.write_in_frame(A1, instruction.target, 8);
                self.write_in_frame(A0, instruction.target + 8, 8);
                return;
            }
            Op::CountOnes => {
                put_instruction_bits(CPOP | A0 << 7 | A0 << 15);
                put_instruction_bits(CPOP | A1 << 7 | A1 << 15);
                put_instruction_with_registers(ADD, A0, A0, A1);
                self.write_in_frame(A0, instruction.target, 4);
                return;
            }
            _ => {
                // The half that is looked at first
                let is_leading = instruction.op == Op::LeadingZeros;
                let code = if is_leading { CLZ } else { CTZ };
                let first = if is_leading { A1 } else { A0 };
                let second = if is_leading { A0 } else { A1 };
                put_instruction_bits(code | A2 << 7 | first << 15);
                let end = branch(BNE, first, ZERO, UNKNOWN_PLACE);
                put_instruction_bits(code | A2 << 7 | second << 15);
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
    unsafe fn wide_code(&mut self, instruction: &Code) {
        let is_signed = instruction.flag & WITH_SIGN != 0;
        match instruction.op {
            Op::Div => {
                let name: &[u8] = if is_signed { b"__divti3" } else { b"__udivti3" };
                return self.wide_call(name, instruction);
            }
            Op::Rem => {
                let name: &[u8] = if is_signed { b"__modti3" } else { b"__umodti3" };
                return self.wide_call(name, instruction);
            }
            Op::MulOverflow => {
                let signed_name: &[u8] = b"__rust_i128_mulo";
                let name: &[u8] = if is_signed {
                    signed_name
                } else {
                    b"__rust_u128_mulo"
                };
                return self.wide_call(name, instruction);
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
            Op::Sub => self.wide_subtract(),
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
            Op::ShiftLeft => self.wide_shift(A0, A1, SLL, SRL, false),
            Op::ShiftRight => {
                self.wide_shift(A1, A0, if is_signed { SRA } else { SRL }, SLL, is_signed)
            }
            _ => {
                self.wide_test(instruction.op, is_signed);
                self.write_in_frame(A0, instruction.target, 1);
                return;
            }
        }
        self.write_pair(A0, instruction.target);
    }

    unsafe fn wide_subtract(&self) {
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(SUB, A0, A0, A2);
        put_instruction_with_registers(SUB, A1, A1, A3);
        put_instruction_with_registers(SUB, A1, A1, A4);
    }

    // The bits go from one register to the other. The count is in a2
    unsafe fn wide_shift(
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
            put_instruction_with_number(ADDI, from_register, ZERO, 0);
        }
        let end = jump_to(UNKNOWN_PLACE);
        finish_branch(small);
        // The bits that change of register: 1, then 63 - count
        put_instruction_with_number(if back == SRL { SRLI } else { SLLI }, A5, from_register, 1);
        put_instruction_with_number(XORI, A6, A2, -1);
        put_instruction_with_registers(back, A5, A5, A6);
        put_instruction_with_registers(
            if back == SRL { SLL } else { SRL },
            to_register,
            to_register,
            A2,
        );
        put_instruction_with_registers(OR, to_register, to_register, A5);
        put_instruction_with_registers(code, from_register, from_register, A2);
        finish_jump(end);
    }

    // a0 = a0 a1 < a2 a3
    unsafe fn wide_less_code(&self, is_signed: bool) {
        put_instruction_with_registers(SLTU, A4, A0, A2);
        put_instruction_with_registers(XOR, A5, A1, A3);
        put_instruction_with_registers(if is_signed { SLT } else { SLTU }, A0, A1, A3);
        let end = branch(BNE, A5, ZERO, UNKNOWN_PLACE);
        move_register(A0, A4);
        finish_branch(end);
    }

    unsafe fn wide_test(&self, op: Op, is_signed: bool) {
        let is_equality = op == Op::Equal || op == Op::NotEqual;
        // Without a sign, left - right is too small if left < right
        let is_unsigned_overflow = op == Op::SubOverflow && !is_signed;
        let is_less = op == Op::Less || is_unsigned_overflow;
        if is_equality {
            put_instruction_with_registers(XOR, A0, A0, A2);
            put_instruction_with_registers(XOR, A1, A1, A3);
            put_instruction_with_registers(OR, A0, A0, A1);
            if op == Op::Equal {
                put_instruction_with_number(SLTIU, A0, A0, 1);
            } else {
                put_instruction_with_registers(SLTU, A0, ZERO, A0);
            }
        } else if is_less {
            self.wide_less_code(is_signed);
        } else if op == Op::LessEqual {
            // Not less in the other order
            move_register(A6, A0);
            move_register(A7, A1);
            move_register(A0, A2);
            move_register(A1, A3);
            move_register(A2, A6);
            move_register(A3, A7);
            self.wide_less_code(is_signed);
            put_instruction_with_number(XORI, A0, A0, 1);
        } else if op == Op::AddOverflow {
            move_register(A7, A1);
            put_instruction_with_registers(ADD, A0, A0, A2);
            put_instruction_with_registers(SLTU, A4, A0, A2);
            put_instruction_with_registers(ADD, A1, A1, A3);
            if !is_signed {
                put_instruction_with_registers(SLTU, A5, A1, A3);
            }
            put_instruction_with_registers(ADD, A1, A1, A4);
            if is_signed {
                // The sign is not the one of the two numbers
                put_instruction_with_registers(XOR, A6, A1, A7);
                put_instruction_with_registers(XOR, A7, A1, A3);
                put_instruction_with_registers(AND, A0, A6, A7);
                put_instruction_with_number(SRLI, A0, A0, 63);
            } else {
                put_instruction_with_registers(SLTU, A6, A1, A4);
                put_instruction_with_registers(OR, A0, A5, A6);
            }
        } else {
            move_register(A7, A1);
            self.wide_subtract();
            put_instruction_with_registers(XOR, A6, A7, A3);
            put_instruction_with_registers(XOR, A7, A7, A1);
            put_instruction_with_registers(AND, A0, A6, A7);
            put_instruction_with_number(SRLI, A0, A0, 63);
        }
    }

    // The two numbers go after the result, like for any call
    unsafe fn wide_call(&mut self, name: &[u8], instruction: &Code) {
        self.copy_any(SP, 16, SP, self.distance_from_sp(instruction.source), 16);
        self.copy_any(SP, 32, SP, self.distance_from_sp(instruction.other), 16);
        if instruction.op == Op::MulOverflow {
            put_instruction_with_number(ADDI, A0, SP, 64);
            put_store(SD, A0, SP, 48);
            self.call_symbol(name);
            put_instruction_with_number(LWU, A0, SP, 64);
            put_instruction_with_registers(SLTU, A0, ZERO, A0);
            self.write_in_frame(A0, instruction.target, 1);
            return;
        }
        self.call_symbol(name);
        self.copy_any(SP, self.distance_from_sp(instruction.target), SP, 0, 16);
    }

    // Floats. The registers have the numbers of the integer ones, and f16 is computed
    // with f32

    unsafe fn read_float(&self, to_register: u32, place: u32, size: u64) {
        self.read_with(
            FLOAT_LOAD | size_bits(size) << 12,
            to_register,
            self.distance_from_sp(place),
        );
        if size == 2 {
            put_instruction_with_registers(FLOAT_TO_FLOAT, to_register, to_register, 2);
        }
    }

    unsafe fn write_float(&self, from_register: u32, place: u32, size: u64) {
        if size == 2 {
            put_instruction_with_registers(
                FLOAT_TO_FLOAT | DOUBLE * 2,
                from_register,
                from_register,
                0,
            );
        }
        self.write_with(
            FLOAT_STORE | size_bits(size) << 12,
            from_register,
            self.distance_from_sp(place),
        );
    }

    // Change the sign bit. It is in the last 8 bytes of an f128
    unsafe fn negate_float(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let mut last: u32 = 0;
        let mut bytes = size;
        if size == 16 {
            last = 8;
            bytes = 8;
            let to = self.distance_from_sp(instruction.target);
            self.copy_any(SP, to, SP, self.distance_from_sp(instruction.source), 8);
        }
        self.read_from_frame(A0, instruction.source + last, bytes, false);
        put_instruction_with_number(ADDI, A1, ZERO, 1);
        put_instruction_with_number(SLLI, A1, A1, bytes as i64 * 8 - 1);
        put_instruction_with_registers(XOR, A0, A0, A1);
        self.write_in_frame(A0, instruction.target + last, bytes);
    }

    // The two floats are in A0 and A1
    unsafe fn compare_floats(&mut self, instruction: &Code, kind: u32) {
        let code = if instruction.op == Op::Less {
            FLT
        } else if instruction.op == Op::LessEqual {
            FLE
        } else {
            FEQ
        };
        put_instruction_with_registers(code | kind, A2, A0, A1);
        if instruction.op == Op::NotEqual {
            put_instruction_with_number(XORI, A2, A2, 1);
        }
        self.write_in_frame(A2, instruction.target, 1);
    }

    unsafe fn float_code(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        if instruction.op == Op::Negate {
            self.negate_float(instruction);
            return;
        }
        if size == 16 {
            return self.long_float(instruction);
        }
        let kind = if size == 8 { DOUBLE } else { 0 };
        if instruction.op == Op::Rem {
            return self.float_rest(instruction);
        }
        let is_small_multiply_add = instruction.op == Op::MulAdd && size == 2;
        if is_small_multiply_add {
            return self.small_multiply_add(instruction);
        }
        self.read_float(A0, instruction.source, size);
        match instruction.op {
            Op::Root => put_instruction_with_registers(FSQRT | kind, A2, A0, 0),
            Op::Round => {
                let how = match instruction.other {
                    TO_FLOOR => 2,
                    TO_CEILING => 3,
                    TO_ZERO => 1,
                    TO_EVEN => 0,
                    _ => 4,
                };
                put_instruction_with_registers(FROUND | kind | how << 12, A2, A0, 4);
            }
            Op::MulAdd => {
                self.read_float(A1, instruction.source + size as u32, size);
                self.read_float(A3, instruction.source + size as u32 * 2, size);
                put_instruction_with_registers(FMADD | kind | A3 << 27, A2, A0, A1);
            }
            _ => self.read_float(A1, instruction.other, size),
        }
        if is_test(instruction.op) {
            self.compare_floats(instruction, kind);
            return;
        }
        match instruction.op {
            Op::Add => put_instruction_with_registers(FADD | kind, A2, A0, A1),
            Op::Sub => put_instruction_with_registers(FSUB | kind, A2, A0, A1),
            Op::Mul => put_instruction_with_registers(FMUL | kind, A2, A0, A1),
            Op::Div => put_instruction_with_registers(FDIV | kind, A2, A0, A1),
            _ => {}
        }
        self.write_float(A2, instruction.target, size);
    }

    // f32 is not enough to round only once, but f64 is
    unsafe fn small_multiply_add(&self, instruction: &Code) {
        let mut i: u32 = 0;
        while i < 3 {
            self.read_with(
                FLOAT_LOAD | 1 << 12,
                A0 + i,
                self.distance_from_sp(instruction.source + i * 2),
            );
            put_instruction_with_registers(
                FLOAT_TO_FLOAT & !ANY_ROUNDING | DOUBLE,
                A0 + i,
                A0 + i,
                2,
            );
            i += 1;
        }
        put_instruction_with_registers(FMADD | DOUBLE | A2 << 27, A0, A0, A1);
        put_instruction_with_registers(FLOAT_TO_FLOAT | DOUBLE * 2, A0, A0, 1);
        self.write_with(
            FLOAT_STORE | 1 << 12,
            A0,
            self.distance_from_sp(instruction.target),
        );
    }

    unsafe fn float_rest(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        // f16 is given as f32
        let given = if size == 2 { 4 } else { size };
        let store = FLOAT_STORE | size_bits(given) << 12;
        self.read_float(A0, instruction.source, size);
        self.read_float(A1, instruction.other, size);
        put_store(store, A0, SP, given as i64);
        put_store(store, A1, SP, given as i64 * 2);
        self.call_symbol(if size == 8 { b"fmod" } else { b"fmodf" });
        put_instruction_with_number(FLOAT_LOAD | size_bits(given) << 12, A2, SP, 0);
        self.write_float(A2, instruction.target, size);
    }

    // RVA23 has no instruction for f128: call a function of compiler_builtins
    unsafe fn long_float(&mut self, instruction: &Code) {
        let is_order = is_test(instruction.op);
        let name: &[u8] = match instruction.op {
            Op::Add => b"__addtf3",
            Op::Sub => b"__subtf3",
            Op::Mul => b"__multf3",
            Op::Div => b"__divtf3",
            Op::Rem => b"fmodf128",
            Op::Equal => b"__eqtf2",
            Op::NotEqual => b"__netf2",
            Op::Less => b"__lttf2",
            Op::LessEqual => b"__letf2",
            Op::Root => b"sqrtf128",
            Op::MulAdd => b"fmaf128",
            _ => b"rounding of f128",
        };
        // The result of a comparison is a number that is compared with 0
        let first: i64 = 16;
        let count: i64 = if instruction.op == Op::MulAdd {
            3
        } else if instruction.op == Op::Root {
            1
        } else {
            2
        };
        self.copy_any(SP, first, SP, self.distance_from_sp(instruction.source), 16);
        if count > 1 {
            self.copy_any(
                SP,
                first + 16,
                SP,
                self.distance_from_sp(if instruction.op == Op::MulAdd {
                    instruction.source + 16
                } else {
                    instruction.other
                }),
                16,
            );
        }
        if count > 2 {
            self.copy_any(
                SP,
                first + 32,
                SP,
                self.distance_from_sp(instruction.source + 32),
                16,
            );
        }
        self.call_symbol(name);
        if !is_order {
            self.copy_any(SP, self.distance_from_sp(instruction.target), SP, 0, 16);
            return;
        }
        put_instruction_with_number(LW, A0, SP, 0);
        match instruction.op {
            Op::Equal => put_instruction_with_number(SLTIU, A0, A0, 1),
            Op::NotEqual => put_instruction_with_registers(SLTU, A0, ZERO, A0),
            Op::Less => put_instruction_with_registers(SLT, A0, A0, ZERO),
            _ => {
                put_instruction_with_registers(SLT, A0, ZERO, A0);
                put_instruction_with_number(XORI, A0, A0, 1);
            }
        }
        self.write_in_frame(A0, instruction.target, 1);
    }

    unsafe fn float_to_float(&mut self, instruction: &Code, size: u64, to: u64) {
        self.read_float(A0, instruction.source, size);
        // From and to f32, except for f64
        let is_from_double = size == 8 && to != 8;
        if is_from_double {
            let kind = if to == 2 { DOUBLE * 2 } else { 0 };
            put_instruction_with_registers(FLOAT_TO_FLOAT | kind, A0, A0, 1);
        }
        let is_to_double = size != 8 && to == 8;
        if is_to_double {
            put_instruction_with_registers(FLOAT_TO_FLOAT & !ANY_ROUNDING | DOUBLE, A0, A0, 0);
        }
        let is_double_to_small = size == 8 && to == 2;
        if is_double_to_small {
            self.write_with(
                FLOAT_STORE | 1 << 12,
                A0,
                self.distance_from_sp(instruction.target),
            );
        } else {
            self.write_float(A0, instruction.target, to);
        }
    }

    // Between integers and floats. A conversion with 128 bits is a call
    unsafe fn convert(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let to = instruction.other as u64 & RESULT_SIZE as u64;
        let from_float = instruction.flag & WITH_FLOAT != 0;
        let to_float = instruction.other & TO_FLOAT != 0;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let needs_call = (from_float || to_float) && (size == 16 || to == 16);
        if needs_call {
            self.convert_with_call(instruction, size, to);
            return;
        }
        let is_float_to_float = from_float && to_float;
        if is_float_to_float {
            self.float_to_float(instruction, size, to);
            return;
        }
        if from_float {
            self.float_to_integer(instruction, size, to);
            return;
        }
        // A register has 8 bytes: the high half of 16 bytes is written after
        let read_size = if size == 16 { 8 } else { size };
        let is_small = !to_float && size <= 8 && to <= 8;
        if is_small {
            let value = self.register_with_value(A0, instruction.source, size, is_signed);
            self.keep_value(value, instruction.target, to);
            return;
        }
        self.read_from_frame(A0, instruction.source, read_size, is_signed);
        if to_float {
            let kind = if to == 8 { DOUBLE } else { 0 };
            let sign = if is_signed { 2 } else { 3 };
            put_instruction_with_registers(INTEGER_TO_FLOAT | kind, A0, A0, sign);
            self.write_float(A0, instruction.target, to);
            return;
        }
        self.write_in_frame(A0, instruction.target, if to == 16 { 8 } else { to });
        if to == 16 {
            if size == 16 {
                self.read_from_frame(A0, instruction.source + 8, 8, false);
            } else if is_signed {
                put_instruction_with_number(SRAI, A0, A0, 63);
            } else {
                put_instruction_with_number(ADDI, A0, ZERO, 0);
            }
            self.write_in_frame(A0, instruction.target + 8, 8);
        }
    }

    // The nearest number that fits, and 0 for NaN
    unsafe fn float_to_integer(&self, instruction: &Code, size: u64, to: u64) {
        let is_signed = instruction.other & TO_SIGNED != 0;
        let kind = if size == 8 { DOUBLE } else { 0 };
        self.read_float(A0, instruction.source, size);
        put_instruction_with_registers(
            FLOAT_TO_INTEGER | kind,
            A0,
            A0,
            if is_signed { 2 } else { 3 },
        );
        if to < 8 {
            let bits = to * 8 - is_signed as u64;
            load_number(A1, (1 << bits) - 1);
            put_instruction_with_registers(if is_signed { MIN } else { MINU }, A0, A0, A1);
            if is_signed {
                put_instruction_with_number(XORI, A1, A1, -1);
                put_instruction_with_registers(MAX, A0, A0, A1);
            }
        }
        // -1 for a number, 0 for NaN
        put_instruction_with_registers(FEQ | kind, A1, A0, A0);
        put_instruction_with_registers(SUB, A1, ZERO, A1);
        put_instruction_with_registers(AND, A0, A0, A1);
        self.write_in_frame(A0, instruction.target, to);
    }

    // With 128 bits: functions of compiler_builtins, like __fixdfti
    unsafe fn convert_with_call(&mut self, instruction: &Code, size: u64, to: u64) {
        let from_float = instruction.flag & WITH_FLOAT != 0;
        let to_float = instruction.other & TO_FLOAT != 0;
        let is_signed = if from_float {
            instruction.other & TO_SIGNED != 0
        } else {
            instruction.flag & WITH_SIGN != 0
        };
        let given = size_for_call(size, from_float, to_float);
        let result = size_for_call(to, to_float, from_float);
        let mut name: [u8; 16] = [0; 16];
        let mut length = append(
            &mut name,
            0,
            conversion_verb(from_float, to_float, size < to),
        );
        let is_unsigned_integer = !is_signed && !(from_float && to_float);
        if is_unsigned_integer {
            let unsigned: &[u8] = if from_float { b"uns" } else { b"un" };
            length = append(&mut name, length, unsigned);
        }
        name[length] = size_letter(given, from_float);
        name[length + 1] = if from_float { b'f' } else { b'i' };
        name[length + 2] = size_letter(result, to_float);
        name[length + 3] = if to_float { b'f' } else { b'i' };
        length += 4;
        let has_two_floats = from_float && to_float;
        if has_two_floats {
            name[length] = b'2';
            length += 1;
        }
        let at = round_up(result, given) as i64;
        let needs_larger_float = given != size && from_float;
        if needs_larger_float {
            self.read_float(A0, instruction.source, size);
            put_store(FLOAT_STORE | 2 << 12, A0, SP, at);
        } else if given != size {
            self.read_from_frame(A0, instruction.source, size, is_signed);
            put_store(SD, A0, SP, at);
        } else {
            self.copy_any(SP, at, SP, self.distance_from_sp(instruction.source), size);
        }
        self.call_symbol(&name[..length]);
        let needs_smaller_float = result != to && to_float;
        if needs_smaller_float {
            put_instruction_with_number(FLOAT_LOAD | 2 << 12, A0, SP, 0);
            self.write_float(A0, instruction.target, to);
            return;
        }
        let needs_limit = !to_float && to < 8;
        if needs_limit {
            self.limit_code(to, is_signed);
        }
        self.copy_any(SP, self.distance_from_sp(instruction.target), SP, 0, to);
    }

    // The 64 bits at sp become the nearest number of a smaller size
    unsafe fn limit_code(&self, to: u64, is_signed: bool) {
        put_instruction_with_number(LD, A0, SP, 0);
        load_number(A1, (1 << to * 8 - is_signed as u64) - 1);
        put_instruction_with_registers(if is_signed { MIN } else { MINU }, A0, A0, A1);
        if is_signed {
            put_instruction_with_number(XORI, A1, A1, -1);
            put_instruction_with_registers(MAX, A0, A0, A1);
        }
        put_store(SD, A0, SP, 0);
    }

    // a0 is the address, a1 the wanted value, a2 the new one, a6 the old one
    unsafe fn atomic_code(&self, instruction: &Code) {
        let size = instruction.size as u64;
        let is_exchange = instruction.op == Op::CompareExchange;
        let is_signed = size == 4
            || !is_exchange && (instruction.flag == FETCH_MAX || instruction.flag == FETCH_MIN);
        let is_small = size < 4;
        let wide = if size == 8 { ATOMIC_64_BITS } else { 0 };
        let shift = 64 - size as i64 * 8;
        self.read_from_frame(A0, instruction.source, 8, false);
        if is_exchange {
            self.read_from_frame(A1, instruction.other, size, is_signed);
        }
        // For an exchange, the wanted value is before the new one
        let new_offset = if is_exchange { size as u32 } else { 0 };
        self.read_from_frame(A2, instruction.other + new_offset, size, is_signed);
        if is_small {
            // The 4 bytes around, and where the value starts in them
            put_instruction_with_number(ANDI, A4, A0, 3);
            put_instruction_with_number(SLLI, A4, A4, 3);
            put_instruction_with_number(ANDI, A0, A0, -4);
        }
        let again = CODE_SIZE;
        put_instruction_with_registers(LR | wide, A5, A0, 0);
        if is_small {
            put_instruction_with_registers(SRL, A6, A5, A4);
            put_instruction_with_number(SLLI, A6, A6, shift);
            put_instruction_with_number(if is_signed { SRAI } else { SRLI }, A6, A6, shift);
        } else {
            move_register(A6, A5);
        }
        let mut stop: usize = 0;
        if is_exchange {
            stop = branch(BNE, A6, A1, UNKNOWN_PLACE);
            move_register(A7, A2);
        } else {
            atomic_change(instruction.flag);
        }
        if is_small {
            // Only change the bits of the value
            put_instruction_with_registers(XOR, A7, A7, A6);
            put_instruction_with_number(SLLI, A7, A7, shift);
            put_instruction_with_number(SRLI, A7, A7, shift);
            put_instruction_with_registers(SLL, A7, A7, A4);
            put_instruction_with_registers(XOR, A7, A7, A5);
        }
        put_instruction_with_registers(SC | wide, A7, A0, A7);
        branch(BNE, A7, ZERO, again);
        if is_exchange {
            finish_branch(stop);
        }
        self.write_in_frame(A6, instruction.target, size);
    }
}

// Write text at the place start of name. The result is the place after it
fn append(name: &mut [u8; 16], start: usize, text: &[u8]) -> usize {
    let mut i: usize = 0;
    while i < text.len() {
        name[start + i] = text[i];
        i += 1;
    }
    return start + text.len();
}

fn conversion_verb(from_float: bool, to_float: bool, is_longer: bool) -> &'static [u8] {
    if !to_float {
        return b"__fix";
    }
    if !from_float {
        return b"__float";
    }
    return if is_longer { b"__extend" } else { b"__trunc" };
}

// compiler_builtins has no function for an integer below 64 bits, or between f16 and an
// integer. So a small integer becomes 64 bits, and this f16 becomes f32
fn size_for_call(size: u64, is_float: bool, other_is_float: bool) -> u64 {
    let is_small_integer = !is_float && size < 8;
    if is_small_integer {
        return 8;
    }
    let is_small_float = size == 2 && !other_is_float;
    return if is_small_float { 4 } else { size };
}

fn size_letter(size: u64, is_float: bool) -> u8 {
    if is_float {
        return match size {
            2 => b'h',
            4 => b's',
            8 => b'd',
            _ => b't',
        };
    }
    return if size == 16 { b't' } else { b'd' };
}

// Bytes for the results and the arguments of the calls
unsafe fn out_size(first: *mut Code, count: usize) -> u64 {
    // For the functions of compiler_builtins
    let mut most: u64 = 0;
    let mut i: usize = 0;
    while i < count {
        let instruction = &*first.add(i);
        let is_wide = instruction.size == 16
            || instruction.op == Op::Convert && instruction.other & RESULT_SIZE == 16;
        let mut one: u64 = if is_wide {
            80
        } else if instruction.flag & WITH_FLOAT != 0 {
            32
        } else {
            0
        };
        let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
        if is_call {
            let mut place = instruction.source as usize;
            one = passed_with_number(place).size as u64;
            place += 1;
            while passed_with_number(place).align != 0 {
                let passed = passed_with_number(place);
                one = round_up(one, passed.align as u64) + passed.size as u64;
                place += 1;
            }
        }
        if one > most {
            most = one;
        }
        i += 1;
    }
    return round_up(most, 16);
}

unsafe fn make_machine_code(number: u32, places: *mut u32) {
    let has_no_code = instance_with_number(number).code as u64 == 0;
    if has_no_code {
        make_code(number);
    }
    inline_small_functions(number);
    let instance_info = instance_with_number(number);
    let count = INLINED_COUNT;
    let out = out_size(INLINED, count);
    let own = INLINED_FRAME as u64 - (instance_info.arguments_end & 0xfffffff0) as u64;
    let mut machine = Machine {
        frame: round_up(out + own + 8, 16),
        out,
        arguments_end: instance_info.arguments_end,
        places,
        first_places: 0 as *mut u32,
        current: 0,
        jumps_count: 0,
    };
    set_text_place_of_instance(number, CODE_SIZE as u32);
    mark_jump_targets();
    // Twice: the first time gives the distances of the jumps, the second time chooses the short
    // ones
    let start = CODE_SIZE;
    let calls_before = CALLS_LATER_COUNT;
    machine.make_function(count);
    CODE_SIZE = start;
    CALLS_LATER_COUNT = calls_before;
    machine.first_places = machine.places;
    machine.places = machine.places.add(count + 1);
    machine.make_function(count);
    let mut jump: usize = 0;
    while jump < machine.jumps_count {
        machine.end_code_jump(&*JUMPS.add(jump));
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

// memmove(a0, a1, a2), without other registers than t5, t6 and v8 to v15
unsafe fn make_copy() {
    COPY_AT = CODE_SIZE;
    put_instruction_with_registers(SUB, T5, A0, A1);
    // The end is overwritten if to - from < size: then start with it
    let backward = branch(BLTU, T5, A2, UNKNOWN_PLACE);
    let next = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_bits(VLE8 | 8 << 7 | A1 << 15);
    put_instruction_bits(VSE8 | 8 << 7 | A0 << 15);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(ADD, A1, A1, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, next);
    put_instruction_with_number(JALR, ZERO, RA, 0);
    finish_branch(backward);
    put_instruction_with_registers(ADD, A0, A0, A2);
    put_instruction_with_registers(ADD, A1, A1, A2);
    let again = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_with_registers(SUB, A0, A0, T6);
    put_instruction_with_registers(SUB, A1, A1, T6);
    put_instruction_bits(VLE8 | 8 << 7 | A1 << 15);
    put_instruction_bits(VSE8 | 8 << 7 | A0 << 15);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, again);
    put_instruction_with_number(JALR, ZERO, RA, 0);
}

// Write a2 times the byte a1 at a0
unsafe fn make_set() {
    SET_AT = CODE_SIZE;
    let next = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_bits(VMV | 8 << 7 | A1 << 15);
    put_instruction_bits(VSE8 | 8 << 7 | A0 << 15);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, next);
    put_instruction_with_number(JALR, ZERO, RA, 0);
}

// a0 = -1, 0 or 1 for the a2 bytes at a0 and a1
unsafe fn make_compare() {
    COMPARE_AT = CODE_SIZE;
    let next = CODE_SIZE;
    let end = branch(BEQ, A2, ZERO, UNKNOWN_PLACE);
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_bits(VLE8 | 8 << 7 | A0 << 15);
    put_instruction_bits(VLE8 | 16 << 7 | A1 << 15);
    put_instruction_bits(VMSNE | 16 << 15 | 8 << 20);
    put_instruction_bits(VFIRST | T5 << 7);
    // -1 if there is no difference
    put_instruction_with_number(SLTIU, A3, T5, -1);
    let found = branch(BNE, A3, ZERO, UNKNOWN_PLACE);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(ADD, A1, A1, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    let back = jump_to(next);
    finish_branch(found);
    put_instruction_with_registers(ADD, A0, A0, T5);
    put_instruction_with_registers(ADD, A1, A1, T5);
    put_instruction_with_number(LBU, A0, A0, 0);
    put_instruction_with_number(LBU, A1, A1, 0);
    put_instruction_with_registers(SLTU, A2, A0, A1);
    put_instruction_with_registers(SLTU, A3, A1, A0);
    put_instruction_with_registers(SUB, A0, A3, A2);
    put_instruction_with_number(JALR, ZERO, RA, 0);
    finish_branch(end);
    put_instruction_with_number(ADDI, A0, ZERO, 0);
    put_instruction_with_number(JALR, ZERO, RA, 0);
}

// Print the a2 bytes at a1, and stop the program
unsafe fn make_stop() {
    STOP_AT = CODE_SIZE;
    put_instruction_with_number(ADDI, A0, ZERO, 2);
    put_instruction_with_number(ADDI, A7, ZERO, LINUX_WRITE as i64);
    put_instruction_bits(ECALL);
    put_instruction_with_number(ADDI, A0, ZERO, PANIC_EXIT);
    put_instruction_with_number(ADDI, A7, ZERO, LINUX_EXIT_ALL as i64);
    put_instruction_bits(ECALL);
}

// Linux gives the arguments at sp. The functions have their own stack
unsafe fn make_start(entry: u32) {
    move_register(S0, SP);
    put_instruction_with_number(ADDI, A0, ZERO, 0);
    load_number(A1, STACK_SIZE as i64);
    put_instruction_with_number(ADDI, A2, ZERO, READ_WRITE as i64);
    load_number(A3, NEW_MEMORY as i64);
    put_instruction_with_number(ADDI, A4, ZERO, -1);
    put_instruction_with_number(ADDI, A5, ZERO, 0);
    put_instruction_with_number(ADDI, A7, ZERO, LINUX_MMAP as i64);
    put_instruction_bits(ECALL);
    load_number(A1, STACK_SIZE as i64 - 16);
    put_instruction_with_registers(ADD, SP, A0, A1);
    put_instruction_with_number(ADDI, SP, SP, -32);
    // Result, number of arguments, their addresses
    put_instruction_with_number(LD, A0, S0, 0);
    put_store(SD, A0, SP, 8);
    put_instruction_with_number(ADDI, A0, S0, 8);
    put_store(SD, A0, SP, 16);
    let machine = Machine {
        frame: 0,
        out: 0,
        arguments_end: 0,
        places: 0 as *mut u32,
        first_places: 0 as *mut u32,
        current: 0,
        jumps_count: 0,
    };
    machine.write_call(entry);
    put_instruction_with_number(LD, A0, SP, 0);
    put_instruction_with_number(ADDI, A7, ZERO, LINUX_EXIT_ALL as i64);
    put_instruction_bits(ECALL);
}

unsafe fn init_machine() {
    CODE = reserve_large();
    JUMPS = reserve_memory() as *mut Later32;
    CALLS_LATER = reserve_memory() as *mut Later32;
    MADE_AT = reserve_memory() as *mut u32;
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
            need(instance_of_stub(stubs));
            stubs += 1;
        }
    }
    i = 0;
    while i < CALLS_LATER_COUNT {
        let call_later = &*CALLS_LATER.add(i);
        let distance = text_place_of_instance(call_later.to) as i64 - call_later.at as i64;
        end_long_jump(call_later.at as usize, distance);
        i += 1;
    }
}
