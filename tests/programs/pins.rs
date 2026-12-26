// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// pin!(value) uses super let: the value lives longer than the block of the macro
#![no_std]
use core::pin::{pin, Pin};
static mut LOG: u64 = 0;
fn note(x: u64) {
    unsafe { LOG = LOG.wrapping_mul(31).wrapping_add(x) }
}
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) {
        note(self.0)
    }
}
impl Loud {
    fn number(self: Pin<&Self>) -> u64 {
        self.0
    }
}
struct Holder<'a>(&'a Loud);
fn show(p: Pin<&mut Loud>) -> u64 {
    note(p.0 + 100);
    p.0
}
fn after(first: &Loud, number: u64) -> Loud {
    note(first.0 + 200);
    Loud(number)
}
fn leave(is_early: bool) -> u64 {
    let p = pin!(Loud(1));
    if is_early {
        return show(p);
    }
    let q = pin!(Loud(2));
    show(q) + p.0
}
pub fn test() -> u64 {
    let _before = Loud(3);
    let p = pin!(Loud(4));
    let _between = Loud(5);
    note(p.as_ref().number());
    let p = p.into_ref();
    note(p.number());
    note(show(pin!(Loud(6))));
    note(show(pin!(after(&Loud(7), 8))));
    let q = pin!(after(&Loud(9), 10));
    note(q.0);
    let holder = pin!(Holder(&Loud(11)));
    note(holder.0 .0);
    let either = if q.0 > 3 { pin!(Loud(12)) } else { pin!(Loud(13)) };
    note(either.0);
    for i in 0..3 {
        let one = pin!(Loud(14 + i));
        if i == 1 {
            continue;
        }
        note(one.0 + 300);
    }
    note(leave(true));
    note(leave(false));
    unsafe { LOG }
}
