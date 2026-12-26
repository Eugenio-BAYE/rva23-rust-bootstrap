// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
use core::cell::{Cell, RefCell};
use core::fmt;
use core::ops::{AddAssign, Deref, DerefMut, Index};
struct Buf {
    d: [u8; 200],
    n: usize,
}
impl fmt::Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            self.d[self.n] = b;
            self.n += 1;
        }
        Ok(())
    }
}
struct My<T>(T);
impl<T> Deref for My<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> DerefMut for My<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
struct Grid([u32; 9]);
impl Index<(usize, usize)> for Grid {
    type Output = u32;
    fn index(&self, i: (usize, usize)) -> &u32 {
        &self.0[i.0 * 3 + i.1]
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Default)]
struct V {
    x: i32,
    y: i32,
}
impl AddAssign<i32> for V {
    fn add_assign(&mut self, n: i32) {
        self.x += n;
        self.y -= n;
    }
}
#[repr(u8)]
#[derive(Clone, Copy)]
enum K {
    A = 3,
    B = 200,
    C,
}
trait Step {
    const N: u32;
    type T: Default;
    fn go(&self) -> u32 {
        Self::N * 2
    }
}
impl Step for u8 {
    const N: u32 = 21;
    type T = u16;
}
impl Step for V {
    const N: u32 = 1;
    type T = V;
    fn go(&self) -> u32 {
        5
    }
}
fn sum<S: Step>(s: S) -> u64
where
    S::T: Copy,
{
    let _t = S::T::default();
    s.go() as u64 + core::mem::size_of::<S::T>() as u64
}
static TABLE: [&str; 3] = ["a", "bcd", "ef"];
const NEST: &[&[u8]] = &[&[1, 2], &[], b"xyz"];
// libc writes derive with its whole path
#[::core::prelude::v1::derive(::core::clone::Clone, ::core::marker::Copy, PartialEq)]
struct Whole(u64);
fn with_path(first: Whole) -> u64 {
    let second = first.clone();
    let third = first;
    (second == third) as u64 + third.0
}
pub fn test() -> u64 {
    let of_path = with_path(Whole(40));
    let mut m = My([1u32, 2, 3]);
    m[1] = 9;
    m.reverse();
    let mut s = m[0] as u64 * 100 + m[1] as u64 * 10 + m.len() as u64;
    let g = Grid([1, 2, 3, 4, 5, 6, 7, 8, 9]);
    s = s * 10 + g[(1, 2)] as u64;
    let mut v = V { x: 1, y: -4 };
    v += 3;
    s = s * 100 + v.x as u64 + (v < V { x: 4, y: 0 }) as u64 * 10 + (v == v.clone()) as u64 * 20;
    s ^= (v.y as i64 as u64) & 0xffff;
    s = s * 100 + K::A as u64 + K::C as u8 as u64 + (K::B as i32 as u64);
    s = s * 10 + sum(7u8) + sum(v);
    let c = Cell::new(5);
    c.set(c.get() + 1);
    let r = RefCell::new(3);
    *r.borrow_mut() += c.get();
    s = s * 10 + *r.borrow() as u64;
    for t in TABLE {
        s = s * 3 + t.len() as u64;
    }
    for n in NEST {
        s = s * 3 + n.len() as u64;
    }
    s = s.wrapping_mul(31)
        ^ "12345".parse::<u32>().unwrap() as u64
        ^ (i64::from_str_radix("-7f", 16).unwrap() as u64);
    let label = 'a: {
        for i in 0..10 {
            for j in 0..10 {
                if i * j == 42 {
                    break 'a i * 10 + j;
                }
                if j > i {
                    continue;
                }
            }
        }
        0
    };
    s += label;
    let words = "the quick  brown fox"
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::len)
        .fold(0, |a, b| a * 10 + b);
    s ^= words as u64;
    let mut it = (1..=4)
        .flat_map(|n| (0..n).rev())
        .zip(5u64..)
        .skip_while(|p| p.0 < 1)
        .peekable();
    while let Some((a, b)) = it.next() {
        s = s.wrapping_mul(7) + a * b;
        if let Some(&(c, _)) = it.peek() {
            s ^= c;
        }
    }
    let mut a = [
        5i32, -3, 9, 0, 2, 7, -8, 1, 1, 4, 6, 3, -2, 8, 10, 12, 11, 13, 40, 20, 33, 21,
    ];
    a.sort_unstable_by(|x, y| y.cmp(x));
    for x in a.chunks(3) {
        s = s.wrapping_mul(5) ^ x.iter().sum::<i32>() as u64;
    }
    s ^= a.binary_search_by(|p| 9.cmp(p)).unwrap() as u64;
    s ^ of_path
}
