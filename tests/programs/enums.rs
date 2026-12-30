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
// The comparisons that derive writes: first the numbers of the variants, then the fields
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    High = 5,
    Low = -5,
    Middle = 0,
}
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Size {
    Unknown,
    Exact(f64),
    Between { low: i8, high: f64 },
    Infinite,
}
fn order_number(order: Option<core::cmp::Ordering>) -> u64 {
    match order {
        None => 3,
        Some(order) => (order as i8 + 1) as u64,
    }
}
fn comparisons() -> u64 {
    let levels = [Level::High, Level::Low, Level::Middle];
    let sizes = [
        Size::Unknown,
        Size::Exact(1.5),
        Size::Exact(f64::NAN),
        Size::Between { low: -1, high: 2.0 },
        Size::Between { low: -1, high: 1.0 },
        Size::Infinite,
    ];
    let mut s: u64 = 7;
    for a in levels {
        for b in levels {
            s = s.wrapping_mul(31) + (a == b) as u64 * 8 + (a.cmp(&b) as i8 + 1) as u64;
            s = s.wrapping_mul(31) + order_number(a.partial_cmp(&b));
        }
    }
    for a in sizes {
        for b in sizes {
            s = s.wrapping_mul(31) + (a == b) as u64 * 8 + order_number(a.partial_cmp(&b));
        }
    }
    s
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
    s ^ comparisons()
}
