// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The start of a program with std: the last crate of the list, after the crate "program".
// main and lang_start are not pub, but rust2 does not check it.
#![no_std]

// std changes this signal, so that a write to a closed pipe is an error and not the end
const DEFAULT_SIGPIPE: u8 = 0;

pub unsafe fn entry(count: u64, arguments: *mut *mut u8) -> u64 {
    unsafe { runtime::process::start(count as usize, arguments) }
    std::rt::lang_start(
        program::main,
        count as isize,
        arguments as *const *const u8,
        DEFAULT_SIGPIPE,
    ) as u64
}
