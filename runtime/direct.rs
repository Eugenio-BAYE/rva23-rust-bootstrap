// Copyright (C) 2026 Eugenio BAYE

// The functions that only give their arguments to Linux, with the number of the Linux call.
// The numbers are in include/uapi/asm-generic/unistd.h of Linux.

use crate::{linux, linux_result};

fn six_arguments<const COUNT: usize>(given: [u64; COUNT]) -> [u64; 6] {
    let mut all = [0; 6];
    all[..COUNT].copy_from_slice(&given);
    all
}

macro_rules! direct {
    ($($number:literal: $name:ident($($argument:ident: $type:ty),*) -> $result:ty;)*) => {$(
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($argument: $type),*) -> $result {
            let arguments = six_arguments([$($argument as u64),*]);
            unsafe { linux_result(linux($number, arguments)) as $result }
        }
    )*};
}

// Files
direct! {
    23: dup(file: i32) -> i32;
    25: fcntl(file: i32, command: i32, argument: i64) -> i32;
    29: ioctl(file: i32, command: u64, argument: i64) -> i32;
    32: flock(file: i32, command: i32) -> i32;
    34: mkdirat(directory: i32, path: *const u8, rights: u32) -> i32;
    35: unlinkat(directory: i32, path: *const u8, flags: i32) -> i32;
    37: linkat(
        old_directory: i32, old_path: *const u8, new_directory: i32, new_path: *const u8, flags: i32
    ) -> i32;
    46: ftruncate64(file: i32, size: i64) -> i32;
    49: chdir(path: *const u8) -> i32;
    51: chroot(path: *const u8) -> i32;
    52: fchmod(file: i32, rights: u32) -> i32;
    55: fchown(file: i32, user: u32, group: u32) -> i32;
    56: openat64(directory: i32, path: *const u8, flags: i32, rights: i64) -> i32;
    57: close(file: i32) -> i32;
    59: pipe2(files: *mut i32, flags: i32) -> i32;
    62: lseek64(file: i32, distance: i64, start: i32) -> i64;
    63: read(file: i32, result_address: *mut u8, size: usize) -> isize;
    64: write(file: i32, data_address: *const u8, size: usize) -> isize;
    66: writev(file: i32, parts: *const u8, count: i32) -> isize;
    71: sendfile64(target_file: i32, source_file: i32, start: *mut i64, size: usize) -> isize;
    76: splice(
        source_file: i32, start: *mut i64, target_file: i32, target_start: *mut i64, size: usize, flags: u32
    ) -> isize;
    79: fstatat64(directory: i32, path: *const u8, result_address: *mut u8, flags: i32) -> i32;
    80: fstat(file: i32, result_address: *mut u8) -> i32;
    80: fstat64(file: i32, result_address: *mut u8) -> i32;
    82: fsync(file: i32) -> i32;
    83: fdatasync(file: i32) -> i32;
    88: utimensat(directory: i32, path: *const u8, times: *const u8, flags: i32) -> i32;
}

// Processes and time
direct! {
    95: waitid(kind: i32, process: u32, result_address: *mut u8, flags: i32, usage: *mut u8) -> i32;
    113: clock_gettime(clock: i32, result_address: *mut u8) -> i32;
    124: sched_yield() -> i32;
    129: kill(process: i32, signal: i32) -> i32;
    132: sigaltstack(stack: *const u8, old: *mut u8) -> i32;
    144: setgid(group: u32) -> i32;
    146: setuid(user: u32) -> i32;
    154: setpgid(process: i32, group: i32) -> i32;
    157: setsid() -> i32;
    159: setgroups(count: usize, groups: *const u32) -> i32;
    172: getpid() -> i32;
    260: wait4(process: i32, status: *mut i32, flags: i32, usage: *mut u8) -> i32;
    278: getrandom(result_address: *mut u8, size: usize, flags: u32) -> isize;
}

// Sockets
direct! {
    199: socketpair(family: i32, kind: i32, protocol: i32, files: *mut i32) -> i32;
    211: sendmsg(socket: i32, message: *const u8, flags: i32) -> isize;
    212: recvmsg(socket: i32, message: *mut u8, flags: i32) -> isize;
}

// Memory
direct! {
    215: munmap(address: *mut u8, size: usize) -> i32;
    222: mmap(
        address: *mut u8, size: usize, rights: i32, flags: i32, file: i32, file_position: i64
    ) -> *mut u8;
    222: mmap64(
        address: *mut u8, size: usize, rights: i32, flags: i32, file: i32, file_position: i64
    ) -> *mut u8;
    226: mprotect(address: *mut u8, size: usize, rights: i32) -> i32;
}
