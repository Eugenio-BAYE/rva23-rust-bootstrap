// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)]
struct Id(usize);
type Ids = impl Iterator<Item = Id>;
struct Forest<O> {
    ids: Ids,
    all: Vec<O>,
}
impl<O> Forest<O> {
    #[define_opaque(Ids)]
    fn new() -> Self {
        Forest {
            ids: (4..).map(Id),
            all: vec![],
        }
    }
    fn add(&mut self, o: O) -> usize {
        self.all.push(o);
        self.ids.next().unwrap().0
    }
}
struct Boxed<T>(T);
type Small<T: Copy> = Boxed<impl Copy>;
#[define_opaque(Small)]
fn hide<T: Copy>(t: T) -> Small<T> {
    Boxed((t, 1u8))
}
#[define_opaque(Small)]
fn show<T: Copy>(t: Small<T>) -> T {
    let Boxed(v): Boxed<(T, u8)> = t;
    v.0
}
struct Words(String);
impl<'a> IntoIterator for &'a Words {
    type Item = &'a str;
    type IntoIter = impl Iterator<Item = &'a str>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.split(' ').filter(|w| w.len() > 1)
    }
}
type Late = impl (FnOnce(u8) -> u32) + Send;
#[define_opaque(Late)]
fn late(n: u32) -> Late {
    move |x| x as u32 + n
}
fn main() {
    let mut f = Forest::new();
    println!("{} {}", f.add("a"), f.add("b"));
    println!("{} {}", show(hide(7u64)), show(hide('x')));
    for w in &Words("ab c def".to_string()) {
        print!("{w},");
    }
    println!("{} {}", std::mem::size_of_val(&hide(2u8)), late(3)(4));
}
