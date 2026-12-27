// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]

// Types that are only known from other types

extern crate alloc;

use alloc::alloc::{GlobalAlloc, Layout};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::marker::PhantomData;

struct Bump;
static mut HEAP: [u64; 1000] = [0; 1000];
static mut AT: usize = 0;
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let start = (AT + layout.align() - 1) & !(layout.align() - 1);
        AT = start + layout.size();
        (&raw mut HEAP as *mut u8).add(start)
    }
    unsafe fn dealloc(&self, _address: *mut u8, _layout: Layout) {}
}
#[global_allocator]
static BUMP: Bump = Bump;

// S::First and S::Second have no value before S is found in Store<S>
trait Server {
    type First: 'static;
    type Second: 'static;
}

struct Marked<T, K> {
    value: T,
    kind: PhantomData<K>,
}

struct FirstKind;
struct SecondKind;
struct Store<S: Server>(PhantomData<S>);

trait Encode<S>: Sized {
    fn encode(self, store: &mut S) -> u64;
}

impl<S: Server> Encode<Store<S>> for Marked<<S as Server>::First, FirstKind> {
    fn encode(self, _: &mut Store<S>) -> u64 {
        1
    }
}

impl<S: Server> Encode<Store<S>> for Marked<<S as Server>::Second, SecondKind> {
    fn encode(self, _: &mut Store<S>) -> u64 {
        2
    }
}

impl<S, A: Encode<S>, B: Encode<S>> Encode<S> for (A, B) {
    fn encode(self, store: &mut S) -> u64 {
        self.0.encode(store) * 10 + self.1.encode(store)
    }
}

struct Numbers;

impl Server for Numbers {
    type First = u8;
    type Second = u16;
}

type Pair<S> = (
    Marked<<S as Server>::First, FirstKind>,
    Marked<<S as Server>::Second, SecondKind>,
);

fn pair<S: Server>(first: S::First, second: S::Second) -> Pair<S> {
    let first = Marked {
        value: first,
        kind: PhantomData,
    };
    (
        first,
        Marked {
            value: second,
            kind: PhantomData,
        },
    )
}

fn encode_all<S: Server, I: Encode<Store<S>>>(input: I) -> u64 {
    input.encode(&mut Store(PhantomData))
}

fn encoded() -> u64 {
    let (first, second) = pair::<Numbers>(3, 4);
    let sum = first.value as u64 + second.value as u64;
    encode_all::<Numbers, _>((first, (second, pair::<Numbers>(1, 2)))) * 10 + sum
}

// The type Item of a dyn is in the trait above
trait Values<'a, T: 'a>: Iterator<Item = &'a T> + DoubleEndedIterator {
    fn code(&self) -> u64;
}

impl<'a, T: 'a, I: DoubleEndedIterator<Item = &'a T>> Values<'a, T> for I {
    fn code(&self) -> u64 {
        4
    }
}

struct Iter<'a, T: 'a> {
    inside: Box<dyn Values<'a, T> + 'a>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.inside.next()
    }
}

fn above() -> u64 {
    let values = [1u64, 2, 3];
    let iter = Iter {
        inside: Box::new(values.iter()),
    };
    iter.inside.code() * 100 + iter.map(|x| x * 2).sum::<u64>()
}

// (_, u8) can be cloned, even if the first type is not known yet
fn cloned() -> u64 {
    let mut set = BTreeSet::new();
    set.insert((0, 1u8));
    let other: BTreeSet<(usize, u8)> = BTreeSet::from([(5, 6), (7, 8)]);
    set.clone_from(&other);
    set.iter().map(|(a, b)| *a as u64 * *b as u64).sum()
}

// <_>::default() is the function of the trait, not the one of Other
struct Other;

impl Other {
    #[allow(clippy::should_implement_trait)]
    const fn default() -> Other {
        Other
    }
}

#[derive(Default)]
struct State(u64);

struct Map<K, S = State> {
    keys: Vec<K>,
    state: S,
}

impl<K> Map<K> {
    fn new() -> Self {
        Self::with(<_>::default())
    }
}

impl<K, S> Map<K, S> {
    fn with(state: S) -> Self {
        Map {
            keys: Vec::new(),
            state,
        }
    }
}

fn defaults() -> u64 {
    let Other = Other::default();
    let map: Map<u8> = Map::new();
    map.keys.len() as u64 + map.state.0 + 1
}

trait Instruction {
    const SIZE: u64;
    fn sizes(count: u64) -> (u64, &'static [u64]);
}

trait Machine {
    type Instruction: Instruction;
}

struct Short;
struct Small;

impl Instruction for Short {
    const SIZE: u64 = 2;
    fn sizes(count: u64) -> (u64, &'static [u64]) {
        (count * Self::SIZE, &[3, 4])
    }
}

impl Machine for Small {
    type Instruction = Short;
}

// <M>::Instruction is M::Instruction
fn between_brackets<M: Machine>() -> u64 {
    let (total, sizes) = <M>::Instruction::sizes(5);
    total + sizes[1] + <M>::Instruction::SIZE + M::Instruction::SIZE
}

pub fn test() -> u64 {
    between_brackets::<Small>() * 1_000_000_000_000
        + encoded() * 1_000_000
        + above() * 10_000
        + cloned() * 10
        + defaults()
}
