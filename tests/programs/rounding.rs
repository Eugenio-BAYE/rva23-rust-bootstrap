// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#![feature(core_intrinsics)]
#![allow(internal_features)]
use core::intrinsics::*;
static mut H: u64 = 7;
fn d(x: f64) {
    unsafe {
        H = (H ^ if x.is_nan() { 1 } else { x.to_bits() })
            .wrapping_mul(1099511628211)
            .rotate_left(23);
    }
}
fn s(x: f32) {
    d(x as f64)
}
pub fn test() -> u64 {
    let mut n = 88172645463325252u64;
    let mut next = || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        n
    };
    for i in 0..300u64 {
        let f =
            |r: u64, e: u64| f64::from_bits(r & 0x800f_ffff_ffff_ffff | (1023 - 5 + e % 60) << 52);
        let (x, y) = (f(next(), next()), f(next(), next()));
        let k = (next() % 64) as f64 / 4.0 - 8.0;
        let z = if i % 3 == 0 {
            -(x * y)
        } else {
            f(next(), next())
        };
        for v in [x, k, -0.3, f64::from_bits(next())] {
            d(floorf64(v));
            d(ceilf64(v));
            d(truncf64(v));
            d(round_ties_even_f64(v));
            d(roundf64(v));
            d(sqrtf64(v));
            d(sqrtf64(v.abs()));
            let w = v as f32;
            s(floorf32(w));
            s(roundf32(w));
            s(round_ties_even_f32(w));
            s(sqrtf32(w.abs()));
        }
        d(fmaf64(x, y, z));
        s(fmaf32(x as f32, y as f32, z as f32));
        d(fmaf64(x, k, y));
    }
    unsafe { H }
}
