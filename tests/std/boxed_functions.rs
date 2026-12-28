// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A call of a function in a Box must not end the Box, except for FnOnce

struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("end of {}", self.0);
    }
}

fn counter(name: &'static str) -> Box<dyn FnMut(u32) -> u32 + Send> {
    let noisy = Noisy(name);
    let mut total = 0;
    return Box::new(move |added| {
        total += added;
        println!("{} has {total}", noisy.0);
        return total;
    });
}

fn reader(name: &'static str) -> Box<dyn Fn()> {
    let noisy = Noisy(name);
    return Box::new(move || println!("read {}", noisy.0));
}

fn call_twice(mut function: impl FnMut()) {
    function();
    println!("between the calls");
    function();
}

struct Holder {
    first: Box<dyn FnMut(u32) -> u32 + Send>,
    two_arguments: Box<dyn Fn(u32, &str) -> String>,
}

fn main() {
    let mut direct = counter("direct");
    direct(1);
    direct(2);

    let shared = reader("shared");
    shared();
    shared();

    let mut captured = counter("captured");
    call_twice(|| {
        captured(5);
    });

    let mut moved = counter("moved");
    let mut outside = move || {
        call_twice(|| {
            moved(7);
        })
    };
    outside();

    let noisy = Noisy("two arguments");
    let mut holder = Holder {
        first: counter("field"),
        two_arguments: Box::new(move |number, text| format!("{} {number} {text}", noisy.0)),
    };
    (holder.first)(3);
    (holder.first)(4);
    println!("{}", (holder.two_arguments)(1, "a"));
    println!("{}", (holder.two_arguments)(2, "b"));

    let noisy = Noisy("once");
    let once: Box<dyn FnOnce() -> usize> = Box::new(move || noisy.0.len());
    println!("{}", once());
    println!("end of main");
}
