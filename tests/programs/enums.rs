// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Dot,
    Circle(u32),
    Box { w: u16, h: u8 },
}
struct P<T> {
    x: T,
    y: T,
}
impl<T: Copy + core::ops::Add<Output = T>> P<T> {
    fn sum(&self) -> T {
        self.x + self.y
    }
}
fn area(s: Shape) -> u64 {
    match s {
        Shape::Dot => 0,
        Shape::Circle(r) if r > 10 => 1000,
        Shape::Circle(r) => r as u64 * 3,
        Shape::Box { w, h: hh @ 1..=9 } => w as u64 * hh as u64,
        Shape::Box { .. } => 7,
    }
}
pub fn test() -> u64 {
    let p = P { x: 5u8, y: 6 };
    let all = [
        Shape::Dot,
        Shape::Circle(4),
        Shape::Circle(40),
        Shape::Box { w: 300, h: 3 },
        Shape::Box { w: 1, h: 100 },
    ];
    let mut s = p.sum() as u64;
    let mut i = 0;
    while i < all.len() {
        s = s * 31 + area(all[i]);
        i += 1;
    }
    if all[1] == Shape::Circle(4) && all[1] != all[2] {
        s += 1;
    }
    s
}
