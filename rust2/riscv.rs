// Copyright (C) 2026 Eugenio BAYE

// Instructions of RVA23, and functions that write them

// Registers
const ZERO: u32 = 0;
const RA: u32 = 1;
const SP: u32 = 2;
const TP: u32 = 4;
// Address of a place that is far in the frame
const T5: u32 = 30;
const T6: u32 = 31;
const S0: u32 = 8;
const A0: u32 = 10;
const A1: u32 = 11;
const A2: u32 = 12;
const A3: u32 = 13;
const A4: u32 = 14;
const A5: u32 = 15;
const A6: u32 = 16;
const A7: u32 = 17;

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
// On 32 bits, with a sign
const ADDW: u32 = 0x3b;
const SUBW: u32 = 0x4000003b;
const MULW: u32 = 0x200003b;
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

// Floats: S for 32 bits, + DOUBLE for 64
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

// Atomics: with .d if + 0x1000
const LR: u32 = 0x1600202f;
const SC: u32 = 0x1e00202f;

// Vectors of bytes, 8 registers at a time
// The part of a number that LUI and AUIPC can give
const HIGH_20: u32 = 0xfffff000;

const VSETVLI: u32 = 0x7057;
// Bytes in groups of 8 registers, the other places can have any value
const VECTOR_BYTES: i64 = 0xc3;
const VLE8: u32 = 0x2000007;
const VSE8: u32 = 0x2000027;
const VMV: u32 = 0x5e004057;
const VMSNE: u32 = 0x66000057;
const VFIRST: u32 = 0x4208a057;

static mut TEXT: *mut u8 = 0 as *mut u8;
static mut TEXT_SIZE: usize = 0;

unsafe fn put_instruction(bits: u32) {
    if replace_load(bits) {
        return;
    }
    *(TEXT.add(TEXT_SIZE) as *mut u32) = bits;
    TEXT_SIZE += 4;
    note_instruction(bits);
}

unsafe fn text_word(text_place: usize) -> *mut u32 {
    return TEXT.add(text_place) as *mut u32;
}

unsafe fn put_register_instruction(code: u32, to_register: u32, left: u32, second: u32) {
    put_instruction(code | to_register << 7 | left << 15 | second << 20);
}

// n has 12 bits with a sign
unsafe fn put_number_instruction(code: u32, to_register: u32, left: u32, number: i64) {
    put_instruction(code | to_register << 7 | left << 15 | (number as u32) << 20);
}

unsafe fn put_s(code: u32, from_register: u32, base: u32, number: i64) {
    let bits = number as u32;
    put_instruction(code | (bits & 31) << 7 | base << 15 | from_register << 20 | (bits >> 5) << 25);
}

fn branch_bits(number: i64) -> u32 {
    let bits = number as u32;
    return (bits >> 11 & 1) << 7
        | (bits >> 1 & 15) << 8
        | (bits >> 5 & 63) << 25
        | (bits >> 12 & 1) << 31;
}

fn jump_bits(number: i64) -> u32 {
    let bits = number as u32;
    return (bits >> 12 & 255) << 12
        | (bits >> 11 & 1) << 20
        | (bits >> 1 & 0x3ff) << 21
        | (bits >> 20 & 1) << 31;
}

// Branch to another place of the text. 0 if it is not known: see end_branch
unsafe fn branch(code: u32, left: u32, right: u32, to: usize) -> usize {
    let text_place = TEXT_SIZE;
    put_instruction(
        code | left << 15
            | right << 20
            | if to == 0 {
                0
            } else {
                branch_bits(to as i64 - text_place as i64)
            },
    );
    return text_place;
}

unsafe fn end_branch(text_place: usize) {
    *text_word(text_place) |= branch_bits(TEXT_SIZE as i64 - text_place as i64);
    note_arrival();
}

unsafe fn jump_to(to: usize) -> usize {
    let text_place = TEXT_SIZE;
    put_instruction(
        JAL | if to == 0 {
            0
        } else {
            jump_bits(to as i64 - text_place as i64)
        },
    );
    return text_place;
}

unsafe fn end_jump(text_place: usize) {
    *text_word(text_place) |= jump_bits(TEXT_SIZE as i64 - text_place as i64);
    note_arrival();
}

unsafe fn move_register(to_register: u32, from_register: u32) {
    put_number_instruction(ADDI, to_register, from_register, 0);
}

fn is_near(number: i64) -> bool {
    return number >= -2048 && number < 2048;
}

unsafe fn load_number(to_register: u32, number: u64) {
    let signed = number as i64;
    if is_near(signed) {
        put_number_instruction(ADDI, to_register, ZERO, signed);
        return;
    }
    let low = (signed << 52) >> 52;
    if signed == signed as i32 as i64 {
        put_instruction(LUI | to_register << 7 | (signed - low) as u32 & HIGH_20);
        // On 32 bits, for the numbers near the largest one
        if low != 0 {
            put_number_instruction(ADDIW, to_register, to_register, low);
        }
        return;
    }
    let mut high = (signed - low) >> 12;
    let mut shift: i64 = 12;
    while high & 1 == 0 {
        high = high >> 1;
        shift += 1;
    }
    load_number(to_register, high as u64);
    put_number_instruction(SLLI, to_register, to_register, shift);
    if low != 0 {
        put_number_instruction(ADDI, to_register, to_register, low);
    }
}
