// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Added at the end of rust2, to compile it with rust2.

unsafe extern "C" {
    fn linux_call(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64;
}

unsafe fn syscall(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64 {
    return linux_call(n, a, b, c, d, e, f);
}
