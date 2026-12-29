// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The place of the value in an Option. The library finds it with offset_of!(Self, Some.0)
#![feature(offset_of_enum)]

use std::mem::offset_of;

fn show<T>(name: &str, value: Option<T>) {
    let start = &raw const value as usize;
    let place = |inside: &T| inside as *const T as usize - start;
    let slice = value.as_slice();
    println!(
        "{name}: {:?} {} {}",
        value.as_ref().map(place),
        offset_of!(Option<T>, Some.0),
        slice.len()
    );
    if let [inside] = slice {
        println!(
            "same place: {}",
            Some(place(inside)) == value.as_ref().map(place)
        );
    }
}

struct Pair {
    _first: u64,
    second: [u16; 4],
}

#[repr(C)]
enum Shape {
    _Empty,
    _Round { _size: u32, center: Pair },
    _Text(u8, String),
}

fn main() {
    show("u8", Some(3u8));
    show("u64", Some(3u64));
    show("u128", Some(3u128));
    show("char", Some('a'));
    show("&str", Some("text"));
    show("String", Some("text".to_string()));
    show("nothing", None::<String>);
    println!(
        "{:?} {:?}",
        Some(3u8).as_slice(),
        Some("text".to_string()).as_slice()
    );
    println!("{}", offset_of!(Shape, _Round.center));
    println!(
        "{}",
        offset_of!(Shape, _Round.center.second) - offset_of!(Pair, second)
    );
    println!("{}", offset_of!(Shape, _Text.1));
}
