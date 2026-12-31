// Copyright (C) 2026 Eugenio BAYE

// The value of a float in the source, like 1_000.5e-3f64. It must be exact before the rounding, so
// it is computed with long numbers

const LONG_WORDS: usize = 4096;
// Memory for two long numbers
static mut LONGS: [u32; 8192] = [0; 8192];
const DIVIDEND: usize = 0;
const DIVISOR: usize = 1;
// The quotient has more bits than any float
const QUOTIENT_BITS: i64 = 126;

// A number in words of 32 bits, from the lowest one
struct Long {
    words: *mut u32,
    count: usize,
}

// place is DIVIDEND or DIVISOR
unsafe fn new_long(place: usize, number: u32) -> Long {
    let words = (&raw mut LONGS as *mut u32).add(place * LONG_WORDS);
    *words = number;
    return Long { words, count: 1 };
}

impl Long {
    unsafe fn word(&self, place: usize) -> u32 {
        if place < self.count {
            return *self.words.add(place);
        }
        return 0;
    }

    unsafe fn push_word(&mut self, word: u32) {
        if self.count == LONG_WORDS {
            stop_with_message(b"this number is too long");
        }
        *self.words.add(self.count) = word;
        self.count += 1;
    }

    // number * factor + added
    unsafe fn multiply_add(&mut self, factor: u32, added: u32) {
        let mut carry = added as u64;
        let mut i: usize = 0;
        while i < self.count {
            let product = (self.word(i) as u64 * factor as u64) + carry;
            *self.words.add(i) = product as u32;
            carry = product >> 32;
            i += 1;
        }
        if carry != 0 {
            self.push_word(carry as u32);
        }
    }

    // Nothing changes if the power is negative
    unsafe fn multiply_by_power_of_10(&mut self, power: i64) {
        let mut left = power;
        while left > 0 {
            self.multiply_add(10, 0);
            left -= 1;
        }
    }

    // Nothing changes if count is negative
    unsafe fn move_left(&mut self, count: i64) {
        let mut left = count;
        while left > 0 {
            let step = if left < 16 { left } else { 16 };
            self.multiply_add(1 << step, 0);
            left -= step;
        }
    }

    // How many bits the number needs: 3 for 5
    unsafe fn bits(&self) -> i64 {
        let mut count = self.count;
        while count > 0 && self.word(count - 1) == 0 {
            count -= 1;
        }
        if count == 0 {
            return 0;
        }
        let first_word = self.word(count - 1);
        return count as i64 * 32 - leading_zeros(first_word as u64, 32) as i64;
    }

    unsafe fn is_less(&self, other: &Long) -> bool {
        let mut i = if self.count > other.count {
            self.count
        } else {
            other.count
        };
        while i > 0 {
            i -= 1;
            if self.word(i) != other.word(i) {
                return self.word(i) < other.word(i);
            }
        }
        return false;
    }

    // The other number is not larger
    unsafe fn subtract(&mut self, other: &Long) {
        let mut borrow: u64 = 0;
        let mut i: usize = 0;
        while i < self.count {
            let difference = self.word(i) as u64 - other.word(i) as u64 - borrow;
            *self.words.add(i) = difference as u32;
            borrow = difference >> 63;
            i += 1;
        }
    }
}

/// Computes the value of a float in the source.
///
/// In `1_000.5e-3f64` the digits are 10005, with 1 decimal, and the power is -3. So the value is
/// 10005 / 10^4.
unsafe fn float_value(text: &[u8]) -> Real {
    let mut dividend = new_long(DIVIDEND, 0);
    let mut divisor = new_long(DIVISOR, 1);
    let end = end_of_digits(text);
    let decimals = read_digits(&text[..end], &mut dividend);
    let power = written_power(&text[end..]) - decimals;
    if dividend.bits() == 0 {
        return special(Class::Zero, false);
    }
    dividend.multiply_by_power_of_10(power);
    divisor.multiply_by_power_of_10(-power);
    return divide_long(&mut dividend, &mut divisor);
}

unsafe fn end_of_digits(text: &[u8]) -> usize {
    let mut i: usize = 0;
    while i < text.len() && (is_digit(text[i]) || text[i] == b'_' || text[i] == b'.') {
        i += 1;
    }
    return i;
}

// Put the digits in number. Gives the count of digits after the point
unsafe fn read_digits(text: &[u8], number: &mut Long) -> i64 {
    let mut decimals: i64 = 0;
    let mut is_after_point = false;
    let mut i: usize = 0;
    while i < text.len() {
        if text[i] == b'.' {
            is_after_point = true;
        }
        if is_digit(text[i]) {
            number.multiply_add(10, (text[i] - b'0') as u32);
            decimals += is_after_point as i64;
        }
        i += 1;
    }
    return decimals;
}

// -3 for e-3f64, and 0 for f64
unsafe fn written_power(text: &[u8]) -> i64 {
    let has_power = text.len() > 0 && (text[0] == b'e' || text[0] == b'E');
    if !has_power {
        return 0;
    }
    let is_negative = text[1] == b'-';
    let has_sign = is_negative || text[1] == b'+';
    let mut i: usize = if has_sign { 2 } else { 1 };
    let mut power: i64 = 0;
    while i < text.len() && (is_digit(text[i]) || text[i] == b'_') {
        if text[i] != b'_' {
            power = power * 10 + (text[i] - b'0') as i64;
        }
        i += 1;
    }
    if is_negative {
        return -power;
    }
    return power;
}

unsafe fn divide_long(dividend: &mut Long, divisor: &mut Long) -> Real {
    // Give the same count of bits to both, so that the first bit of the quotient is for 1
    let distance = dividend.bits() - divisor.bits();
    divisor.move_left(distance);
    dividend.move_left(-distance);
    let mut quotient = WIDE_ZERO;
    let mut i: i64 = 0;
    while i < QUOTIENT_BITS {
        quotient = wide_left(&quotient, 1);
        if !dividend.is_less(divisor) {
            dividend.subtract(divisor);
            quotient.low |= 1;
        }
        dividend.move_left(1);
        i += 1;
    }
    let has_rest = dividend.bits() != 0;
    if has_rest {
        // So that the rounding knows it
        quotient.low |= 1;
    }
    return new_finite(false, quotient, distance - (QUOTIENT_BITS - 1));
}
