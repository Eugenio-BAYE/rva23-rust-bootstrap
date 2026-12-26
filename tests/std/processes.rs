// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use std::io::{Read, Write};
use std::process::{Command, Stdio};

fn main() {
    let output = Command::new("echo").arg("from echo").output().unwrap();
    print!(
        "{} {}",
        output.status,
        String::from_utf8_lossy(&output.stdout)
    );

    let status = Command::new("/bin/sh")
        .args(["-c", "echo $COLOR in $PWD; exit 3"])
        .env("COLOR", "blue")
        .env_remove("HOME")
        .current_dir("/")
        .status()
        .unwrap();
    println!("{:?}", status.code());

    let mut sort = Command::new("sort")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    sort.stdin.take().unwrap().write_all(b"b\nc\na\n").unwrap();
    let mut sorted = String::new();
    sort.stdout
        .take()
        .unwrap()
        .read_to_string(&mut sorted)
        .unwrap();
    println!("{:?} {}", sorted, sort.wait().unwrap().success());

    println!(
        "{:?}",
        Command::new("no-such-program")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.kind())
    );

    let mut sleep = Command::new("sleep").arg("10").spawn().unwrap();
    println!("{:?}", sleep.try_wait().unwrap());
    sleep.kill().unwrap();
    println!("{}", sleep.wait().unwrap());
}
