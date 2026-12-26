// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Types that a later or an outer part of the source gives: the parameters of a closure in a
// Box, impl Trait, the length of an array, and what a closure takes
#![no_std]
extern crate alloc;
use alloc::{boxed::Box, format, rc::Rc, string::String, vec, vec::Vec};
use core::{fmt::Debug, iter::once, mem::size_of_val};

struct Point {
    x: u64,
    y: (u64, u8),
}
struct Field {
    f: Box<dyn Fn(Point) -> u64>,
    g: Option<Box<dyn Fn(&Point) -> u64>>,
}
fn call(f: Rc<dyn Fn(&Point) -> u64>) -> u64 {
    (*f)(&Point { x: 3, y: (1, 2) })
}
fn closures() -> u64 {
    let length: Box<dyn Fn(String) -> usize> = Box::new(|s| s.len());
    let nested: Box<dyn Fn(String) -> Box<dyn Fn(&str) -> usize>> =
        Box::new(|s| Box::new(move |t| t.len() * 10 + s.len()));
    let mut list: Vec<Box<dyn FnMut(&mut Point)>> = Vec::new();
    list.push(Box::new(|p| p.x += 1));
    list.push(Box::new(|p| p.y.0 = p.x));
    let mut p = Point { x: 3, y: (0, 7) };
    for f in &mut list {
        f(&mut p)
    }
    let field = Field {
        f: Box::new(|p| p.x),
        g: Some(Box::new(|p| p.y.0)),
    };
    let mut s = length("abc".into()) + nested("abcd".into())("xy");
    s = s * 31 + call(Rc::new(|p| p.y.0 * 10 + p.x)) as usize;
    s = s * 31 + field.g.unwrap()(&p) as usize;
    s as u64 * 31 + (field.f)(p)
}

fn bytes() -> impl Iterator<Item = u8> {
    [1, 2, 3].into_iter()
}
fn names() -> impl Iterator<Item = impl Debug> {
    [Some(1), None].into_iter()
}
fn two() -> (impl Fn(u64) -> u64, impl Into<u64>) {
    (|x| x + 1, 7u8)
}
trait Maker {
    fn function(&self) -> impl Fn(u64) -> u64;
    fn all(&self, n: u8) -> impl Iterator<Item = u64> + '_;
    fn own(&self) -> Option<impl Debug> {
        Some(3u16)
    }
}
struct Add(u64);
struct Triple;
impl Maker for Add {
    fn function(&self) -> impl Fn(u64) -> u64 {
        let k = self.0;
        move |x| x + k
    }
    fn all(&self, n: u8) -> impl Iterator<Item = u64> + '_ {
        (0..n).map(|x| x as u64 + self.0)
    }
}
impl Maker for Triple {
    fn function(&self) -> impl Fn(u64) -> u64 {
        |x| x * 3
    }
    fn all(&self, n: u8) -> impl Iterator<Item = u64> + '_ {
        vec![1, 2, n as u64].into_iter()
    }
    fn own(&self) -> Option<impl Debug> {
        Some("text")
    }
}
fn use_maker<T: Maker>(t: &T) -> u64 {
    let length = format!("{:?}", t.own()).len() as u64;
    t.function()(3) * 1000 + t.all(4).sum::<u64>() * 10 + length
}
fn hidden_types() -> u64 {
    let (f, x) = two();
    let mut s = bytes().map(|b| b as u64).sum::<u64>() * 31 + f(x.into());
    for name in names() {
        s = s * 31 + format!("{name:?}").len() as u64;
    }
    s = s * 31 + use_maker(&Add(2));
    s * 31 + use_maker(&Triple)
}

fn plus(x: u64) -> u64 {
    x + 1
}
fn functions(i: u64) -> u64 {
    let f = if i == 0 { plus } else { |x| x * 5 };
    let g = match i {
        0 => |x: u64| x * 7,
        1 => plus,
        _ => |x| x + 9,
    };
    f(3) * 100 + g(3)
}
fn lengths() -> u64 {
    let v = vec![1u8, 2, 3];
    let [a, b, c] = v.try_into().unwrap();
    let small: u8 = a * 100 + b * 10 + c;
    let chain = once(1).chain(once(2)).chain([3, 4]);
    small as u64 + chain.map(|x| x as u64).sum::<u64>()
}

struct Loud<'a>(&'a mut u64, u64);
impl Drop for Loud<'_> {
    fn drop(&mut self) {
        *self.0 = *self.0 * 10 + self.1
    }
}
enum OneVariant<'a> {
    Only(Loud<'a>, u64),
}
fn taken_fields() -> u64 {
    let mut log = 0;
    let n = {
        let e = OneVariant::Only(Loud(&mut log, 1), 2);
        let read = || {
            let OneVariant::Only(_, n) = &e;
            *n
        };
        let number = read();
        let take = move || {
            let OneVariant::Only(_first, _) = e;
        };
        take();
        number
    };
    let p = Point { x: 1, y: (2, 3) };
    let r = &p;
    let boxed = Box::new((1u64, 2u64));
    let one_reference = || r.x + r.y.0;
    let two_references = || boxed.0 + boxed.1;
    let sizes = size_of_val(&one_reference) * 100 + size_of_val(&two_references);
    (log * 10 + n) * 10000 + sizes as u64 + one_reference() + two_references()
}

pub fn test() -> u64 {
    let mut s = closures();
    s = s * 31 + hidden_types();
    for i in 0..3 {
        s = s * 31 + functions(i);
    }
    s = s * 31 + lengths();
    s * 31 + taken_fields()
}
