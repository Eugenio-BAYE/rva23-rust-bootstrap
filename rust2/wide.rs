// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Numbers of 128 bits for the interpreter

struct Wide {
    low: u64,
    high: u64,
}

unsafe fn read_wide(p: *mut u8) -> Wide {
    return Wide {
        low: read_number(p, 8),
        high: read_number(p.add(8), 8),
    };
}

unsafe fn write_wide(p: *mut u8, w: &Wide) {
    write_number(p, w.low, 8);
    write_number(p.add(8), w.high, 8);
}

fn wide_add(a: &Wide, b: &Wide) -> Wide {
    let low = a.low + b.low;
    return Wide {
        low,
        high: a.high + b.high + (low < a.low) as u64,
    };
}

fn wide_negate(a: &Wide) -> Wide {
    return Wide {
        low: 0 - a.low,
        high: 0 - a.high - (a.low != 0) as u64,
    };
}

fn wide_less(a: &Wide, b: &Wide, is_signed: bool) -> bool {
    if a.high == b.high {
        return a.low < b.low;
    }
    return if is_signed {
        (a.high as i64) < b.high as i64
    } else {
        a.high < b.high
    };
}

fn wide_multiply(a: &Wide, b: &Wide) -> Wide {
    return Wide {
        low: a.low * b.low,
        high: high_product(a.low, b.low) + a.low * b.high + a.high * b.low,
    };
}

fn wide_left(a: &Wide, n: u64) -> Wide {
    if n == 0 {
        return Wide {
            low: a.low,
            high: a.high,
        };
    }
    if n >= 64 {
        return Wide {
            low: 0,
            high: a.low << n - 64,
        };
    }
    return Wide {
        low: a.low << n,
        high: a.high << n | a.low >> 64 - n,
    };
}

fn wide_right(a: &Wide, n: u64, is_signed: bool) -> Wide {
    let top = if is_signed && (a.high as i64) < 0 {
        0xffffffffffffffff
    } else {
        0
    };
    if n == 0 {
        return Wide {
            low: a.low,
            high: a.high,
        };
    }
    if n == 64 {
        return Wide {
            low: a.high,
            high: top,
        };
    }
    if n > 64 {
        return Wide {
            low: a.high >> n - 64 | top << 128 - n,
            high: top,
        };
    }
    return Wide {
        low: a.low >> n | a.high << 64 - n,
        high: a.high >> n | top << 64 - n,
    };
}

// Without sign. The rest goes in rest
fn wide_divide(a: &Wide, b: &Wide, rest: &mut Wide) -> Wide {
    let mut out = Wide { low: 0, high: 0 };
    let mut i: u64 = 128;
    rest.low = 0;
    rest.high = 0;
    while i > 0 {
        i -= 1;
        let is_large = rest.high >> 63 != 0;
        let bit = if i >= 64 {
            a.high >> i - 64
        } else {
            a.low >> i
        } & 1;
        let next = wide_left(rest, 1);
        rest.low = next.low | bit;
        rest.high = next.high;
        out = wide_left(&out, 1);
        if is_large || !wide_less(rest, b, false) {
            let less = wide_add(rest, &wide_negate(b));
            rest.low = less.low;
            rest.high = less.high;
            out.low |= 1;
        }
    }
    return out;
}

fn wide_absolute(a: &Wide) -> Wide {
    return if (a.high as i64) < 0 {
        wide_negate(a)
    } else {
        Wide {
            low: a.low,
            high: a.high,
        }
    };
}

fn wide_overflow(op: Op, a: &Wide, b: &Wide, is_signed: bool) -> bool {
    let is_negative = (a.high as i64) < 0;
    let other_negative = (b.high as i64) < 0;
    if op == Op::MulOverflow {
        let x = if is_signed {
            wide_absolute(a)
        } else {
            Wide {
                low: a.low,
                high: a.high,
            }
        };
        let y = if is_signed {
            wide_absolute(b)
        } else {
            Wide {
                low: b.low,
                high: b.high,
            }
        };
        if x.high != 0 && y.high != 0 {
            return true;
        }
        if high_product(x.high, y.low) != 0 || high_product(x.low, y.high) != 0 {
            return true;
        }
        let middle = x.high * y.low + x.low * y.high;
        let high = high_product(x.low, y.low) + middle;
        if high < middle {
            return true;
        }
        if !is_signed || high >> 63 == 0 {
            return false;
        }
        // Only the smallest number fits
        return !(is_negative != other_negative && high == 1 << 63 && x.low * y.low == 0);
    }
    if op == Op::AddOverflow {
        let r = wide_add(a, b);
        return if is_signed {
            wide_less(&r, a, true) != other_negative
        } else {
            wide_less(&r, a, false)
        };
    }
    if !is_signed {
        return wide_less(a, b, false);
    }
    let r = wide_add(a, &wide_negate(b));
    return wide_less(a, &r, true) != other_negative;
}

