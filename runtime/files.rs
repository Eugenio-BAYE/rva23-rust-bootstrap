// Copyright (C) 2026 Eugenio BAYE

// Files. Linux only has the functions with a directory, such as openat, so the other ones
// give it HERE.

use crate::direct::{close, fcntl, ioctl};
use crate::memory::{free, malloc};
use crate::{linux, linux_result};
use core::ptr::null_mut;

const LINUX_GETCWD: u64 = 17;
const LINUX_DUP3: u64 = 24;
const LINUX_MKNODAT: u64 = 33;
const LINUX_MKDIRAT: u64 = 34;
const LINUX_UNLINKAT: u64 = 35;
const LINUX_SYMLINKAT: u64 = 36;
const LINUX_FCHMODAT: u64 = 53;
const LINUX_FCHOWNAT: u64 = 54;
const LINUX_OPENAT: u64 = 56;
const LINUX_PPOLL: u64 = 73;
const LINUX_READLINKAT: u64 = 78;
const LINUX_FSTATAT: u64 = 79;
const LINUX_UTIMENSAT: u64 = 88;
const LINUX_RECVFROM: u64 = 207;
const LINUX_RENAMEAT2: u64 = 276;

// Paths start in the current directory
const HERE: u64 = -100i64 as u64;

// Flags of the functions with a directory
const NOT_BEHIND_LINK: u64 = 0x100;
const DIRECTORY: u64 = 0x200;

// The kind of a file that two programs use to talk to each other
const PIPE: u32 = 0o10000;

const GET_FLAGS: i32 = 1;
// Read the settings of a terminal: TCGETS of Linux, which writes 36 bytes
const GET_TERMINAL: u64 = 0x5401;
const TERMINAL_SIZE: usize = 36;
// Open a file only for its path, without a right to read it. 0x80000: not for the programs
// that this one starts
const ONLY_PATH: i32 = 0x200000 | 0x80000;
const PATH_MAX: usize = 4096;
const LINK_MAX: usize = 32;

