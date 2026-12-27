// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Ways to leave a function or a try block before its end

#![feature(try_blocks, try_trait_v2, yeet_expr)]
#![allow(incomplete_features)]

#[derive(Debug)]
struct Problem(String);
impl From<&str> for Problem {
    fn from(text: &str) -> Problem {
        Problem(text.to_string())
    }
}
struct Noisy(u32);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn small(n: u32) -> Result<u32, Problem> {
    let _noisy = Noisy(n);
    if n > 3 {
        do yeet "too big";
    }
    Ok(n)
}
fn even(n: u32) -> Option<u32> {
    if n % 2 == 1 {
        do yeet;
    }
    Some(n)
}
fn never(n: u32) -> Result<(), Problem> {
    do yeet Problem(format!("never {n}"));
}

// The type of the block only comes from its ?
fn next_number(text: &str) -> Result<u32, String> {
    let next = try {
        let n = text.parse::<u32>()?;
        n + 1
    };
    next.map_err(|problem| problem.to_string())
}
fn both(left: Option<u8>, right: Option<u8>) -> bool {
    let block = try {
        let _noisy = Noisy(100);
        left?;
        right?;
    };
    block.is_some()
}
// The ? of a closure is for the closure, not for the block around it
fn inside_closure(texts: &[&str]) -> Option<usize> {
    try {
        let read =
            |text: &str| -> Result<u32, std::num::ParseIntError> { Ok(text.parse::<u32>()? * 2) };
        let first = texts.first()?;
        read(first).unwrap_or(0) as usize + texts.len()
    }
}

fn main() {
    for n in [2, 5] {
        println!("{:?} {:?}", small(n), even(n));
    }
    println!("{:?}", never(4));
    println!("{:?} {:?}", next_number("4"), next_number("x"));
    println!("{} {}", both(Some(1), Some(2)), both(Some(1), None));
    println!(
        "{:?} {:?}",
        inside_closure(&["7", "8"]),
        inside_closure(&[])
    );
}
