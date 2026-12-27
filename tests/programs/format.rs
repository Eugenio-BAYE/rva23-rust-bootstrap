// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::fmt::{self, Write};
struct Buf {
    d: [u8; 4000],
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
#[derive(Debug, Clone, Default)]
struct P {
    x: i32,
    name: &'static str,
    o: Option<(u8, char)>,
}
#[derive(Debug)]
enum E {
    A,
    B(u8, P),
    C { z: [u16; 2] },
}
#[derive(Debug, Clone, PartialEq, Default)]
struct Keywords {
    r#type: u8,
    r#match: (u8, u8),
}
struct H;
impl fmt::Display for H {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad("hé")
    }
}
pub fn test() -> u64 {
    let mut b = Buf { d: [0; 4000], n: 0 };
    let p = P {
        x: -5,
        name: "a\"b\n",
        o: Some((3, 'é')),
    };
    write!(b, "plain").unwrap();
    write!(b, "{{}} {} {:?} {}\n", 42u8, "q\t", true).unwrap();
    let w = 9;
    let pr = 2;
    let name = "zz";
    write!(
        b,
        "[{:5}|{:<5}|{:^5}|{:>5}|{:*^7}|{:05}|{:+}|{:#x}|{:#010b}|{:X}|{:o}]",
        1, 2, 3, 4, "a", -5, 6, 255, 5, 0xabcu32, 8
    )
    .unwrap();
    write!(
        b,
        "[{name:>w$}|{0:1$}|{0:>2$}|{3:.pr$}|{x:.pr$}|{H:-<6}|{H:>5}]",
        7,
        4,
        3,
        "abcdef",
        x = "uvwxyz"
    )
    .unwrap_or(());
    writeln!(
        b,
        "{p:?} {:?} {:#?} {:?}",
        E::A,
        E::B(1, p.clone()),
        E::C { z: [1, 2] }
    )
    .unwrap();
    write!(
        b,
        "{:?} {:?} {:x?} {}",
        "é\u{1}",
        'x',
        [10u8, 200],
        u128::MAX
    )
    .unwrap();
    write!(b, "{} {}", i64::MIN, format_args!("{}{:?}", 1, ())).unwrap();
    // The character before < > or ^ can be } or \\ too
    write!(b, "{:}<5}{:\\<5}{:{<5}{:é>4}{:}{: >3}", 1, 2, 3, 4, 5, 6).unwrap();
    // The text ends after :}
    write!(b, "{:}", 7).unwrap();
    write!(b, "a\0b{:\0<4}{name:\0^w$}{:?}", 1, '\0').unwrap();
    let keywords = Keywords {
        r#type: 1,
        ..Default::default()
    };
    write!(b, "{keywords:?} {}", keywords.clone() == keywords).unwrap();
    let mut h = 0u64;
    for x in &b.d[..b.n] {
        h = h.wrapping_mul(1099511628211) ^ *x as u64;
    }
    h
}
