// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Threads.
//
// A thread has one area of memory, from the lowest address: GUARD bytes that nobody can
// use, so that a stack that is too long stops the program, the stack, and its Thread at the
// end. The number that std uses for a thread is the address of its Thread.
//
// Linux keeps this address in the register tp of each thread. It is 0 for the first one,
// that Linux started without us.
//
// A thread cannot free its own stack, because it uses it until its last instruction.
// pthread_join does it, or the next pthread_create if nobody waits for the thread.
//
// A key is a number that std asks for, and each thread has its own value for it.

use crate::direct::{getpid, munmap};
use crate::lock::Lock;
use crate::memory::{new_area, protect};
use crate::{linux, linux_result};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

const LINUX_EXIT_THREAD: u64 = 93;
const LINUX_FUTEX: u64 = 98;
const LINUX_GET_PROCESSORS: u64 = 123;
const LINUX_SIGNAL_THREAD: u64 = 131;
const LINUX_PRCTL: u64 = 167;

const FUTEX_WAIT: u64 = 0;
const PRCTL_SET_NAME: u64 = 15;

// The new thread shares everything with the first one
const SHARE_MEMORY: u64 = 0x100;
const SHARE_DIRECTORY: u64 = 0x200;
const SHARE_FILES: u64 = 0x400;
const SHARE_SIGNALS: u64 = 0x800;
const SAME_PROCESS: u64 = 0x10000;
const SHARE_SEMAPHORES: u64 = 0x40000;
// Linux writes tp, and Thread.number at the start and at the end
const SET_POINTER: u64 = 0x80000;
const SET_NUMBER: u64 = 0x100000;
const CLEAR_NUMBER: u64 = 0x200000;
const NEW_THREAD: u64 = SHARE_MEMORY
    | SHARE_DIRECTORY
    | SHARE_FILES
    | SHARE_SIGNALS
    | SAME_PROCESS
    | SHARE_SEMAPHORES
    | SET_POINTER
    | SET_NUMBER
    | CLEAR_NUMBER;

const ERROR_NO_THREAD: i32 = 3;
const ERROR_TRY_AGAIN: i32 = 11;
const ERROR_NOT_DONE: i32 = 38;

const KEYS_MAX: usize = 1024;
// The functions at the end can give new values: try again, but not without an end
const END_ROUNDS: u32 = 4;

const PAGE: usize = 4096;
const GUARD: usize = 1 << 20;
// The code of rust2 keeps every value in the stack, so it needs more than std asks for.
// Linux only gives the memory that the thread uses
const STACK_FACTOR: usize = 16;
const STACK_ALIGN: usize = 16;

type AtEnd = unsafe extern "C" fn(*mut u8);

struct Thread {
    // The number of Linux for the thread, 0 when it does not run any more
    number: AtomicU32,
    errno: i32,
    values: [*mut u8; KEYS_MAX],
    function: extern "C" fn(*mut u8) -> *mut u8,
    data: *mut u8,
    result: *mut u8,
    area: usize,
    area_size: usize,
    // In the list UNWANTED
    next: *mut Thread,
}

extern "C" fn no_function(data: *mut u8) -> *mut u8 {
    data
}

static mut FIRST: Thread = Thread {
    number: AtomicU32::new(0),
    errno: 0,
    values: [null_mut(); KEYS_MAX],
    function: no_function,
    data: null_mut(),
    result: null_mut(),
    area: 0,
    area_size: 0,
    next: null_mut(),
};

static KEYS_COUNT: AtomicUsize = AtomicUsize::new(0);
static mut AT_END: [Option<AtEnd>; KEYS_MAX] = [None; KEYS_MAX];

// The threads that nobody waits for
static mut UNWANTED: *mut Thread = null_mut();
static UNWANTED_LOCK: Lock = Lock::new();

unsafe extern "C" {
    // rust2 changes these calls to instructions. The new thread starts with function, that
    // must not return
    fn new_thread(
        function: unsafe fn(),
        settings: u64,
        stack_end: usize,
        number_at_start: *mut AtomicU32,
        pointer: *mut Thread,
        number_at_end: *mut AtomicU32,
    ) -> i64;
    fn thread_pointer() -> *mut Thread;
}

