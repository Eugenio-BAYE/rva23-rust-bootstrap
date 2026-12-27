// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The functions of runtime/ that std does not call, but that rustc and its crates do
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

#[repr(C, align(8))]
struct Semaphore([u8; 32]);

#[repr(C)]
struct Place {
    file: *const c_char,
    start: *mut c_void,
    name: *const c_char,
    address: *mut c_void,
}

unsafe extern "C" {
    fn sem_init(semaphore: *mut Semaphore, is_for_processes: c_int, value: c_uint) -> c_int;
    fn sem_post(semaphore: *mut Semaphore) -> c_int;
    fn sem_wait(semaphore: *mut Semaphore) -> c_int;
    fn sigemptyset(set: *mut [u64; 16]) -> c_int;
    fn sigaddset(set: *mut [u64; 16], signal: c_int) -> c_int;
    fn isatty(file: c_int) -> c_int;
    fn getrandom(to: *mut u8, size: usize, flags: c_uint) -> isize;
    fn dladdr(function: *const c_void, place: *mut Place) -> c_int;
}

static mut READY: Semaphore = Semaphore([0; 32]);
static mut DONE: Semaphore = Semaphore([0; 32]);
static SUM: AtomicU32 = AtomicU32::new(0);

const ROUNDS: u32 = 200;
const THREADS: u32 = 3;

fn add_when_ready() {
    for _ in 0..ROUNDS {
        unsafe { while sem_wait(&raw mut READY) == -1 {} }
        SUM.fetch_add(1, Ordering::Relaxed);
        unsafe { sem_post(&raw mut DONE) };
    }
}

fn semaphores() {
    unsafe {
        println!("{}", sem_init(&raw mut READY, 0, 2));
        println!("{}", sem_init(&raw mut DONE, 0, 0));
    }
    let threads: Vec<_> = (0..THREADS)
        .map(|_| thread::spawn(add_when_ready))
        .collect();
    for _ in 0..ROUNDS * THREADS - 2 {
        unsafe { sem_post(&raw mut READY) };
    }
    for _ in 0..ROUNDS * THREADS {
        unsafe { while sem_wait(&raw mut DONE) == -1 {} }
    }
    println!("sum {}", SUM.load(Ordering::Relaxed));
    for thread in threads {
        thread.join().unwrap();
    }
}

fn signals() {
    let mut set = [u64::MAX; 16];
    unsafe {
        println!("{}", sigemptyset(&mut set));
        for signal in [1, 13, 31] {
            println!("{}", sigaddset(&mut set, signal));
        }
    }
    println!("{:x}", set[0]);
}

fn files() {
    let nothing = File::open("/dev/null").unwrap();
    println!("terminal {}", unsafe { isatty(nothing.as_raw_fd()) });

    let mut place: Place = unsafe { std::mem::zeroed() };
    let result = unsafe { dladdr(files as fn() as *const c_void, &mut place) };
    let file = unsafe { CStr::from_ptr(place.file) }.to_str().unwrap();
    let is_this_program = std::fs::canonicalize(file).unwrap() == std::env::current_exe().unwrap();
    println!("found {} {is_this_program}", result != 0);
}

fn random() {
    let mut bytes = [0u8; 64];
    println!("random {}", unsafe { getrandom(bytes.as_mut_ptr(), 64, 0) });
    println!("{}", bytes.iter().any(|&byte| byte != 0));
}

fn main() {
    semaphores();
    signals();
    files();
    random();
}
