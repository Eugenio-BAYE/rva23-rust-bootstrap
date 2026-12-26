// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The parts of a value are dropped if ?, return, break or continue comes before its end
#![no_std]
static mut LOG: u64 = 0;
fn note(x: u64) {
    unsafe { LOG = LOG * 31 + x }
}
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) {
        note(self.0)
    }
}
impl core::ops::Add for Loud {
    type Output = Loud;
    fn add(self, other: Loud) -> Loud {
        Loud(self.0 + other.0)
    }
}
impl Loud {
    fn with(self, other: Loud) -> Loud {
        note(other.0 + 10);
        self
    }
}
struct Three {
    a: Loud,
    b: Option<Loud>,
    c: Loud,
}
fn give(number: u64, missing: u64) -> Option<Loud> {
    if number == missing {
        None
    } else {
        Some(Loud(number))
    }
}
fn three(_a: Loud, _b: Loud, _c: Loud) {
    note(20)
}
fn call(m: u64) -> Option<()> {
    three(give(1, m)?, give(2, m)?, give(3, m)?);
    None
}
fn method(m: u64) -> Option<Loud> {
    Some(give(1, m)?.with(give(2, m)?).with(give(3, m)?))
}
fn tuple(m: u64) -> Option<(Loud, [Loud; 2])> {
    Some((give(1, m)?, [give(2, m)?, give(3, m)?]))
}
fn fields(m: u64) -> Option<Three> {
    Some(Three {
        c: give(1, m)?,
        a: give(2, m)?,
        b: Some(give(3, m)?),
    })
}
fn sum(m: u64) -> Option<Loud> {
    Some(give(1, m)? + give(2, m)? + give(3, m)?)
}
fn assigned(place: Option<usize>) -> Option<()> {
    let mut list = [Loud(1), Loud(2)];
    list[place?] = Loud(3);
    note(21);
    None
}
// The parts that are not finished are dropped before the temporaries, and the variables
// of a block before what is outside
fn none(_from: &Loud) -> Option<Loud> {
    None
}
fn part_and_temporary() -> Option<(Loud, Loud)> {
    let _variable = Loud(1);
    Some((Loud(2), none(&Loud(3))?))
}
fn part_and_guard(missing: Option<bool>) -> Option<(Loud, u64)> {
    let part = |_: u64| Loud(4);
    let value = (
        part(0),
        match (3, Loud(5)) {
            (n, _) if missing? => n,
            _ => 2,
        },
    );
    Some(value)
}
fn in_loop() {
    let mut turn = 0;
    let last = loop {
        turn += 1;
        let t = (Loud(turn), if turn < 3 { continue } else { Loud(7) });
        break (
            t.1,
            if turn < 4 {
                Loud(8)
            } else {
                break (Loud(9), Loud(6));
            },
        );
    };
    note(last.0 .0 + 22);
}

pub fn test() -> u64 {
    // With 4, nothing is missing
    for missing in 1..5 {
        call(missing);
        method(missing);
        tuple(missing);
        if let Some(t) = fields(missing) {
            note(t.a.0 + t.c.0 + t.b.is_some() as u64);
        }
        sum(missing);
        note(23);
    }
    assigned(None);
    assigned(Some(1));
    part_and_temporary();
    part_and_guard(None);
    part_and_guard(Some(true));
    in_loop();
    unsafe { LOG }
}
