// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Numbers of 128 bits for the interpreter

struct Wide {
    low: u64,
    high: u64,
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
    return Wide {
        low,
        high: left.high + right.high + (low < left.low) as u64,
    };
}

fn wide_negate(left: &Wide) -> Wide {
    return Wide {
        low: 0 - left.low,
        high: 0 - left.high - (left.low != 0) as u64,
    };
}

fn wide_less(left: &Wide, right: &Wide, is_signed: bool) -> bool {
    if left.high == right.high {
        return left.low < right.low;
    }
    return if is_signed {
        (left.high as i64) < right.high as i64
    } else {
        left.high < right.high
    };
}

fn wide_multiply(left: &Wide, right: &Wide) -> Wide {
    return Wide {
        low: left.low * right.low,
        high: high_product(left.low, right.low) + left.low * right.high + left.high * right.low,
    };
}

fn wide_left(left: &Wide, count: u64) -> Wide {
    if count == 0 {
        return Wide {
            low: left.low,
            high: left.high,
        };
    }
    if count >= 64 {
        return Wide {
            low: 0,
            high: left.low << count - 64,
        };
    }
    return Wide {
        low: left.low << count,
        high: left.high << count | left.low >> 64 - count,
    };
}

fn wide_right(left: &Wide, count: u64, is_signed: bool) -> Wide {
    let is_negative = is_signed && (left.high as i64) < 0;
    let top = if is_negative { 0xffffffffffffffff } else { 0 };
    if count == 0 {
        return Wide {
            low: left.low,
            high: left.high,
        };
    }
    if count == 64 {
        return Wide {
            low: left.high,
            high: top,
        };
    }
    if count > 64 {
        return Wide {
            low: left.high >> count - 64 | top << 128 - count,
            high: top,
        };
    }
    return Wide {
        low: left.low >> count | left.high << 64 - count,
        high: left.high >> count | top << 64 - count,
    };
}

// Without sign. The rest goes in rest
fn wide_divide(left: &Wide, right: &Wide, rest: &mut Wide) -> Wide {
    let mut out = Wide { low: 0, high: 0 };
    let mut i: u64 = 128;
    rest.low = 0;
    rest.high = 0;
    while i > 0 {
        i -= 1;
        let is_large = rest.high >> 63 != 0;
        let bit = if i >= 64 {
            left.high >> i - 64
        } else {
            left.low >> i
        } & 1;
        let next = wide_left(rest, 1);
        rest.low = next.low | bit;
        rest.high = next.high;
        out = wide_left(&out, 1);
        let can_subtract = is_large || !wide_less(rest, right, false);
        if can_subtract {
            let less = wide_add(rest, &wide_negate(right));
            rest.low = less.low;
            rest.high = less.high;
            out.low |= 1;
        }
    }
    return out;
}

fn wide_absolute(left: &Wide) -> Wide {
    return if (left.high as i64) < 0 {
        wide_negate(left)
    } else {
        Wide {
            low: left.low,
            high: left.high,
        }
    };
}

fn wide_overflow(op: Op, left: &Wide, right: &Wide, is_signed: bool) -> bool {
    let is_negative = (left.high as i64) < 0;
    let other_negative = (right.high as i64) < 0;
    if op == Op::MulOverflow {
        let left_size = if is_signed {
            wide_absolute(left)
        } else {
            Wide {
                low: left.low,
                high: left.high,
            }
        };
        let right_size = if is_signed {
            wide_absolute(right)
        } else {
            Wide {
                low: right.low,
                high: right.high,
            }
        };
        let is_too_large = left_size.high != 0 && right_size.high != 0;
        if is_too_large {
            return true;
        }
        let has_high_part = high_product(left_size.high, right_size.low) != 0
            || high_product(left_size.low, right_size.high) != 0;
        if has_high_part {
            return true;
        }
        let middle = left_size.high * right_size.low + left_size.low * right_size.high;
        let high = high_product(left_size.low, right_size.low) + middle;
        if high < middle {
            return true;
        }
        let is_right_sign = !is_signed || high >> 63 == 0;
        if is_right_sign {
            return false;
        }
        // Only the smallest number fits
        return !(is_negative != other_negative
            && high == 1 << 63
            && left_size.low * right_size.low == 0);
    }
    if op == Op::AddOverflow {
        let result = wide_add(left, right);
        return if is_signed {
            wide_less(&result, left, true) != other_negative
        } else {
            wide_less(&result, left, false)
        };
    }
    if !is_signed {
        return wide_less(left, right, false);
    }
    let result = wide_add(left, &wide_negate(right));
    return wide_less(left, &result, true) != other_negative;
}

