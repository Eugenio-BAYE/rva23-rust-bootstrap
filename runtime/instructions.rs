// Copyright (C) 2026 Eugenio BAYE

// The 4 functions that Rust cannot write, because they need a special instruction. rust2 makes
// them itself, so this file is only for rustc. It is a crate of its own: in one object file, the
// same name cannot be a function for a file and data for another one.
//
// asm! in rustc_codegen_cranelift starts the assembler of GNU, a program in C. So they are
// here as the numbers of their instructions. A disassembler shows the same text. The sections
// are in .text, so the linker puts them with the code.
//
// A function receives its arguments in a0, a1, a2..., and gives its result in a0. Linux wants
// the number of the call in a7

#![no_std]
#![allow(non_upper_case_globals)]

unsafe extern "C" {
    // rustc makes this function from the main of the program
    fn main(count: i32, arguments: *const *const u8) -> i32;
}

// stack is the place that Linux gives: the count of the arguments, then their addresses
#[unsafe(no_mangle)]
unsafe extern "C" fn first_function(stack: *mut usize) -> ! {
    unsafe {
        let count = *stack;
        let arguments = stack.add(1) as *mut *mut u8;
        runtime::process::start(count, arguments);
        let code = main(count as i32, arguments as *const *const u8);
        runtime::process::exit(code)
    }
}

#[repr(C)]
pub struct Start {
    code: [u32; 5],
    next: unsafe extern "C" fn(*mut usize) -> !,
}

// Linux starts the program here, with the arguments of the program at the address in sp. In tp, it
// leaves a number of the program before. 0 says that this is the first thread: see threads.rs
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text._start")]
pub static _start: Start = Start {
    code: [
        0x00000213, // mv     tp, zero
        0x00010513, // mv     a0, sp
        0x00000297, // auipc  t0, 0         the address of this instruction
        0x0102b283, // ld     t0, 16(t0)    next, at a multiple of 8
        0x000280e7, // jalr   t0
    ],
    next: first_function,
};

// linux_call(number, first, second, third, fourth, fifth, sixth) -> i64
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.linux_call")]
pub static linux_call: [u32; 9] = [
    0x00050893, // mv     a7, a0
    0x00058513, // mv     a0, a1
    0x00060593, // mv     a1, a2
    0x00068613, // mv     a2, a3
    0x00070693, // mv     a3, a4
    0x00078713, // mv     a4, a5
    0x00080793, // mv     a5, a6
    0x00000073, // ecall
    0x00008067, // ret
];

// new_thread(function, settings, stack_end, number_at_start, pointer, number_at_end) -> i64
//
// After the call to Linux there are two threads. The result is 0 in the new one, which calls
// the function. The function never returns
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.new_thread")]
pub static new_thread: [u32; 11] = [
    0x00050293, // mv     t0, a0
    0x00058513, // mv     a0, a1
    0x00060593, // mv     a1, a2
    0x00068613, // mv     a2, a3
    0x00070693, // mv     a3, a4
    0x00078713, // mv     a4, a5
    0x0dc00893, // li     a7, 220       clone
    0x00000073, // ecall
    0x00051463, // bnez   a0, 8         to ret
    0x000280e7, // jalr   t0
    0x00008067, // ret
];

// thread_pointer() -> the number that new_thread gave to this thread
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.thread_pointer")]
pub static thread_pointer: [u32; 2] = [
    0x00020513, // mv     a0, tp
    0x00008067, // ret
];
