// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use small::{describe, make_variables, repeat, Fields};

#[derive(Clone, Fields, Debug)]
#[note(outside)]
struct Point {
    #[note(first = "a")]
    x: u8,
    #[cfg(any())]
    never: u8,
    #[cfg_attr(all(), note(second))]
    y: [u8; 2],
}

// The parts that a rule finds are between hidden brackets
macro_rules! with_fields {
    ($(#[$attribute:meta])* $visible:vis struct $name:ident { $inner:vis $field:ident: $t:ty }) => {
        $(#[$attribute])*
        $visible struct $name { $inner $field: $t }
    };
}

with_fields! {
    /// One field
    #[derive(Fields)]
    pub struct Single { pub only: u8 }
}

#[repeat(3)]
fn seven() -> u32 {
    7
}

struct Counter;

impl Counter {
    #[repeat(2)]
    pub fn five() -> u32 {
        5
    }
}

fn five() -> u32 {
    50
}

macro_rules! describe_value {
    ($v:expr) => {
        describe!($v * 2)
    };
}

fn main() {
    println!(
        "{:?}",
        describe!(a + b::<'static>(c, 1.5f32, "text", br#"raw"#) -> { x: 'c' } r#type)
    );
    println!(
        "{:?}",
        describe!(if (a) { b.c; #[d] e } else {} x += 0x1fu8 << 3 .. =)
    );
    println!("{:?}", describe_value!(1 + 2));
    let hidden = 1;
    make_variables!(shown);
    println!("{hidden} {shown}");
    println!("{:?}", Point::FIELDS);
    println!("{:?} {}", Single::FIELDS, Single { only: 4 }.only);
    let point = Point { x: 1, y: [2, 3] };
    println!("{:?}", point.clone());
    println!("{} {}", seven(), seven_repeated());
    println!("{} {}", Counter::five(), Counter::five_repeated());
}
