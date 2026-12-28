// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A very small assembler for the asm! blocks of RISC-V. It only knows the instructions that
// Cranelift writes around a block, and the few ones that core uses. It stops with an error for
// all the others.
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

const REGISTERS: [&str; 32] = [
    "zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4",
    "a5", "a6", "a7", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4",
    "t5", "t6",
];

// The largest distances that addi, ld and sd can have
const DISTANCE_MIN: i32 = -2048;
const DISTANCE_MAX: i32 = 2047;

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

fn assemble(text: &str) -> Vec<Function> {
    let mut functions: Vec<Function> = Vec::new();
    for line in text.lines().map(str::trim) {
        let name = line.split_whitespace().next().unwrap_or_default();
        let is_ignored = name.is_empty() || IGNORED.contains(&name);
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

// The number of an instruction. The formats are in chapter 2 of the RISC-V manual, volume 1
fn encode(line: &str) -> Option<u32> {
    let (name, operands) = line.split_once(' ').unwrap_or((line, ""));
    let operands: Vec<&str> = operands.split(',').map(str::trim).collect();
    let instruction = match (name, operands.as_slice()) {
        ("nop", [""]) => 0x00000013,
        ("ret", [""]) => 0x00008067,
        ("ecall", [""]) => 0x00000073,
        ("ebreak", [""]) => 0x00100073,
        ("pause", [""]) => 0x0100000f,
        ("mv", [to, from]) => add(register(to)?, register(from)?, 0),
        ("addi", [to, from, number]) => add(register(to)?, register(from)?, distance(number)?),
        ("ld", [to, place]) => {
            let (base, distance) = memory_place(place)?;
            distance << 20 | base << 15 | 3 << 12 | register(to)? << 7 | 0x03
        }
        ("sd", [from, place]) => {
            let (base, distance) = memory_place(place)?;
            let (high, low) = (distance >> 5, distance & 0x1f);
            high << 25 | register(from)? << 20 | base << 15 | 3 << 12 | low << 7 | 0x23
        }
        _ => return None,
    };
    Some(instruction)
}

fn add(to: u32, from: u32, distance: u32) -> u32 {
    distance << 20 | from << 15 | to << 7 | 0x13
}

// Cranelift writes a7 for its own instructions, but x17 for the ones of a block
fn register(name: &str) -> Option<u32> {
    let numbered = name
        .strip_prefix('x')
        .and_then(|digits| digits.parse().ok());
    let number = numbered.or_else(|| REGISTERS.iter().position(|register| *register == name))?;
    let exists = number < REGISTERS.len();
    exists.then_some(number as u32)
}

// The 12 bits of a number like -16 or 0x10
fn distance(text: &str) -> Option<u32> {
    let number = match text.strip_prefix("0x") {
        Some(digits) => i32::from_str_radix(digits, 16).ok()?,
        None => text.parse().ok()?,
    };
    let has_place = (DISTANCE_MIN..=DISTANCE_MAX).contains(&number);
    has_place.then_some(number as u32 & 0xfff)
}

// 8(sp) is the place 8 bytes after the address in sp
fn memory_place(text: &str) -> Option<(u32, u32)> {
    let (number, base) = text.strip_suffix(')')?.split_once('(')?;
    Some((register(base)?, distance(number)?))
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
