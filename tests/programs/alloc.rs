// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
extern crate alloc;
use alloc::{
    alloc::{GlobalAlloc, Layout},
    boxed::Box,
    collections::{BTreeMap, BinaryHeap, VecDeque},
    format,
    rc::Rc,
    string::{String, ToString},
    sync::Arc,
    vec,
    vec::Vec,
};
use core::cell::RefCell;
struct Bump;
static mut HEAP: [u64; 100000] = [0; 100000];
static mut AT: usize = 0;
static mut LIVE: isize = 0;
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let start = (AT + l.align() - 1) & !(l.align() - 1);
        AT = start + l.size();
        LIVE += 1;
        (&raw mut HEAP as *mut u8).add(start)
    }
    unsafe fn dealloc(&self, _p: *mut u8, _l: Layout) {
        LIVE -= 1;
    }
}
#[global_allocator]
static A: Bump = Bump;
trait Op {
    fn go(&self, n: u64) -> u64;
}
struct Add(u64);
struct Mul(Box<u64>);
impl Op for Add {
    fn go(&self, n: u64) -> u64 {
        n + self.0
    }
}
impl Op for Mul {
    fn go(&self, n: u64) -> u64 {
        n * *self.0
    }
}
#[derive(Debug, Clone, PartialEq)]
enum Tree {
    Leaf(i32),
    Node(Box<Tree>, Box<Tree>),
}
fn sum(t: &Tree) -> i32 {
    match t {
        Tree::Leaf(n) => *n,
        Tree::Node(a, b) => sum(a) + sum(b),
    }
}
fn flip(t: Tree) -> Tree {
    match t {
        Tree::Node(a, b) => Tree::Node(Box::new(flip(*b)), Box::new(flip(*a))),
        l => l,
    }
}
struct Node {
    v: u32,
    kids: RefCell<Vec<Rc<Node>>>,
}
fn work() -> u64 {
    let mut v: Vec<u32> = (0..50).map(|x| x * 7 % 31).collect();
    v.sort();
    v.dedup();
    v.retain(|x| x % 3 != 0);
    v.insert(2, 77);
    v.extend_from_slice(&[5, 6]);
    let mut h = v.iter().fold(0u64, |a, x| a.wrapping_mul(31) + *x as u64);
    let ops: Vec<Box<dyn Op>> = vec![Box::new(Add(5)), Box::new(Mul(Box::new(3)))];
    h = ops.iter().fold(h, |a, o| o.go(a) % 1000003);
    let t = Tree::Node(
        Box::new(Tree::Leaf(3)),
        Box::new(Tree::Node(Box::new(Tree::Leaf(4)), Box::new(Tree::Leaf(5)))),
    );
    let f = flip(t.clone());
    h = h * 100 + sum(&f) as u64 + (f != t) as u64;
    let s = format!("{f:?} {:>8} {}", "ab".to_string() + "cd", v.len());
    h = s.bytes().fold(h, |a, b| a.wrapping_mul(33) ^ b as u64);
    let mut m = BTreeMap::new();
    for w in "a b c a d b a e f g h i j k l m n o p q r s t".split(' ') {
        *m.entry(String::from(w)).or_insert(0u32) += 1;
    }
    m.remove("c");
    for (k, n) in &m {
        h = h.wrapping_mul(7) + k.len() as u64 * 3 + *n as u64;
    }
    let leaf = Rc::new(Node {
        v: 3,
        kids: RefCell::new(vec![]),
    });
    let root = Rc::new(Node {
        v: 4,
        kids: RefCell::new(vec![leaf.clone()]),
    });
    root.kids.borrow_mut().push(leaf.clone());
    h += Rc::strong_count(&leaf) as u64 * 10
        + root
            .kids
            .borrow()
            .iter()
            .map(|n| n.v + n.kids.borrow().len() as u32)
            .sum::<u32>() as u64
        + root.v as u64;
    let once: Box<dyn FnOnce(u64) -> u64> = {
        let v = v.clone();
        Box::new(move |x| {
            let w = v;
            x + w.len() as u64
        })
    };
    h = once(h);
    let mut q: VecDeque<_> = [1, 2, 3].into();
    q.push_front(0);
    q.rotate_left(1);
    h = h * 10 + q[3] as u64 + q.pop_back().unwrap() as u64;
    let mut b: BinaryHeap<_> = vec![3, 9, 4].into();
    b.push(7);
    h = h * 10 + b.pop().unwrap() as u64;
    let a: Arc<str> = "shared".into();
    let c = a.clone();
    h += c.len() as u64 + Arc::strong_count(&a) as u64;
    let r: Result<Vec<u32>, _> = "1,2,x".split(',').map(|s| s.parse::<u32>()).collect();
    h += r.is_err() as u64;
    let words: Vec<String> = ["x", "yy"].iter().map(|s| s.repeat(2)).collect();
    h ^ words.join("-").len() as u64 ^ (words.concat().to_uppercase().as_bytes()[0] as u64)
}
pub fn test() -> u64 {
    unsafe {
        let before = LIVE;
        let h = work();
        h * 1000 + (LIVE - before) as u64
    }
}
