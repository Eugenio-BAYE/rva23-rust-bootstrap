// Copyright (C) 2026 Eugenio BAYE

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
            stop_with_message(b"this number is too long");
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
