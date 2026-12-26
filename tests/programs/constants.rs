// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
static mut COUNT: u32 = 5;
const T: [u16; 4] = [1, 2, 3, make(4)];
const fn make(n: u16) -> u16 {
    n * 10
}
struct N<const K: usize>;
impl<const K: usize> N<K> {
    const D: usize = K * 2;
    fn f(&self) -> [u8; K] {
        [7; K]
    }
}
fn opt(x: Option<&u32>) -> u32 {
    if let Some(v) = x {
        *v
    } else {
        99
    }
}
fn res(x: u32) -> Result<u32, u8> {
    let y = half(x)?;
    Ok(y + 1)
}
fn half(x: u32) -> Result<u32, u8> {
    if x % 2 == 0 {
        Ok(x / 2)
    } else {
        Err(3)
    }
}
pub fn test() -> u64 {
    let mut s = T[3] as u64;
    unsafe {
        COUNT += 1;
        s += COUNT as u64;
    }
    s = s * 100 + N::<5>::D as u64 + N::<6>.f().len() as u64;
    s = s * 100 + opt(None) as u64 + opt(Some(&3)) as u64;
    s = s * 100 + res(10).unwrap() as u64 + res(7).unwrap_err() as u64;
    let (a, b) = 7u32.overflowing_mul(1 << 30);
    s = s * 10 + a as u64 % 7 + b as u64;
    let w = 0xffff_ffff_ffffu64 as u128 * 0xffff_ffff_ffff;
    s ^= (w >> 64) as u64 ^ (w / 12345) as u64;
    s ^= (-7i32).rem_euclid(5) as u64
        ^ i8::MAX.saturating_add(3) as u64
        ^ (-100i8).checked_sub(100).is_none() as u64;
    s ^ 12345u32.leading_zeros() as u64 ^ (0x1234u16.swap_bytes() as u64) << 8
}
