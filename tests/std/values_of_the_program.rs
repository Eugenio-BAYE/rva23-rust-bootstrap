// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// `&value` can live as long as the program, even if other values of its type have something to
// drop or can change

use std::borrow::Cow;
use std::cell::Cell;
use std::hint::black_box;
use std::sync::atomic::{AtomicU32, Ordering};

struct Options {
    families: Cow<'static, [Cow<'static, str>]>,
    names: &'static [Option<String>],
    pair: &'static (Option<Vec<u8>>, u32),
}

struct Holder<T> {
    value: Option<T>,
    count: u32,
}

const NO_NAME: Option<String> = None;
const NO_CELL: Option<Cell<u32>> = None;

fn options() -> Options {
    Options {
        families: Cow::Borrowed(&[Cow::Borrowed("unix"), Cow::Borrowed("linux")]),
        names: &[None, None],
        pair: &(None, 42),
    }
}

fn no_name() -> &'static Option<String> {
    &NO_NAME
}

fn no_cell() -> &'static Option<Cell<u32>> {
    &NO_CELL
}

fn holder<T>() -> &'static Holder<T>
where
    T: 'static,
{
    &Holder {
        value: None,
        count: 7,
    }
}

// Each call has its own cell: this value can change
fn count_calls() -> u32 {
    let calls = &AtomicU32::new(0);
    let some = &Some(Cell::new(1));
    some.as_ref().unwrap().set(some.as_ref().unwrap().get() + 1);
    calls.fetch_add(some.as_ref().unwrap().get(), Ordering::Relaxed);
    calls.load(Ordering::Relaxed)
}

struct Loud(u32);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn use_the_stack(depth: u64) -> u64 {
    let numbers = [depth + 7; 64];
    if depth == 0 {
        return numbers[3];
    }
    use_the_stack(depth - 1) + numbers[(depth % 64) as usize]
}

fn main() {
    // Calls with a pointer: the place of a temporary value in these functions is free after them
    let options = black_box(options as fn() -> Options)();
    let name = black_box(no_name as fn() -> &'static Option<String>)();
    let cell = black_box(no_cell as fn() -> &'static Option<Cell<u32>>)();
    let texts = black_box(holder::<String> as fn() -> &'static Holder<String>)();
    let cells = black_box(holder::<Cell<u8>> as fn() -> &'static Holder<Cell<u8>>)();
    println!("{}", use_the_stack(50));
    println!(
        "{:?} {:?} {:?}",
        options.families, options.names, options.pair
    );
    println!("{name:?} {cell:?}");
    println!(
        "{:?} {} {:?} {}",
        texts.value, texts.count, cells.value, cells.count
    );
    println!("{} {}", count_calls(), count_calls());
    let loud = &Loud(1);
    let maybe_loud: &Option<Loud> = &None;
    println!("{} {}", loud.0, maybe_loud.is_none());
}
