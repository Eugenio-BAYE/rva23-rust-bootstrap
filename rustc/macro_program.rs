// Copyright (C) 2026 Eugenio BAYE

// The start of a program made of procedural macros, for the rustc of the chain.
//
// rustc normally loads the macros from a shared library with dlopen. The dlopen of runtime/
// always fails, so each crate of macros is a program, and rustc starts it. macro_programs.patch
// changes rustc for that, and adds the function serve, which has the messages between the two
// programs.
//
// runtime/macros.rs does the same work for rust2, with other messages
#![feature(proc_macro_internals)]

extern crate proc_macro;

use proc_macro::bridge::client::Client;
use proc_macro::bridge::program::serve;

unsafe extern "C" {
    // rustc makes this table for each crate of macros, and linker/ gives it this name
    safe static macro_table: &'static [Client];
}

#[unsafe(no_mangle)]
pub extern "C" fn main(_count: i32, _arguments: *const *const u8) -> i32 {
    serve(macro_table);
    0
}
