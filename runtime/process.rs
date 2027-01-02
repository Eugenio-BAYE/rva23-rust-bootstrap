// Copyright (C) 2026 Eugenio BAYE

// The process: its arguments, its end, its signals and the time.

use crate::direct::{getpid, wait4};
use crate::memory::malloc;
use crate::{linux, linux_result};
use core::ffi::CStr;

const LINUX_EXIT_GROUP: u64 = 94;
const LINUX_CLOCK_NANOSLEEP: u64 = 115;
const LINUX_KILL_THREAD: u64 = 131;
const LINUX_THREAD_NUMBER: u64 = 178;
const LINUX_RT_SIGACTION: u64 = 134;
const LINUX_PPOLL: u64 = 73;

const SIGNAL_ABORT: u64 = 6;
// What a shell shows for a process that SIGNAL_ABORT stopped
const ABORT_CODE: i32 = 134;
const SIGNAL_ERROR: usize = usize::MAX;
// Size of the list of signals for Linux
const SIGNALS_SIZE: u64 = 8;

const PAGE_SIZE_NAME: i32 = 30;
const PAGE_SIZE: i64 = 4096;
const ERROR_WRONG_ARGUMENT: i32 = 22;

// The variables such as PATH=/bin, then 0. std reads and changes this list
#[unsafe(no_mangle)]
pub static mut environ: *mut *mut u8 = core::ptr::null_mut();
// Pairs of numbers that Linux gives after the variables, for getauxval
static mut START_VALUES: *const [u64; 2] = core::ptr::null();

