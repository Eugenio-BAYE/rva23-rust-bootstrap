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
    s = s * 31 + one_side();
    s = s * 31 + nested(false) + nested(true) * 3;
    s * 31 + unsafe { DROPS }
}
