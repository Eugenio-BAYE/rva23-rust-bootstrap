// Copyright (C) 2026 Eugenio BAYE

// Numbers of 128 bits for the interpreter, in two halves of 64 bits: high * 2^64 + low

const ALL_BITS: u64 = 0xffffffffffffffff;
const WIDE_ZERO: Wide = Wide { low: 0, high: 0 };
const WIDE_ONE: Wide = Wide { low: 1, high: 0 };

#[derive(Clone, Copy)]
struct Wide {
    low: u64,
    high: u64,
}

fn new_wide(low: u64, high: u64) -> Wide {
    return Wide { low, high };
}

fn is_wide_zero(number: &Wide) -> bool {
    return (number.low | number.high) == 0;
}

fn is_wide_negative(number: &Wide) -> bool {
    return (number.high as i64) < 0;
}

fn same_wide(left: &Wide, right: &Wide) -> bool {
    return left.low == right.low && left.high == right.high;
}

unsafe fn read_wide(place: *mut u8) -> Wide {
    return Wide {
        low: read_number(place, 8),
        high: read_number(place.add(8), 8),
    };
}

unsafe fn write_wide(place: *mut u8, number: &Wide) {
    write_number(place, number.low, 8);
    write_number(place.add(8), number.high, 8);
}

fn wide_add(left: &Wide, right: &Wide) -> Wide {
    let low = left.low + right.low;
    let carry = (low < left.low) as u64;
    return new_wide(low, left.high + right.high + carry);
}

fn wide_negate(number: &Wide) -> Wide {
    let borrow = (number.low != 0) as u64;
    return new_wide(0 - number.low, 0 - number.high - borrow);
}

fn wide_subtract(left: &Wide, right: &Wide) -> Wide {
    return wide_add(left, &wide_negate(right));
}

fn wide_less(left: &Wide, right: &Wide, is_signed: bool) -> bool {
    if left.high == right.high {
        return left.low < right.low;
    }
    if is_signed {
        return (left.high as i64) < right.high as i64;
    }
    return left.high < right.high;
}

// The product of the two high halves is too large for 128 bits
fn wide_multiply(left: &Wide, right: &Wide) -> Wide {
    let middle = (left.low * right.high) + (left.high * right.low);
    let high = high_product(left.low, right.low) + middle;
    return new_wide(left.low * right.low, high);
}

fn wide_left(number: &Wide, count: u64) -> Wide {
    if count == 0 {
        return *number;
    }
    if count >= 64 {
        return new_wide(0, number.low << (count - 64));
    }
    let from_low = number.low >> (64 - count);
    return new_wide(number.low << count, (number.high << count) | from_low);
}

fn wide_right(number: &Wide, count: u64, is_signed: bool) -> Wide {
    // The bits that come in at the top
    let mut top: u64 = 0;
    if is_signed && is_wide_negative(number) {
        top = ALL_BITS;
    }
    if count == 0 {
        return *number;
    }
    if count == 64 {
        return new_wide(number.high, top);
    }
    if count > 64 {
        let low = (number.high >> (count - 64)) | (top << (128 - count));
        return new_wide(low, top);
    }
    let low = (number.low >> count) | (number.high << (64 - count));
    let high = (number.high >> count) | (top << (64 - count));
    return new_wide(low, high);
}

fn wide_bit(number: &Wide, place: u64) -> u64 {
    return wide_right(number, place, false).low & 1;
}

// Divide without sign, one bit at a time, as on paper: take the next bit of the dividend, then
// subtract the divisor if it fits. What is left goes in rest
fn wide_divide(dividend: &Wide, divisor: &Wide, rest: &mut Wide) -> Wide {
    let mut quotient = WIDE_ZERO;
    let mut place: u64 = 128;
    *rest = WIDE_ZERO;
    while place > 0 {
        place -= 1;
        // The bit that goes out of rest: then rest is larger than any divisor
        let is_large = is_wide_negative(rest);
        *rest = wide_left(rest, 1);
        rest.low |= wide_bit(dividend, place);
        quotient = wide_left(&quotient, 1);
        let can_subtract = is_large || !wide_less(rest, divisor, false);
        if can_subtract {
            *rest = wide_subtract(rest, divisor);
            quotient.low |= 1;
        }
    }
    return quotient;
}

// The number without its sign
fn wide_absolute(number: &Wide, is_signed: bool) -> Wide {
    if is_signed && is_wide_negative(number) {
        return wide_negate(number);
    }
    return *number;
}

fn wide_multiply_overflow(left: &Wide, right: &Wide, is_signed: bool) -> bool {
    let first = wide_absolute(left, is_signed);
    let second = wide_absolute(right, is_signed);
    let has_two_high_halves = first.high != 0 && second.high != 0;
    if has_two_high_halves {
        return true;
    }
    let is_middle_too_large =
        high_product(first.high, second.low) != 0 || high_product(first.low, second.high) != 0;
    if is_middle_too_large {
        return true;
    }
    let middle = (first.high * second.low) + (first.low * second.high);
    let product = wide_multiply(&first, &second);
    if product.high < middle {
        return true;
    }
    let is_sign_bit_free = !is_signed || !is_wide_negative(&product);
    if is_sign_bit_free {
        return false;
    }
    // Only the smallest number, -2^127, uses the bit of the sign
    let is_result_negative = is_wide_negative(left) != is_wide_negative(right);
    let is_smallest = same_wide(&product, &wide_left(&WIDE_ONE, 127));
    return !(is_result_negative && is_smallest);
}

