// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Files. Most of the functions only call Linux with the same arguments.

use crate::{linux, linux_result};

const LINUX_GETCWD: u64 = 17;
const LINUX_DUP: u64 = 23;
const LINUX_FCNTL: u64 = 25;
const LINUX_UNLINKAT: u64 = 35;
const LINUX_OPENAT: u64 = 56;
const LINUX_CLOSE: u64 = 57;
const LINUX_LSEEK: u64 = 62;
const LINUX_READ: u64 = 63;
const LINUX_WRITE: u64 = 64;
const LINUX_WRITEV: u64 = 66;
const LINUX_PPOLL: u64 = 73;
const LINUX_FSTAT: u64 = 80;

// Paths start in the current directory
const HERE: u64 = -100i64 as u64;

#[repr(C)]
struct Time {
    seconds: i64,
    nanoseconds: i64,
}

#[no_mangle]
pub unsafe extern "C" fn open64(path: *const u8, flags: i32, mode: i64) -> i32 {
    let arguments = [HERE, path as u64, flags as u64, mode as u64, 0, 0];
    unsafe { linux_result(linux(LINUX_OPENAT, arguments)) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn close(file: i32) -> i32 {
    unsafe { linux_result(linux(LINUX_CLOSE, [file as u64, 0, 0, 0, 0, 0])) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn dup(file: i32) -> i32 {
    unsafe { linux_result(linux(LINUX_DUP, [file as u64, 0, 0, 0, 0, 0])) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn fcntl(file: i32, command: i32, argument: i64) -> i32 {
    let arguments = [file as u64, command as u64, argument as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_FCNTL, arguments)) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn read(file: i32, to: *mut u8, size: usize) -> isize {
    let arguments = [file as u64, to as u64, size as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_READ, arguments)) as isize }
}

#[no_mangle]
pub unsafe extern "C" fn write(file: i32, from: *const u8, size: usize) -> isize {
    let arguments = [file as u64, from as u64, size as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_WRITE, arguments)) as isize }
}

#[no_mangle]
pub unsafe extern "C" fn writev(file: i32, parts: *const u8, count: i32) -> isize {
    let arguments = [file as u64, parts as u64, count as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_WRITEV, arguments)) as isize }
}

#[no_mangle]
pub unsafe extern "C" fn lseek64(file: i32, distance: i64, from: i32) -> i64 {
    let arguments = [file as u64, distance as u64, from as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_LSEEK, arguments)) }
}

#[no_mangle]
pub unsafe extern "C" fn fstat64(file: i32, to: *mut u8) -> i32 {
    unsafe { linux_result(linux(LINUX_FSTAT, [file as u64, to as u64, 0, 0, 0, 0])) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn unlink(path: *const u8) -> i32 {
    unsafe { linux_result(linux(LINUX_UNLINKAT, [HERE, path as u64, 0, 0, 0, 0])) as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn getcwd(to: *mut u8, size: usize) -> *mut u8 {
    let result = unsafe { linux_result(linux(LINUX_GETCWD, [to as u64, size as u64, 0, 0, 0, 0])) };
    if result == -1 {
        core::ptr::null_mut()
    } else {
        to
    }
}

// A time below 0 waits without an end
#[no_mangle]
pub unsafe extern "C" fn poll(files: *mut u8, count: u64, milliseconds: i32) -> i32 {
    let time = Time {
        seconds: milliseconds as i64 / 1000,
        nanoseconds: milliseconds as i64 % 1000 * 1_000_000,
    };
    let limit = if milliseconds < 0 {
        0
    } else {
        &raw const time as u64
    };
    unsafe { linux_result(linux(LINUX_PPOLL, [files as u64, count, limit, 0, 0, 0])) as i32 }
}
