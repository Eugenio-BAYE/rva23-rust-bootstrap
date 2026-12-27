// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A semaphore is a number: sem_post adds 1, and sem_wait waits until it can remove 1.

use crate::{linux, linux_result};
use core::sync::atomic::{AtomicU32, Ordering};

const LINUX_FUTEX: u64 = 98;
const FUTEX_WAIT: u64 = 0;
const FUTEX_WAKE: u64 = 1;

const ERROR_INTERRUPTED: i32 = 4;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sem_init(
    semaphore: *mut AtomicU32,
    _is_for_processes: i32,
    value: u32,
) -> i32 {
    unsafe { semaphore.write(AtomicU32::new(value)) }
    0
}

// A handler of a signal can call this: it never waits
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sem_post(semaphore: *mut AtomicU32) -> i32 {
    unsafe {
        (*semaphore).fetch_add(1, Ordering::Release);
        linux(LINUX_FUTEX, [semaphore as u64, FUTEX_WAKE, 1, 0, 0, 0]);
    }
    0
}

// The result is -1 if a signal comes first
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sem_wait(semaphore: *mut AtomicU32) -> i32 {
    let value = unsafe { &*semaphore };
    loop {
        let remove_one = |current: u32| current.checked_sub(1);
        let removed = value.fetch_update(Ordering::Acquire, Ordering::Relaxed, remove_one);
        if removed.is_ok() {
            return 0;
        }
        // Sleep only if the number is still 0
        let arguments = [semaphore as u64, FUTEX_WAIT, 0, 0, 0, 0];
        let result = unsafe { linux(LINUX_FUTEX, arguments) };
        if result == -ERROR_INTERRUPTED as i64 {
            return unsafe { linux_result(result) as i32 };
        }
    }
}
