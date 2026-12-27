// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Types that are only known later, or from another place

use std::borrow::Cow;
use std::fmt;

// The bound of a struct gives the types of a closure in its field
struct Change<F: FnOnce(&mut String)>(F);
struct Measure<F, G>
where
    F: Fn(String) -> usize,
    G: Fn(u32) -> u32,
{
    size: F,
    bits: G,
}

// The parameter of Cow::Owned is <_ as ToOwned>::Owned until collect() gives the type
fn owned(words: Vec<String>) -> Vec<Cow<'static, str>> {
    words.into_iter().map(Cow::Owned).collect()
}

// The methods of Display can be used in a function inside the impl of Display
struct List(Vec<List>, u32);
impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn write_all(lists: &[List], f: &mut fmt::Formatter<'_>) -> fmt::Result {
            for list in lists {
                list.fmt(f)?;
            }
            Ok(())
        }
        write!(f, "({}", self.1)?;
        write_all(&self.0, f)?;
        write!(f, ")")
    }
}

fn main() {
    let change = Change(|text| text.push('a'));
    let mut text = String::from("b");
    (change.0)(&mut text);
    let measure = Measure {
        size: |text| text.len(),
        bits: |n| n.count_ones(),
    };
    println!(
        "{text} {} {}",
        (measure.size)(text.clone()),
        (measure.bits)(7)
    );
    println!("{}", owned(vec![text, String::from("c")]).join("-"));
    println!(
        "{}",
        List(vec![List(vec![], 2), List(vec![List(vec![], 4)], 3)], 1)
    );
}
