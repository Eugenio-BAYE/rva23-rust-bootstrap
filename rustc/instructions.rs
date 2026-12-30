// Copyright (C) 2026 Eugenio BAYE

// From the text of a RISC-V instruction to its 32 bits: the instructions that Cranelift writes
// around an asm! block, and the few ones that core uses. tests/assembler.sh compares them with
// the ones of LLVM

const REGISTERS: [&str; 32] = [
    "zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4",
    "a5", "a6", "a7", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4",
    "t5", "t6",
];

// The largest distances that addi, ld and sd can have
const DISTANCE_MIN: i32 = -2048;
const DISTANCE_MAX: i32 = 2047;

// The number of an instruction. The formats are in chapter 2 of the RISC-V manual, volume 1
pub fn encode(line: &str) -> Option<u32> {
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

fn add(to_register: u32, from_register: u32, distance: u32) -> u32 {
    distance << 20 | from_register << 15 | to_register << 7 | 0x13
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
fn distance(operand: &str) -> Option<u32> {
    let number = match operand.strip_prefix("0x") {
        Some(digits) => i32::from_str_radix(digits, 16).ok()?,
        None => operand.parse().ok()?,
    };
    let has_place = (DISTANCE_MIN..=DISTANCE_MAX).contains(&number);
    has_place.then_some(number as u32 & 0xfff)
}

// 8(sp) is the place 8 bytes after the address in sp
fn memory_place(operand: &str) -> Option<(u32, u32)> {
    let (number, base) = operand.strip_suffix(')')?.split_once('(')?;
    Some((register(base)?, distance(number)?))
}
