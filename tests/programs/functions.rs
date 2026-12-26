// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
fn fib(n: u64) -> u64 {
    if n < 2 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}
pub fn test() -> u64 {
    let mut s = 0;
    let mut i = 0;
    while i < 10 {
        s += fib(i);
        i += 1;
    }
    s
}
