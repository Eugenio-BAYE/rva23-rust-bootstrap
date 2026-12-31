// Copyright (C) 2026 Eugenio BAYE

// Instructions of RVA23, and functions that write them

// Registers
const ZERO: u32 = 0;
const RA: u32 = 1;
const SP: u32 = 2;
const TP: u32 = 4;
const S0: u32 = 8;
const A0: u32 = 10;
const A1: u32 = 11;
const A2: u32 = 12;
const A3: u32 = 13;
const A4: u32 = 14;
const A5: u32 = 15;
const A6: u32 = 16;
const A7: u32 = 17;
// For addresses that do not fit in one instruction, and other short calculations
const T5: u32 = 30;
const T6: u32 = 31;

// Instructions, with the names of the RISC-V manual. Each number is the instruction with all its
// registers at 0. The functions below add the registers and the numbers
const ADD: u32 = 0x33;
const SUB: u32 = 0x40000033;
const SLL: u32 = 0x1033;
const SLT: u32 = 0x2033;
const SLTU: u32 = 0x3033;
const XOR: u32 = 0x4033;
const SRL: u32 = 0x5033;
const SRA: u32 = 0x40005033;
const OR: u32 = 0x6033;
const AND: u32 = 0x7033;
const MUL: u32 = 0x2000033;
const MULH: u32 = 0x2001033;
const MULHU: u32 = 0x2003033;
const DIV: u32 = 0x2004033;
const DIVU: u32 = 0x2005033;
const REM: u32 = 0x2006033;
const REMU: u32 = 0x2007033;
const MIN: u32 = 0xa004033;
const MINU: u32 = 0xa005033;
const MAX: u32 = 0xa006033;
const MAXU: u32 = 0xa007033;

// On 32 bits, with a sign
const ADDW: u32 = 0x3b;
const SUBW: u32 = 0x4000003b;
const MULW: u32 = 0x200003b;

const ADDI: u32 = 0x13;
const ADDIW: u32 = 0x1b;
const SLLI: u32 = 0x1013;
const SLTIU: u32 = 0x3013;
const XORI: u32 = 0x4013;
const SRLI: u32 = 0x5013;
const SRAI: u32 = 0x40005013;
const ORI: u32 = 0x6013;
const SEXT_B: u32 = 0x60401013;
const SEXT_H: u32 = 0x60501013;
const ZEXT_H: u32 = 0x800403b;
// With zero, it keeps the first 4 bytes and makes the other ones 0
const ADD_UW: u32 = 0x800003b;
const ANDI: u32 = 0x7013;
const CLZ: u32 = 0x60001013;
const CTZ: u32 = 0x60101013;
const CPOP: u32 = 0x60201013;
const REV8: u32 = 0x6b805013;
const JALR: u32 = 0x67;

const LB: u32 = 0x3;
const LH: u32 = 0x1003;
const LW: u32 = 0x2003;
const LD: u32 = 0x3003;
const LBU: u32 = 0x4003;
const LHU: u32 = 0x5003;
const LWU: u32 = 0x6003;
const SB: u32 = 0x23;
const SH: u32 = 0x1023;
const SW: u32 = 0x2023;
const SD: u32 = 0x3023;

const BEQ: u32 = 0x63;
const BNE: u32 = 0x1063;
const BLT: u32 = 0x4063;
const BLTU: u32 = 0x6063;
const BGE: u32 = 0x5063;
const BGEU: u32 = 0x7063;
const LUI: u32 = 0x37;
const AUIPC: u32 = 0x17;
const JAL: u32 = 0x6f;
const ECALL: u32 = 0x73;
const FENCE: u32 = 0x330000f;

// Floats of 32 bits, + DOUBLE for 64
const DOUBLE: u32 = 0x2000000;
const FLOAT_LOAD: u32 = 0x7;
const FLOAT_STORE: u32 = 0x27;
const FADD: u32 = 0x7053;
const FSUB: u32 = 0x8007053;
const FMUL: u32 = 0x10007053;
const FDIV: u32 = 0x18007053;
const FSQRT: u32 = 0x58007053;
const FMADD: u32 = 0x7043;
const FROUND: u32 = 0x40400053;
const FLE: u32 = 0xa0000053;
const FLT: u32 = 0xa0001053;
const FEQ: u32 = 0xa0002053;
// Toward zero
const FLOAT_TO_INTEGER: u32 = 0xc0001053;
const INTEGER_TO_FLOAT: u32 = 0xd0007053;
const FLOAT_TO_FLOAT: u32 = 0x40007053;

// Atomics of 32 bits, + ATOMIC_64_BITS for 64
const ATOMIC_64_BITS: u32 = 0x1000;
const LR: u32 = 0x1600202f;
const SC: u32 = 0x1e00202f;

