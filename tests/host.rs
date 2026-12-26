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

unsafe fn syscall(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64 {
    unsafe {
        match n {
            56 => host_open(a as i32, b as *const u8, c as i32, d as u32) as i64,
            57 => host_close(a as i32) as i64,
            63 => host_read(a as i32, b as *mut u8, c as usize) as i64,
            64 => host_write(a as i32, b as *const u8, c as usize) as i64,
            93 => std::process::exit(a as i32),
            222 => host_mmap(a, b as usize, c as i32, d as i32, e as i32, f as i64),
            _ => panic!("unknown Linux call {n}"),
        }
    }
}
