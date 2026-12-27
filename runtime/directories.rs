// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Lists of the files in a directory. Linux writes several entries at a time in a buffer, in
// the format that std reads: its size is at the byte 16 of each entry.

use crate::direct::close;
use crate::files::open64;
use crate::memory::{free, malloc};
use crate::threads::__errno_location;
use crate::{linux, linux_result};
use core::ptr::null_mut;

const LINUX_GETDENTS64: u64 = 61;

// Only a directory, not for the programs that this one starts
const DIRECTORY: i32 = 0x10000 | 0x80000;
const ERROR_NO_MEMORY: i32 = 12;
const BUFFER_SIZE: usize = 0x8000;
const ENTRY_SIZE_PLACE: usize = 16;

#[repr(C, align(8))]
pub struct Directory {
    entries: [u8; BUFFER_SIZE],
    // The part of entries that is not read yet
    next: usize,
    end: usize,
    file: i32,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn opendir(path: *const u8) -> *mut Directory {
    let file = unsafe { open64(path, DIRECTORY, 0) };
    if file == -1 {
        return null_mut();
    }
    let directory = unsafe { fdopendir(file) };
    if directory.is_null() {
        unsafe { close(file) };
    }
    directory
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fdopendir(file: i32) -> *mut Directory {
    let directory = unsafe { malloc(size_of::<Directory>()) } as *mut Directory;
    if directory.is_null() {
        unsafe { *__errno_location() = ERROR_NO_MEMORY }
        return null_mut();
    }
    unsafe {
        (*directory).next = 0;
        (*directory).end = 0;
        (*directory).file = file;
    }
    directory
}

// The entry stays there until the next call. 0 at the end, or for an error
#[unsafe(no_mangle)]
pub unsafe extern "C" fn readdir64(directory: *mut Directory) -> *mut u8 {
    let directory = unsafe { &mut *directory };
    if directory.next == directory.end {
        let buffer = directory.entries.as_mut_ptr() as u64;
        let arguments = [directory.file as u64, buffer, BUFFER_SIZE as u64, 0, 0, 0];
        let size = unsafe { linux_result(linux(LINUX_GETDENTS64, arguments)) };
        if size <= 0 {
            return null_mut();
        }
        directory.next = 0;
        directory.end = size as usize;
    }
    let entry = &raw mut directory.entries[directory.next];
    let size = unsafe { *(entry.add(ENTRY_SIZE_PLACE) as *const u16) };
    directory.next += size as usize;
    entry
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dirfd(directory: *mut Directory) -> i32 {
    unsafe { (*directory).file }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn closedir(directory: *mut Directory) -> i32 {
    unsafe {
        let file = (*directory).file;
        free(directory as *mut u8);
        close(file)
    }
}