// arguments has count texts, 0, the variables, 0, then the pairs of numbers
pub unsafe fn start(count: usize, arguments: *mut *mut u8) {
    unsafe {
        environ = arguments.add(count + 1);
        let mut end = environ;
        while !(*end).is_null() {
            end = end.add(1);
        }
        START_VALUES = end.add(1) as *const [u64; 2];
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn getauxval(name: u64) -> u64 {
    let mut pair = unsafe { START_VALUES };
    loop {
        let [this_name, value] = unsafe { *pair };
        let is_last = this_name == 0;
        let is_end_of_search = is_last || this_name == name;
        if is_end_of_search {
            return value;
        }
        pair = unsafe { pair.add(1) };
    }
}

// The place of a variable in the list, and the text after its =. At the end of the list, the
// text is null
unsafe fn find_variable(name: *const u8) -> (*mut *mut u8, *mut u8) {
    let mut variable = unsafe { environ };
    while unsafe { !(*variable).is_null() } {
        let mut text = unsafe { *variable };
        let mut wanted = name;
        while unsafe { *wanted != 0 && *wanted == *text } {
            text = unsafe { text.add(1) };
            wanted = unsafe { wanted.add(1) };
        }
        let is_found = unsafe { *wanted == 0 && *text == b'=' };
        if is_found {
            return (variable, unsafe { text.add(1) });
        }
        variable = unsafe { variable.add(1) };
    }
    (variable, core::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn getenv(name: *const u8) -> *mut u8 {
    unsafe { find_variable(name).1 }
}

// std gives name=value in two texts. The old text and the old list are not freed: a caller of
// getenv can still read them
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setenv(name: *const u8, value: *const u8, can_replace: i32) -> i32 {
    let (place, old) = unsafe { find_variable(name) };
    let must_keep_old = !old.is_null() && can_replace == 0;
    if must_keep_old {
        return 0;
    }
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    let value = unsafe { CStr::from_ptr(value) }.to_bytes_with_nul();
    unsafe {
        let text = malloc(name.len() + 1 + value.len());
        text.copy_from_nonoverlapping(name.as_ptr(), name.len());
        *text.add(name.len()) = b'=';
        let to = text.add(name.len() + 1);
        to.copy_from_nonoverlapping(value.as_ptr(), value.len());
        if old.is_null() {
            add_variable(place.offset_from(environ) as usize, text);
        } else {
            *place = text;
        }
    }
    0
}

unsafe fn add_variable(count: usize, name_and_value: *mut u8) {
    unsafe {
        // With the new one and the null at the end
        let list = malloc((count + 2) * size_of::<*mut u8>()) as *mut *mut u8;
        list.copy_from_nonoverlapping(environ, count);
        *list.add(count) = name_and_value;
        *list.add(count + 1) = core::ptr::null_mut();
        environ = list;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unsetenv(name: *const u8) -> i32 {
    let (mut place, old) = unsafe { find_variable(name) };
    if old.is_null() {
        return 0;
    }
    while unsafe { !(*place).is_null() } {
        unsafe {
            *place = *place.add(1);
            place = place.add(1);
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sysconf(name: i32) -> i64 {
    if name == PAGE_SIZE_NAME {
        return PAGE_SIZE;
    }
    unsafe { *crate::threads::__errno_location() = ERROR_WRONG_ARGUMENT }
    -1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn syscall(
    number: i64,
    first: i64,
    second: i64,
    third: i64,
    fourth: i64,
    fifth: i64,
    sixth: i64,
) -> i64 {
    let arguments = [first, second, third, fourth, fifth, sixth].map(|x| x as u64);
    unsafe { linux_result(linux(number as u64, arguments)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _exit(code: i32) -> ! {
    loop {
        unsafe { linux(LINUX_EXIT_GROUP, [code as u64, 0, 0, 0, 0, 0]) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn exit(code: i32) -> ! {
    unsafe { _exit(code) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn abort() -> ! {
    unsafe {
        // A signal for the whole process can come later, when this thread is already at _exit
        let thread = linux(LINUX_THREAD_NUMBER, [0; 6]) as u64;
        let arguments = [getpid() as u64, thread, SIGNAL_ABORT, 0, 0, 0];
        linux(LINUX_KILL_THREAD, arguments);
        _exit(ABORT_CODE)
    }
}

const LINUX_CLONE: u64 = 220;
const LINUX_EXECVE: u64 = 221;
// Linux sends this signal to the first process when the new one ends
const SIGNAL_CHILD: u64 = 17;

// The new process has a copy of all the memory, with the stack: it continues here too, with
// the result 0
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fork() -> i32 {
    unsafe { linux_result(linux(LINUX_CLONE, [SIGNAL_CHILD, 0, 0, 0, 0, 0])) as i32 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn waitpid(process: i32, status: *mut i32, flags: i32) -> i32 {
    unsafe { wait4(process, status, flags, core::ptr::null_mut()) }
}

const DEFAULT_DIRECTORIES: &CStr = c"/bin:/usr/bin";
const PATH_MAX: usize = 4096;
const ERROR_NO_FILE: i64 = -2;
const ERROR_NO_PERMISSION: i64 = -13;
const ERROR_NOT_A_DIRECTORY: i64 = -20;

// Become the program at this path. The result is an error, because there is no way back
unsafe fn execute(path: *const u8, arguments: *const *const u8) -> i64 {
    unsafe {
        let all = [path as u64, arguments as u64, environ as u64, 0, 0, 0];
        linux(LINUX_EXECVE, all)
    }
}

// A name without / is searched in the directories of the variable PATH
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execvp(name: *const u8, arguments: *const *const u8) -> i32 {
    let text = unsafe { CStr::from_ptr(name) }.to_bytes();
    if text.contains(&b'/') {
        return unsafe { linux_result(execute(name, arguments)) as i32 };
    }
    let given = unsafe { getenv(c"PATH".as_ptr()) };
    let directories = if given.is_null() {
        DEFAULT_DIRECTORIES
    } else {
        unsafe { CStr::from_ptr(given) }
    };
    let mut error = ERROR_NO_FILE;
    for directory in directories.to_bytes().split(|character| *character == b':') {
        let mut path = [0; PATH_MAX];
        let size = directory.len() + 1 + text.len();
        // The path ends with a 0
        let cannot_be_path = text.is_empty() || size >= PATH_MAX;
        if cannot_be_path {
            continue;
        }
        path[..directory.len()].copy_from_slice(directory);
        path[directory.len()] = b'/';
        path[directory.len() + 1..size].copy_from_slice(text);
        // An empty name in PATH is the current directory
        let start = if directory.is_empty() { 1 } else { 0 };
        let this_error = unsafe { execute(&raw const path[start], arguments) };
        let is_not_here = this_error == ERROR_NO_FILE || this_error == ERROR_NOT_A_DIRECTORY;
        if is_not_here {
            continue;
        }
        error = this_error;
        if error != ERROR_NO_PERMISSION {
            break;
        }
    }
    unsafe { linux_result(error) as i32 }
}

// std uses posix_spawn if the GNU library is recent enough. With this answer, it uses fork
// and execvp
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gnu_get_libc_version() -> *const u8 {
    c"0.0".as_ptr()
}

// Wait for a signal
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pause() -> i32 {
    unsafe { linux_result(linux(LINUX_PPOLL, [0; 6])) as i32 }
}

// Unlike the other functions, the result is the number of the error
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_nanosleep(
    clock: i32,
    flags: i32,
    time: *const u8,
    left: *mut u8,
) -> i32 {
    let arguments = [clock as u64, flags as u64, time as u64, left as u64, 0, 0];
    unsafe { -linux(LINUX_CLOCK_NANOSLEEP, arguments) as i32 }
}

// What to do for a signal: the struct of C, then the one of Linux
#[repr(C)]
pub struct SignalAction {
    handler: usize,
    blocked: [u64; 16],
    flags: i32,
    restorer: usize,
}

#[repr(C)]
#[derive(Default)]
struct LinuxSignalAction {
    handler: usize,
    flags: u64,
    blocked: u64,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaction(
    signal: i32,
    action: *const SignalAction,
    old: *mut SignalAction,
) -> i32 {
    let mut new_action = LinuxSignalAction::default();
    let mut old_action = LinuxSignalAction::default();
    let mut new_address = 0;
    if let Some(given) = unsafe { action.as_ref() } {
        new_action.handler = given.handler;
        new_action.flags = given.flags as u64;
        new_action.blocked = given.blocked[0];
        new_address = &raw const new_action as u64;
    }
    let old_address = &raw mut old_action as u64;
    let arguments = [signal as u64, new_address, old_address, SIGNALS_SIZE, 0, 0];
    let result = unsafe { linux_result(linux(LINUX_RT_SIGACTION, arguments)) as i32 };
    if let Some(given) = unsafe { old.as_mut() } {
        given.handler = old_action.handler;
        given.flags = old_action.flags as i32;
        given.blocked = [0; 16];
        given.blocked[0] = old_action.blocked;
    }
    result
}

// A set of signals has one bit for each signal, from signal 1
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigemptyset(signals: *mut [u64; 16]) -> i32 {
    unsafe { *signals = [0; 16] }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaddset(signals: *mut [u64; 16], signal: i32) -> i32 {
    let bit = signal as usize - 1;
    unsafe { (*signals)[bit / 64] |= 1 << (bit % 64) }
    0
}

// A call to Linux that waits starts again after the signal, in place of giving an error
const RESTART: i32 = 0x1000_0000;

// The result is the old handler
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal(signal: i32, handler: usize) -> usize {
    let action = SignalAction {
        handler,
        blocked: [0; 16],
        flags: RESTART,
        restorer: 0,
    };
    let mut old = SignalAction {
        handler: 0,
        blocked: [0; 16],
        flags: 0,
        restorer: 0,
    };
    if unsafe { sigaction(signal, &action, &mut old) } == -1 {
        return SIGNAL_ERROR;
    }
    old.handler
}
