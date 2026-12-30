// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The functions of runtime/ that std does not call, but that rustc and its crates do
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::fs::File;
use std::io::{Error, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::thread::JoinHandleExt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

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
    fn signal(signal: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn pthread_self() -> usize;
    fn pthread_kill(thread: usize, signal: c_int) -> c_int;
    fn isatty(file: c_int) -> c_int;
    fn getrandom(to: *mut u8, size: usize, flags: c_uint) -> isize;
    fn fchmodat(directory: c_int, path: *const c_char, rights: c_uint, flags: c_int) -> c_int;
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

static RECEIVER: AtomicUsize = AtomicUsize::new(0);

extern "C" fn receive(_signal: c_int) {
    RECEIVER.store(unsafe { pthread_self() }, Ordering::Relaxed);
}

fn wait_for_signal() -> usize {
    while RECEIVER.load(Ordering::Relaxed) == 0 {
        thread::yield_now();
    }
    RECEIVER.swap(0, Ordering::Relaxed)
}

// The thread that receives the signal is the one that pthread_kill names
fn signals_to_threads() {
    const USER_SIGNAL: c_int = 10;
    unsafe { signal(USER_SIGNAL, receive) };

    let first = unsafe { pthread_self() };
    println!("kill {}", unsafe { pthread_kill(first, USER_SIGNAL) });
    println!("first {}", wait_for_signal() == first);

    static IS_DONE: AtomicBool = AtomicBool::new(false);
    let other = thread::spawn(|| {
        while !IS_DONE.load(Ordering::Relaxed) {
            thread::yield_now();
        }
    });
    let number = other.as_pthread_t() as usize;
    println!("kill {}", unsafe { pthread_kill(number, USER_SIGNAL) });
    println!("other {}", wait_for_signal() == number);
    IS_DONE.store(true, Ordering::Relaxed);
    other.join().unwrap();
}

// A read that waits continues after a signal
fn signal_during_read() {
    const USER_SIGNAL: c_int = 10;
    let (mut from, mut to) = std::io::pipe().unwrap();
    let reader = thread::spawn(move || from.read(&mut [0; 4]).map_err(|error| error.kind()));
    thread::sleep(Duration::from_millis(100));
    unsafe { pthread_kill(reader.as_pthread_t() as usize, USER_SIGNAL) };
    wait_for_signal();
    to.write_all(b"one").unwrap();
    println!("read {:?}", reader.join().unwrap());
}

// The memory for such a stack is never there. The size is a power of 2, so a multiplication
// that overflows can give 0
fn too_large_stack() {
    let result = thread::Builder::new().stack_size(1 << 60).spawn(|| 1);
    println!("too large {}", result.is_err());
}

fn errors() {
    for number in [2, 95, 111, 133, 134, 4000, 0, -7] {
        println!("{}", Error::from_raw_os_error(number));
    }
}

fn rights() {
    const HERE: c_int = -100;
    let path = c"rights_of_a_file";
    File::create("rights_of_a_file").unwrap();
    println!("rights {}", unsafe {
        fchmodat(HERE, path.as_ptr(), 0o400, 0)
    });
    let is_readonly = std::fs::metadata("rights_of_a_file")
        .unwrap()
        .permissions()
        .readonly();
    println!("{is_readonly}");
    std::fs::remove_file("rights_of_a_file").unwrap();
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
    signals_to_threads();
    signal_during_read();
    too_large_stack();
    errors();
    rights();
    files();
    random();
}
