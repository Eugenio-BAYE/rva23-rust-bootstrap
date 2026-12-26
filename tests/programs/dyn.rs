// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
trait Animal {
    fn legs(&self) -> u64;
    fn name(&self) -> &str {
        "none"
    }
    fn grow(&mut self, _n: u64) {}
    fn new() -> Self
    where
        Self: Sized;
}
trait Loud: Animal {
    fn cry(&self) -> u64;
}
struct Dog(u64);
struct Bird {
    a: u8,
    b: u32,
}
impl Animal for Dog {
    fn legs(&self) -> u64 {
        self.0
    }
    fn name(&self) -> &str {
        "dog"
    }
    fn grow(&mut self, n: u64) {
        self.0 += n;
    }
    fn new() -> Self {
        Dog(4)
    }
}
impl Animal for Bird {
    fn legs(&self) -> u64 {
        self.a as u64
    }
    fn new() -> Self {
        Bird { a: 2, b: 9 }
    }
}
impl Loud for Dog {
    fn cry(&self) -> u64 {
        77
    }
}
impl Loud for Bird {
    fn cry(&self) -> u64 {
        self.b as u64
    }
}
fn sum(all: &[&dyn Animal]) -> u64 {
    let mut s = 0;
    for a in all {
        s = s * 10 + a.legs() + a.name().len() as u64;
    }
    s
}
fn up(l: &dyn Loud) -> &dyn Animal {
    l
}
fn call(f: &dyn Fn(u32, u32) -> u32) -> u32 {
    f(3, 4)
}
fn call_mut(f: &mut dyn FnMut(u32)) {
    f(1);
    f(2);
}
struct W<T: ?Sized> {
    n: u16,
    t: T,
}
pub fn test() -> u64 {
    let mut d = Dog::new();
    let b = Bird::new();
    {
        let m: &mut dyn Animal = &mut d;
        m.grow(3);
    }
    let mut s = sum(&[&d, &b]);
    let l: [&dyn Loud; 2] = [&d, &b];
    for x in l {
        s = s * 100 + x.cry() + x.legs() + up(x).legs();
    }
    let k = 5;
    s = s * 100 + call(&|a, b| a * b + k) as u64 + call(&|a, _| a) as u64;
    let mut t = 0;
    call_mut(&mut |x| t += x);
    s += t as u64;
    let w: &W<[u8]> = &W {
        n: 3,
        t: [1u8, 2, 3],
    };
    s = s * 100 + core::mem::size_of_val(w) as u64 + w.t.len() as u64 + w.n as u64;
    let w: &W<dyn Animal> = &W { n: 3, t: Dog(8) };
    s = s * 100 + core::mem::size_of_val(w) as u64 + w.t.legs();
    s
}
