// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Floats, only with integers: rust1 has no floats

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Zero,
    Finite,
    Infinite,
    NotNumber,
}

// number * 2^exponent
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
        2 => 0 - 24,
        4 => 0 - 149,
        8 => 0 - 1074,
        _ => 0 - 16494,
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

fn wide_bits(left: &Wide) -> u64 {
    return if left.high != 0 {
        128 - leading_zeros(left.high, 64)
    } else {
        64 - leading_zeros(left.low, 64)
    };
}

fn new_real(class: Class, is_negative: bool, number: Wide, exponent: i64) -> Real {
    let is_zero = class == Class::Finite && number.low | number.high == 0;
    return Real {
        class: if is_zero { Class::Zero } else { class },
        is_negative,
        number,
        exponent,
    };
}

fn special(class: Class, is_negative: bool) -> Real {
    return Real {
        class,
        is_negative,
        number: Wide { low: 0, high: 0 },
        exponent: 0,
    };
}

fn real_from(wide: &Wide, size: u64) -> Real {
    let places = precision_of(size) - 1;
    let is_negative = wide_right(wide, size * 8 - 1, false).low & 1 != 0;
    let written = wide_right(wide, places, false).low & last_exponent(size);
    let mut number = wide_right(&wide_left(wide, 128 - places), 128 - places, false);
    if written == last_exponent(size) {
        return special(
            if number.low | number.high == 0 {
                Class::Infinite
            } else {
                Class::NotNumber
            },
            is_negative,
        );
    }
    if written == 0 {
        return new_real(Class::Finite, is_negative, number, lowest_exponent(size));
    }
    number = wide_add(&number, &wide_left(&Wide { low: 1, high: 0 }, places));
    return new_real(
        Class::Finite,
        is_negative,
        number,
        lowest_exponent(size) + written as i64 - 1,
    );
}

unsafe fn read_real(place: *mut u8, size: u64) -> Real {
    if size == 16 {
        return real_from(&read_wide(place), size);
    }
    return real_from(
        &Wide {
            low: read_number(place, size),
            high: 0,
        },
        size,
    );
}

// number / 2^n, to the nearest one, and to the even one in the middle
fn round_right(number: &Wide, value: u64) -> Wide {
    if value == 0 {
        return wide_left(number, 0);
    }
    if value > wide_bits(number) {
        return Wide { low: 0, high: 0 };
    }
    let before = wide_right(number, value - 1, false);
    let back = wide_left(&before, value - 1);
    let has_rest = back.low != number.low || back.high != number.high;
    let out = wide_right(&before, 1, false);
    let goes_up = before.low & 1 != 0 && (has_rest || out.low & 1 != 0);
    return wide_add(
        &out,
        &Wide {
            low: goes_up as u64,
            high: 0,
        },
    );
}

// The bits of a float
fn real_bits(real: &Real, size: u64) -> Wide {
    let places = precision_of(size) - 1;
    let sign = wide_left(
        &Wide {
            low: real.is_negative as u64,
            high: 0,
        },
        size * 8 - 1,
    );
    let infinite = wide_left(
        &Wide {
            low: last_exponent(size),
            high: 0,
        },
        places,
    );
    if real.class == Class::Zero {
        return sign;
    }
    if real.class == Class::NotNumber {
        return wide_add(&infinite, &wide_left(&Wide { low: 1, high: 0 }, places - 1));
    }
    if real.class == Class::Infinite {
        return wide_add(&sign, &infinite);
    }
    let lowest = lowest_exponent(size);
    let mut exponent = real.exponent + wide_bits(&real.number) as i64 - places as i64 - 1;
    if exponent < lowest {
        exponent = lowest;
    }
    let move_right = exponent - real.exponent;
    let number = if move_right >= 0 {
        round_right(&real.number, move_right as u64)
    } else {
        wide_left(&real.number, (0 - move_right) as u64)
    };
    // The first bit of the number adds 1 to the exponent, and also the end of the rounding
    let written = (exponent - lowest) as u64;
    if written >= last_exponent(size) {
        return wide_add(&sign, &infinite);
    }
    let bits = wide_add(
        &wide_left(
            &Wide {
                low: written,
                high: 0,
            },
            places,
        ),
        &number,
    );
    return wide_add(
        &sign,
        if wide_less(&bits, &infinite, false) {
            &bits
        } else {
            &infinite
        },
    );
}

