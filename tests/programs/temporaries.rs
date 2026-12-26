// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// When the values without a name are dropped. It is not the same with the edition 2021 and
// with the edition 2024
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
fn number(l: &Loud) -> Option<u64> {
    if l.0 < 5 {
        Some(l.0)
    } else {
        None
    }
}
fn triple(x: u64) -> u64 {
    x * 3
}

// let x = &value in a branch: the value lives as long as x
fn branches(i: u64) {
    let _before = Loud(20);
    let x = if i == 0 {
        &Loud(1)
    } else if i == 1 {
        let _inside = Loud(21);
        &Loud(2)
    } else {
        match i {
            2 => &Loud(3),
            3 => return,
            _ => &Loud(4),
        }
    };
    let _after = Loud(22);
    note(x.0 + 10);
}
fn labeled(i: u64) {
    let outside = Loud(23);
    let x = 'a: {
        if i == 0 {
            break 'a &outside;
        }
        &Loud(5)
    };
    note(x.0 + 10);
}
// The places of numbers must also stay
fn numbers(i: u64) -> u64 {
    let x: &[u64] = match i {
        0 => &[triple(i + 5), 2],
        1 => &[triple(i + 9)],
        _ => &[],
    };
    let y = if i == 1 { &triple(7) } else { &triple(8) };
    let other = [triple(1), triple(2), triple(3), triple(4)];
    x.iter().sum::<u64>() * 100 + *y + other[i as usize]
}

fn conditions(i: u64) {
    if let Some(x) = number(&Loud(i)) {
        note(x + 10)
    } else if let Some(y) = number(&Loud(i - 5)) {
        note(y + 20)
    } else {
        note(30)
    }
    note(31);
}
fn last_value() -> u64 {
    let _inside = Loud(6);
    number(&Loud(1)).unwrap_or(0)
}
fn last_in_block() {
    let x = {
        let _inside = Loud(7);
        number(&Loud(2)).unwrap_or(0)
    };
    note(x + 10);
}

pub fn test() -> u64 {
    let mut s = 0;
    for i in 0..5 {
        branches(i);
        s = s * 31 + numbers(i.min(3));
    }
    labeled(0);
    labeled(1);
    conditions(1);
    conditions(6);
    conditions(12);
    note(last_value());
    last_in_block();
    let nothing = [Loud(8); 0];
    note(9 + nothing.len() as u64);
    s ^ unsafe { LOG }
}
