// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Added at the end of rust2, to compile it with rust2.

unsafe extern "C" {
    fn linux_call(
        number: u64,
        first: u64,
        second: u64,
        third: u64,
        fourth: u64,
        fifth: u64,
        sixth: u64,
    ) -> i64;
}

unsafe fn syscall(
    number: u64,
    first: u64,
    second: u64,
    third: u64,
    fourth: u64,
    fifth: u64,
    sixth: u64,
) -> i64 {
    return linux_call(number, first, second, third, fourth, fifth, sixth);
}
