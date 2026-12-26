// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::sync::atomic::*;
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
macro_rules! all { ($($name:ident $t:ty, $u:ty);*) => { $(fn $name() { for i in 0..40u32 {
    let pick = |n: u64| -> $t { match n % 9 { 0 => 0, 1 => <$t>::MAX, 2 => <$t>::MIN, 3 => 1, 4 => (0 as $t).wrapping_sub(1), 5 => (next() % 20) as $t, _ => ((next() as u128) << 64 | next() as u128) as $t } };
    let (a, b) = (pick(next()), pick(next())); let s = next() as u32 % <$t>::BITS;
    let mut put = |x: $t| { add(x as u64); add((x as u128 >> 64) as u64) };
    put(a.wrapping_add(b)); put(a.wrapping_sub(b)); put(a.wrapping_mul(b)); put(a & b); put(a | b); put(a ^ b); put(!a); put(a.wrapping_neg()); put(a << s); put(a >> s); put(a.rotate_left(s)); put(a.swap_bytes()); put(a.reverse_bits());
    if let Some(x) = a.checked_div(b) { put(x) } if let Some(x) = a.checked_rem(b) { put(x) }
    for (x, o) in [a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b)] { put(x); add(o as u64); } put(a.saturating_add(b)); put(a.saturating_sub(b));
    add((a < b) as u64 | ((a <= b) as u64) << 1 | ((a == b) as u64) << 2 | ((a != b) as u64) << 3 | ((a >= b) as u64) << 4); add(a.count_ones() as u64); add(a.leading_zeros() as u64); add(a.trailing_zeros() as u64);
    add(a as u8 as u64); add(a as i16 as u64); add(a as u32 as u64); add(a as i64 as u64); let w = a as i128; add(w as u64); add((w >> 64) as u64);
    add((a as f64).to_bits()); add((a as f32).to_bits() as u64); let f = f64::from_bits(next()); add((f as $t) as u64); add(((a as f64 * 0.75) as $t) as u64); add((i as f32 as $t) as u64);
} })* } }
all! { t1 u8, u8; t2 i8, u8; t3 u16, u16; t4 i16, u16; t5 u32, u32; t6 i32, u32; t7 u64, u64; t8 i64, u64; t9 u128, u128; t10 i128, u128; t11 usize, u64 }
macro_rules! atomics { ($($name:ident $a:ident $t:ty);*) => { $(fn $name() { let cells = [const { $a::new(5) }; 4]; for i in 0..40usize { let c = &cells[i % 4]; let n = next() as $t; let o = Ordering::SeqCst;
    let old = match i % 11 { 0 => c.swap(n, o), 1 => c.fetch_add(n, o), 2 => c.fetch_sub(n, o), 3 => c.fetch_and(n, o), 4 => c.fetch_or(n, o), 5 => c.fetch_xor(n, o), 6 => c.fetch_nand(n, o), 7 => c.fetch_max(n, o), 8 => c.fetch_min(n, o), 9 => match c.compare_exchange(c.load(o), n, o, Ordering::Relaxed) { Ok(x) => x, Err(_) => 77 }, _ => match c.compare_exchange(n, 1, o, o) { Ok(_) => 78, Err(x) => x } }; add(old as u64); for c in &cells { add(c.load(Ordering::Acquire) as u64); } } })* } }
atomics! { a1 AtomicU8 u8; a2 AtomicI8 i8; a3 AtomicU16 u16; a4 AtomicI16 i16; a5 AtomicU32 u32; a6 AtomicI32 i32; a7 AtomicU64 u64; a8 AtomicI64 i64 }
pub fn test() -> u64 {
    t1();
    t2();
    t3();
    t4();
    t5();
    t6();
    t7();
    t8();
    t9();
    t10();
    t11();
    a1();
    a2();
    a3();
    a4();
    a5();
    a6();
    a7();
    a8();
    let big: [u8; 300] = core::array::from_fn(|i| (i * 7) as u8);
    let mut c = big;
    c.copy_within(10..200, 13);
    c.copy_within(50..280, 3);
    c[100..150].fill(9);
    for x in c {
        add(x as u64);
    }
    add((c < big) as u64);
    add((big[1..] == c[1..]) as u64);
    add(big[..90].cmp(&c[..90]) as u64);
    unsafe { H }
}
