// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#![feature(f16, f128)]
static mut H: u64 = 7;
static mut R: u64 = 88172645463325252;
fn add(x: u64) {
    unsafe {
        H = (H ^ x).wrapping_mul(1099511628211).rotate_left(23);
    }
}
fn next() -> u64 {
    unsafe {
        R ^= R << 13;
        R ^= R >> 7;
        R ^= R << 17;
        R
    }
}
fn h(x: f16) {
    add(if x.is_nan() { 1 } else { x.to_bits() as u64 })
}
fn q(x: f128) {
    let b = if x.is_nan() { 1 } else { x.to_bits() };
    add(b as u64);
    add((b >> 64) as u64)
}
pub fn test() -> u64 {
    for i in 0..300u64 {
        let (a, b) = (f16::from_bits(next() as u16), f16::from_bits(next() as u16));
        h(a + b);
        h(a - b);
        h(a * b);
        h(a / b);
        h(-a);
        add((a < b) as u64
            | ((a == b) as u64) << 1
            | ((a != b) as u64) << 2
            | ((a <= b) as u64) << 3);
        add((a as f64).to_bits().min(0x7ff0 << 48));
        h((next() as i64 >> (i % 64)) as f16);
        add(a as i32 as u64);
        h(f64::from_bits(next() & !(1023 << 52) | (1000 + next() % 40) << 52) as f16);
        h(f32::from_bits(next() as u32 & !(255 << 23) | (110 + next() as u32 % 30) << 23) as f16);
        let f = |k: u128| {
            f128::from_bits(
                (next() as u128 & 0x8000_ffff_ffff_ffff | (16383 - 30 + k as u128 % 60) << 48)
                    << 64
                    | next() as u128,
            )
        };
        let (x, y) = (f(next() as u128), f(next() as u128));
        q(x + y);
        q(x - y);
        q(-x);
        add((x < y) as u64
            | ((x == y) as u64) << 1
            | ((x != y) as u64) << 2
            | ((x <= y) as u64) << 3
            | ((x > y) as u64) << 4);
        add((x as f64).to_bits());
        q(a as f128);
        q(next() as f128);
        q(next() as i64 as f128);
        q(((next() as u128) << 64 | 5) as f128);
        add(x as i64 as u64);
        add(x as u128 as u64);
        add(x as i8 as u64);
        q(0.1f128);
    }
    unsafe { H }
}
