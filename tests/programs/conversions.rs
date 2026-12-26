// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#![feature(ptr_metadata)]
extern crate alloc;
use alloc::rc::Rc;
use alloc::{
    alloc::{GlobalAlloc, Layout},
    boxed::Box,
    string::String,
};
use core::{cell::RefCell, fmt::Debug};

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
#[repr(i8)]
#[derive(Clone, Copy)]
enum E8 {
    A = -3,
    B = 4,
}
#[repr(u64)]
enum U {
    A = 0xffff_ffff_ffff_fff0,
}
trait T {
    fn n(&self) -> u64;
}
impl T for i32 {
    fn n(&self) -> u64 {
        *self as u64 + 40
    }
}
mod inside {
    pub struct Name(pub u8);
    impl Name {
        fn size(&self) -> u64 {
            1
        }
        pub fn own_size(&self) -> u64 {
            self.size()
        }
    }
}
trait Size {
    fn size(&self) -> u64;
}
impl Size for inside::Name {
    fn size(&self) -> u64 {
        2
    }
}
struct Items<I>(I);
impl<I: Iterator<Item = u8>> Items<I> {
    fn size(&self) -> u64 {
        3
    }
}
impl<I> Size for Items<I> {
    fn size(&self) -> u64 {
        4
    }
}
trait Both: T + Debug {}
impl Both for i32 {}
// The type of the value is not the type that the call expects: RefCell<dyn Debug> has no
// known size
fn inside_cell() -> usize {
    let shared: Rc<RefCell<dyn Debug>> = Rc::new(RefCell::new(5u8));
    let text = alloc::format!("{:?}", shared.borrow());
    text.len()
}
fn to_parent(value: &dyn Both) -> u64 {
    let parent: &dyn T = value;
    parent.n()
}
fn size_from_table(value: &dyn Debug) -> usize {
    core::ptr::metadata(value).size_of()
}
pub fn test() -> u64 {
    let wide = E8::A as i128 as u128;
    let mut s = (wide >> 64) as u64 ^ (U::A as i128 >> 64) as u64 ^ E8::B as u64;
    let f: Box<dyn Fn() -> i64> = Box::new(|| -1);
    s = s * 31 + f() as u64;
    let i: Box<dyn Iterator<Item = u8>> = Box::new([1, 2, 3].into_iter());
    s = s * 31 + i.map(|x| x as u64).sum::<u64>();
    let text = String::from("hey");
    let chosen = if s > 1 { &text } else { "abcde" };
    s = s * 31 + chosen.len() as u64;
    let name = inside::Name(1);
    s = s * 31 + name.size() + name.own_size() * 5;
    s = s * 31 + Items([1u8].into_iter()).size() + Items([1u16].into_iter()).size() * 7;
    let d: &dyn Debug = &5;
    s = s * 31 + alloc::format!("{d:?}").len() as u64;
    let t: Box<dyn T> = Box::new(4);
    s = s * 31 + t.n();
    s = s * 31 + inside_cell() as u64 + to_parent(&6) * 3;
    s = s * 31 + size_from_table(&7u16) as u64;
    s * 31 + (i64::MIN / 7) as u64 + (-9i8 / -1) as u64
}
