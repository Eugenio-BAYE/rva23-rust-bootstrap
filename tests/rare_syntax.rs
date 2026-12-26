// Syntax that is rare in real sources, for tests/trees.sh. Not a program.
#![allow(unused)]
fn operators() {
    a = b = c; a += b -= c; a || b && c | d ^ e & f == g << h + i * -j as u8;
    a..b; ..b; a..; ..; ..=b; a + 1..=b * 2; x = ..; a as u8 as u16 + 1; -a.b; !a?.c; &&a; &mut &raw const a; &raw mut b;
    a - b - c; a < b; a >= b; a >> b; a >>= b; a as usize <= b; *a = *b; &a[..]; -1.0.sin();
    t.0; t.0.1; t.0.1.2; t.0.a(); t.0 .1; a.b::<c>(d); a::<b>::c; <a>::b; <a as b<c>>::d::<e>(f);
}
fn blocks() {
    if a { b } else if let Some(c) | Other(c) = d && (e || f) { } else { }
    match a { }.b(); if a { b }.c; if a { b } -1; { a } * b; unsafe { a } & b; loop { } (a); while a { } [b];
    match (a {}) { a if b && let c = d => e, 1..=2 | 3.. | ..=4 | -5 => { } _ => { }.g() - 1, #[x] A::B { c, ref mut d, e: f, 0: g, .. } => return, }
    for A { b } in (C { d: 1 }) { } 'a: loop { break 'a b; continue 'a; } 'b: { break 'b; } 'c: while a { } 'd: for a in b..{ }
    if (A { b: 1, c, ..d }) == e { } if a == b { return } while let Some(x) = y.pop() { } let _ = if a { 1 } else { 2 } + 3;
    m!{}; m!{} m![]; m!(a) + 1; m!{}.a(); a::m!(b)?; x = m!{}; ; ;
    let A(b, .., c) = d else { return }; let [a, b @ .., _]: [u8; 3]; let (a,) = (b,); let ((a)) = ((b)); let &mut (ref a, mut b) = c; let &&x = y; let (..) = a; let ((..), (.., b)) = c;
    const { 1 }; let c = const { 2 } + 3; async { a.await }; async move { }; return; return a + b; #[a] b; #[a] { } #[b] let c = d; [#[a] b, c]; f(#[a] b);
    || -> A { b }(); || -> A { b }.c + 1; match a { | b => c, | d | e => f }
    |a| b; || c; |a: u8, (b, c)| -> u8 { d } ; move || a..b; static || a; async move |x| x; |&a, _| a = b; (|| a)(); for<'a> |x: &'a u8| -> u8 { x };
    [a; b]; []; [a]; [a,]; (); (a,); (a, b,); (a); break; r#if.r#else; _ = a; (a, _) = b; { fn f() { } struct S; use a; 1 }
}
fn types<'a, 'b: 'a + 'static, T: ?Sized + 'a, U: for<'c> Fn(&'c u8) -> &'c u8, const N: usize = 3, const M: i8 = { 1 }>(
    a: &'a mut dyn A, b: Box<dyn A + Send + 'a>, c: *const *mut [u8], d: [u8; N + 1], e: (), f: (u8,), g: (u8), h: !, i: impl A + 'a, j: fn(u8, x: u16) -> u8,
    k: unsafe extern "C" fn(...), l: for<'d> fn(&'d u8), m: <T as A>::B, n: A<'a, u8, 3, -1, { N }, C = u8, D: E, F<'a> = G>, o: m!(a), p: &&u8, q: ::a::B, r: Vec<Vec<u8>>, s: Fn(u8, u16) -> u8,
) -> impl for<'e> A<'e> + use<'a, T> where T: A, for<'f> &'f T: B<C = u8>, 'a: 'b, [T]: , { }
pub(crate) struct A; pub(in a::b) struct B(pub u8, pub(super) u8, #[a] pub (u8, u8)); struct C<T> where T: D { a: T, pub b: u8, } struct D<T>(T) where T: E; struct E { } struct F();
union U { a: u8, b: u16 } enum V { } enum W<T> { A = 1, B(T) = 2, C { d: T }, #[x] D, }
pub unsafe trait T1<A = Self>: B + 'static where Self: Sized { const C: u8; const D: u8 = 1; type E: F where Self: G; type H<'a> = u8; fn i(self); fn j(&self) { } fn k(&'a mut self, _: u8); fn l(mut self: Box<Self>); m!(); m!{ } }
auto trait T2 { } trait T3 = A + B where C: D;
default unsafe impl A for B { } impl<T> A<T> { pub const fn a() { } default fn b() { } } unsafe impl<T: B> !C for D<T> where T: E { } impl dyn A + B { } impl <A as B>::C { } impl<'a> A for &'a [u8] { } impl A for (B, C) { } impl<#[a] T> A for T { }
const _: () = (); static mut S: u8 = 0; const fn c() { } async unsafe extern "C" fn d() { } pub extern fn e() { } type G<T> where T: A = B where T: C;
extern "C" { fn f(a: u8, ...); static g: u8; type H; safe fn i(); pub static mut j: u8; } unsafe extern { } extern crate a; extern crate self as b; extern crate c as _;
use a; use a::b as c; use ::d::{self, e::*, f::{g, h as _,},}; use {i, j}; use *; use ::*; use ::{k}; use crate::l; use super::super::m; use self::n;
mod a; mod b { #![c] //! d
    use e; } macro_rules! c { () => { } } macro_rules! d(() => { }); macro e($a:expr) { } macro f { () => { } } m! { } a::m!(b); m![c];
fn union(union: u8, auto: u8, default: u8, raw: u8, safe: u8) { union = auto; default(raw); &raw; &raw.a; safe.b; union { a: 1 }; auto::c; default!(d); macro_rules; }
