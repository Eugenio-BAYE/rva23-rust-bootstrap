// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Read one instruction on each line, and write its bytes with the assembler of rustc/

#[path = "../rustc/instructions.rs"]
mod instructions;

use std::io::Write;

fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let Some(instruction) = instructions::encode(&line) else {
            println!("unknown instruction: {line}");
            std::process::exit(1);
        };
        std::io::stdout()
            .write_all(&instruction.to_le_bytes())
            .unwrap();
    }
}