unsafe fn write_real(place: *mut u8, real: &Real, size: u64) {
    let wide = real_bits(real, size);
    if size == 16 {
        write_wide(place, &wide);
    } else {
        write_number(place, wide.low, size);
    }
}

// The first bit goes to the place 125, to have free bits on both sides
fn spread(real: &Real) -> Real {
    let shift = 126 - wide_bits(&real.number);
    return Real {
        class: real.class,
        is_negative: real.is_negative,
        number: wide_left(&real.number, shift),
        exponent: real.exponent - shift as i64,
    };
}

// The numbers have 113 bits at most
fn real_add(left: &Real, right: &Real) -> Real {
    let has_no_number = left.class == Class::NotNumber || right.class == Class::NotNumber;
    if has_no_number {
        return special(Class::NotNumber, false);
    }
    let has_infinite = left.class == Class::Infinite || right.class == Class::Infinite;
    if has_infinite {
        let is_wrong = left.class == right.class && left.is_negative != right.is_negative;
        return special(
            if is_wrong {
                Class::NotNumber
            } else {
                Class::Infinite
            },
            if left.class == Class::Infinite {
                left.is_negative
            } else {
                right.is_negative
            },
        );
    }
    let are_both_zero = left.class == Class::Zero && right.class == Class::Zero;
    if are_both_zero {
        return special(Class::Zero, left.is_negative && right.is_negative);
    }
    if left.class == Class::Zero {
        return new_real(
            right.class,
            right.is_negative,
            wide_left(&right.number, 0),
            right.exponent,
        );
    }
    if right.class == Class::Zero {
        return new_real(
            left.class,
            left.is_negative,
            wide_left(&left.number, 0),
            left.exponent,
        );
    }
    let mut large = spread(left);
    let mut small = spread(right);
    if large.exponent < small.exponent {
        large = spread(right);
        small = spread(left);
    }
    let distance = (large.exponent - small.exponent) as u64;
    let mut other = Wide { low: 0, high: 0 };
    if distance < 128 {
        other = wide_right(&small.number, distance, false);
    }
    let back = if distance < 128 {
        wide_left(&other, distance)
    } else {
        Wide { low: 0, high: 0 }
    };
    // The last bit says that something was lost
    let lost_bits = back.low != small.number.low || back.high != small.number.high;
    if lost_bits {
        other.low |= 1;
    }
    if left.is_negative == right.is_negative {
        return new_real(
            Class::Finite,
            left.is_negative,
            wide_add(&large.number, &other),
            large.exponent,
        );
    }
    let sum = wide_add(&large.number, &wide_negate(&other));
    if (sum.high as i64) < 0 {
        return new_real(
            Class::Finite,
            small.is_negative,
            wide_negate(&sum),
            large.exponent,
        );
    }
    if sum.low | sum.high == 0 {
        return special(Class::Zero, false);
    }
    return new_real(Class::Finite, large.is_negative, sum, large.exponent);
}

