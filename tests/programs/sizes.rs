// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::cell::*;
use core::cmp::Ordering;
use core::mem::*;
use core::num::*;
use core::ops::*;
use core::ptr::NonNull;
use core::time::Duration;
struct S1 {
    a: u8,
    b: u32,
    c: u16,
}
#[repr(C)]
struct S2 {
    a: u8,
    b: u32,
    c: u16,
}
#[repr(C, packed)]
struct S3 {
    a: u8,
    b: u32,
    c: u16,
}
#[repr(align(64))]
struct S4 {
    a: u8,
}
enum E1 {
    A,
    B,
    C,
}
enum E2 {
    A(u32),
    B(u8),
    C,
}
enum E3 {
    A(bool),
    B,
    C,
    D,
}
#[repr(u16)]
enum E4 {
    A = 5,
    B,
    C,
}
#[repr(C)]
enum E5 {
    A(u8),
    B(u64),
}
enum E6 {
    A = -1,
    B = 200,
}
enum E7 {
    A = 300,
    B,
}
enum E8 {
    A(E1),
    B,
    C,
}
enum Void {}
struct Tail<T: ?Sized> {
    a: u16,
    b: u8,
    c: T,
}
union U1 {
    a: u8,
    b: u32,
}
type T1 = S1;
type T2 = S2;
type T3 = S3;
type T4 = S4;
type T5 = E1;
type T6 = E2;
type T7 = E3;
type T8 = E4;
type T9 = E5;
type T10 = E6;
type T11 = E7;
type T12 = E8;
type T13 = Void;
type T14 = Tail<u32>;
type T15 = Tail<[u32; 3]>;
type T16 = U1;
type T17 = Option<&'static u8>;
type T18 = Option<&'static [u8]>;
type T19 = &'static str;
type T20 = Option<NonZero<u32>>;
type T21 = Option<NonNull<u8>>;
type T22 = Option<char>;
type T23 = Option<bool>;
type T24 = Option<Option<bool>>;
type T25 = Option<u64>;
type T26 = Option<Option<u64>>;
type T27 = Result<u32, ()>;
type T28 = Result<(), core::fmt::Error>;
type T29 = Cell<bool>;
type T30 = Option<Cell<bool>>;
type T31 = MaybeUninit<[u16; 5]>;
type T32 = (u8, u64, u16, u8);
type T33 = Option<Duration>;
type T34 = Duration;
type T35 = Option<Ordering>;
type T36 = &'static dyn core::fmt::Debug;
type T37 = fn(u8) -> u8;
type T38 = Option<fn()>;
type T39 = RefCell<u8>;
type T40 = Option<Range<usize>>;
type T41 = [Option<u16>; 7];
type T42 = u128;
type T43 = Option<u128>;
type T44 = Option<S1>;
type T45 = Option<(u8, bool)>;
type T46 = core::slice::Iter<'static, u32>;
type T47 = Option<core::slice::Iter<'static, u32>>;
type T48 = core::str::Chars<'static>;
type T49 = Option<E2>;
type T50 = Option<Option<Option<char>>>;
type T51 = *const Tail<[u8]>;
type T52 = u8;
type T53 = core::alloc::Layout;
type T54 = Option<core::alloc::Layout>;
type T55 = NonZero<i128>;
type T56 = Result<core::alloc::Layout, core::alloc::LayoutError>;
type T57 = core::fmt::Formatter<'static>;
type T58 = ControlFlow<u8, Void>;

fn add<T>(s: u64) -> u64 {
    return s.wrapping_mul(1000003) ^ (size_of::<T>() * 256 + align_of::<T>()) as u64;
}

// The packing also limits the alignment of a last field without a known size
#[repr(C, packed(2))]
struct PackedEnd<T: ?Sized> {
    first: u8,
    last: ManuallyDrop<T>,
}
fn packed_sizes() -> u64 {
    let numbers = PackedEnd {
        first: 1,
        last: ManuallyDrop::new([2u32; 3]),
    };
    let list: &PackedEnd<[u32]> = &numbers;
    let debug: &PackedEnd<dyn core::fmt::Debug> = &numbers;
    let distance = (&raw const debug.last).cast::<u8>() as usize - &raw const debug.first as usize;
    let sizes = size_of_val(list) * 100 + size_of_val(debug);
    (sizes * 100 + align_of_val(debug) * 10 + distance) as u64
}
pub fn test() -> u64 {
    let mut s = 0;
    s = add::<T1>(s);
    s = add::<T2>(s);
    s = add::<T3>(s);
    s = add::<T4>(s);
    s = add::<T5>(s);
    s = add::<T6>(s);
    s = add::<T7>(s);
    s = add::<T8>(s);
    s = add::<T9>(s);
    s = add::<T10>(s);
    s = add::<T11>(s);
    s = add::<T12>(s);
    s = add::<T13>(s);
    s = add::<T14>(s);
    s = add::<T15>(s);
    s = add::<T16>(s);
    s = add::<T17>(s);
    s = add::<T18>(s);
    s = add::<T19>(s);
    s = add::<T20>(s);
    s = add::<T21>(s);
    s = add::<T22>(s);
    s = add::<T23>(s);
    s = add::<T24>(s);
    s = add::<T25>(s);
    s = add::<T26>(s);
    s = add::<T27>(s);
    s = add::<T28>(s);
    s = add::<T29>(s);
    s = add::<T30>(s);
    s = add::<T31>(s);
    s = add::<T32>(s);
    s = add::<T33>(s);
    s = add::<T34>(s);
    s = add::<T35>(s);
    s = add::<T36>(s);
    s = add::<T37>(s);
    s = add::<T38>(s);
    s = add::<T39>(s);
    s = add::<T40>(s);
    s = add::<T41>(s);
    s = add::<T42>(s);
    s = add::<T43>(s);
    s = add::<T44>(s);
    s = add::<T45>(s);
    s = add::<T46>(s);
    s = add::<T47>(s);
    s = add::<T48>(s);
    s = add::<T49>(s);
    s = add::<T50>(s);
    s = add::<T51>(s);
    s = add::<T52>(s);
    s = add::<T53>(s);
    s = add::<T54>(s);
    s = add::<T55>(s);
    s = add::<T56>(s);
    s = add::<T57>(s);
    s = add::<T58>(s);
    return s * 31 + packed_sizes();
}
