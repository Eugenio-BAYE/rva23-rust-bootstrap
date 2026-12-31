// Copyright (C) 2026 Eugenio BAYE

// Operations on floats for the interpreter, only with integers: rust1 has no floats
//
// A float is changed to a Real, a number of 128 bits and a power of 2: 0.75 is 3 * 2^-2. The
// operation is done on Reals, and the result is rounded once, when it is written as a float

const LARGEST_SHIFT: u64 = 127;
// The last bit of the last byte of a float
const SIGN_IN_BYTE: u8 = 0x80;

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Zero,
    Finite,
    Infinite,
    NotNumber,
}

// number * 2^exponent
#[derive(Clone, Copy)]
struct Real {
    class: Class,
    is_negative: bool,
    number: Wide,
    exponent: i64,
}

// Bits of the number, with the first one that is not written
fn precision_of(size: u64) -> u64 {
    return match size {
        2 => 11,
        4 => 24,
        8 => 53,
        _ => 113,
    };
}

// Exponent of the lowest bit of the smallest numbers
fn lowest_exponent(size: u64) -> i64 {
    return match size {
        2 => -24,
        4 => -149,
        8 => -1074,
        _ => -16494,
    };
}

// The exponent as it is written, for infinity and NaN
fn last_exponent(size: u64) -> u64 {
    return match size {
        2 => 31,
        4 => 255,
        8 => 2047,
        _ => 32767,
    };
}

// How many bits the number needs: 3 for 5
fn wide_bits(number: &Wide) -> u64 {
    return 128 - wide_leading_zeros(number);
}

fn new_finite(is_negative: bool, number: Wide, exponent: i64) -> Real {
    let class = if is_wide_zero(&number) {
        Class::Zero
    } else {
        Class::Finite
    };
    return Real {
        class,
        is_negative,
        number,
        exponent,
    };
}

fn special(class: Class, is_negative: bool) -> Real {
    return Real {
        class,
        is_negative,
        number: WIDE_ZERO,
        exponent: 0,
    };
}

fn opposite(real: &Real) -> Real {
    let mut result = *real;
    result.is_negative = !real.is_negative;
    return result;
}

/// Reads the bits of a float: the sign, the exponent, then the fraction.
///
/// The f32 `0.75` is 0x3f400000: sign 0, exponent 126, fraction 0x400000. The number has one more
/// bit before the fraction, so it is 0xc00000 * 2^-24.
fn real_from(bits: &Wide, size: u64) -> Real {
    let fraction_size = precision_of(size) - 1;
    let is_negative = wide_bit(bits, size * 8 - 1) != 0;
    let written_exponent = wide_right(bits, fraction_size, false).low & last_exponent(size);
    let bits_before = 128 - fraction_size;
    let fraction = wide_right(&wide_left(bits, bits_before), bits_before, false);
    if written_exponent == last_exponent(size) {
        if is_wide_zero(&fraction) {
            return special(Class::Infinite, is_negative);
        }
        return special(Class::NotNumber, is_negative);
    }
    if written_exponent == 0 {
        return new_finite(is_negative, fraction, lowest_exponent(size));
    }
    let number = wide_add(&fraction, &wide_left(&WIDE_ONE, fraction_size));
    let exponent = lowest_exponent(size) + written_exponent as i64 - 1;
    return new_finite(is_negative, number, exponent);
}

unsafe fn read_integer(place: *mut u8, size: u64) -> Wide {
    if size == 16 {
        return read_wide(place);
    }
    return new_wide(read_number(place, size), 0);
}

unsafe fn write_integer(place: *mut u8, number: &Wide, size: u64) {
    if size == 16 {
        write_wide(place, number);
    } else {
        write_number(place, number.low, size);
    }
}

unsafe fn read_real(place: *mut u8, size: u64) -> Real {
    return real_from(&read_integer(place, size), size);
}

unsafe fn write_real(place: *mut u8, real: &Real, size: u64) {
    write_integer(place, &real_bits(real, size), size);
}

