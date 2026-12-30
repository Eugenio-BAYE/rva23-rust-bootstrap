// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Shared libraries: there are none. All the code of a program is in its file.

use core::ptr::null_mut;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dlopen(_path: *const u8, _flags: i32) -> *mut u8 {
    null_mut()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn dlclose(_library: *mut u8) -> i32 {
    -1
}

// The reason of the last error. A caller asks for it only after an error
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dlerror() -> *const u8 {
    c"this runtime has no shared libraries".as_ptr()
}

// std uses this to find functions that some C libraries do not have: we have none of them
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dlsym(_library: *mut u8, _name: *const u8) -> *mut u8 {
    null_mut()
}

// What dladdr writes. This is Dl_info of the libc crate
#[repr(C)]
pub struct FunctionPlace {
    file: *const u8,
    start: *const u8,
    name: *const u8,
    address: *const u8,
}

// The file that contains a function: all the functions are in the program itself. Linux
// gives its path with this link
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dladdr(_function: *const u8, place: *mut FunctionPlace) -> i32 {
    let found = FunctionPlace {
        file: c"/proc/self/exe".as_ptr().cast(),
        start: null_mut(),
        name: null_mut(),
        address: null_mut(),
    };
    unsafe { *place = found }
    1
}
