// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A program without std, for the linker. rustc compiles it, and it uses the core of rustc: an
// archive with thousands of sections, tables of addresses, data with zeros

#![no_std]
#![no_main]
// The loops of memcpy must not become calls to memcpy
#![no_builtins]

use core::fmt::Write;

core::arch::global_asm!(".globl _start", "_start: mv a0, sp", "call first_function");

struct Output;

fn linux(number: usize, first: usize, second: usize, third: usize) -> isize {
    let result;
    unsafe {
        core::arch::asm!("ecall", in("a7") number, inlateout("a0") first => result, in("a1") second, in("a2") third)
    };
    result
}

impl Write for Output {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        linux(64, 1, text.as_ptr() as usize, text.len());
        Ok(())
    }
}

static mut ZEROS: [u64; 1000] = [0; 1000];
static mut COUNT: u32 = 7;
static NAMES: [&str; 3] = ["one", "two", "three"];

#[unsafe(no_mangle)]
extern "C" fn first_function(stack: *const usize) -> ! {
    let count = unsafe { *stack };
    unsafe {
        ZEROS[999] += 5;
        COUNT += 1;
        let _ = writeln!(
            Output,
            "{count} {:?} {} {}",
            NAMES,
            ZEROS[999] + ZEROS[0],
            *&raw const COUNT
        );
    }
    let _ = writeln!(
        Output,
        "{:?} {:e} {:>8.3}|{:#x}",
        1.5f64,
        123456.0f64,
        2.0f32 / 3.0,
        u128::MAX / 7
    );
    let _ = writeln!(
        Output,
        "{:?} {:?}",
        "a,b,c".split(',').rev().nth(1),
        "12x".parse::<u8>()
    );
    linux(93, 42, 0, 0);
    loop {}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memcpy(to: *mut u8, from: *const u8, size: usize) -> *mut u8 {
    for i in 0..size {
        unsafe { *to.add(i) = *from.add(i) };
    }
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memset(to: *mut u8, byte: i32, size: usize) -> *mut u8 {
    for i in 0..size {
        unsafe { *to.add(i) = byte as u8 };
    }
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memcmp(left: *const u8, right: *const u8, size: usize) -> i32 {
    for i in 0..size {
        let (left, right) = unsafe { (*left.add(i), *right.add(i)) };
        if left != right {
            return left as i32 - right as i32;
        }
    }
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn bcmp(left: *const u8, right: *const u8, size: usize) -> i32 {
    unsafe { memcmp(left, right, size) }
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn stop(info: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(Output, "{info}");
    linux(93, 1, 0, 0);
    loop {}
}
