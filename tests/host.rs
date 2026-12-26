// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Added at the end of a program for rust1, to compile it with rustc for this
// computer. The Linux call numbers are the RISC-V ones.

unsafe extern "C" {
    #[link_name = "openat"]
    fn host_open(directory: i32, path: *const u8, flags: i32, mode: u32) -> i32;
    #[link_name = "close"]
    fn host_close(fd: i32) -> i32;
    #[link_name = "read"]
    fn host_read(fd: i32, to: *mut u8, size: usize) -> isize;
    #[link_name = "write"]
    fn host_write(fd: i32, from: *const u8, size: usize) -> isize;
    #[link_name = "mmap"]
    fn host_mmap(at: u64, size: usize, protection: i32, flags: i32, fd: i32, offset: i64) -> i64;
}

// Numbers of the Linux calls for RISC-V
const HOST_OPEN: u64 = 56;
const HOST_CLOSE: u64 = 57;
const HOST_READ: u64 = 63;
const HOST_WRITE: u64 = 64;
const HOST_EXIT: u64 = 93;
const HOST_MMAP: u64 = 222;

unsafe fn syscall(
    number: u64,
    first: u64,
    second: u64,
    third: u64,
    fourth: u64,
    fifth: u64,
    sixth: u64,
) -> i64 {
    unsafe {
        match number {
            HOST_OPEN => host_open(
                first as i32,
                second as *const u8,
                third as i32,
                fourth as u32,
            ) as i64,
            HOST_CLOSE => host_close(first as i32) as i64,
            HOST_READ => host_read(first as i32, second as *mut u8, third as usize) as i64,
            HOST_WRITE => host_write(first as i32, second as *const u8, third as usize) as i64,
            HOST_EXIT => std::process::exit(first as i32),
            HOST_MMAP => host_mmap(
                first,
                second as usize,
                third as i32,
                fourth as i32,
                fifth as i32,
                sixth as i64,
            ),
            _ => panic!("unknown Linux call {number}"),
        }
    }
}
