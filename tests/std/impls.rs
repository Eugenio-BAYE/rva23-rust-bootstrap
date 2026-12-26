// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// std compares a u32 with a value as _. This impl must not change what _ is there
struct Mine(u32);
impl PartialEq<Mine> for u32 {
    fn eq(&self, other: &Mine) -> bool {
        *self == other.0
    }
}

fn main() {
    let missing = std::fs::File::open("/no/such/file").unwrap_err();
    println!("{:?} {}", missing.kind(), missing);
    let simple = std::io::Error::from(std::io::ErrorKind::TimedOut);
    println!("{simple:?} {}", 5 == Mine(5));
}
