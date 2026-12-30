// Copyright (C) 2026 Eugenio BAYE

// rust2 for RISC-V Linux, written in the language of rust1. The files of this
// directory are put together with join.rs.

// Linux calls

const LINUX_OPEN: u64 = 56;
const LINUX_CLOSE: u64 = 57;
const LINUX_READ: u64 = 63;
const LINUX_WRITE: u64 = 64;
const LINUX_EXIT: u64 = 93;
const LINUX_EXIT_ALL: u64 = 94;
const LINUX_CLONE: u64 = 220;
const LINUX_MUNMAP: u64 = 215;
const LINUX_MMAP: u64 = 222;

// Paths start in the current directory
const HERE: u64 = -100 as i64 as u64;
const READ_ONLY: u64 = 0;
// Write, create, empty
const WRITE_NEW: u64 = 1 | 0x40 | 0x200;
// rwxr-xr-x
const PROGRAM_MODE: u64 = 0x1ed;

// The result of a failed call is from -4095 to -1
const LAST_ERROR: i64 = -4095;
const NO_FILE: u64 = -1 as i64 as u64;
const READ_WRITE: u64 = 1 | 2;
// Private, without a file, not counted in advance
const NEW_MEMORY: u64 = 0x2 | 0x20 | 0x4000;
// Never at the place of other memory
const ONLY_HERE: u64 = 0x100000;

// Memory

// Each table has its own large area of addresses. Linux only gives the memory
// that is really used, so a table can grow without a copy. All the areas together must
// fit in the 256 GiB of Sv39
const TABLE_SIZE: u64 = 0x100000000;
const SMALL_TABLE_SIZE: u64 = 0x40000000;

unsafe fn reserve_size(size: u64) -> *mut u8 {
    let address = syscall(LINUX_MMAP, 0, size, READ_WRITE, NEW_MEMORY, NO_FILE, 0);
    let has_failed = address < 0 && address >= LAST_ERROR;
    if has_failed {
        stop_with_message(b"not enough memory");
    }
    return address as *mut u8;
}

unsafe fn reserve_memory() -> *mut u8 {
    return reserve_size(SMALL_TABLE_SIZE);
}

// For the tokens, the trees and the code
unsafe fn reserve_large() -> *mut u8 {
    return reserve_size(TABLE_SIZE);
}

// Give a table back to Linux. It must not be used again
unsafe fn release_large(table: *mut u8) {
    syscall(LINUX_MUNMAP, table as u64, TABLE_SIZE, 0, 0, 0, 0);
}

unsafe fn exit(code: u64) {
    syscall(LINUX_EXIT, code, 0, 0, 0, 0, 0);
}

unsafe fn write(file: u64, text: &[u8]) {
    let mut done: usize = 0;
    while done < text.len() {
        let written = syscall(
            LINUX_WRITE,
            file,
            text.as_ptr().add(done) as u64,
            (text.len() - done) as u64,
            0,
            0,
            0,
        );
        if written <= 0 {
            exit(3);
        }
        done += written as usize;
    }
}

unsafe fn stop_with_message(message: &[u8]) {
    write(2, message);
    write(2, b"\n");
    exit(1);
}

const LONGEST_TEXT: usize = 0x10000000;

// The memory from an address, as a slice
unsafe fn bytes<'a>(start: *mut u8, size: usize) -> &'a [u8] {
    if size > LONGEST_TEXT {
        stop_with_message(b"text too long");
    }
    let all = &*(start as *mut [u8; LONGEST_TEXT]);
    return &all[..size];
}

// Size of a text that ends with 0
unsafe fn length(text: *mut u8) -> usize {
    let mut index: usize = 0;
    while *text.add(index) != 0 {
        index += 1;
    }
    return index;
}

// Text that is kept until the end

static mut TEXTS: *mut u8 = 0 as *mut u8;
static mut TEXTS_SIZE: usize = 0;

// Negative if there is an error
unsafe fn open_file(path: *mut u8, how: u64) -> i64 {
    return syscall(LINUX_OPEN, HERE, path as u64, how, PROGRAM_MODE, 0, 0);
}

unsafe fn close_file(file: i64) {
    syscall(LINUX_CLOSE, file as u64, 0, 0, 0, 0, 0);
}

unsafe fn read_file<'a>(path: *mut u8) -> &'a [u8] {
    let file = open_file(path, READ_ONLY);
    if file < 0 {
        write(2, text_of_path(path));
        stop_with_message(b": cannot open this file");
    }
    if TEXTS_SIZE as u64 > TABLE_SIZE - 2 * LONGEST_TEXT as u64 {
        stop_with_message(b"too much text");
    }
    let start = TEXTS.add(TEXTS_SIZE);
    let mut size: usize = 0;
    loop {
        let read_now = syscall(
            LINUX_READ,
            file as u64,
            start.add(size) as u64,
            (LONGEST_TEXT + 1 - size) as u64,
            0,
            0,
            0,
        );
        if read_now < 0 {
            stop_with_message(b"cannot read a file");
        }
        if read_now == 0 {
            break;
        }
        size += read_now as usize;
    }
    close_file(file);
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

unsafe fn put_byte(byte: u8) {
    if OUTPUT_SIZE == OUTPUT.len() {
        flush();
    }
    OUTPUT[OUTPUT_SIZE] = byte;
    OUTPUT_SIZE += 1;
}

unsafe fn put(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        put_byte(text[i]);
        i += 1;
    }
}

unsafe fn put_number(number: u64) {
    if number > 9 {
        put_number(number / 10);
    }
    put_byte(b'0' + (number % 10) as u8);
}

// A path of Linux ends with a 0
unsafe fn text_of_path<'a>(path: *mut u8) -> &'a [u8] {
    return bytes(path, length(path));
}
