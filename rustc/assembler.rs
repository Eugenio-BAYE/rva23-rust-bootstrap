// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A very small assembler for the asm! blocks of RISC-V. It only knows the instructions of
// instructions.rs, and stops with an error for all the others.
//
// Cranelift makes one function for each block:
//
//     .globl name
//     .type name,@function
//     .section .text.name,"ax",@progbits
//     name:
//         addi sp, sp, -16
//         ...
//         ret
//     .size name, .-name
//     .text
//
// It sends them in a small Rust program that only has global_asm!(r###"..."###)

use crate::instructions::encode;
use object::elf::EF_RISCV_FLOAT_ABI_DOUBLE;
use object::write::{Object, Symbol, SymbolSection};
use object::{
    Architecture, BinaryFormat, Endianness, FileFlags, SectionKind, SymbolFlags, SymbolKind,
    SymbolScope,
};
use std::fmt::Display;
use std::io::Read;

const TEXT_START: &str = "r###\"";
const TEXT_END: &str = "\"###";
const INSTRUCTION_SIZE: u64 = 4;

// What we do not need: the functions have the same sections and sizes in all the blocks.
// .option gives the names of more instructions
const IGNORED: [&str; 6] = [".globl", ".type", ".section", ".size", ".text", ".option"];

struct Function {
    name: String,
    code: Vec<u8>,
}

fn fail(message: impl Display) -> ! {
    eprintln!("error: assembler: {message}");
    std::process::exit(1);
}

pub fn run(arguments: &[String]) {
    let Some(output_option) = arguments.iter().position(|argument| argument == "-o") else {
        fail("no -o");
    };
    let mut program = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut program) {
        fail(error);
    }
    let functions = assemble(find_text(&program));
    if let Err(error) = std::fs::write(&arguments[output_option + 1], make_object(&functions)) {
        fail(error);
    }
}

fn find_text(program: &str) -> &str {
    let after_start = program.split_once(TEXT_START).map(|(_, after)| after);
    let text = after_start.and_then(|after| after.split_once(TEXT_END));
    match text {
        Some((text, _)) => text,
        None => fail("no global_asm! in the program"),
    }
}

// The crate constant_time_eq has an asm! with only a comment, so that the compiler cannot know a
// value. A comment next to an instruction is an error, like all the rest
fn is_comment(line: &str) -> bool {
    let end = line
        .strip_prefix("/*")
        .and_then(|rest| rest.split_once("*/"));
    matches!(end, Some((_, "")))
}

fn assemble(text: &str) -> Vec<Function> {
    let mut functions: Vec<Function> = Vec::new();
    for line in text.lines().map(str::trim) {
        let name = line.split_whitespace().next().unwrap_or_default();
        let is_ignored = name.is_empty() || IGNORED.contains(&name) || is_comment(line);
        if is_ignored {
            continue;
        }
        if let Some(name) = line.strip_suffix(':') {
            functions.push(Function {
                name: name.to_string(),
                code: Vec::new(),
            });
            continue;
        }
        let Some(instruction) = encode(line) else {
            fail(format!("unknown instruction: {line}"));
        };
        let Some(function) = functions.last_mut() else {
            fail(format!("instruction before the first name: {line}"));
        };
        function.code.extend(instruction.to_le_bytes());
    }
    functions
}

fn make_object(functions: &[Function]) -> Vec<u8> {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::Riscv64, Endianness::Little);
    object.flags = FileFlags::Elf {
        os_abi: 0,
        abi_version: 0,
        // The other object files say it, and some linkers compare them
        e_flags: EF_RISCV_FLOAT_ABI_DOUBLE,
    };
    for function in functions {
        let section_name = format!(".text.{}", function.name).into_bytes();
        let section = object.add_section(Vec::new(), section_name, SectionKind::Text);
        let symbol = object.add_symbol(Symbol {
            name: function.name.clone().into_bytes(),
            value: 0,
            size: function.code.len() as u64,
            kind: SymbolKind::Text,
            scope: SymbolScope::Linkage,
            weak: false,
            section: SymbolSection::Section(section),
            flags: SymbolFlags::None,
        });
        object.add_symbol_data(symbol, section, &function.code, INSTRUCTION_SIZE);
    }
    match object.write() {
        Ok(bytes) => bytes,
        Err(error) => fail(error),
    }
}