// The numbers have 64 bits at most
fn real_multiply(left: &Real, right: &Real) -> Real {
    let is_negative = left.is_negative != right.is_negative;
    let has_no_number = left.class == Class::NotNumber || right.class == Class::NotNumber;
    if has_no_number {
        return special(Class::NotNumber, false);
    }
    let has_infinite = left.class == Class::Infinite || right.class == Class::Infinite;
    if has_infinite {
        let is_wrong = left.class == Class::Zero || right.class == Class::Zero;
        return special(
            if is_wrong {
                Class::NotNumber
            } else {
                Class::Infinite
            },
            is_negative,
        );
    }
    let has_zero = left.class == Class::Zero || right.class == Class::Zero;
    if has_zero {
        return special(Class::Zero, is_negative);
    }
    return new_real(
        Class::Finite,
        is_negative,
        wide_multiply(&left.number, &right.number),
        left.exponent + right.exponent,
    );
}

// The last bit of the quotient is 1 if something is left, so that new_real can round it
fn real_divide(left: &Real, right: &Real) -> Real {
    let is_negative = left.is_negative != right.is_negative;
    let has_no_result = left.class == Class::NotNumber
        || right.class == Class::NotNumber
        || left.class == right.class && left.class != Class::Finite;
    if has_no_result {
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
    let value = spread(left);
    let mut rest = Wide { low: 0, high: 0 };
    let mut quotient = wide_divide(&value.number, &right.number, &mut rest);
    if rest.low | rest.high != 0 {
        quotient.low |= 1;
    }
    return new_real(
        Class::Finite,
        is_negative,
        quotient,
        value.exponent - right.exponent,
    );
}

// What is left of a, with its sign
fn real_rest(dividend: &Real, right: &Real) -> Real {
    let has_no_result = dividend.class == Class::NotNumber
        || right.class == Class::NotNumber
        || dividend.class == Class::Infinite
        || right.class == Class::Zero;
    if has_no_result {
        return special(Class::NotNumber, false);
    }
    let mut left = dividend.number.low;
    let needs_subtraction = dividend.class == Class::Finite
        && right.class == Class::Finite
        && dividend.exponent >= right.exponent;
    if needs_subtraction {
        let mut shift = dividend.exponent - right.exponent;
        left = left % right.number.low;
        while shift > 0 && left != 0 {
            left = (left << 1) % right.number.low;
            shift -= 1;
        }
        if left == 0 {
            return special(Class::Zero, dividend.is_negative);
        }
        return new_real(
            Class::Finite,
            dividend.is_negative,
            Wide { low: left, high: 0 },
            right.exponent,
        );
    }
    return new_real(
        dividend.class,
        dividend.is_negative,
        Wide { low: left, high: 0 },
        dividend.exponent,
    );
}

fn real_root(left: &Real) -> Real {
    if left.class == Class::Zero {
        return special(Class::Zero, left.is_negative);
    }
    let has_no_root = left.class == Class::NotNumber || left.is_negative;
    if has_no_root {
        return special(Class::NotNumber, false);
    }
    if left.class == Class::Infinite {
        return special(Class::Infinite, false);
    }
    let mut value = spread(left);
    if value.exponent & 1 != 0 {
        value.number = wide_left(&value.number, 1);
        value.exponent -= 1;
    }
    // One bit of the root at a time, from the highest one
    let mut root: u64 = 0;
    let mut i: u64 = 64;
    while i > 0 {
        i -= 1;
        let next = root | 1 << i;
        let square = Wide {
            low: next * next,
            high: high_product(next, next),
        };
        if !wide_less(&value.number, &square, false) {
            root = next;
        }
    }
    let is_exact = root * root == value.number.low && high_product(root, root) == value.number.high;
    // Two more bits, because the root can have all its bits
    let number = wide_add(
        &wide_left(&Wide { low: root, high: 0 }, 2),
        &Wide {
            low: !is_exact as u64,
            high: 0,
        },
    );
    return new_real(Class::Finite, false, number, value.exponent / 2 - 2);
}

const TO_FLOOR: u32 = 0;
const TO_CEILING: u32 = 1;
const TO_ZERO: u32 = 2;
const TO_EVEN: u32 = 3;
const TO_NEAREST: u32 = 4;

// To a number without decimals
fn real_round(left: &Real, how: u32) -> Real {
    let copy = new_real(
        left.class,
        left.is_negative,
        wide_left(&left.number, 0),
        left.exponent,
    );
    let is_already_round = left.class != Class::Finite || left.exponent >= 0;
    if is_already_round {
        return copy;
    }
    let rest_bits = (0 - left.exponent) as u64;
    let is_small = rest_bits >= 128;
    let mut out = if is_small {
        Wide { low: 0, high: 0 }
    } else {
        wide_right(&left.number, rest_bits, false)
    };
    let back = if is_small {
        Wide { low: 0, high: 0 }
    } else {
        wide_left(&out, rest_bits)
    };
    let has_rest = back.low != left.number.low || back.high != left.number.high;
    let is_half = !is_small && wide_right(&left.number, rest_bits - 1, false).low & 1 != 0;
    if how == TO_EVEN {
        out = round_right(&left.number, rest_bits);
    } else {
        let goes_up = if how == TO_FLOOR {
            left.is_negative && has_rest
        } else if how == TO_CEILING {
            !left.is_negative && has_rest
        } else {
            how == TO_NEAREST && is_half
        };
        out = wide_add(
            &out,
            &Wide {
                low: goes_up as u64,
                high: 0,
            },
        );
    }
    return new_real(Class::Finite, left.is_negative, out, 0);
}

// -1, 0, 1, or 2 if one is not a number
fn real_order(left: &Real, right: &Real) -> i32 {
    let has_no_order = left.class == Class::NotNumber || right.class == Class::NotNumber;
    if has_no_order {
        return 2;
    }
    let are_same_infinite = left.class == Class::Infinite
        && right.class == Class::Infinite
        && left.is_negative == right.is_negative;
    if are_same_infinite {
        return 0;
    }
    let less = real_add(
        left,
        &Real {
            class: right.class,
            is_negative: !right.is_negative,
            number: wide_left(&right.number, 0),
            exponent: right.exponent,
        },
    );
    return if less.class == Class::Zero {
        0
    } else if less.is_negative {
        -1
    } else {
        1
    };
}

// To an integer: the nearest one that fits, 0 for NaN
fn real_integer(left: &Real, size: u64, is_signed: bool) -> Wide {
    let zero = Wide { low: 0, high: 0 };
    let gives_zero = left.class == Class::NotNumber
        || left.class == Class::Zero
        || left.is_negative && !is_signed;
    if gives_zero {
        return zero;
    }
    let bits = size * 8 - is_signed as u64;
    let largest = if bits == 128 {
        Wide {
            low: 0xffffffffffffffff,
            high: 0xffffffffffffffff,
        }
    } else {
        wide_add(
            &wide_left(&Wide { low: 1, high: 0 }, bits),
            &Wide {
                low: 0xffffffffffffffff,
                high: 0xffffffffffffffff,
            },
        )
    };
    let left_real = real_round(left, TO_ZERO);
    if left_real.class == Class::Zero {
        return zero;
    }
    let is_too_large = left_real.class == Class::Infinite
        || left_real.exponent + wide_bits(&left_real.number) as i64 > bits as i64;
    if is_too_large {
        return if left.is_negative {
            wide_add(
                &wide_negate(&largest),
                &Wide {
                    low: 0xffffffffffffffff,
                    high: 0xffffffffffffffff,
                },
            )
        } else {
            largest
        };
    }
    let number = wide_left(&left_real.number, left_real.exponent as u64);
    return if left.is_negative {
        wide_negate(&number)
    } else {
        number
    };
}

// The interpreter

// Between two floats, or between a float and an integer. With WITH_FLOAT the source is a
// float, with TO_FLOAT the result is one
unsafe fn float_convert(instruction: &Code, left: *mut u8, right: *mut u8) {
    let from = instruction.size as u64;
    let to = instruction.other as u64 & RESULT_SIZE as u64;
    if instruction.flag & WITH_FLOAT != 0 {
        let left_real = read_real(right, from);
        if instruction.other & TO_FLOAT != 0 {
            write_real(left, &left_real, to);
            return;
        }
        let integer = real_integer(&left_real, to, instruction.other & TO_SIGNED != 0);
        if to == 16 {
            write_wide(left, &integer);
        } else {
            write_number(left, integer.low, to);
        }
        return;
    }
    let mut integer = if from == 16 {
        read_wide(right)
    } else {
        Wide {
            low: read_number(right, from),
            high: 0,
        }
    };
    let mut is_negative = false;
    if instruction.flag & WITH_SIGN != 0 {
        if from < 16 {
            integer.low = with_sign(integer.low, from);
            if (integer.low as i64) < 0 {
                integer.high = 0xffffffffffffffff;
            }
        }
        is_negative = (integer.high as i64) < 0;
        integer = wide_absolute(&integer);
    }
    write_real(
        left,
        &new_real(
            Class::Finite,
            is_negative && integer.low | integer.high != 0,
            integer,
            0,
        ),
        to,
    );
}

// One instruction on floats, for the interpreter
unsafe fn float_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let left = frame.add(instruction.target as usize);
    let right = frame.add(instruction.source as usize);
    let left_real = read_real(right, size);
    let is_missing = size == 16
        && (instruction.op == Op::Mul
            || instruction.op == Op::Div
            || instruction.op == Op::Rem
            || instruction.op == Op::Root
            || instruction.op == Op::MulAdd);
    if is_missing {
        stop(b"this operation of f128 is not done");
    }
    match instruction.op {
        Op::Negate => {
            copy_bytes(left, right, size);
            *left.add(size as usize - 1) ^= 128;
            return;
        }
        Op::Root => {
            write_real(left, &real_root(&left_real), size);
            return;
        }
        Op::Round => {
            write_real(left, &real_round(&left_real, instruction.other), size);
            return;
        }
        Op::MulAdd => {
            let product = real_multiply(&left_real, &read_real(right.add(size as usize), size));
            let added = read_real(right.add(size as usize * 2), size);
            write_real(left, &real_add(&product, &added), size);
            return;
        }
        _ => {}
    }
    let right_real = read_real(frame.add(instruction.other as usize), size);
    if is_test(instruction.op) {
        let order = real_order(&left_real, &right_real);
        *left = match instruction.op {
            Op::Equal => order == 0,
            Op::NotEqual => order != 0,
            Op::Less => order == -1,
            _ => order == -1 || order == 0,
        } as u8;
        return;
    }
    let result = match instruction.op {
        Op::Add => real_add(&left_real, &right_real),
        Op::Sub => real_add(
            &left_real,
            &Real {
                class: right_real.class,
                is_negative: !right_real.is_negative,
                number: wide_left(&right_real.number, 0),
                exponent: right_real.exponent,
            },
        ),
        Op::Mul => real_multiply(&left_real, &right_real),
        Op::Div => real_divide(&left_real, &right_real),
        _ => real_rest(&left_real, &right_real),
    };
    write_real(left, &result, size);
}

