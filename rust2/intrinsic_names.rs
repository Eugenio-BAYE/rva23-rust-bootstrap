// Copyright (C) 2026 Eugenio BAYE

// The instruction for each intrinsic of core that is only one operation

// Operation of unchecked_add, wrapping_add, exact_div, NO_OPERATION if there is none
const NO_OPERATION: Op = Op::Return;
const NO_ROUNDING: u32 = 5;

// Intrinsics that are one instruction of the intermediate code
unsafe fn operation_of(name: &[u8]) -> Op {
    let mut i: usize = 0;
    while name[i] != b'_' {
        i += 1;
        if i == name.len() {
            return NO_OPERATION;
        }
    }
    let first = &name[..i];
    let is_unknown = !same_text(first, b"unchecked")
        && !same_text(first, b"wrapping")
        && !same_text(first, b"exact");
    if is_unknown {
        return NO_OPERATION;
    }
    let last = &name[i + 1..];
    if same_text(last, b"add") {
        return Op::Add;
    }
    if same_text(last, b"sub") {
        return Op::Sub;
    }
    if same_text(last, b"mul") {
        return Op::Mul;
    }
    if same_text(last, b"div") {
        return Op::Div;
    }
    if same_text(last, b"rem") {
        return Op::Rem;
    }
    if same_text(last, b"shl") {
        return Op::ShiftLeft;
    }
    if same_text(last, b"shr") {
        return Op::ShiftRight;
    }
    return NO_OPERATION;
}

unsafe fn rounding_of(name: &[u8]) -> u32 {
    if starts_with(name, b"floorf") {
        return TO_FLOOR;
    }
    if starts_with(name, b"ceilf") {
        return TO_CEILING;
    }
    if starts_with(name, b"truncf") {
        return TO_ZERO;
    }
    if starts_with(name, b"round_ties_even_f") {
        return TO_EVEN;
    }
    if starts_with(name, b"roundf") {
        return TO_NEAREST;
    }
    return NO_ROUNDING;
}

// Operation of fadd_fast, fsub_algebraic, NO_OPERATION if there is none
unsafe fn float_operation_of(name: &[u8]) -> Op {
    if starts_with(name, b"fadd_") {
        return Op::Add;
    }
    if starts_with(name, b"fsub_") {
        return Op::Sub;
    }
    if starts_with(name, b"fmul_") {
        return Op::Mul;
    }
    if starts_with(name, b"fdiv_") {
        return Op::Div;
    }
    if starts_with(name, b"frem_") {
        return Op::Rem;
    }
    return NO_OPERATION;
}

unsafe fn unary_of(name: &[u8]) -> Op {
    if same_text(name, b"ctpop") {
        return Op::CountOnes;
    }
    if starts_with(name, b"ctlz") {
        return Op::LeadingZeros;
    }
    if starts_with(name, b"cttz") {
        return Op::TrailingZeros;
    }
    if same_text(name, b"bswap") {
        return Op::SwapBytes;
    }
    if same_text(name, b"bitreverse") {
        return Op::ReverseBits;
    }
    return NO_OPERATION;
}

unsafe fn atomic_of(name: &[u8]) -> u8 {
    if same_text(name, b"xchg") {
        return SWAP;
    }
    if same_text(name, b"xadd") {
        return FETCH_ADD;
    }
    if same_text(name, b"and") {
        return FETCH_AND;
    }
    if same_text(name, b"or") {
        return FETCH_OR;
    }
    if same_text(name, b"xor") {
        return FETCH_XOR;
    }
    if same_text(name, b"max") {
        return FETCH_MAX;
    }
    if same_text(name, b"min") {
        return FETCH_MIN;
    }
    if same_text(name, b"umax") {
        return FETCH_UMAX;
    }
    if same_text(name, b"umin") {
        return FETCH_UMIN;
    }
    return FETCH_NAND;
}
