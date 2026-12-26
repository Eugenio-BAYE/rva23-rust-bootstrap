// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// rust2 for RISC-V Linux, written in the language of rust1. The files of this
// directory are put together with catm.

// Linux calls and memory

// Each table has its own large area of addresses. Linux only gives the memory
// that is really used, so a table can grow without a copy. All the areas together must
// fit in the 256 GiB of Sv39
const TABLE_SIZE: u64 = 0x100000000;
const SMALL_TABLE_SIZE: u64 = 0x40000000;

unsafe fn reserve_size(size: u64) -> *mut u8 {
    // Read and write, private, without a file, not counted in advance
    let address = syscall(222, 0, size, 3, 0x4022, -1 as i64 as u64, 0);
    if address < 0 && address > -4096 {
        stop(b"not enough memory");
    }
    return address as *mut u8;
}

unsafe fn reserve() -> *mut u8 {
    return reserve_size(SMALL_TABLE_SIZE);
}

// For the tokens, the trees and the code
unsafe fn reserve_large() -> *mut u8 {
    return reserve_size(TABLE_SIZE);
}

unsafe fn exit(code: u64) {
    syscall(93, code, 0, 0, 0, 0, 0);
}

unsafe fn write(file: u64, text: &[u8]) {
    let mut done: usize = 0;
    while done < text.len() {
        let n = syscall(
            64,
            file,
            text.as_ptr().add(done) as u64,
            (text.len() - done) as u64,
            0,
            0,
            0,
        );
        if n <= 0 {
            exit(3);
        }
        done += n as usize;
    }
}

unsafe fn stop(message: &[u8]) {
    write(2, message);
    write(2, b"\n");
    exit(1);
}

const LONGEST_TEXT: usize = 0x1000000;

// The memory from an address, as a slice
unsafe fn bytes<'a>(start: *mut u8, size: usize) -> &'a [u8] {
    if size > LONGEST_TEXT {
        stop(b"text too long");
    }
    let all = &*(start as *mut [u8; LONGEST_TEXT]);
    return &all[..size];
}

// Size of a text that ends with 0
unsafe fn length(text: *mut u8) -> usize {
    let mut n: usize = 0;
    while *text.add(n) != 0 {
        n += 1;
    }
    return n;
}

// Text that is kept until the end

static mut TEXTS: *mut u8 = 0 as *mut u8;
static mut TEXTS_SIZE: usize = 0;

unsafe fn read_file<'a>(path: *mut u8) -> &'a [u8] {
    // -100 is the current directory
    let file = syscall(56, -100 as i64 as u64, path as u64, 0, 0, 0, 0);
    if file < 0 {
        write(2, bytes(path, length(path)));
        stop(b": cannot open this file");
    }
    if TEXTS_SIZE as u64 > TABLE_SIZE - 0x2000000 {
        stop(b"too much text");
    }
    let start = TEXTS.add(TEXTS_SIZE);
    let mut size: usize = 0;
    loop {
        let n = syscall(
            63,
            file as u64,
            start.add(size) as u64,
            (LONGEST_TEXT + 1 - size) as u64,
            0,
            0,
            0,
        );
        if n < 0 {
            stop(b"cannot read a file");
        }
        if n == 0 {
            break;
        }
        size += n as usize;
    }
    syscall(57, file as u64, 0, 0, 0, 0, 0);
    TEXTS_SIZE += size;
    return bytes(start, size);
}

// Output, written in large pieces

static mut OUTPUT: [u8; 65536] = [0; 65536];
static mut OUTPUT_SIZE: usize = 0;

unsafe fn flush() {
    write(1, &OUTPUT[..OUTPUT_SIZE]);
    OUTPUT_SIZE = 0;
}

unsafe fn put_byte(c: u8) {
    if OUTPUT_SIZE == OUTPUT.len() {
        flush();
    }
    OUTPUT[OUTPUT_SIZE] = c;
    OUTPUT_SIZE += 1;
}

unsafe fn put(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        put_byte(text[i]);
        i += 1;
    }
}

unsafe fn put_number(n: u64) {
    if n > 9 {
        put_number(n / 10);
    }
    put_byte(b'0' + (n % 10) as u8);
}
