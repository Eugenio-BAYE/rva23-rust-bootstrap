// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A | B if let c = d: the body reads c with each choice, and each value is dropped once

struct Loud(u32);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("  drop {}", self.0);
    }
}

enum Operand {
    Copy(u32),
    Move(u32),
    Pair(u32, u32),
    Owned(Loud),
    Other,
}

fn find(operand: &Operand, known: Option<(u32, u64)>) -> u64 {
    match operand {
        Operand::Copy(place) | Operand::Move(place)
            if let Some((other, value)) = known
                && other == *place =>
        {
            value
        }
        _ => 1000,
    }
}

fn even(number: u32) -> Option<Loud> {
    if number % 2 == 0 {
        Some(Loud(number))
    } else {
        None
    }
}

fn owned(operand: Operand) -> String {
    match operand {
        Operand::Copy(n) | Operand::Move(n) | Operand::Pair(n, _) | Operand::Pair(_, n)
            if let Some(loud) = even(n)
                && let Some(second) = even(n / 2) =>
        {
            format!("{} {} {}", n, loud.0, second.0)
        }
        Operand::Owned(loud) => format!("owned {}", loud.0),
        _ => String::from("other"),
    }
}

fn first_large(list: &[(u32, u32)]) -> u32 {
    for pair in list {
        match *pair {
            (n, 0) | (0, n) if let Some(rest) = n.checked_sub(10) => return rest,
            (1 | 2, n) | (n, 1 | 2)
                if (n > 3)
                    && let Some(rest) = n.checked_sub(5) =>
            {
                let add = |more: u32| rest + more;
                return add(100);
            }
            _ => continue,
        }
    }
    0
}

fn main() {
    for operand in [Operand::Copy(20), Operand::Move(20), Operand::Other] {
        let same = find(&operand, Some((20, 7)));
        let other = find(&operand, Some((21, 7)));
        println!("{same} {other} {}", find(&operand, None));
    }
    let list = [
        Operand::Copy(4),
        Operand::Move(8),
        Operand::Copy(6),
        Operand::Move(3),
        Operand::Pair(4, 1),
        Operand::Pair(1, 4),
        Operand::Pair(6, 12),
        Operand::Pair(3, 5),
        Operand::Owned(Loud(77)),
        Operand::Other,
    ];
    for operand in list {
        println!("{}", owned(operand));
    }
    println!("{}", first_large(&[(3, 3), (0, 9), (0, 15)]));
    println!("{}", first_large(&[(12, 0)]));
    println!("{}", first_large(&[(9, 2)]));
    println!("{}", first_large(&[(1, 9), (0, 11)]));
    println!("{}", first_large(&[(1, 1)]));
}