// number / 2^count, to the nearest number. In the middle, to the even one: 2.5 gives 2, and 3.5
// gives 4
fn round_right(number: &Wide, count: u64) -> Wide {
    if count == 0 {
        return *number;
    }
    if count > wide_bits(number) {
        return WIDE_ZERO;
    }
    // One bit more than the result, to know if the rest is a half or more
    let doubled = wide_right(number, count - 1, false);
    let result = wide_right(&doubled, 1, false);
    let has_half = doubled.low & 1 != 0;
    let has_more = !same_wide(&wide_left(&doubled, count - 1), number);
    let is_odd = result.low & 1 != 0;
    let goes_up = has_half && (has_more || is_odd);
    return wide_add(&result, &new_wide(goes_up as u64, 0));
}

// The bits of a float
fn real_bits(real: &Real, size: u64) -> Wide {
    let fraction_size = precision_of(size) - 1;
    let sign = wide_left(&new_wide(real.is_negative as u64, 0), size * 8 - 1);
    let infinite = wide_left(&new_wide(last_exponent(size), 0), fraction_size);
    if real.class == Class::Zero {
        return sign;
    }
    if real.class == Class::NotNumber {
        return wide_add(&infinite, &wide_left(&WIDE_ONE, fraction_size - 1));
    }
    if real.class == Class::Infinite {
        return wide_add(&sign, &infinite);
    }
    let lowest = lowest_exponent(size);
    let extra_bits = wide_bits(&real.number) as i64 - precision_of(size) as i64;
    let mut exponent = real.exponent + extra_bits;
    if exponent < lowest {
        exponent = lowest;
    }
    let move_right = exponent - real.exponent;
    let number = if move_right >= 0 {
        round_right(&real.number, move_right as u64)
    } else {
        wide_left(&real.number, -move_right as u64)
    };
    let written_exponent = (exponent - lowest) as u64;
    if written_exponent >= last_exponent(size) {
        return wide_add(&sign, &infinite);
    }
    // The first bit of the number is not in the fraction: it adds 1 to the exponent. If the
    // rounding makes one more bit, this adds 1 too
    let exponent_bits = wide_left(&new_wide(written_exponent, 0), fraction_size);
    let bits = wide_add(&exponent_bits, &number);
    if wide_less(&bits, &infinite, false) {
        return wide_add(&sign, &bits);
    }
    return wide_add(&sign, &infinite);
}

// The same value, with the first bit of the number at the place 125. The 2 bits before it are for
// the sign and for one more bit in a sum, and the bits after it for the rounding
fn with_free_bits(real: &Real) -> Real {
    let shift = 126 - wide_bits(&real.number);
    let mut result = *real;
    result.number = wide_left(&real.number, shift);
    result.exponent = real.exponent - shift as i64;
    return result;
}

// If a bit that is 1 goes out, the last bit of the result is 1, so that the rounding knows it
fn shift_right(number: &Wide, distance: u64) -> Wide {
    if distance > LARGEST_SHIFT {
        let is_lost = !is_wide_zero(number);
        return new_wide(is_lost as u64, 0);
    }
    let mut shifted = wide_right(number, distance, false);
    let is_lost = !same_wide(&wide_left(&shifted, distance), number);
    if is_lost {
        shifted.low |= 1;
    }
    return shifted;
}

fn is_one_of(class: Class, left: &Real, right: &Real) -> bool {
    return left.class == class || right.class == class;
}

// The numbers have 113 bits at most
fn real_add(left: &Real, right: &Real) -> Real {
    if is_one_of(Class::NotNumber, left, right) {
        return special(Class::NotNumber, false);
    }
    let are_both_infinite = left.class == Class::Infinite && right.class == Class::Infinite;
    let is_infinite_minus_infinite = are_both_infinite && left.is_negative != right.is_negative;
    if is_infinite_minus_infinite {
        return special(Class::NotNumber, false);
    }
    let are_both_zero = left.class == Class::Zero && right.class == Class::Zero;
    if are_both_zero {
        return special(Class::Zero, left.is_negative && right.is_negative);
    }
    let is_sum_left = left.class == Class::Infinite || right.class == Class::Zero;
    if is_sum_left {
        return *left;
    }
    let is_sum_right = right.class == Class::Infinite || left.class == Class::Zero;
    if is_sum_right {
        return *right;
    }
    return add_finite(left, right);
}