fn wide_overflow(op: Op, left: &Wide, right: &Wide, is_signed: bool) -> bool {
    if op == Op::MulOverflow {
        return wide_multiply_overflow(left, right, is_signed);
    }
    if op == Op::AddOverflow {
        let sum = wide_add(left, right);
        let is_sum_less = wide_less(&sum, left, is_signed);
        if is_signed {
            // Only a negative number can make the sum less
            return is_sum_less != is_wide_negative(right);
        }
        return is_sum_less;
    }
    if !is_signed {
        return wide_less(left, right, false);
    }
    let difference = wide_subtract(left, right);
    return wide_less(left, &difference, true) != is_wide_negative(right);
}

// Divide the numbers without their signs, then give the sign to the result
unsafe fn wide_divide_with(op: Op, left: &Wide, right: &Wide, is_signed: bool) -> Wide {
    if is_wide_zero(right) {
        stop_with_message(b"division by 0");
    }
    let dividend = wide_absolute(left, is_signed);
    let divisor = wide_absolute(right, is_signed);
    let mut rest = WIDE_ZERO;
    let quotient = wide_divide(&dividend, &divisor, &mut rest);
    let is_left_negative = is_signed && is_wide_negative(left);
    let is_right_negative = is_signed && is_wide_negative(right);
    if op == Op::Rem {
        // -7 % 2 is -1: the rest has the sign of the dividend
        if is_left_negative {
            return wide_negate(&rest);
        }
        return rest;
    }
    if is_left_negative != is_right_negative {
        return wide_negate(&quotient);
    }
    return quotient;
}

fn wide_leading_zeros(number: &Wide) -> u64 {
    if number.high != 0 {
        return leading_zeros(number.high, 64);
    }
    return 64 + leading_zeros(number.low, 64);
}

fn wide_reverse_bits(number: &Wide) -> Wide {
    return new_wide(reverse_bits(number.high, 64), reverse_bits(number.low, 64));
}

// One instruction with one number, for the interpreter. A count of bits is a u32
unsafe fn wide_unary_step(op: Op, number: &Wide, target: *mut u8) {
    let result = match op {
        Op::CountOnes => {
            let count = count_ones(number.low) + count_ones(number.high);
            write_number(target, count, 4);
            return;
        }
        Op::LeadingZeros => {
            write_number(target, wide_leading_zeros(number), 4);
            return;
        }
        Op::TrailingZeros => {
            let reversed = wide_reverse_bits(number);
            write_number(target, wide_leading_zeros(&reversed), 4);
            return;
        }
        Op::Not => new_wide(!number.low, !number.high),
        Op::Negate => wide_negate(number),
        Op::SwapBytes => new_wide(swap_bytes(number.high, 8), swap_bytes(number.low, 8)),
        _ => wide_reverse_bits(number),
    };
    write_wide(target, &result);
}

// One instruction with two numbers whose result is true or false
unsafe fn wide_test(op: Op, left: &Wide, right: &Wide, is_signed: bool) -> bool {
    return match op {
        Op::Equal => same_wide(left, right),
        Op::NotEqual => !same_wide(left, right),
        Op::Less => wide_less(left, right, is_signed),
        Op::LessEqual => !wide_less(right, left, is_signed),
        _ => wide_overflow(op, left, right, is_signed),
    };
}

// One instruction on 128 bits, for the interpreter
unsafe fn wide_step(instruction: &Code, frame: *mut u8) {
    let op = instruction.op;
    let target = frame.add(instruction.target as usize);
    let left = read_wide(frame.add(instruction.source as usize));
    let has_one_number = op as u32 >= Op::Not as u32;
    if has_one_number {
        wide_unary_step(op, &left, target);
        return;
    }
    let right = read_wide(frame.add(instruction.other as usize));
    let is_signed = instruction.flag & WITH_SIGN != 0;
    // A shift by 128 or more uses only the low bits of the count
    let shift = right.low & 127;
    let result = match op {
        Op::Add => wide_add(&left, &right),
        Op::Sub => wide_subtract(&left, &right),
        Op::Mul => wide_multiply(&left, &right),
        Op::Div | Op::Rem => wide_divide_with(op, &left, &right, is_signed),
        Op::And => new_wide(left.low & right.low, left.high & right.high),
        Op::Or => new_wide(left.low | right.low, left.high | right.high),
        Op::Xor => new_wide(left.low ^ right.low, left.high ^ right.high),
        Op::ShiftLeft => wide_left(&left, shift),
        Op::ShiftRight => wide_right(&left, shift, is_signed),
        _ => {
            *target = wide_test(op, &left, &right, is_signed) as u8;
            return;
        }
    };
    write_wide(target, &result);
}
