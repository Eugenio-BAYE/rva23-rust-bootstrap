// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The functions of the C library that std calls, written in Rust. std declares them in
// extern "C" blocks, and rust2 finds them here by their name. Only the ones that std needs
// are here, and only for RISC-V Linux.
//
// A C function that fails gives -1 and writes the number of the error in errno. Linux gives
// the number of the error directly, as a negative result: linux_result changes one to the
// other.
#![no_std]
#![allow(clippy::missing_safety_doc)]

mod errors;
mod files;
mod memory;
pub mod process;
mod threads;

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

static mut ERRNO: i32 = 0;

#[no_mangle]
pub unsafe extern "C" fn __errno_location() -> *mut i32 {
    &raw mut ERRNO
}

// Linux uses the results from -4095 to -1 for errors
const LAST_ERROR: i64 = -4095;

unsafe fn linux_result(result: i64) -> i64 {
    let is_error = (LAST_ERROR..0).contains(&result);
    if !is_error {
        return result;
    }
    unsafe { *__errno_location() = -result as i32 }
    -1
}
