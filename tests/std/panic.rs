// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

fn main() {
    let v = vec![1, 2];
    let i = std::env::args().count() + 4;
    println!("{}", v[i]);
}
