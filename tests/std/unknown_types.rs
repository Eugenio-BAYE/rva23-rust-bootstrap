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

// The result of a closure that never ends has no other type than the default one
fn never_called<T>(_: impl FnOnce() -> T) -> usize {
    size_of::<T>()
}

fn length_of<const LENGTH: usize>(_: [u8; LENGTH]) -> usize {
    LENGTH
}

trait Array {
    type Item;
}
impl<T, const LENGTH: usize> Array for [T; LENGTH] {
    type Item = T;
}
struct Small<A: Array> {
    items: Vec<A::Item>,
}
impl<A: Array> Small<A> {
    fn new() -> Self {
        Small { items: Vec::new() }
    }
}
impl<A: Array> Extend<A::Item> for Small<A> {
    fn extend<I: IntoIterator<Item = A::Item>>(&mut self, others: I) {
        for item in others {
            self.items.push(item)
        }
    }
}

fn count_smaller<T: Ord>(values: &[(u8, T)], limits: &[&T]) -> usize {
    let is_smaller = |value: &(u8, T)| limits.iter().all(|limit| &value.1 < limit);
    values.iter().filter(|value| is_smaller(value)).count()
}

// The type of get(place) is an Output that is still unknown in the first arm
fn name_at(names: &[&'static str], place: usize) -> &'static str {
    match names.get(place) {
        Some(name) => name,
        None => "no name",
    }
}

fn main() {
    println!("{}", count_smaller(&[(1, 5), (2, 9), (3, 1)], &[&6, &7]));

    // The type of the items is known before the type of the list
    let mut small = Small::new();
    small.extend(Some(5u16));
    let small: Small<[u16; 1]> = small;
    println!("{:?}", small.items);

    let listed: [u8; _] = [1, 2, 3];
    let repeated: [u32; _] = [7; 4];
    println!("{} {}", listed.len(), repeated.len());
    println!("{}", length_of::<_>([1, 2]));

    println!("{}", never_called(|| loop {}));
    println!("{}", never_called(|| std::process::exit(1)));
    println!("{}", never_called(|| if true { 1u16 } else { panic!() }));

    // &[u8; 0] becomes &[u8], because only an Option<&[u8]> can be compared with parts.next()
    let mut parts = b"a.".split(|byte| *byte == b'.');
    println!(
        "{} {}",
        parts.next() == Some(b"a"),
        parts.next() != Some(b"")
    );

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

    let bit = &3;
    let mut bits = 0x1_ffu16;
    println!("{}", bits & (1 << bit) != 0);
    println!("{:x} {:x}", bits ^ (0x8000 >> &1u8), 2 + &bits);
    bits += &(1 << &4u8);
    println!("{bits:x}");

    println!("{} {}", name_at(&["one", "two"], 1), name_at(&[], 1));
}
