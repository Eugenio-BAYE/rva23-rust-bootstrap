// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Threads. There is only the first one for now: pthread_create gives an error.
//
// A key is a number that std asks for, and each thread has its own value for it.

const ERROR_TRY_AGAIN: i32 = 11;
const ERROR_NOT_DONE: i32 = 38;

const KEYS_MAX: usize = 128;

static mut KEYS_COUNT: u32 = 0;
static mut VALUES: [*mut u8; KEYS_MAX] = [core::ptr::null_mut(); KEYS_MAX];

#[no_mangle]
pub unsafe extern "C" fn pthread_key_create(to: *mut u32, _at_end: usize) -> i32 {
    unsafe {
        if KEYS_COUNT as usize == KEYS_MAX {
            return ERROR_TRY_AGAIN;
        }
        *to = KEYS_COUNT;
        KEYS_COUNT += 1;
    }
    0
}

// A key is not used again
#[no_mangle]
pub unsafe extern "C" fn pthread_key_delete(_key: u32) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_getspecific(key: u32) -> *mut u8 {
    unsafe { VALUES[key as usize] }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_setspecific(key: u32, value: *mut u8) -> i32 {
    unsafe { VALUES[key as usize] = value }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_self() -> usize {
    1
}

#[no_mangle]
pub unsafe extern "C" fn pthread_create(
    _to: *mut usize,
    _settings: *const usize,
    _function: usize,
    _data: *mut u8,
) -> i32 {
    ERROR_TRY_AGAIN
}

// The settings of a new thread: only the size of its stack
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_init(settings: *mut usize) -> i32 {
    unsafe { *settings = 0 }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setstacksize(settings: *mut usize, size: usize) -> i32 {
    unsafe { *settings = size }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_attr_destroy(_settings: *mut usize) -> i32 {
    0
}

// std asks for the end of the stack, to write a message if the program goes over it.
// Without an answer, the program stops without this message
#[no_mangle]
pub unsafe extern "C" fn pthread_getattr_np(_thread: usize, _settings: *mut usize) -> i32 {
    ERROR_NOT_DONE
}
