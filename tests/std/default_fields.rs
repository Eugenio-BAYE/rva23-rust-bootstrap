// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Default values that are written in the fields of a struct or of an enum

#![feature(default_field_values)]

use std::fmt::Debug;

const START: usize = 2;

#[derive(Debug, Default, Clone)]
struct Options<T> {
    name: &'static str = "none",
    list: Vec<T> = Vec::new(),
    count: usize = START + size_of::<T>(),
    extra: Option<Box<T>> = None,
    last: u8,
}

#[derive(Debug, Default)]
enum Output {
    #[allow(dead_code)]
    Json { pretty: bool },
    #[default]
    Human {
        short: bool = true,
        width: Option<u16> = Some(80),
        color: u8 = 9,
    },
}

struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
struct Pair {
    left: Noisy = Noisy("left"),
    right: Noisy = Noisy("right"),
}

// More fields than the bits of a u64
#[derive(Clone)]
struct Large {
    f0: u8 = 0,
    f1: u8 = 1,
    f2: u8 = 2,
    f3: u8 = 3,
    f4: u8 = 4,
    f5: u8 = 5,
    f6: u8 = 6,
    f7: u8 = 7,
    f8: u8 = 8,
    f9: u8 = 9,
    f10: u8 = 10,
    f11: u8 = 11,
    f12: u8 = 12,
    f13: u8 = 13,
    f14: u8 = 14,
    f15: u8 = 15,
    f16: u8 = 16,
    f17: u8 = 17,
    f18: u8 = 18,
    f19: u8 = 19,
    f20: u8 = 20,
    f21: u8 = 21,
    f22: u8 = 22,
    f23: u8 = 23,
    f24: u8 = 24,
    f25: u8 = 25,
    f26: u8 = 26,
    f27: u8 = 27,
    f28: u8 = 28,
    f29: u8 = 29,
    f30: u8 = 30,
    f31: u8 = 31,
    f32: u8 = 32,
    f33: u8 = 33,
    f34: u8 = 34,
    f35: u8 = 35,
    f36: u8 = 36,
    f37: u8 = 37,
    f38: u8 = 38,
    f39: u8 = 39,
    f40: u8 = 40,
    f41: u8 = 41,
    f42: u8 = 42,
    f43: u8 = 43,
    f44: u8 = 44,
    f45: u8 = 45,
    f46: u8 = 46,
    f47: u8 = 47,
    f48: u8 = 48,
    f49: u8 = 49,
    f50: u8 = 50,
    f51: u8 = 51,
    f52: u8 = 52,
    f53: u8 = 53,
    f54: u8 = 54,
    f55: u8 = 55,
    f56: u8 = 56,
    f57: u8 = 57,
    f58: u8 = 58,
    f59: u8 = 59,
    f60: u8 = 60,
    f61: u8 = 61,
    f62: u8 = 62,
    f63: u8 = 63,
    f64: u8 = 64,
    f65: u8 = 65,
    f66: u8 = 66,
    f67: u8 = 67,
    f68: u8 = 68,
    f69: u8 = 69,
}

fn options<T: Debug>(value: T) -> Options<T> {
    Options {
        extra: Some(Box::new(value)),
        last: 1,
        ..
    }
}

fn main() {
    println!("{:?}", options(5u32));
    println!("{:?}", options("text"));
    let mut first: Options<u16> = Options::default();
    first.list.push(7);
    let second = Options {
        name: "second",
        ..first.clone()
    };
    println!("{first:?} {second:?}");
    println!(
        "{:?} {:?}",
        Output::default(),
        Output::Human {
            color: 3,
            short: false,
            ..
        }
    );

    let pair = Pair {
        left: Noisy("other"),
        ..
    };
    println!("{} {}", pair.left.0, pair.right.0);
    drop(pair);

    let large = Large {
        f69: 1,
        f3: 100,
        ..
    };
    let copy = Large {
        f68: 2,
        f69: 3,
        ..large.clone()
    };
    println!("{} {} {} {}", large.f3, large.f64, large.f68, large.f69);
    println!("{} {} {} {}", copy.f3, copy.f64, copy.f68, copy.f69);
}