fn add_finite(left: &Real, right: &Real) -> Real {
    let mut large = with_free_bits(left);
    let mut small = with_free_bits(right);
    if large.exponent < small.exponent {
        large = with_free_bits(right);
        small = with_free_bits(left);
    }
    // Both numbers with the same exponent
    let distance = (large.exponent - small.exponent) as u64;
    let small_number = shift_right(&small.number, distance);
    if left.is_negative == right.is_negative {
        let sum = wide_add(&large.number, &small_number);
        return new_finite(left.is_negative, sum, large.exponent);
    }
    let difference = wide_subtract(&large.number, &small_number);
    if is_wide_zero(&difference) {
        return special(Class::Zero, false);
    }
    if is_wide_negative(&difference) {
        return new_finite(small.is_negative, wide_negate(&difference), large.exponent);
    }
    return new_finite(large.is_negative, difference, large.exponent);
}

// The numbers have 64 bits at most
fn real_multiply(left: &Real, right: &Real) -> Real {
    let is_negative = left.is_negative != right.is_negative;
    let has_zero = is_one_of(Class::Zero, left, right);
    let has_infinite = is_one_of(Class::Infinite, left, right);
    if is_one_of(Class::NotNumber, left, right) {
        return special(Class::NotNumber, false);
    }
    if has_zero && has_infinite {
        return special(Class::NotNumber, is_negative);
    }
    if has_infinite {
        return special(Class::Infinite, is_negative);
    }
    if has_zero {
        return special(Class::Zero, is_negative);
    }
    let product = wide_multiply(&left.number, &right.number);
    return new_finite(is_negative, product, left.exponent + right.exponent);
}

fn real_divide(left: &Real, right: &Real) -> Real {
    let is_negative = left.is_negative != right.is_negative;
    // 0 / 0, or infinite / infinite
    let has_no_result = left.class == right.class && left.class != Class::Finite;
    if has_no_result || is_one_of(Class::NotNumber, left, right) {
        return special(Class::NotNumber, false);
    }
    let is_result_infinite = left.class == Class::Infinite || right.class == Class::Zero;
    if is_result_infinite {
        return special(Class::Infinite, is_negative);
    }
    let is_result_zero = left.class == Class::Zero || right.class == Class::Infinite;
    if is_result_zero {
        return special(Class::Zero, is_negative);
    }
    let dividend = with_free_bits(left);
    let mut rest = WIDE_ZERO;
    let mut quotient = wide_divide(&dividend.number, &right.number, &mut rest);
    if !is_wide_zero(&rest) {
        // So that the rounding knows that something is left
        quotient.low |= 1;
    }
    return new_finite(is_negative, quotient, dividend.exponent - right.exponent);
}

// The rest of a division, with the sign of the dividend: -7.5 % 2.0 is -1.5. The numbers have 64
// bits at most
fn real_rest(dividend: &Real, divisor: &Real) -> Real {
    let has_no_result = is_one_of(Class::NotNumber, dividend, divisor)
        || dividend.class == Class::Infinite
        || divisor.class == Class::Zero;
    if has_no_result {
        return special(Class::NotNumber, false);
    }
    let is_dividend_smaller = dividend.class == Class::Zero
        || divisor.class == Class::Infinite
        || dividend.exponent < divisor.exponent;
    if is_dividend_smaller {
        return *dividend;
    }
    // The dividend is number * 2^shift, with the exponent of the divisor. The rest is computed
    // after each multiplication by 2, because the whole number can be too large
    let mut shift = dividend.exponent - divisor.exponent;
    let mut rest = dividend.number.low % divisor.number.low;
    while shift > 0 && rest != 0 {
        rest = (rest << 1) % divisor.number.low;
        shift -= 1;
    }
    return new_finite(dividend.is_negative, new_wide(rest, 0), divisor.exponent);
}

