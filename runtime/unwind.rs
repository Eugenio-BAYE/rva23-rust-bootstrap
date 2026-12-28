// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Unwinding is to go back through the functions that are running, after a panic or for a
// backtrace. Our programs stop at the first panic, and they have no tables for this.
//
// The functions with a context are never called, because nothing makes a context. They are
// here because Cranelift puts all the data of an object file together: a program that uses one
// text of std also has the addresses of these functions.

// The names of functions for the text of a panic are not known: there is no function in the
// list
const END_OF_STACK: i32 = 5;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_Backtrace(_visit: usize, _data: *mut u8) -> i32 {
    END_OF_STACK
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_GetIP(_context: *mut u8) -> usize {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_GetCFA(_context: *mut u8) -> usize {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_GetDataRelBase(_context: *mut u8) -> usize {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_GetTextRelBase(_context: *mut u8) -> usize {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Unwind_FindEnclosingFunction(address: *mut u8) -> *mut u8 {
    address
}
