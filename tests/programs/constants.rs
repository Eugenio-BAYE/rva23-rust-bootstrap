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
// Numbers with a sign in types
const BELOW_ZERO: i8 = -1;
const MINUS_FIVE: i32 = -5;
const LARGE: u16 = 300;
struct Long<const NUMBER: i64>;
impl<const NUMBER: i64> Long<NUMBER> {
    fn number(&self) -> u64 {
        NUMBER as u64
    }
}
struct Short<const NUMBER: i8>;
impl<const NUMBER: i8> Short<NUMBER> {
    fn number(&self) -> u64 {
        NUMBER as u64
    }
}
fn signed_numbers_in_types() -> u64 {
    let one: Short<1> = Short::<{ -1 + 2 }>;
    let bytes = [0u8; { (MINUS_FIVE + 9) as usize }];
    let mut sum = Long::<{ BELOW_ZERO as i64 }>.number();
    sum = sum * 31 + Long::<{ MINUS_FIVE as i64 }>.number();
    sum = sum * 31 + Long::<{ LARGE as u8 as i64 }>.number();
    sum = sum * 31 + Short::<{ MINUS_FIVE as i8 }>.number();
    sum = sum * 31 + Short::<{ -6 / 2 }>.number();
    sum * 31 + one.number() * 10 + bytes.len() as u64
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
    (s ^ 12345u32.leading_zeros() as u64 ^ (0x1234u16.swap_bytes() as u64) << 8)
        ^ signed_numbers_in_types()
}
