// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
fn apply<F: Fn(u32) -> u32>(f: F, n: u32) -> u32 {
    f(f(n))
}
fn make(k: u32) -> impl Fn(u32) -> u32 {
    move |x| x * k + 1
}
fn plus(x: u32) -> u32 {
    x + 100
}
fn many(f: fn(u32) -> u32) -> u32 {
    f(1)
}
fn each(mut f: impl FnMut(&u8)) {
    for b in b"hello" {
        f(b);
    }
}
pub fn test() -> u64 {
    let base = 10;
    let mut s = apply(|x| x + base, 1) as u64;
    s = s * 1000 + apply(make(3), 2) as u64;
    s = s * 1000 + apply(plus, 0) as u64 + many(plus) as u64 + many(|x| x * 5) as u64;
    let mut sum = 0u64;
    each(|b| sum += *b as u64);
    let v = [5, 3, 8, 1u32];
    let mut w = v;
    w.sort_unstable();
    for x in w {
        s = s * 10 + x as u64;
    }
    let t = "h\u{e9}llo w\n";
    s ^ sum
        ^ t.len() as u64
        ^ t.chars().map(|c| c as u64).sum::<u64>()
        ^ (t.find('w').unwrap() as u64) << 20
}
