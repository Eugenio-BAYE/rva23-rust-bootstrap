// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
extern crate alloc;
use alloc::alloc::{GlobalAlloc, Layout};
use alloc::rc::Rc;
use alloc::vec::Vec;

struct Bump;
static mut HEAP: [u64; 100] = [0; 100];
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

trait Pair {
    fn sum(self) -> u64;
}
impl<A: Into<u64>, B: Into<u64>> Pair for (A, B) {
    fn sum(self) -> u64 {
        self.0.into() + self.1.into()
    }
}
struct Pairs<I>(I);
// When Pairs::new is found, I is not known, then I::Item: Pair can be true or false
impl<I: Iterator> Pairs<I>
where
    I::Item: Pair,
{
    fn new(items: I) -> Self {
        Pairs(items)
    }
    fn total(self) -> u64 {
        self.0.map(|pair| pair.sum()).sum()
    }
}
fn pairs_of<T: Iterator<Item = (u8, u16)>>(items: T) -> Pairs<T> {
    Pairs::new(items)
}

// A question about a tuple is the same question about its parts, that are not known
trait Make<T> {
    fn make(&self) -> T;
}
struct Maker;
impl Make<u32> for Maker {
    fn make(&self) -> u32 {
        6
    }
}
impl Make<u8> for Maker {
    fn make(&self) -> u8 {
        2
    }
}
macro_rules! make_tuples {
    ($($($name:ident)*;)*) => { $(
        impl<$($name),*> Make<($($name,)*)> for Maker where $(Maker: Make<$name>),* {
            fn make(&self) -> ($($name,)*) {
                ($(<Maker as Make<$name>>::make(self),)*)
            }
        }
    )* };
}
make_tuples! { A; A B; A B C; A B C D; A B C D E; A B C D E F; }
fn made<T>() -> T
where
    Maker: Make<T>,
{
    let value = Maker.make();
    value
}

// The bound of List<B, Self::Size> says nothing about Self
trait Length {
    type Size;
}
struct List<T, S>(T, S);
trait Sequence {
    fn first(&self) -> u64;
}
impl<T: Copy + Into<u64>> Sequence for List<T, u8> {
    fn first(&self) -> u64 {
        self.0.into() + self.1 as u64
    }
}
impl Length for u32 {
    type Size = u8;
}
trait User: Length + Sized {
    fn first_of<B>(self, list: List<B, Self::Size>) -> u64
    where
        List<B, Self::Size>: Sequence,
        Self::Size: Copy,
    {
        list.first()
    }
}
impl User for u32 {}

// Rc<_, _> is enough to know that &name can be a &str
struct Named {
    name: Rc<str>,
}
fn size_of_name(name: &str) -> Option<usize> {
    Some(name.len())
}
fn named(text: &str) -> Option<(usize, Named)> {
    let name = Rc::from(text);
    size_of_name(&name).map(|size| (size, Named { name }))
}

// Only the parameter of the last field loses its size
struct Aligned<B: ?Sized, T> {
    _align: [T; 0],
    bytes: B,
}
static BYTES: &Aligned<[u8], u32> = &Aligned {
    _align: [],
    bytes: *b"abcde",
};

fn all_bytes(value: u16, is_little: bool) -> u64 {
    let sum = |bytes: &[u8]| bytes[0] as u64 * 1000 + bytes[bytes.len() - 1] as u64;
    sum(&if is_little {
        value.to_le_bytes()
    } else {
        value.to_be_bytes()
    })
}

fn with_default(first: u64, state: Vec<u8>) -> u64 {
    first + state.len() as u64
}

// Each question about Next<T> asks two questions about T: 2^32 questions here, if the
// answers are not kept
struct Next<T>(core::marker::PhantomData<T>);
struct Zero;
trait Number {
    fn number() -> u64;
}
trait Even {}
impl Number for Zero {
    fn number() -> u64 {
        0
    }
}
impl Even for Zero {}
impl<T: Number + Even> Number for Next<T> {
    fn number() -> u64 {
        T::number() + 1
    }
}
impl<T: Number + Even> Even for Next<T> {}
type Next4<T> = Next<Next<Next<Next<T>>>>;
type Next16<T> = Next4<Next4<Next4<Next4<T>>>>;

fn same_address(value: &u64, other: &u64) -> bool {
    let address: *const u64 = value;
    address == value && address != other
}

pub fn test() -> u64 {
    let pairs = [(1u8, 300u16), (2, 500)];
    let (small, (large, last)): (u8, (u32, u8)) = made();
    let (size, named) = named("name").unwrap();
    let mut result = pairs_of(pairs.into_iter()).total();
    result = result * 10 + small as u64 + large as u64 + last as u64;
    result = result * 100 + 7u32.first_of(List(b'a', 4));
    result = result * 10 + size as u64 + named.name.len() as u64;
    result = result * 10 + BYTES.bytes.len() as u64 + BYTES.bytes[4] as u64;
    result = result * 10 + all_bytes(0x102, true) + all_bytes(0x305, false);
    result = result * 10 + with_default(3, <_>::default());
    result * 100 + Next16::<Next16<Zero>>::number() + same_address(&result, &small.into()) as u64
}
