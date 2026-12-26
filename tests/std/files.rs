// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use std::{
    fs,
    io::{Read, Write},
    sync::{Arc, Mutex},
    thread,
};
fn main() -> std::io::Result<()> {
    let mut f = fs::File::create("some.tmp")?;
    f.write_all(b"some text")?;
    drop(f);
    let mut s = String::new();
    fs::File::open("some.tmp")?.read_to_string(&mut s)?;
    println!("{s}");
    println!("{:?}", fs::read("none").map_err(|e| e.kind()));
    fs::remove_file("some.tmp")?;
    let total = Arc::new(Mutex::new(0));
    let all: Vec<_> = (0..4)
        .map(|i| {
            let t = total.clone();
            thread::spawn(move || *t.lock().unwrap() += i)
        })
        .collect();
    for one in all {
        one.join().unwrap();
    }
    println!("{}", total.lock().unwrap());
    Ok(())
}
