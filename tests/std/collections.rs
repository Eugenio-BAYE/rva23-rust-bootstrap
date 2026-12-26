// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use std::collections::{BTreeMap, HashMap};
fn main() {
    let words = "the cat and the dog and the bird";
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for word in words.split(' ') {
        *counts.entry(word).or_insert(0) += 1;
    }
    let sorted: BTreeMap<_, _> = counts.into_iter().collect();
    for (word, count) in &sorted {
        println!("{word:>5} {count}");
    }
    let v: Vec<String> = std::env::args().collect();
    println!("{} arguments, pi {:.3}", v.len(), std::f64::consts::PI);
    std::process::exit(7);
}
