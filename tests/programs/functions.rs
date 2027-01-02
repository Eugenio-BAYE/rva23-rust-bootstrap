// Copyright (C) 2026 Eugenio BAYE

#![no_std]
fn fib(n: u64) -> u64 {
    if n < 2 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}
// The loop needs all the registers, so source and target stay in the frame. The address in source
// is still in a register when it is written behind target
unsafe fn read_and_keep_address(source: *mut u64, target: *mut *mut u64) -> u64 {
    let (mut a, mut b, mut c, mut d, mut e, mut f) = (1u64, 2u64, 3u64, 4u64, 5u64, 6u64);
    let (mut g, mut h, mut i, mut j, mut k, mut l) = (7u64, 8u64, 9u64, 10u64, 11u64, 12u64);
    while a < 100 {
        a += b;
        b ^= c;
        c += d;
        d ^= e;
        e += f;
        f ^= g;
        g += h;
        h ^= i;
        i += j;
        j ^= k;
        k += l;
        l ^= a;
    }
    unsafe {
        let value = *source;
        *target = source;
        value + (a ^ b ^ c ^ d ^ e ^ f ^ g ^ h ^ i ^ j ^ k ^ l)
    }
}
fn keeps_right_address() -> u64 {
    let mut number = 5u64;
    let mut kept: *mut u64 = core::ptr::null_mut();
    let sum = unsafe { read_and_keep_address(&mut number, &mut kept) };
    sum * 10 + (kept == &raw mut number) as u64
}
pub fn test() -> u64 {
    let mut s = 0;
    let mut i = 0;
    while i < 10 {
        s += fib(i);
        i += 1;
    }
    s * 10000 + keeps_right_address()
}