#[repr(C)]
struct Time {
    seconds: i64,
    nanoseconds: i64,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn open64(path: *const u8, flags: i32, mode: i64) -> i32 {
    let arguments = [HERE, path as u64, flags as u64, mode as u64, 0, 0];
    unsafe { linux_result(linux(LINUX_OPENAT, arguments)) as i32 }
}

// A Linux call with a path that starts in the current directory
unsafe fn here(number: u64, path: *const u8, second: u64, third: u64) -> i64 {
    unsafe { linux_result(linux(number, [HERE, path as u64, second, third, 0, 0])) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unlink(path: *const u8) -> i32 {
    unsafe { here(LINUX_UNLINKAT, path, 0, 0) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rmdir(path: *const u8) -> i32 {
    unsafe { here(LINUX_UNLINKAT, path, DIRECTORY, 0) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mkdir(path: *const u8, rights: u32) -> i32 {
    unsafe { here(LINUX_MKDIRAT, path, rights as u64, 0) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chmod(path: *const u8, rights: u32) -> i32 {
    unsafe { here(LINUX_FCHMODAT, path, rights as u64, 0) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn chown(path: *const u8, user: u32, group: u32) -> i32 {
    unsafe { here(LINUX_FCHOWNAT, path, user as u64, group as u64) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lchown(path: *const u8, user: u32, group: u32) -> i32 {
    let arguments = [
        HERE,
        path as u64,
        user as u64,
        group as u64,
        NOT_BEHIND_LINK,
        0,
    ];
    unsafe { linux_result(linux(LINUX_FCHOWNAT, arguments)) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn stat64(path: *const u8, result_address: *mut u8) -> i32 {
    unsafe { here(LINUX_FSTATAT, path, result_address as u64, 0) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn lstat64(path: *const u8, result_address: *mut u8) -> i32 {
    unsafe { here(LINUX_FSTATAT, path, result_address as u64, NOT_BEHIND_LINK) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn readlink(path: *const u8, result_address: *mut u8, size: usize) -> isize {
    unsafe { here(LINUX_READLINKAT, path, result_address as u64, size as u64) as isize }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn futimens(file: i32, times: *const u8) -> i32 {
    let arguments = [file as u64, 0, times as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_UTIMENSAT, arguments)) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rename(old_path: *const u8, new_path: *const u8) -> i32 {
    unsafe { here(LINUX_RENAMEAT2, old_path, HERE, new_path as u64) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn renameat(
    from_directory: i32,
    from: *const u8,
    to_directory: i32,
    to: *const u8,
) -> i32 {
    let arguments = [
        from_directory as u64,
        from as u64,
        to_directory as u64,
        to as u64,
        0,
        0,
    ];
    unsafe { linux_result(linux(LINUX_RENAMEAT2, arguments)) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mkfifo(path: *const u8, rights: u32) -> i32 {
    let kind_and_rights = PIPE | rights;
    unsafe { here(LINUX_MKNODAT, path, kind_and_rights as u64, 0) as i32 }
}

// The first path is only a text, so it has no directory
#[unsafe(no_mangle)]
pub unsafe extern "C" fn symlink(target_path: *const u8, path: *const u8) -> i32 {
    let arguments = [target_path as u64, HERE, path as u64, 0, 0, 0];
    unsafe { linux_result(linux(LINUX_SYMLINKAT, arguments)) as i32 }
}

// Unlike dup2, dup3 refuses two equal numbers
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dup2(file: i32, wanted: i32) -> i32 {
    if file == wanted {
        let is_open = unsafe { fcntl(file, GET_FLAGS, 0) } != -1;
        return if is_open { wanted } else { -1 };
    }
    unsafe { linux_result(linux(LINUX_DUP3, [file as u64, wanted as u64, 0, 0, 0, 0])) as i32 }
}

const LINUX_FCHMODAT2: u64 = 452;

// The first call has no flags. The second one has them, but only since Linux 6.6
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fchmodat(directory: i32, path: *const u8, rights: u32, flags: i32) -> i32 {
    let call = if flags == 0 {
        LINUX_FCHMODAT
    } else {
        LINUX_FCHMODAT2
    };
    let arguments = [
        directory as u64,
        path as u64,
        rights as u64,
        flags as u64,
        0,
        0,
    ];
    unsafe { linux_result(linux(call, arguments)) as i32 }
}

// The path without links: Linux gives it for a file that is open
#[unsafe(no_mangle)]
pub unsafe extern "C" fn realpath(path: *const u8, result_address: *mut u8) -> *mut u8 {
    let file = unsafe { open64(path, ONLY_PATH, 0) };
    if file == -1 {
        return null_mut();
    }
    let mut link = [0; LINK_MAX];
    let start = b"/proc/self/fd/";
    link[..start.len()].copy_from_slice(start);
    write_number(&mut link[start.len()..], file as u32);
    // The caller frees the result
    let result = if result_address.is_null() {
        unsafe { malloc(PATH_MAX) }
    } else {
        result_address
    };
    if result.is_null() {
        unsafe { close(file) };
        return null_mut();
    }
    let size = unsafe { readlink(link.as_ptr(), result, PATH_MAX - 1) };
    unsafe { close(file) };
    if size == -1 {
        if result_address.is_null() {
            unsafe { free(result) };
        }
        return null_mut();
    }
    unsafe { *result.offset(size) = 0 }
    result
}

// In decimal
pub fn write_number(digits: &mut [u8], number: u32) {
    let digits_count = number.checked_ilog10().unwrap_or(0) + 1;
    let mut rest = number;
    for place in (0..digits_count as usize).rev() {
        digits[place] = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn recv(
    socket: i32,
    result_address: *mut u8,
    size: usize,
    flags: i32,
) -> isize {
    let arguments = [
        socket as u64,
        result_address as u64,
        size as u64,
        flags as u64,
        0,
        0,
    ];
    unsafe { linux_result(linux(LINUX_RECVFROM, arguments)) as isize }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn getcwd(result_address: *mut u8, size: usize) -> *mut u8 {
    let result = unsafe {
        linux_result(linux(
            LINUX_GETCWD,
            [result_address as u64, size as u64, 0, 0, 0, 0],
        ))
    };
    if result == -1 {
        null_mut()
    } else {
        result_address
    }
}

// A time below 0 waits without an end
#[unsafe(no_mangle)]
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

// Only a terminal has settings
#[unsafe(no_mangle)]
pub unsafe extern "C" fn isatty(file: i32) -> i32 {
    let mut settings = [0u8; TERMINAL_SIZE];
    let result = unsafe { ioctl(file, GET_TERMINAL, settings.as_mut_ptr() as i64) };
    (result == 0) as i32
}
