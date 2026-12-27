// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A function with more than 1 MB of machine code: its jumps need two instructions

macro_rules! step {
    ($sum:ident $number:ident) => {
        if $number % 7 == 3 {
            $sum = $sum.wrapping_mul(31).rotate_left(5) ^ $number;
        } else {
            $sum = $sum.wrapping_add($number * 3);
        }
        $number += 1;
    };
}
macro_rules! eight {
    ($name:ident $sum:ident $number:ident) => {
        $name!($sum $number); $name!($sum $number); $name!($sum $number); $name!($sum $number);
        $name!($sum $number); $name!($sum $number); $name!($sum $number); $name!($sum $number);
    };
}
macro_rules! steps_64 {
    ($sum:ident $number:ident) => { eight!(step $sum $number); eight!(step $sum $number);
        eight!(step $sum $number); eight!(step $sum $number); eight!(step $sum $number);
        eight!(step $sum $number); eight!(step $sum $number); eight!(step $sum $number); };
}
macro_rules! steps_512 {
    ($sum:ident $number:ident) => { eight!(steps_64 $sum $number); };
}

fn large(turns: u64) -> u64 {
    let mut sum = 0u64;
    let mut number = 0u64;
    let mut turn = 0;
    // The jump to the start of the loop goes over all the steps
    while turn < turns {
        turn += 1;
        if turn == 2 {
            continue;
        }
        eight!(steps_512 sum number);
    }
    sum
}

fn main() {
    println!("{} {} {}", large(0), large(1), large(4));
}