unsafe fn wide_divide_with(op: Op, a: &Wide, b: &Wide, is_signed: bool) -> Wide {
    if b.low | b.high == 0 {
        stop(b"division by 0");
    }
    let mut rest = Wide { low: 0, high: 0 };
    let x = if is_signed {
        wide_absolute(a)
    } else {
        Wide {
            low: a.low,
            high: a.high,
        }
    };
    let y = if is_signed {
        wide_absolute(b)
    } else {
        Wide {
            low: b.low,
            high: b.high,
        }
    };
    let q = wide_divide(&x, &y, &mut rest);
    let is_negative = is_signed && (a.high as i64) < 0;
    let other_negative = is_signed && (b.high as i64) < 0;
    if op == Op::Rem {
        return if is_negative {
            wide_negate(&rest)
        } else {
            rest
        };
    }
    return if is_negative != other_negative {
        wide_negate(&q)
    } else {
        q
    };
}

unsafe fn wide_step(c: &Code, frame: *mut u8) {
    let to = frame.add(c.a as usize);
    let a = read_wide(frame.add(c.b as usize));
    let is_signed = c.flag & WITH_SIGN != 0;
    if c.op as u32 >= Op::Not as u32 {
        match c.op {
            Op::Not => write_wide(
                to,
                &Wide {
                    low: !a.low,
                    high: !a.high,
                },
            ),
            Op::Negate => write_wide(to, &wide_negate(&a)),
            Op::CountOnes => write_number(to, count_ones(a.low) + count_ones(a.high), 4),
            Op::LeadingZeros => write_number(
                to,
                if a.high != 0 {
                    leading_zeros(a.high, 64)
                } else {
                    64 + leading_zeros(a.low, 64)
                },
                4,
            ),
            Op::TrailingZeros => write_number(
                to,
                if a.low != 0 {
                    leading_zeros(reverse_bits(a.low, 64), 64)
                } else {
                    64 + leading_zeros(reverse_bits(a.high, 64), 64)
                },
                4,
            ),
            Op::SwapBytes => write_wide(
                to,
                &Wide {
                    low: swap_bytes(a.high, 8),
                    high: swap_bytes(a.low, 8),
                },
            ),
            _ => write_wide(
                to,
                &Wide {
                    low: reverse_bits(a.high, 64),
                    high: reverse_bits(a.low, 64),
                },
            ),
        }
        return;
    }
    let b = read_wide(frame.add(c.c as usize));
    let is_equal = a.low == b.low && a.high == b.high;
    match c.op {
        Op::Add => write_wide(to, &wide_add(&a, &b)),
        Op::Sub => write_wide(to, &wide_add(&a, &wide_negate(&b))),
        Op::Mul => write_wide(to, &wide_multiply(&a, &b)),
        Op::Div | Op::Rem => write_wide(to, &wide_divide_with(c.op, &a, &b, is_signed)),
        Op::And => write_wide(
            to,
            &Wide {
                low: a.low & b.low,
                high: a.high & b.high,
            },
        ),
        Op::Or => write_wide(
            to,
            &Wide {
                low: a.low | b.low,
                high: a.high | b.high,
            },
        ),
        Op::Xor => write_wide(
            to,
            &Wide {
                low: a.low ^ b.low,
                high: a.high ^ b.high,
            },
        ),
        Op::ShiftLeft => write_wide(to, &wide_left(&a, b.low & 127)),
        Op::ShiftRight => write_wide(to, &wide_right(&a, b.low & 127, is_signed)),
        Op::Equal => *to = is_equal as u8,
        Op::NotEqual => *to = !is_equal as u8,
        Op::Less => *to = wide_less(&a, &b, is_signed) as u8,
        Op::LessEqual => *to = !wide_less(&b, &a, is_signed) as u8,
        _ => *to = wide_overflow(c.op, &a, &b, is_signed) as u8,
    }
}