// Literals. A long number is in words of 32 bits, from the lowest one

const LONG_WORDS: usize = 4096;
static mut LONGS: [u32; 8192] = [0; 8192];

struct Long {
    words: *mut u32,
    count: usize,
}

unsafe fn new_long(place: usize, number: u32) -> Long {
    let words = (&raw mut LONGS as *mut u32).add(place * LONG_WORDS);
    *words = number;
    return Long { words, count: 1 };
}

impl Long {
    unsafe fn multiply_add(&mut self, by: u32, more: u32) {
        let mut carry = more as u64;
        let mut i: usize = 0;
        while i < self.count {
            let sum = *self.words.add(i) as u64 * by as u64 + carry;
            *self.words.add(i) = sum as u32;
            carry = sum >> 32;
            i += 1;
        }
        if carry != 0 {
            self.push_word(carry as u32);
        }
    }

    unsafe fn push_word(&mut self, word: u32) {
        if self.count == LONG_WORDS {
            stop(b"this number is too long");
        }
        *self.words.add(self.count) = word;
        self.count += 1;
    }

    unsafe fn power_of_10(&mut self, number: i64) {
        let mut left = number;
        while left > 0 {
            self.multiply_add(10, 0);
            left -= 1;
        }
    }

    unsafe fn bits(&self) -> i64 {
        let mut count = self.count;
        while count > 0 && *self.words.add(count - 1) == 0 {
            count -= 1;
        }
        if count == 0 {
            return 0;
        }
        return count as i64 * 32 - leading_zeros(*self.words.add(count - 1) as u64, 32) as i64;
    }

