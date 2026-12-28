// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The names of computers, like example.com. To find their addresses is not done: std gives an
// error with the text below. The addresses that are written with numbers do not come here

const ERROR_FAILED: i32 = -4;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn getaddrinfo(
    _name: *const u8,
    _service: *const u8,
    _wanted: *const u8,
    _found: *mut *mut u8,
) -> i32 {
    ERROR_FAILED
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gai_strerror(_error: i32) -> *const u8 {
    c"the names of computers are not done in this runtime".as_ptr()
}

// Read the settings for the names again: there are none
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __res_init() -> i32 {
    0
}