// Divide the numbers without their signs, then give the sign to the result
unsafe fn wide_divide_with(op: Op, left: &Wide, right: &Wide, is_signed: bool) -> Wide {
    if right.low | right.high == 0 {
        stop(b"division by 0");
    }
    let mut rest = Wide { low: 0, high: 0 };
    let dividend = if is_signed {
        wide_absolute(left)
    } else {
        Wide {
            low: left.low,
            high: left.high,
        }
    };
    let divisor = if is_signed {
        wide_absolute(right)
    } else {
        Wide {
            low: right.low,
            high: right.high,
        }
    };
    let quotient = wide_divide(&dividend, &divisor, &mut rest);
    let is_negative = is_signed && (left.high as i64) < 0;
    let other_negative = is_signed && (right.high as i64) < 0;
    if op == Op::Rem {
        return if is_negative {
            wide_negate(&rest)
        } else {
            rest
        };
    }
    return if is_negative != other_negative {
        wide_negate(&quotient)
    } else {
        quotient
    };
}

// One instruction on 128 bits, for the interpreter
unsafe fn wide_step(instruction: &Code, frame: *mut u8) {
    let to = frame.add(instruction.target as usize);
    let left = read_wide(frame.add(instruction.source as usize));
    let is_signed = instruction.flag & WITH_SIGN != 0;
    if instruction.op as u32 >= Op::Not as u32 {
        match instruction.op {
            Op::Not => write_wide(
                to,
                &Wide {
                    low: !left.low,
                    high: !left.high,
                },
            ),
            Op::Negate => write_wide(to, &wide_negate(&left)),
            Op::CountOnes => write_number(to, count_ones(left.low) + count_ones(left.high), 4),
            Op::LeadingZeros => write_number(
                to,
                if left.high != 0 {
                    leading_zeros(left.high, 64)
                } else {
                    64 + leading_zeros(left.low, 64)
                },
                4,
            ),
            Op::TrailingZeros => write_number(
                to,
                if left.low != 0 {
                    leading_zeros(reverse_bits(left.low, 64), 64)
                } else {
                    64 + leading_zeros(reverse_bits(left.high, 64), 64)
                },
                4,
            ),
            Op::SwapBytes => write_wide(
                to,
                &Wide {
                    low: swap_bytes(left.high, 8),
                    high: swap_bytes(left.low, 8),
                },
            ),
            _ => write_wide(
                to,
                &Wide {
                    low: reverse_bits(left.high, 64),
                    high: reverse_bits(left.low, 64),
                },
            ),
        }
        return;
    }
    let right = read_wide(frame.add(instruction.other as usize));
    let is_equal = left.low == right.low && left.high == right.high;
    match instruction.op {
        Op::Add => write_wide(to, &wide_add(&left, &right)),
        Op::Sub => write_wide(to, &wide_add(&left, &wide_negate(&right))),
        Op::Mul => write_wide(to, &wide_multiply(&left, &right)),
        Op::Div | Op::Rem => write_wide(
            to,
            &wide_divide_with(instruction.op, &left, &right, is_signed),
        ),
        Op::And => write_wide(
            to,
            &Wide {
                low: left.low & right.low,
                high: left.high & right.high,
            },
        ),
        Op::Or => write_wide(
            to,
            &Wide {
                low: left.low | right.low,
                high: left.high | right.high,
            },
        ),
        Op::Xor => write_wide(
            to,
            &Wide {
                low: left.low ^ right.low,
                high: left.high ^ right.high,
            },
        ),
        Op::ShiftLeft => write_wide(to, &wide_left(&left, right.low & 127)),
        Op::ShiftRight => write_wide(to, &wide_right(&left, right.low & 127, is_signed)),
        Op::Equal => *to = is_equal as u8,
        Op::NotEqual => *to = !is_equal as u8,
        Op::Less => *to = wide_less(&left, &right, is_signed) as u8,
        Op::LessEqual => *to = !wide_less(&right, &left, is_signed) as u8,
        _ => *to = wide_overflow(instruction.op, &left, &right, is_signed) as u8,
    }
}