fn square_of(number: u64) -> Wide {
    return new_wide(number * number, high_product(number, number));
}

fn real_root(real: &Real) -> Real {
    if real.class == Class::Zero {
        return *real;
    }
    let has_no_root = real.class == Class::NotNumber || real.is_negative;
    if has_no_root {
        return special(Class::NotNumber, false);
    }
    if real.class == Class::Infinite {
        return *real;
    }
    // The root of 2^exponent is 2^(exponent / 2), so the exponent must be even
    let mut value = with_free_bits(real);
    if value.exponent & 1 != 0 {
        value.number = wide_left(&value.number, 1);
        value.exponent -= 1;
    }
    // One bit of the root at a time, from the highest one
    let mut root: u64 = 0;
    let mut bit: u64 = 1 << 63;
    while bit != 0 {
        let is_too_large = wide_less(&value.number, &square_of(root | bit), false);
        if !is_too_large {
            root |= bit;
        }
        bit = bit >> 1;
    }
    // Two more bits, so that the rounding knows if the root is exact
    let mut number = wide_left(&new_wide(root, 0), 2);
    if !same_wide(&square_of(root), &value.number) {
        number.low |= 1;
    }
    return new_finite(false, number, value.exponent / 2 - 2);
}

const TO_FLOOR: u32 = 0;
const TO_CEILING: u32 = 1;
const TO_ZERO: u32 = 2;
const TO_EVEN: u32 = 3;
const TO_NEAREST: u32 = 4;

// To a number without decimals
fn real_round(real: &Real, rounding: u32) -> Real {
    let is_already_round = real.class != Class::Finite || real.exponent >= 0;
    if is_already_round {
        return *real;
    }
    let decimals = -real.exponent as u64;
    if rounding == TO_EVEN {
        let rounded = round_right(&real.number, decimals);
        return new_finite(real.is_negative, rounded, 0);
    }
    let mut whole = WIDE_ZERO;
    let mut has_rest = true;
    let mut has_half = false;
    if decimals <= LARGEST_SHIFT {
        whole = wide_right(&real.number, decimals, false);
        has_rest = !same_wide(&wide_left(&whole, decimals), &real.number);
        has_half = wide_bit(&real.number, decimals - 1) != 0;
    }
    let goes_up = match rounding {
        TO_FLOOR => real.is_negative && has_rest,
        TO_CEILING => !real.is_negative && has_rest,
        TO_NEAREST => has_half,
        _ => false,
    };
    let rounded = wide_add(&whole, &new_wide(goes_up as u64, 0));
    return new_finite(real.is_negative, rounded, 0);
}

const NO_ORDER: i32 = 2;

// -1 if left is less, 0 if they are equal, 1 if left is more, NO_ORDER with NaN
fn real_order(left: &Real, right: &Real) -> i32 {
    if is_one_of(Class::NotNumber, left, right) {
        return NO_ORDER;
    }
    let are_same_infinite = left.class == Class::Infinite
        && right.class == Class::Infinite
        && left.is_negative == right.is_negative;
    if are_same_infinite {
        return 0;
    }
    let difference = real_add(left, &opposite(right));
    if difference.class == Class::Zero {
        return 0;
    }
    if difference.is_negative {
        return -1;
    }
    return 1;
}

