// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Added after the modules with the programs of tests/programs, to build them with
// rust2: prints the result of each one.

unsafe extern "C" {
    fn linux_call(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64;
}

fn print(text: &[u8]) {
    unsafe {
        linux_call(64, 1, text.as_ptr() as u64, text.len() as u64, 0, 0, 0);
    }
}

fn print_number(number: u64) {
    if number > 9 {
        print_number(number / 10);
    }
    print(&[b'0' + (number % 10) as u8]);
}

pub unsafe fn entry(_argc: u64, _argv: *mut *mut u8) -> u64 {
    for (name, program) in PROGRAMS {
        print(name.as_bytes());
        print(b" ");
        print_number(program());
        print(b"\n");
    }
    0
}

struct Output;

impl core::fmt::Write for Output {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        print(text.as_bytes());
        Ok(())
    }
}

#[panic_handler]
fn stop(info: &core::panic::PanicInfo) -> ! {
    let _ = core::fmt::Write::write_fmt(&mut Output, format_args!("{info}\n"));
    loop {
        unsafe {
            linux_call(94, 101, 0, 0, 0, 0, 0);
        }
    }
}

// For the interpreter, that only gives one number
pub fn test() -> u64 {
    PROGRAMS.iter().fold(0, |all: u64, (_, program)| {
        all.wrapping_mul(1000003).wrapping_add(program())
    })
}
