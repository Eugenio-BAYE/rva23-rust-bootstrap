// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Names that are easy to confuse. Only compared with rustc, never run

#![no_std]
#![feature(decl_macro)]
#![allow(warnings)]

pub struct One(pub u32);
pub struct Empty;
pub const LIMIT: u32 = 3;
pub static PLACE: u32 = 4;
pub enum Choice { A, B(u32), C { x: u32 } }
use self::Choice::*;

macro_rules! hidden {
    ($e:expr) => {{ let x = 1u32; let y = $e; x + y + $e }};
}
macro_rules! named {
    ($n:ident, $e:expr) => {{ let $n = 1u32; let x = 2u32; $e + $n + x }};
}
macro_rules! nested {
    ($e:expr) => { hidden!({ let x = $e; hidden!(x) + x }) };
}
macro_rules! function {
    ($n:ident, $t:ident) => { fn $n<T, $t>(x: T, y: $t) -> (T, $t) { let z: (T, $t) = (x, y); z } };
}
function!(make, U);
macro two($e:expr) {{ let x = LIMIT; helper(x) + $e }}
fn helper(x: u32) -> u32 { x }

fn contexts(x: u32) -> u32 {
    let a = hidden!(x);
    let b = named!(z, z + x);
    let x = nested!(x + a) + b;
    let y = two!(x);
    hidden!(hidden!(x + y))
}

fn hides(x: u32) -> u32 {
    let y = x;
    let x = x + y;
    { let x = x * 2; let y = x; }
    let x = { let y = x; y + x };
    if let Some(x) = Some(x) && x > 1 { return x; } else { let z = x; }
    while let Some(y) = Some(x) { let x = y; return x + y; }
    for x in x..y { let y = x; }
    let f = |y: u32, z| { let x = y + z; x };
    let g = |x| x;
    match x {
        LIMIT => x,
        y @ 5 => y + x,
        x if x > 3 => x,
        y => f(y, x) + g(y),
    };
    match (B(x), y) {
        (A, x) => x,
        (B(y), _) if y > x => y,
        (B(x) | C { x }, y) => x + y,
    }
}

fn after_arm(x: u32, y: u32) -> u32 {
    let f = |x: u32| x;
    let r = match y { x => x };
    let s = if let y = x { y } else { y };
    for y in 0..x { }
    while let y = x { break; }
    x + y + r + s
}

fn inside(a: u32) -> u32 {
    const LIMIT: u32 = 7;
    let c = 1u32;
    static c2: u32 = 8;
    fn helper(b: u32) -> u32 { b + LIMIT + PLACE + c2 }
    struct One { x: u32 }
    impl One { fn new(x: u32) -> Self { let LIMIT = x else { return One { x } }; One { x } } }
    {
        const LIMIT: u32 = 9;
        fn helper(b: u32) -> u32 { b + LIMIT }
        let r = helper(LIMIT);
        mod deep {
            pub const LIMIT: u32 = 1;
            pub fn f(x: u32) -> u32 { x + LIMIT + super::LIMIT + super::rare() }
        }
        let q = deep::f(r);
    }
    match a { LIMIT => 1, PLACE2 => PLACE2 }
}

// The item is found before the variable that is outside of its block
fn block_first(value: u32) -> u32 {
    let r = {
        fn value() -> u32 { 5 }
        value()
    };
    let value = value + r;
    { use self::helper as value; value(3) };
    value
}

fn rare() -> u32 { 1 }

fn hidden_items(x: u32) {
    const x2: u32 = 2;
}

struct Pair<T, const N: usize>([T; N]);
impl<T: Clone, const N: usize> Pair<T, N> {
    const M: usize = N + 1;
    fn get<U>(&self, N2: U) -> Pair<T, N> { let r: Pair<T, N> = Self(self.0.clone()); r }
    fn put<U: Into<T>>(self, u: U) where T: From<U> { let Self(list) = self; }
}

trait Shape { type Side; const COUNT: u32; fn side(&self) -> Self::Side; fn new() -> Self where Self: Sized; }
impl Shape for One {
    type Side = u32;
    const COUNT: u32 = LIMIT;
    fn side(&self) -> Self::Side { self.0 + Self::COUNT + <Self as Shape>::COUNT }
    fn new() -> Self { Self(1) }
}
fn call<S: Shape>(s: S) -> S::Side { let x: <S as Shape>::Side = Shape::side(&s); let y = <S as Shape>::side(&s); x }

pub mod a {
    pub mod str { pub fn from() { } }
    pub mod b {
        use super::str;
        pub fn f(s: &str) -> u32 { str::from(); let r = u32::MAX; super::super::rare() + self::g() + crate::a::b::g() }
        fn g() -> u32 { super::super::LIMIT + ::core::primitive::u32::MIN }
    }
}
