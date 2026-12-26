// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
extern crate alloc;
use alloc::{
    alloc::{GlobalAlloc, Layout},
    rc::Rc,
};
use core::cell::Cell;

struct Bump;
static mut HEAP: [u64; 1000] = [0; 1000];
static mut AT: usize = 0;
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let start = (AT + layout.align() - 1) & !(layout.align() - 1);
        AT = start + layout.size();
        (&raw mut HEAP as *mut u8).add(start)
    }
    unsafe fn dealloc(&self, _address: *mut u8, _layout: Layout) {}
}
#[global_allocator]
static BUMP: Bump = Bump;
struct Count<'a>(&'a Cell<u64>);
impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
struct Loud(u64);
static mut DROPS: u64 = 0;
impl Drop for Loud {
    fn drop(&mut self) {
        unsafe { DROPS = DROPS * 10 + self.0 }
    }
}
fn rest() -> &'static i32 {
    &(60 % 7)
}
fn not() -> &'static bool {
    &!true
}
fn order() -> &'static bool {
    &('a' > 'b')
}
fn block() -> &'static i32 {
    &const { 11 }
}
fn use_stack(x: u64) -> u64 {
    let a = [x; 20];
    a.iter().sum()
}
fn first(x: u64) -> u64 {
    x + 1
}
fn second(x: u64) -> u64 {
    x + 2
}
pub fn test() -> u64 {
    let constants = (rest(), not(), order(), block());
    let mut s = use_stack(7);
    s = s * 31 + *constants.0 as u64 + *constants.1 as u64 + *constants.2 as u64;
    s = s * 31 + *constants.3 as u64;
    // A closure that can run once, inside another one
    let count = Cell::new(0);
    {
        let value = Count(&count);
        let inside = || {
            let _x = value;
        };
        let around = || inside();
        around();
    }
    s = s * 31 + count.get();
    // A function behind Rc, and one that its own arguments change
    let shared: Rc<dyn Fn(u64) -> u64> = Rc::new(|x| x + 1);
    s = s * 31 + shared(4) + Rc::new(|x: u64| x * 2)(4);
    let mut function: fn(u64) -> u64 = first;
    s = s * 31
        + function({
            function = second;
            1
        });
    s = s * 31 + function(1);
    let mut total = 0;
    let mut add = |x: u64| total += x;
    add(3);
    add(4);
    s = s * 31 + total;
    // mut a behind a reference
    let (mut a, b) = &(1u8, 2u8);
    a += 1;
    s = s * 31 + a as u64 + *b as u64;
    let c = (&Loud(3), 4).1;
    let _ = &Loud(5);
    s * 31 + c + unsafe { DROPS }
}
