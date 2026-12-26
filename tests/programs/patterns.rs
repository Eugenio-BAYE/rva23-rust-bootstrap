// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
static mut DROPS: u64 = 0;
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) {
        unsafe { DROPS = DROPS * 10 + self.0 }
    }
}
fn three() -> [Loud; 3] {
    [Loud(1), Loud(2), Loud(3)]
}
// The items that stay in the array are dropped from the last one, and an arm that is never
// used changes nothing
fn five(which: u64) -> u64 {
    let list = [Loud(1), Loud(2), Loud(3), Loud(4), Loud(5)];
    match list {
        [_, a, ..] if which == 1 => a.0,
        [.., a, _] if which == 2 => a.0,
        [a, .., b] => a.0 + b.0,
        [_, _, a, ..] => a.0,
    }
}
// The condition is computed two times, and it has a pattern of the same kind
fn choice_in_condition() -> u64 {
    match (Some(1), (2, 3)) {
        (Some(x), _) | (_, (x, _))
            if (match (Some(Loud(1)), (Loud(2), Loud(3))) {
                (Some(v), _) | (_, (v, _)) if x > 5 => v.0 == 1,
                _ => false,
            }) =>
        {
            x
        }
        _ => 9,
    }
}
fn larger(pair: (Option<u64>, Option<u64>), limit: u64) -> u64 {
    match pair {
        (Some(x), _) | (_, Some(x)) if x > limit => x,
        (None, None) | (Some(0), _) | (_, Some(0)) => 100,
        _ => 200,
    }
}
fn count(c: char) -> u64 {
    let mut tests = 0;
    let found = match c {
        'a' | 'b'
            if {
                tests += 1;
                c == 'b'
            } =>
        {
            10
        }
        _ => 20,
    };
    found + tests
}
fn one_side() -> u64 {
    match (Some(Loud(1)), Some(Loud(2))) {
        (Some(a), _) | (_, Some(a)) if a.0 > 1 => a.0,
        _ => 5,
    }
}
fn nested(second: bool) -> u64 {
    let pair = if second {
        (Loud(3), Err(Loud(1)))
    } else {
        (Loud(3), Ok(Loud(2)))
    };
    match pair {
        (Loud(4), _) => 1,
        (_, Ok::<Loud, Loud>(a) | Err(a)) => a.0,
    }
}
// The condition is tested for each choice of sides
fn sum_is_seven(p: (u64, u64), q: (u64, u64)) -> u64 {
    match (p, q) {
        ((x, _) | (_, x), (y, _) | (_, y)) if x + y == 7 => x * 10 + y,
        _ => 1,
    }
}
fn inside(value: Option<Result<(u64, u64), (u64, u64)>>) -> u64 {
    match value {
        Some(Ok((a, _) | (_, a)) | Err((_, a) | (a, _))) if a % 2 == 0 => a,
        Some(Ok(p) | Err(p)) if p.0 == p.1 => 50,
        Some(_) => 60,
        None => 70,
    }
}
enum Parts {
    First(Loud, u64),
    Second(u64, Loud),
    Both(Loud, Loud),
}
fn large_part(parts: Parts, n: u64) -> u64 {
    match (parts, n) {
        (
            Parts::First(d, _) | Parts::Second(_, d) | Parts::Both(d, _) | Parts::Both(_, d),
            1 | 2,
        ) if d.0 > 2 => d.0,
        (Parts::Both(_, d), 2) => d.0 + 10,
        _ => 20,
    }
}
pub fn test() -> u64 {
    let mut s = larger((Some(3), Some(5)), 4);
    s = s * 31 + larger((Some(9), Some(5)), 4);
    s = s * 31 + larger((None, None), 4) + larger((Some(1), Some(2)), 4);
    s = s * 31 + count('a') + count('b') * 3 + count('c') * 5;
    {
        let [a, rest @ ..] = three();
        drop(rest);
        unsafe { DROPS = DROPS * 10 + a.0 + 4 }
    }
    {
        let [first @ .., _last] = three();
        s = s * 31 + first[1].0;
    }
    if let [_, middle @ .., Loud(3)] = &three() {
        s = s * 31 + middle.len() as u64;
    }
    unsafe { DROPS %= 1000 }
    s = s * 31 + five(1) + five(2) * 3 + five(3) * 5;
    s = s * 31 + unsafe { DROPS };
    unsafe { DROPS = 0 }
    s = s * 31 + choice_in_condition();
    s = s * 31 + unsafe { DROPS };
    unsafe { DROPS = 0 }
    s = s * 31 + one_side();
    s = s * 31 + nested(false) + nested(true) * 3;
    s = s * 31 + sum_is_seven((1, 2), (3, 5)) + sum_is_seven((1, 2), (6, 5)) * 3;
    s = s * 31 + inside(Some(Ok((1, 2)))) + inside(Some(Err((4, 3)))) * 3;
    s = s * 31 + inside(Some(Err((3, 3)))) + inside(Some(Ok((3, 5)))) * 3 + inside(None);
    for n in 1..4 {
        s = s * 31 + large_part(Parts::First(Loud(3), 1), n);
        s = s * 31 + large_part(Parts::Second(1, Loud(1)), n);
        s = s * 31 + large_part(Parts::Both(Loud(1), Loud(4)), n);
        s = s * 31 + large_part(Parts::Both(Loud(1), Loud(2)), n);
    }
    s * 31 + unsafe { DROPS }
}