    unsafe fn move_left(&mut self, number: i64) {
        let mut left = number;
        while left > 0 {
            self.multiply_add(if left >= 16 { 1 << 16 } else { 1 << left }, 0);
            left -= 16;
        }
    }

    unsafe fn word(&self, i: usize) -> u32 {
        return if i < self.count {
            *self.words.add(i)
        } else {
            0
        };
    }

    // Subtract the other one if it is not larger
    unsafe fn try_subtract(&mut self, other: &Long) -> bool {
        let mut i = if self.count > other.count {
            self.count
        } else {
            other.count
        };
        while i > 0 && self.word(i - 1) == other.word(i - 1) {
            i -= 1;
        }
        let is_smaller = i > 0 && self.word(i - 1) < other.word(i - 1);
        if is_smaller {
            return false;
        }
        let mut borrow: u64 = 0;
        i = 0;
        while i < self.count {
            let difference = *self.words.add(i) as u64 - other.word(i) as u64 - borrow;
            *self.words.add(i) = difference as u32;
            borrow = difference >> 63;
            i += 1;
        }
        return true;
    }
}

// The value of 1_000.5e-3f64
unsafe fn float_value(text: &[u8]) -> Real {
    let mut number = new_long(0, 0);
    let mut power: i64 = 0;
    let mut has_point = false;
    let mut i: usize = 0;
    while i < text.len() && (is_digit(text[i]) || text[i] == b'_' || text[i] == b'.') {
        if text[i] == b'.' {
            has_point = true;
        }
        if is_digit(text[i]) {
            number.multiply_add(10, (text[i] - b'0') as u32);
            if has_point {
                power -= 1;
            }
        }
        i += 1;
    }
    let has_exponent = i < text.len() && (text[i] == b'e' || text[i] == b'E');
    if has_exponent {
        i += 1;
        let is_negative = text[i] == b'-';
        let has_sign = is_negative || text[i] == b'+';
        if has_sign {
            i += 1;
        }
        let mut index: i64 = 0;
        while i < text.len() && (is_digit(text[i]) || text[i] == b'_') {
            if text[i] != b'_' {
                index = index * 10 + (text[i] - b'0') as i64;
            }
            i += 1;
        }
        power += if is_negative { 0 - index } else { index };
    }
    if number.bits() == 0 {
        return special(Class::Zero, false);
    }
    let mut by = new_long(1, 1);
    number.power_of_10(power);
    by.power_of_10(0 - power);
    // The two numbers with the same size, then 126 bits of their quotient
    let distance = number.bits() - by.bits();
    by.move_left(distance);
    number.move_left(0 - distance);
    let mut digits = Wide { low: 0, high: 0 };
    let mut index = 0;
    while index < 126 {
        digits = wide_left(&digits, 1);
        if number.try_subtract(&by) {
            digits.low |= 1;
        }
        number.move_left(1);
        index += 1;
    }
    if number.bits() != 0 {
        digits.low |= 1;
    }
    return new_real(Class::Finite, false, digits, distance - 125);
}
