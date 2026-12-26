// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::fmt::{self, Write};
struct Buf {
    d: [u8; 6000],
    n: usize,
}
impl Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            self.d[self.n] = b;
            self.n += 1;
        }
        Ok(())
    }
}
struct Mix(u64);
impl Mix {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn double(&mut self) -> f64 {
        let n = self.next();
        match n % 11 {
            0 => 0.0,
            1 => -0.0,
            2 => f64::INFINITY,
            3 => f64::NEG_INFINITY,
            4 => f64::NAN,
            5 => f64::from_bits(self.next() >> 13),
            6 => (self.next() % 100) as f64 / 4.0 - 10.0,
            7 => f64::from_bits(self.next()),
            8 => 1.0 + (self.next() % 8) as f64 * f64::EPSILON,
            _ => f64::from_bits(
                self.next() & 0x800f_ffff_ffff_ffff | (1000 + self.next() % 60) << 52,
            ),
        }
    }
    fn single(&mut self) -> f32 {
        let n = self.next();
        match n % 9 {
            0 => -0.0,
            1 => f32::INFINITY,
            2 => f32::NAN,
            3 => f32::from_bits(self.next() as u32 >> 9),
            4 => f32::from_bits(self.next() as u32),
            5 => (self.next() % 50) as f32 * 0.5,
            _ => f32::from_bits(
                self.next() as u32 & 0x807f_ffff | (100 + self.next() as u32 % 50) << 23,
            ),
        }
    }
}
static mut H: u64 = 7;
fn add(x: u64) {
    unsafe {
        H = (H ^ x).wrapping_mul(1099511628211).rotate_left(23);
    }
}
fn d(x: f64) {
    add(if x.is_nan() { 1 } else { x.to_bits() });
}
fn s(x: f32) {
    add(if x.is_nan() { 1 } else { x.to_bits() as u64 });
}
const PI: f64 = 3.141592653589793238462643383279;
const TABLE: [f32; 4] = [1.5, 0.1, 1e-40, 3.4028234e38];
pub fn test() -> u64 {
    let mut m = Mix(88172645463325252);
    let mut b = Buf { d: [0; 6000], n: 0 };
    for _ in 0..300 {
        let (x, y, z) = (m.double(), m.double(), m.double());
        d(x + y);
        d(x - y);
        d(x * y);
        d(x / y);
        d(-x);
        if (x / y).abs() < 1e30 {
            d(x % y);
        }
        add((x < y) as u64
            | ((x <= y) as u64) << 1
            | ((x == y) as u64) << 2
            | ((x != y) as u64) << 3
            | ((x > y) as u64) << 4
            | ((x >= y) as u64) << 5);
        s(x as f32);
        add(x as i64 as u64);
        add(x as u64);
        add(x as u32 as u64);
        add(x as i8 as u64);
        let w = x as i128;
        add(w as u64 ^ (w >> 64) as u64);
        add((x as u128 >> 64) as u64);
        d(x.max(y));
        d(x.min(z));
        d(x.copysign(z));
        d(x.abs());
        let (p, q) = (m.single(), m.single());
        s(p + q);
        s(p - q);
        s(p * q);
        s(p / q);
        if (p / q).abs() < 1e9 {
            s(p % q);
        }
        d(p as f64);
        add(p as i32 as u64);
        add(p as u16 as u64);
        add((p < q) as u64);
        let n = m.next();
        d(n as f64);
        d(n as i64 as f64);
        s(n as f32);
        s(n as i64 as f32);
        d(n as i32 as f64);
        s((n as u128 * n as u128) as f32);
        d((n as i128 * -(n as u32 as i128)) as f64);
    }
    d(PI);
    for x in TABLE {
        s(x);
    }
    d(1.7976931348623157E+308_f64);
    d(4.9e-324);
    d(2.4703282292062327e-324);
    d(0.1 + 0.2);
    d(123456789012345678901234567890.0);
    d(9007199254740993.0);
    s(16777217.0);
    s(1_0.2_5e-1);
    d(5f64);
    s(7f32);
    d(2.2250738585072011e-308);
    write!(
        b,
        "{} {:?} {:.3} {:e} {} {} {:?} {:08.2} {:+}",
        PI,
        1.0f64,
        PI,
        1234.5f64,
        1e21f64,
        f32::MIN_POSITIVE,
        1e-7f64,
        -3.14159f32,
        0.1f32 as f64
    )
    .unwrap();
    write!(
        b,
        " {:?} {:?} {} {}",
        f64::NAN,
        -f64::INFINITY,
        f64::MAX,
        5e-324f64
    )
    .unwrap();
    for t in [
        "3.25",
        "1e10",
        "-0.1",
        "1.7976931348623157e308",
        "2.2250738585072011e-308",
        "123456789.123456789",
        "nan",
        "x",
    ] {
        match t.parse::<f64>() {
            Ok(x) => d(x),
            Err(_) => add(5),
        }
        if let Ok(x) = t.parse::<f32>() {
            s(x)
        }
    }
    for x in &b.d[..b.n] {
        add(*x as u64);
    }
    unsafe { H }
}
