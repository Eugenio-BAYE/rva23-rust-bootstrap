// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// rustc with Cranelift inside. rustc normally loads its code generator from another file with
// dlopen, and the default one is LLVM, in C++.
//
// Cranelift does not know the text of asm!. For this text it starts rustc again, and asks for
// LLVM. This program must answer that call itself: with Cranelift, it would start itself again
// without an end
#![feature(rustc_private)]

mod assembler;
mod instructions;

use rustc_driver::{Callbacks, run_compiler};
use rustc_interface::interface::Config;

// Only Cranelift gives this option to our program
const ASKS_FOR_LLVM: &str = "-Zcodegen-backend=llvm";

struct WithCranelift;

impl Callbacks for WithCranelift {
    fn config(&mut self, config: &mut Config) {
        config.make_codegen_backend = Some(Box::new(|_| {
            rustc_codegen_cranelift::__rustc_codegen_backend()
        }));
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let has_assembler_text = arguments.iter().any(|argument| argument == ASKS_FOR_LLVM);
    if has_assembler_text {
        assembler::run(&arguments);
        return;
    }
    run_compiler(&arguments, &mut WithCranelift);
}
