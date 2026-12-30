// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The functions of the C library that std and rustc call, written in Rust. They are in
// extern "C" blocks there, and rust2 finds them here by their name. Only the ones they need
// are here, and only for RISC-V Linux.
//
// A C function that fails gives -1 and writes the number of the error in errno. Linux gives
// the number of the error directly, as a negative result: linux_result changes one to the
// other.
#![no_std]
#![allow(clippy::missing_safety_doc)]

mod direct;
mod directories;
mod errors;
mod files;
mod libraries;
mod lock;
mod memory;
mod names;
pub mod process;
pub mod semaphores;
mod spawn;
mod threads;
mod unwind;

unsafe extern "C" {
    // rust2 changes this call to the instruction ecall
    fn linux_call(
        number: u64,
        first: u64,
        second: u64,
        third: u64,
        fourth: u64,
        fifth: u64,
        sixth: u64,
    ) -> i64;
}

unsafe fn linux(number: u64, arguments: [u64; 6]) -> i64 {
    let [first, second, third, fourth, fifth, sixth] = arguments;
    unsafe { linux_call(number, first, second, third, fourth, fifth, sixth) }
}

// Linux uses the results from -4095 to -1 for errors
const LAST_ERROR: i64 = -4095;

unsafe fn linux_result(result: i64) -> i64 {
    let is_error = (LAST_ERROR..0).contains(&result);
    if !is_error {
        return result;
    }
    unsafe { *threads::__errno_location() = -result as i32 }
    -1
}