// The part of a number that LUI and AUIPC can give
const HIGH_20: u32 = 0xfffff000;

// Vectors of bytes, 8 registers at a time
const VSETVLI: u32 = 0x7057;
// Bytes in groups of 8 registers, the other places can have any value
const VECTOR_BYTES: i64 = 0xc3;
const VLE8: u32 = 0x2000007;
const VSE8: u32 = 0x2000027;
const VMV: u32 = 0x5e004057;
const VMSNE: u32 = 0x66000057;
const VFIRST: u32 = 0x4208a057;
const V0: u32 = 0;
const V8: u32 = 8;
const V16: u32 = 16;

static mut CODE: *mut u8 = 0 as *mut u8;
static mut CODE_SIZE: usize = 0;
const INSTRUCTION_SIZE: usize = 4;

// Where the registers and the number start in an instruction
const TO_REGISTER_BIT: u32 = 7;
const FIRST_REGISTER_BIT: u32 = 15;
const SECOND_REGISTER_BIT: u32 = 20;
const NUMBER_BIT: u32 = 20;

/// Writes a complete instruction at the end of the code.
unsafe fn put_instruction_bits(bits: u32) {
    let is_value_already_in_register = reuse_value_in_register(bits);
    if is_value_already_in_register {
        return;
    }
    *instruction_at(CODE_SIZE) = bits;
    CODE_SIZE += INSTRUCTION_SIZE;
    note_instruction(bits);
}

unsafe fn instruction_at(place: usize) -> *mut u32 {
    return CODE.add(place) as *mut u32;
}

/// Writes an instruction that computes with two registers.
///
/// With `ADD`, `A0`, `A1` and `A2`, it writes `add a0, a1, a2`: a0 = a1 + a2.
unsafe fn put_instruction_with_registers(
    instruction: u32,
    to_register: u32,
    first_register: u32,
    second_register: u32,
) {
    let instruction_bits = instruction
        | (to_register << TO_REGISTER_BIT)
        | (first_register << FIRST_REGISTER_BIT)
        | (second_register << SECOND_REGISTER_BIT);
    put_instruction_bits(instruction_bits);
}

/// Writes an instruction that computes with a register and a number, or reads memory.
///
/// - With `ADDI`, `A0`, `A1` and 100, it writes `addi a0, a1, 100`: a0 = a1 + 100.
/// - With `LD`, `A0`, `SP` and 16, it writes `ld a0, 16(sp)`: a0 = the 8 bytes at sp + 16.
///
/// The number must fit in the instruction: see `fits_in_instruction`.
unsafe fn put_instruction_with_number(
    instruction: u32,
    to_register: u32,
    first_register: u32,
    number: i64,
) {
    let instruction_bits = instruction
        | (to_register << TO_REGISTER_BIT)
        | (first_register << FIRST_REGISTER_BIT)
        | ((number as u32) << NUMBER_BIT);
    put_instruction_bits(instruction_bits);
}

/// Writes an instruction that puts a register in memory.
///
/// With `SD`, `A0`, `SP` and 16, it writes `sd a0, 16(sp)`: the 8 bytes at sp + 16 = a0.
unsafe fn put_store(instruction: u32, from_register: u32, address_register: u32, number: i64) {
    let bits = number as u32;
    let number_bits = move_bits(bits, 0, 5, 7) | move_bits(bits, 5, 7, 25);
    let register_bits =
        (address_register << FIRST_REGISTER_BIT) | (from_register << SECOND_REGISTER_BIT);
    let instruction_bits = instruction | register_bits | number_bits;
    put_instruction_bits(instruction_bits);
}

fn move_bits(number: u32, from_bit: u32, bits_count: u32, to_bit: u32) -> u32 {
    let mask = (1 << bits_count) - 1;
    return ((number >> from_bit) & mask) << to_bit;
}

// RISC-V wants the bits of a distance in this order: see the types B and J in its manual
fn branch_bits(distance: i64) -> u32 {
    let bits = distance as u32;
    return move_bits(bits, 11, 1, 7)
        | move_bits(bits, 1, 4, 8)
        | move_bits(bits, 5, 6, 25)
        | move_bits(bits, 12, 1, 31);
}

fn jump_bits(distance: i64) -> u32 {
    let bits = distance as u32;
    return move_bits(bits, 12, 8, 12)
        | move_bits(bits, 11, 1, 20)
        | move_bits(bits, 1, 10, 21)
        | move_bits(bits, 20, 1, 31);
}

const UNKNOWN_PLACE: usize = 0;