// To an integer without decimals: the nearest one that fits, 0 for NaN
fn real_integer(real: &Real, size: u64, is_signed: bool) -> Wide {
    let whole = real_round(real, TO_ZERO);
    let gives_zero = whole.class == Class::NotNumber
        || whole.class == Class::Zero
        || whole.is_negative && !is_signed;
    if gives_zero {
        return WIDE_ZERO;
    }
    let bits_count = size * 8 - is_signed as u64;
    let is_too_large = whole.class == Class::Infinite
        || whole.exponent + wide_bits(&whole.number) as i64 > bits_count as i64;
    if is_too_large {
        let largest = wide_right(&new_wide(ALL_BITS, ALL_BITS), 128 - bits_count, false);
        if whole.is_negative {
            // The smallest number: -128 if the largest one is 127
            return new_wide(!largest.low, !largest.high);
        }
        return largest;
    }
    let number = wide_left(&whole.number, whole.exponent as u64);
    if whole.is_negative {
        return wide_negate(&number);
    }
    return number;
}

unsafe fn real_from_integer(place: *mut u8, size: u64, is_signed: bool) -> Real {
    let mut number = read_integer(place, size);
    let needs_sign = is_signed && size < 16;
    if needs_sign {
        let low = with_sign(number.low, size);
        number = wide_right(&new_wide(0, low), 64, true);
    }
    let is_negative = is_signed && is_wide_negative(&number);
    return new_finite(is_negative, wide_absolute(&number, is_signed), 0);
}

// Between two floats, or between a float and an integer. With WITH_FLOAT the source is a
// float, with TO_FLOAT the result is one
unsafe fn float_convert(instruction: &Code, target: *mut u8, source: *mut u8) {
    let source_size = instruction.size as u64;
    let result_size = (instruction.other & RESULT_SIZE) as u64;
    let is_from_float = instruction.flag & WITH_FLOAT != 0;
    if !is_from_float {
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let real = real_from_integer(source, source_size, is_signed);
        write_real(target, &real, result_size);
        return;
    }
    let real = read_real(source, source_size);
    let is_to_float = instruction.other & TO_FLOAT != 0;
    if is_to_float {
        write_real(target, &real, result_size);
        return;
    }
    let is_signed = instruction.other & TO_SIGNED != 0;
    let integer = real_integer(&real, result_size, is_signed);
    write_integer(target, &integer, result_size);
}

fn needs_product(op: Op) -> bool {
    return match op {
        Op::Mul | Op::Div | Op::Rem | Op::Root | Op::MulAdd => true,
        _ => false,
    };
}

// One instruction on floats, for the interpreter
unsafe fn float_step(instruction: &Code, frame: *mut u8) {
    let op = instruction.op;
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    // The product of two numbers of 113 bits is too large for a Wide
    let is_missing = size == 16 && needs_product(op);
    if is_missing {
        stop_with_message(b"this operation of f128 is not done");
    }
    if op == Op::Negate {
        // Only the sign changes, even for NaN
        copy_bytes(target, source, size);
        *target.add(size as usize - 1) ^= SIGN_IN_BYTE;
        return;
    }
    let left = read_real(source, size);
    if op == Op::Root {
        write_real(target, &real_root(&left), size);
        return;
    }
    if op == Op::Round {
        write_real(target, &real_round(&left, instruction.other), size);
        return;
    }
    if op == Op::MulAdd {
        // The three numbers are side by side
        let second = read_real(source.add(size as usize), size);
        let third = read_real(source.add(size as usize * 2), size);
        let product = real_multiply(&left, &second);
        write_real(target, &real_add(&product, &third), size);
        return;
    }
    let right = read_real(frame.add(instruction.other as usize), size);
    if is_test(op) {
        *target = float_test(op, &left, &right) as u8;
        return;
    }
    let result = match op {
        Op::Add => real_add(&left, &right),
        Op::Sub => real_add(&left, &opposite(&right)),
        Op::Mul => real_multiply(&left, &right),
        Op::Div => real_divide(&left, &right),
        _ => real_rest(&left, &right),
    };
    write_real(target, &result, size);
}

fn float_test(op: Op, left: &Real, right: &Real) -> bool {
    let order = real_order(left, right);
    return match op {
        Op::Equal => order == 0,
        Op::NotEqual => order != 0,
        Op::Less => order == -1,
        _ => order == -1 || order == 0,
    };
}
