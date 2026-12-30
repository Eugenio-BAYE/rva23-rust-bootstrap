// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// join for RISC-V Linux, written in the language of rust1. Usage: join output input...
// Writes all the inputs in the output, one after the other. rust1 reads only one file, and
// rust2 has many. An input must not be the output, because the output is emptied first.

const LINUX_OPEN: u64 = 56;
const LINUX_READ: u64 = 63;
const LINUX_WRITE: u64 = 64;

// Paths start from the current directory
const CURRENT_DIRECTORY: u64 = 0xFFFFFFFFFFFFFF9C;
const READ_ONLY: u64 = 0;
// Write, create the file, empty it if it exists
const WRITE_NEW: u64 = 0x241;
// Only the owner can read and write
const RIGHTS: u64 = 0x180;

const BUFFER_SIZE: u64 = 0x1000;
static mut BUFFER: [u8; 0x1000] = [0; 0x1000];

unsafe fn open(path: *mut u8, how: u64) -> i64 {
    return syscall(
        LINUX_OPEN,
        CURRENT_DIRECTORY,
        path as u64,
        how,
        RIGHTS,
        0,
        0,
    );
}

unsafe fn copy(input: u64, output: u64) -> bool {
    let buffer = &mut BUFFER as *mut [u8; 0x1000] as u64;
    loop {
        let size = syscall(LINUX_READ, input, buffer, BUFFER_SIZE, 0, 0, 0);
        if size <= 0 {
            return size == 0;
        }
        let written = syscall(LINUX_WRITE, output, buffer, size as u64, 0, 0, 0);
        if written != size {
            return false;
        }
    }
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc < 3 {
        return 2;
    }
    let output = open(*argv.add(1), WRITE_NEW);
    if output < 0 {
        return 1;
    }
    let mut i: usize = 2;
    while i < argc as usize {
        let input = open(*argv.add(i), READ_ONLY);
        let is_copied = input >= 0 && copy(input as u64, output as u64);
        if !is_copied {
            return 1;
        }
        i += 1;
    }
    return 0;
}
