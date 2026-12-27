// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// What the bounds of a type, of a trait or of a method say about other types

#![feature(trait_alias)]

use std::collections::HashMap;
use std::fmt::Debug;
use std::ops::{Deref, Index};

// The Item of the hidden type has its own bound
fn rows(count: usize) -> impl Iterator<Item: Iterator<Item = usize>> {
    (0..count).map(move |row| (0..row).map(move |column| row * column))
}

// Kind::make(...) has no written type: only the bound Lang<Kind = Self> can give it
trait Lang: Sized {
    type Kind: Kind<Self>;
}
trait Kind<L: Lang<Kind = Self>>: Sized {
    fn make(lang: L, number: u32) -> Self;
    fn twice(self) -> u32;
}
struct Small;
struct Number(u32);
impl Lang for Small {
    type Kind = Number;
}
impl Kind<Small> for Number {
    fn make(_: Small, number: u32) -> Number {
        Number(number)
    }
    fn twice(self) -> u32 {
        self.0 * 2
    }
}
fn make_twice<L: Lang>(lang: L) -> u32 {
    let made = Kind::make(lang, 21);
    made.twice()
}

// A type has an alias of traits if it has all the traits of the alias
trait Key = Copy + Debug + PartialEq + Position;
trait Position {
    fn position(&self) -> usize;
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Id(usize);
impl Position for Id {
    fn position(&self) -> usize {
        self.0
    }
}
struct Table<K, V>(Vec<(K, V)>);
impl<K: Key, V> Index<K> for Table<K, V> {
    type Output = V;
    fn index(&self, key: K) -> &V {
        let (known_key, value) = &self.0[key.position()];
        assert_eq!(*known_key, key);
        value
    }
}

// The result of List::iter only exists if T is Copy. If not, iter is the one of the slice
struct List<T>(Vec<T>);
impl<T> List<T> {
    fn iter(&self) -> <&'_ List<T> as IntoIterator>::IntoIter
    where
        T: Copy,
    {
        self.into_iter()
    }
}
impl<T> Deref for List<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}
impl<'a, T: Copy> IntoIterator for &'a List<T> {
    type Item = T;
    type IntoIter = std::iter::Copied<std::slice::Iter<'a, T>>;
    fn into_iter(self) -> Self::IntoIter {
        println!("copied");
        self.0.iter().copied()
    }
}
fn show_all<T: Debug>(list: &List<T>) {
    for value in list.iter() {
        println!("{value:?}");
    }
}

fn main() {
    let mut all = rows(5);
    if let Some(mut row) = all.nth(3) {
        println!("{}", row.nth(2).unwrap_or(0));
    }
    println!("{}", rows(5).map(|row| row.sum::<usize>()).sum::<usize>());
    println!("{}", make_twice(Small));

    let table = Table(vec![(Id(0), "zero"), (Id(1), "one")]);
    println!("{} {}", table[Id(1)], table[Id(0)]);

    // The key has one & more than the map wants
    let names = HashMap::from([(3u32, "three"), (4, "four")]);
    let numbers = [3u32, 4];
    let found = numbers.iter().find_map(|n| (*n > 3).then_some((n, 1)));
    if let Some((number, _)) = found {
        println!("{}", names[&number]);
    }

    show_all(&List(vec![String::from("a"), String::from("b")]));
    show_all(&List(vec![1u8]));
    println!("{}", List(vec![4u8, 5]).iter().map(|n| n + 1).sum::<u8>());
}
