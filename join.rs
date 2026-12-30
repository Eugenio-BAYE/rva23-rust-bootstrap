// Copyright (C) 2026 Eugenio BAYE

// join for RISC-V Linux, written in the language of rust1. Usage: join output input...
//
// Puts several files in one, one after the other: "join all.rs a.rs b.rs" writes a.rs, then b.rs,
// in all.rs. rust1 reads only one file, and rust2 has many. An input must not be the output,
// because the output is emptied first.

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

const EXIT_SUCCESS: u64 = 0;
const EXIT_FILE_ERROR: u64 = 1;
const EXIT_WRONG_USAGE: u64 = 2;

const BUFFER_SIZE: u64 = 0x1000;
static mut BUFFER: [u8; 0x1000] = [0; 0x1000];

// Linux gives a number to each open file. It is negative if the file cannot be opened
unsafe fn open_file(path: *mut u8, how: u64) -> i64 {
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

// Copies a file to the end of another one, in pieces of BUFFER_SIZE bytes at most. Returns false
// after an error
unsafe fn append_file(input_number: u64, output_number: u64) -> bool {
    let buffer_address = &mut BUFFER as *mut [u8; 0x1000] as u64;
    loop {
        let read_size = syscall(
            LINUX_READ,
            input_number,
            buffer_address,
            BUFFER_SIZE,
            0,
            0,
            0,
        );
        if read_size < 0 {
            return false;
        }
        let is_end_of_file = read_size == 0;
        if is_end_of_file {
            return true;
        }
        let written_size = syscall(
            LINUX_WRITE,
            output_number,
            buffer_address,
            read_size as u64,
            0,
            0,
            0,
        );
        if written_size != read_size {
            return false;
        }
    }
}

// For "join all.rs a.rs b.rs", the arguments are: 0 join, 1 all.rs, 2 a.rs, 3 b.rs
unsafe fn entry(arguments_count: u64, arguments: *mut *mut u8) -> u64 {
    if arguments_count < 3 {
        return EXIT_WRONG_USAGE;
    }
    let output_number = open_file(*arguments.add(1), WRITE_NEW);
    if output_number < 0 {
        return EXIT_FILE_ERROR;
    }
    let mut i: usize = 2;
    while i < arguments_count as usize {
        let input_number = open_file(*arguments.add(i), READ_ONLY);
        if input_number < 0 {
            return EXIT_FILE_ERROR;
        }
        let is_copied = append_file(input_number as u64, output_number as u64);
        if !is_copied {
            return EXIT_FILE_ERROR;
        }
        i += 1;
    }
    return EXIT_SUCCESS;
}
