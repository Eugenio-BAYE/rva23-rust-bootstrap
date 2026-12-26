// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A call of a FnOnce drops the variables of the closure when it ends
#![no_std]
static mut LOG: u64 = 0;
fn note(x: u64) {
    unsafe { LOG = LOG * 31 + x }
}
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) {
        note(self.0)
    }
}
fn once<F: FnOnce(u64) -> u64>(f: F) -> u64 {
    let result = f(5);
    note(result);
    result
}
fn maybe(f: impl FnOnce(u64) -> u64, is_called: bool) {
    if is_called {
        f(6);
    }
    note(10)
}
fn twice<F: Fn(u64) -> u64>(f: F) {
    note(f(1) + f(2))
}
fn or_leave<F: FnOnce() -> Option<u64>>(f: F) -> Option<u64> {
    let x = f()?;
    note(11);
    Some(x)
}
struct Wrapper<F>(F);
impl<R, F: FnOnce(u64) -> R> Wrapper<F> {
    fn call(self) -> R {
        (self.0)(4)
    }
}
// The closure has a reference and a value of 0 bytes: it is called once
fn with_captures<F: FnOnce(&Loud, u64) -> u64>(f: F) -> u64 {
    let (first, second) = (Loud(20), Loud(21));
    let wrapper = Wrapper(|x| f(&first, x + second.0));
    wrapper.call()
}
pub fn test() -> u64 {
    note(with_captures(|a, x| a.0 * 100 + x));
    let (a, b, c) = (Loud(1), Loud(2), Loud(3));
    let f = move |x: Loud| {
        let _both = (&a, &b);
        drop(c);
        note(x.0 + 10)
    };
    f(Loud(4));
    note(12);
    let a = Loud(1);
    once(move |x| a.0 + x);
    for is_called in [true, false] {
        let a = Loud(2);
        maybe(move |x| a.0 + x, is_called);
    }
    let a = Loud(3);
    twice(move |x| a.0 + x);
    for i in 0..2 {
        let a = Loud(i);
        or_leave(move || if a.0 == 0 { None } else { Some(1) });
    }
    let a = Loud(7);
    let shared = move |x| a.0 + x;
    let sum = once(&shared) + once(&shared);
    note(13);
    drop(shared);
    let a = Loud(8);
    note(Some(sum).map_or(0, move |x| x + a.0));
    unsafe { LOG }
}
