// Copyright (C) 2026 Eugenio BAYE

// Operations on numbers of 1, 2, 4 or 8 bytes, for the interpreter. The code of a program is only
// known when rust2 runs, so rust2 must do each operation with a function.
//
// All the numbers are in a u64. The size says how many bytes count.

fn with_sign(number: u64, size: u64) -> u64 {
    if size >= 8 {
        return number;
    }
    let unused_bits = 64 - size * 8;
    return (((number << unused_bits) as i64) >> unused_bits) as u64;
}

// The number without the bytes after its size
fn cut(number: u64, size: u64) -> u64 {
    if size >= 8 {
        return number;
    }
    let used_bits = (1 << (size * 8)) - 1;
    return number & used_bits;
}

fn count_ones(number: u64) -> u64 {
    let mut remaining_bits = number;
    let mut count: u64 = 0;
    while remaining_bits != 0 {
        // This changes the last 1 to 0: 0b1100 & 0b1011 is 0b1000
        remaining_bits = remaining_bits & (remaining_bits - 1);
        count += 1;
    }
    return count;
}

fn leading_zeros(number: u64, bits_count: u64) -> u64 {
    let mut count: u64 = 0;
    while count < bits_count {
        let bit = (number >> (bits_count - 1 - count)) & 1;
        if bit == 1 {
            return count;
        }
        count += 1;
    }
    return bits_count;
}

fn swap_bytes(number: u64, size: u64) -> u64 {
    let mut remaining_bytes = number;
    let mut swapped: u64 = 0;
    let mut i: u64 = 0;
    while i < size {
        let last_byte = remaining_bytes & 255;
        swapped = (swapped << 8) | last_byte;
        remaining_bytes = remaining_bytes >> 8;
        i += 1;
    }
    return swapped;
}

fn reverse_bits(number: u64, bits_count: u64) -> u64 {
    let mut reversed: u64 = 0;
    let mut i: u64 = 0;
    while i < bits_count {
        let bit = (number >> i) & 1;
        reversed = (reversed << 1) | bit;
        i += 1;
    }
    return reversed;
}

/// The high 64 bits of a product of 128 bits.
///
/// It works like a multiplication by hand, but each digit has 32 bits: with digits of 10, 47 * 85
/// is 7 * 5, then 4 * 5 and 7 * 8, then 4 * 8, and what does not fit in a digit goes to the next.
fn high_product(left: u64, right: u64) -> u64 {
    let left_low = left & 0xffffffff;
    let left_high = left >> 32;
    let right_low = right & 0xffffffff;
    let right_high = right >> 32;
    let low = left_low * right_low;
    let first_middle = (left_high * right_low) + (low >> 32);
    let second_middle = (left_low * right_high) + (first_middle & 0xffffffff);
    return (left_high * right_high) + (first_middle >> 32) + (second_middle >> 32);
}

/// Returns true if the exact result does not fit in `size` bytes.
///
/// For 200 + 100 with one byte and no sign, the result is 300, but 255 is the largest number.
fn has_overflow(op: Op, left: u64, right: u64, size: u64, is_signed: bool) -> bool {
    let result = match op {
        Op::AddOverflow => left + right,
        Op::SubOverflow => left - right,
        _ => left * right,
    };
    if size < 8 {
        // The 64 bits have the exact result. It fits if a cut does not change it
        let cut_result = if is_signed {
            with_sign(result, size)
        } else {
            cut(result, size)
        };
        return cut_result != result;
    }
    if is_signed {
        return has_signed_overflow(op, left as i64, right as i64);
    }
    return match op {
        Op::AddOverflow => result < left,
        Op::SubOverflow => left < right,
        _ => high_product(left, right) != 0,
    };
}

// For numbers of 8 bytes
fn has_signed_overflow(op: Op, left: i64, right: i64) -> bool {
    let is_right_negative = right < 0;
    if op == Op::AddOverflow {
        // Only a negative number can make the sum smaller
        let is_smaller = left + right < left;
        return is_smaller != is_right_negative;
    }
    if op == Op::SubOverflow {
        let is_larger = left - right > left;
        return is_larger != is_right_negative;
    }
    return has_signed_product_overflow(left, right);
}

// The product fits if a division gives the first number again
fn has_signed_product_overflow(left: i64, right: i64) -> bool {
    if left == 0 || right == 0 {
        return false;
    }
    // The smallest number has no opposite, and the processor cannot divide it by -1
    let smallest_number: u64 = 1 << 63;
    if left == -1 {
        return right as u64 == smallest_number;
    }
    if right == -1 {
        return left as u64 == smallest_number;
    }
    let product = left * right;
    return product / right != left;
}

unsafe fn divide(op: Op, left: u64, right: u64, is_signed: bool) -> u64 {
    if right == 0 {
        stop_with_message(b"division by 0");
    }
    let is_division = op == Op::Div;
    if !is_signed {
        if is_division {
            return left / right;
        }
        return left % right;
    }
    // The processor cannot divide the smallest number by -1
    if right as i64 == -1 {
        if is_division {
            return 0 - left;
        }
        return 0;
    }
    let result = if is_division {
        left as i64 / right as i64
    } else {
        left as i64 % right as i64
    };
    return result as u64;
}

fn is_less_than(left: u64, right: u64, is_signed: bool) -> bool {
    if is_signed {
        return (left as i64) < right as i64;
    }
    return left < right;
}

/// Computes `left` op `right`, for the operations of `Op` on two numbers.
///
/// A test gives 1 for true and 0 for false. With a sign, the numbers must have their sign in all
/// the 64 bits, like the result of `with_sign`.
unsafe fn compute(op: Op, left: u64, right: u64, size: u64, is_signed: bool) -> u64 {
    // A distance of 33 is 1 for a number of 32 bits, like in RISC-V
    let shift_distance = right & (size * 8 - 1);
    match op {
        Op::Add => return left + right,
        Op::Sub => return left - right,
        Op::Mul => return left * right,
        Op::Div | Op::Rem => return divide(op, left, right, is_signed),
        Op::And => return left & right,
        Op::Or => return left | right,
        Op::Xor => return left ^ right,
        Op::ShiftLeft => return left << shift_distance,
        Op::ShiftRight if is_signed => return ((left as i64) >> shift_distance) as u64,
        Op::ShiftRight => return left >> shift_distance,
        Op::Equal => return (left == right) as u64,
        Op::NotEqual => return (left != right) as u64,
        Op::Less => return is_less_than(left, right, is_signed) as u64,
        Op::LessEqual => {
            let is_greater = is_less_than(right, left, is_signed);
            return !is_greater as u64;
        }
        _ => return has_overflow(op, left, right, size, is_signed) as u64,
    }
}

// What an atomic operation writes in place of the old number
fn change_number(change: u8, old: u64, number: u64, size: u64) -> u64 {
    let is_signed = change == FETCH_MAX || change == FETCH_MIN;
    let is_old_smaller = if is_signed {
        is_less_than(with_sign(old, size), with_sign(number, size), true)
    } else {
        old < number
    };
    let smaller_number = if is_old_smaller { old } else { number };
    let larger_number = if is_old_smaller { number } else { old };
    return match change {
        FETCH_ADD => old + number,
        FETCH_AND => old & number,
        FETCH_OR => old | number,
        FETCH_XOR => old ^ number,
        FETCH_NAND => !(old & number),
        FETCH_MAX | FETCH_UMAX => larger_number,
        FETCH_MIN | FETCH_UMIN => smaller_number,
        _ => number,
    };
}
