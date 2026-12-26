// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#![feature(fn_traits, unboxed_closures)]
struct Counter(u64);
struct Once(u64);
impl FnOnce<(u64, u8)> for Counter {
    type Output = u64;
    extern "rust-call" fn call_once(mut self, a: (u64, u8)) -> u64 {
        self.call_mut(a)
    }
}
impl FnMut<(u64, u8)> for Counter {
    extern "rust-call" fn call_mut(&mut self, (a, b): (u64, u8)) -> u64 {
        self.0 += a * b as u64;
        self.0
    }
}
impl FnOnce<()> for Once {
    type Output = u64;
    extern "rust-call" fn call_once(self, _: ()) -> u64 {
        self.0
    }
}
fn twice(mut f: impl FnMut(u64, u8) -> u64) -> u64 {
    f(3, 2) + f(1, 1)
}
pub fn test() -> u64 {
    let mut c = Counter(1);
    let a = twice(&mut c);
    let a = a * 100 + c(5, 1);
    let k = [1u16, 2, 3].map(|x| x * 2);
    a * 100 + Once(7)() + k[2] as u64
}
