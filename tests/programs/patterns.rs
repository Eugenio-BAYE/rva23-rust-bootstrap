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
        'a' | 'b' if {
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
    s * 31 + unsafe { DROPS }
}
