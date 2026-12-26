// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::panic::Location;

#[track_caller]
fn here() -> u64 {
    let l = Location::caller();
    l.line() as u64 * 1000 + l.column() as u64
}
#[track_caller]
fn through(add: u64) -> u64 {
    here() + add
}
fn not_through() -> u64 {
    here()
}
macro_rules! place {
    () => {
        here()
    };
}
struct S(u64);
impl S {
    #[track_caller]
    fn at(&self) -> u64 {
        here() + self.0
    }
}
impl core::ops::Add for S {
    type Output = u64;
    #[track_caller]
    fn add(self, _other: S) -> u64 {
        here()
    }
}
trait Place {
    fn place(&self) -> u64;
}
impl Place for S {
    #[track_caller]
    fn place(&self) -> u64 {
        here()
    }
}
fn call(f: impl Fn() -> u64) -> u64 {
    f()
}

struct Cell32 {
    inside: u32,
}
// The type of cell is only known after a search: SliceIndex decides it
fn field_of_item(cells: &[Cell32], number: usize) -> u64 {
    let cell = unsafe { cells.get_unchecked(number) };
    cell.inside as u64
}
pub fn test() -> u64 {
    let of_item = field_of_item(&[Cell32 { inside: 7 }, Cell32 { inside: 9 }], 1);
    let pointer: fn() -> u64 = here;
    let object: &dyn Place = &S(0);
    let all = [
        of_item,
        here(),
        through(5),
        through(through(1)),
        not_through(),
        place!(),
        S(3).at(),
        S(1) + S(2),
        pointer(),
        object.place(),
        S(0).place(),
        call(|| here()),
        "é".len() as u64 + here(),
        [1, 2].map(|x| x + here())[1],
    ];
    all.iter().fold(7, |h: u64, x| {
        (h ^ x).wrapping_mul(1099511628211).rotate_left(23)
    })
}
