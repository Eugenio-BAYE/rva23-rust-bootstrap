// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Patterns for what is behind a Box or a Vec, without a * in the source. Drop shows what is
// freed when a pattern takes a part of the Box

#![feature(deref_patterns)]
#![allow(incomplete_features)]

struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
enum Tree {
    Leaf(Noisy),
    Pair(Box<(Noisy, Noisy)>),
    Deep(Box<Tree>),
}
fn first_leaf(tree: Tree) -> Noisy {
    match tree {
        Tree::Leaf(leaf) => leaf,
        Tree::Pair((left, _)) => left,
        Tree::Deep(Tree::Leaf(leaf)) => leaf,
        Tree::Deep(Tree::Deep(inside)) => first_leaf(*inside),
        Tree::Deep(_) => Noisy("none"),
    }
}
fn change(tree: &mut Tree) {
    match tree {
        Tree::Pair((left, right)) => std::mem::swap(left, right),
        Tree::Deep(Tree::Pair((Noisy(name), _))) => *name = "changed",
        _ => {}
    }
}
fn pair(left: &'static str, right: &'static str) -> Tree {
    Tree::Pair(Box::new((Noisy(left), Noisy(right))))
}
fn deep(tree: Tree) -> Tree {
    Tree::Deep(Box::new(tree))
}

enum Number {
    Maybe(Box<Option<u32>>),
    Sure(Box<u32>),
}
fn value(number: &Number) -> u32 {
    match number {
        Number::Maybe(Some(3)) => 100,
        Number::Maybe(Some(n)) => *n,
        Number::Maybe(None) => 0,
        Number::Sure(5) => 50,
        Number::Sure(n) => **n,
    }
}

fn copy_first(words: &mut Vec<String>) {
    if let [first, others @ ..] = words {
        for word in others {
            *word = first.clone();
        }
    }
}

fn main() {
    let trees = [
        Tree::Leaf(Noisy("a")),
        pair("b", "c"),
        deep(Tree::Leaf(Noisy("d"))),
        deep(deep(pair("e", "f"))),
        deep(pair("g", "h")),
    ];
    for tree in trees {
        let leaf = first_leaf(tree);
        println!("first {}", leaf.0);
    }
    let mut tree = pair("i", "j");
    change(&mut tree);
    let mut tree = deep(pair("k", "l"));
    change(&mut tree);
    let name_size = move || match &tree {
        Tree::Deep(Tree::Pair((left, _))) => left.0.len(),
        _ => 0,
    };
    println!("{}", name_size());

    let maybe = |n| value(&Number::Maybe(Box::new(n)));
    println!("{} {} {}", maybe(Some(3)), maybe(Some(4)), maybe(None));
    println!(
        "{}",
        value(&Number::Sure(Box::new(5))) + value(&Number::Sure(Box::new(6)))
    );

    let mut words = vec![String::from("x"), String::from("y"), String::from("z")];
    copy_first(&mut words);
    println!("{words:?}");
}