/// Writes a jump that depends on a comparison of two registers, and returns its place.
///
/// With `BEQ`, `A0` and `A1`, the program jumps to `target_place` if a0 = a1. Else it continues
/// with the next instruction. If the target is `UNKNOWN_PLACE`, call `finish_branch` later.
unsafe fn branch(
    instruction: u32,
    first_register: u32,
    second_register: u32,
    target_place: usize,
) -> usize {
    let branch_place = CODE_SIZE;
    let mut distance_bits = 0;
    if target_place != UNKNOWN_PLACE {
        let distance_to_jump = target_place as i64 - branch_place as i64;
        distance_bits = branch_bits(distance_to_jump);
    }
    let instruction_bits = instruction
        | (first_register << FIRST_REGISTER_BIT)
        | (second_register << SECOND_REGISTER_BIT)
        | distance_bits;
    put_instruction_bits(instruction_bits);
    return branch_place;
}

/// Makes an unfinished branch arrive here, at the end of the code.
unsafe fn finish_branch(branch_place: usize) {
    let distance_to_jump = CODE_SIZE as i64 - branch_place as i64;
    let unfinished_branch = instruction_at(branch_place);
    *unfinished_branch |= branch_bits(distance_to_jump);
    note_arrival();
}

/// Writes a jump that the program always takes, and returns its place.
///
/// If the target is `UNKNOWN_PLACE`, call `finish_jump` later:
///
/// ```text
/// let end = jump_to(UNKNOWN_PLACE);
/// // write the code to skip
/// finish_jump(end);
/// ```
unsafe fn jump_to(target_place: usize) -> usize {
    let jump_place = CODE_SIZE;
    let mut distance_bits = 0;
    if target_place != UNKNOWN_PLACE {
        let distance_to_jump = target_place as i64 - jump_place as i64;
        distance_bits = jump_bits(distance_to_jump);
    }
    let instruction_bits = JAL | distance_bits;
    put_instruction_bits(instruction_bits);
    return jump_place;
}

/// Makes an unfinished jump arrive here, at the end of the code.
unsafe fn finish_jump(jump_place: usize) {
    let distance_to_jump = CODE_SIZE as i64 - jump_place as i64;
    let unfinished_jump = instruction_at(jump_place);
    *unfinished_jump |= jump_bits(distance_to_jump);
    note_arrival();
}

unsafe fn put_return() {
    put_instruction_with_number(JALR, ZERO, RA, 0);
}

unsafe fn move_register(to_register: u32, from_register: u32) {
    put_instruction_with_number(ADDI, to_register, from_register, 0);
}

// Instructions such as addi and ld contain a number of 12 bits, with a sign: -2048 to 2047
const NUMBER_LIMIT: i64 = 2048;

fn fits_in_instruction(number: i64) -> bool {
    return -NUMBER_LIMIT <= number && number < NUMBER_LIMIT;
}

// The part of a large number that ADDI, LD or JALR can add. It has a sign: -2048 to 2047
fn low_12_bits(number: i64) -> i64 {
    return (number << 52) >> 52;
}

// The other part, for LUI and AUIPC. The two parts together give the number
fn high_20_bits(number: i64) -> u32 {
    let high_part = number - low_12_bits(number);
    return high_part as u32 & HIGH_20;
}

/// Writes the instructions that put a number in a register.
///
/// A number that does not fit in one instruction is made in two parts, or more if it has more than
/// 32 bits. For 5000, it is 4096 + 904:
///
/// ```text
/// lui a0, 1            a0 = 4096
/// addiw a0, a0, 904    a0 = 5000
/// ```
unsafe fn load_number(to_register: u32, number: i64) {
    let mut add_instruction = ADDI;
    if fits_in_instruction(number) {
        put_instruction_with_number(add_instruction, to_register, ZERO, number);
        return;
    }

    let low_part = low_12_bits(number);
    let high_part = number - low_part;
    let fits_in_32_bits = number == (number as i32 as i64);
    if fits_in_32_bits {
        let instruction_bits = LUI | (to_register << TO_REGISTER_BIT) | high_20_bits(number);
        put_instruction_bits(instruction_bits);
        // ADDIW stays on 32 bits, for the numbers near the largest one
        add_instruction = ADDIW;
    } else {
        load_number_ending_with_zeros(to_register, high_part);
    }
    if low_part != 0 {
        put_instruction_with_number(add_instruction, to_register, to_register, low_part);
    }
}

unsafe fn load_number_ending_with_zeros(to_register: u32, number: i64) {
    let mut shorter_number = number;
    let mut zeros_count: i64 = 0;
    while shorter_number & 1 == 0 {
        shorter_number = shorter_number >> 1;
        zeros_count += 1;
    }
    load_number(to_register, shorter_number);
    put_instruction_with_number(SLLI, to_register, to_register, zeros_count);
}
