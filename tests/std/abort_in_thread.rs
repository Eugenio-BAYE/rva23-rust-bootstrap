// Copyright (C) 2026 Eugenio BAYE

// A process that stops with abort() in its second thread: its parent must see the signal

unsafe extern "C" {
    fn fork() -> i32;
    fn waitpid(process: i32, status: *mut i32, options: i32) -> i32;
}

// The lower bits of a status have the signal, 0 if the process ended with an exit code
const SIGNAL_BITS: i32 = 0x7f;

fn main() {
    let mut count = 0;
    for _ in 0..20 {
        let process = unsafe { fork() };
        if process == 0 {
            let _ = std::thread::spawn(|| std::process::abort()).join();
        }
        let mut status = 0;
        unsafe { waitpid(process, &mut status, 0) };
        if status & SIGNAL_BITS == 6 {
            count += 1;
        }
    }
    println!("{count} of 20 processes stopped by the signal of abort");
}
