// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#![feature(f16, f128)]
#![feature(core_intrinsics)]
pub fn test() -> u64 {
    let mut n = 88172645463325252u64;
    let mut next = || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        n
    };
    let mut h = 7u64;
    let mut k = 0;
    while k < 3000 {
        let (a, b, c) = (
            f16::from_bits(next() as u16),
            f16::from_bits(next() as u16),
            f16::from_bits(next() as u16),
        );
        let r = core::intrinsics::fmaf16(a, b, c);
        let mut one = |x: u64| h = (h ^ x).wrapping_mul(1099511628211).rotate_left(23);
        one(if r.is_nan() { 1 } else { r.to_bits() as u64 });
        one(a as i128 as u64);
        one(a as u128 as u64);
        one(a as f128 as f16 as i64 as u64);
        let w = (next() as i128) << 64 | next() as i128;
        let w = w >> (next() % 128);
        one((w as f16).to_bits() as u64);
        one((w as u128 as f16).to_bits() as u64);
        k += 1;
    }
    h
}