fn this_thread() -> *mut Thread {
    let pointer = unsafe { thread_pointer() };
    if pointer.is_null() {
        &raw mut FIRST
    } else {
        pointer
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __errno_location() -> *mut i32 {
    unsafe { &raw mut (*this_thread()).errno }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_key_create(to: *mut u32, at_end: Option<AtEnd>) -> i32 {
    let key = KEYS_COUNT.fetch_add(1, Ordering::Relaxed);
    if key >= KEYS_MAX {
        return ERROR_TRY_AGAIN;
    }
    unsafe {
        AT_END[key] = at_end;
        *to = key as u32;
    }
    0
}

// The number of the key is not used again
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_key_delete(key: u32) -> i32 {
    unsafe { AT_END[key as usize] = None }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getspecific(key: u32) -> *mut u8 {
    unsafe { (*this_thread()).values[key as usize] }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setspecific(key: u32, value: *mut u8) -> i32 {
    unsafe { (*this_thread()).values[key as usize] = value }
    0
}

// Call the function of each key that has a value. If there is none, the answer is false
unsafe fn end_values(thread: *mut Thread) -> bool {
    let mut has_values = false;
    let count = KEYS_COUNT.load(Ordering::Relaxed).min(KEYS_MAX);
    for key in 0..count {
        let value = unsafe { (*thread).values[key] };
        let Some(at_end) = (unsafe { AT_END[key] }) else {
            continue;
        };
        if value.is_null() {
            continue;
        }
        has_values = true;
        unsafe {
            (*thread).values[key] = null_mut();
            at_end(value);
        }
    }
    has_values
}

// The first function of a new thread
unsafe fn run_thread() {
    let thread = this_thread();
    unsafe {
        (*thread).result = ((*thread).function)((*thread).data);
        for _ in 0..END_ROUNDS {
            if !end_values(thread) {
                break;
            }
        }
        // Linux writes 0 in number and wakes pthread_join
        linux(LINUX_EXIT_THREAD, [0; 6]);
    }
}

unsafe fn free_thread(thread: *mut Thread) {
    unsafe { munmap((*thread).area as *mut u8, (*thread).area_size) };
}

// Free the threads that nobody waits for and that do not run any more
unsafe fn free_unwanted() {
    UNWANTED_LOCK.lock();
    let mut link = &raw mut UNWANTED;
    unsafe {
        while !(*link).is_null() {
            let thread = *link;
            let is_running = (*thread).number.load(Ordering::Acquire) != 0;
            if is_running {
                link = &raw mut (*thread).next;
            } else {
                *link = (*thread).next;
                free_thread(thread);
            }
        }
    }
    UNWANTED_LOCK.unlock();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_create(
    to: *mut usize,
    settings: *const usize,
    function: extern "C" fn(*mut u8) -> *mut u8,
    data: *mut u8,
) -> i32 {
    unsafe { free_unwanted() };
    let stack_size = unsafe { *settings } * STACK_FACTOR;
    let area_size = (GUARD + stack_size + size_of::<Thread>()).next_multiple_of(PAGE);
    let area = unsafe { new_area(area_size) };
    if area == 0 {
        return ERROR_TRY_AGAIN;
    }
    let thread_at = (area + area_size - size_of::<Thread>()) & !(STACK_ALIGN - 1);
    let thread = thread_at as *mut Thread;
    let result = unsafe {
        protect(area, GUARD);
        // The rest of the new area is 0 already
        (*thread).function = function;
        (*thread).data = data;
        (*thread).area = area;
        (*thread).area_size = area_size;
        let number = &raw mut (*thread).number;
        new_thread(run_thread, NEW_THREAD, thread_at, number, thread, number)
    };
    if result < 0 {
        unsafe { munmap(area as *mut u8, area_size) };
        return ERROR_TRY_AGAIN;
    }
    unsafe { *to = thread_at };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_join(thread: usize, result: *mut *mut u8) -> i32 {
    let thread = thread as *mut Thread;
    unsafe {
        let number = &raw const (*thread).number;
        loop {
            let current = (*number).load(Ordering::Acquire);
            if current == 0 {
                break;
            }
            // Sleep if the number is still the same, until Linux clears it
            linux(
                LINUX_FUTEX,
                [number as u64, FUTEX_WAIT, current as u64, 0, 0, 0],
            );
        }
        if !result.is_null() {
            *result = (*thread).result;
        }
        free_thread(thread);
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_detach(thread: usize) -> i32 {
    let thread = thread as *mut Thread;
    UNWANTED_LOCK.lock();
    unsafe {
        (*thread).next = UNWANTED;
        UNWANTED = thread;
    }
    UNWANTED_LOCK.unlock();
    0
}

// Send a signal to one thread. The result is the number of the error
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_kill(thread: usize, signal: i32) -> i32 {
    let thread = thread as *mut Thread;
    let process = unsafe { getpid() } as u64;
    // Linux gives the number of the process to its first thread
    let is_first = thread == &raw mut FIRST;
    let number = if is_first {
        process
    } else {
        unsafe { (*thread).number.load(Ordering::Acquire) as u64 }
    };
    let has_ended = number == 0;
    if has_ended {
        return ERROR_NO_THREAD;
    }
    let arguments = [process, number, signal as u64, 0, 0, 0];
    -unsafe { linux(LINUX_SIGNAL_THREAD, arguments) } as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_self() -> usize {
    this_thread() as usize
}

// std only gives a name to the thread that calls
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setname_np(_thread: usize, name: *const u8) -> i32 {
    let arguments = [PRCTL_SET_NAME, name as u64, 0, 0, 0, 0];
    unsafe { -linux(LINUX_PRCTL, arguments) as i32 }
}

// The settings of a new thread: only the size of its stack
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_init(settings: *mut usize) -> i32 {
    unsafe { *settings = 0 }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_setstacksize(settings: *mut usize, size: usize) -> i32 {
    unsafe { *settings = size }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_destroy(_settings: *mut usize) -> i32 {
    0
}

// std asks for the end of the stack, to write a message if the program goes over it.
// Without an answer, the program stops without this message
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getattr_np(_thread: usize, _settings: *mut usize) -> i32 {
    ERROR_NOT_DONE
}

// std only calls the next two after an answer of pthread_getattr_np
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_getstack(
    _settings: *const usize,
    _start: *mut *mut u8,
    _size: *mut usize,
) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_getguardsize(
    _settings: *const usize,
    _size: *mut usize,
) -> i32 {
    ERROR_NOT_DONE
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

// The processors that this process can use, one bit for each
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sched_getaffinity(process: i32, size: usize, to: *mut u8) -> i32 {
    let arguments = [process as u64, size as u64, to as u64, 0, 0, 0];
    let result = unsafe { linux_result(linux(LINUX_GET_PROCESSORS, arguments)) };
    // Linux gives the number of bytes that it wrote
    if result < 0 { -1 } else { 0 }
}
