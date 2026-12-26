// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
pub fn test() -> u64 {
    let a = [3u32, 1, 4, 1, 5, 9, 2, 6];
    let mut s = 0u64;
    for x in 0..5 {
        s += x;
    }
    for (i, v) in a.iter().enumerate() {
        s = s * 7 + (i as u64) * *v as u64;
    }
    let m = a
        .iter()
        .copied()
        .filter(|x| x % 2 == 1)
        .map(|x| x * 2)
        .max();
    let t: u32 = a.iter().rev().skip(2).step_by(2).sum();
    s + m.unwrap() as u64 * 1000 + t as u64
}
