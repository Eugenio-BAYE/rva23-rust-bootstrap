// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Compile with rust0, M0 and hex2. Usage: sha256 file: print the SHA-256 of a file, like sha256sum
static mut K: *mut u64 = 0 as *mut u64;
static mut H: *mut u64 = 0 as *mut u64;
static mut W: *mut u64 = 0 as *mut u64;

unsafe fn alloc(size: u64) -> *mut u8 {
    return syscall(222, 0, size, 3, 34, (0 - 1) as u64, 0) as *mut u8;
}

unsafe fn low(x: u64) -> u64 {
    return x << 32 >> 32;
}

unsafe fn rotate(x: u64, n: u64) -> u64 {
    return low(x >> n | x << 32 - n);
}

unsafe fn hex_digit(c: u8) -> u64 {
    if c >= b'a' { return (c - b'a') as u64 + 10; }
    return (c - b'0') as u64;
}

// Read count numbers of 8 hexadecimal digits
unsafe fn read_table(to: *mut u64, text: *mut u8, count: usize) {
    let mut i: usize = 0;
    while i < count {
        let mut value: u64 = 0;
        let mut j: usize = 0;
        while j < 8 {
            value = value << 4 | hex_digit(*text.add((i << 3) + j));
            j = j + 1;
        }
        *to.add(i) = value;
        i = i + 1;
    }
}

unsafe fn block(p: *mut u8) {
    let mut i: usize = 0;
    while i < 16 {
        let q: *mut u8 = p.add(i << 2);
        *W.add(i) = (*q as u64) << 24 | (*q.add(1) as u64) << 16 | (*q.add(2) as u64) << 8 | *q.add(3) as u64;
        i = i + 1;
    }
    while i < 64 {
        let x: u64 = *W.add(i - 15);
        let y: u64 = *W.add(i - 2);
        let s0: u64 = rotate(x, 7) ^ rotate(x, 18) ^ x >> 3;
        let s1: u64 = rotate(y, 17) ^ rotate(y, 19) ^ y >> 10;
        *W.add(i) = low(*W.add(i - 16) + s0 + *W.add(i - 7) + s1);
        i = i + 1;
    }
    let mut a: u64 = *H;
    let mut b: u64 = *H.add(1);
    let mut c: u64 = *H.add(2);
    let mut d: u64 = *H.add(3);
    let mut e: u64 = *H.add(4);
    let mut f: u64 = *H.add(5);
    let mut g: u64 = *H.add(6);
    let mut h: u64 = *H.add(7);
    i = 0;
    while i < 64 {
        let s1: u64 = rotate(e, 6) ^ rotate(e, 11) ^ rotate(e, 25);
        let t1: u64 = h + s1 + (e & f ^ low(!e) & g) + *K.add(i) + *W.add(i);
        let s0: u64 = rotate(a, 2) ^ rotate(a, 13) ^ rotate(a, 22);
        let t2: u64 = s0 + (a & b ^ a & c ^ b & c);
        h = g;
        g = f;
        f = e;
        e = low(d + t1);
        d = c;
        c = b;
        b = a;
        a = low(t1 + t2);
        i = i + 1;
    }
    *H = low(*H + a);
    *H.add(1) = low(*H.add(1) + b);
    *H.add(2) = low(*H.add(2) + c);
    *H.add(3) = low(*H.add(3) + d);
    *H.add(4) = low(*H.add(4) + e);
    *H.add(5) = low(*H.add(5) + f);
    *H.add(6) = low(*H.add(6) + g);
    *H.add(7) = low(*H.add(7) + h);
}

// Fill the buffer with up to 64 bytes, a short read is not the end
unsafe fn read_block(fd: u64, p: *mut u8) -> i64 {
    let mut size: i64 = 0;
    while size < 64 {
        let n: i64 = syscall(63, fd, p.add(size as usize) as u64, (64 - size) as u64, 0, 0, 0);
        if n < 0 { return n; }
        if n == 0 { break; }
        size = size + n;
    }
    return size;
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc != 2 { return 2; }
    let fd: i64 = syscall(56, (0 - 100) as u64, *argv.add(1) as u64, 0, 0, 0, 0);
    if fd < 0 { return 1; }
    K = alloc(4096) as *mut u64;
    H = K.add(64);
    W = K.add(72);
    let buffer: *mut u8 = K.add(136) as *mut u8;
    read_table(K, b"428a2f9871374491b5c0fbcfe9b5dba53956c25b59f111f1923f82a4ab1c5ed5d807aa9812835b01243185be550c7dc372be5d7480deb1fe9bdc06a7c19bf174e49b69c1efbe47860fc19dc6240ca1cc2de92c6f4a7484aa5cb0a9dc76f988da983e5152a831c66db00327c8bf597fc7c6e00bf3d5a7914706ca63511429296727b70a852e1b21384d2c6dfc53380d13650a7354766a0abb81c2c92e92722c85a2bfe8a1a81a664bc24b8b70c76c51a3d192e819d6990624f40e3585106aa07019a4c1161e376c082748774c34b0bcb5391c0cb34ed8aa4a5b9cca4f682e6ff3748f82ee78a5636f84c878148cc7020890befffaa4506cebbef9a3f7c67178f2".as_ptr() as *mut u8, 64);
    read_table(H, b"6a09e667bb67ae853c6ef372a54ff53a510e527f9b05688c1f83d9ab5be0cd19".as_ptr() as *mut u8, 8);
    let mut total: u64 = 0;
    let mut size: i64 = 64;
    while size == 64 {
        size = read_block(fd as u64, buffer);
        if size < 0 { return 1; }
        total = total + size as u64;
        if size == 64 { block(buffer); }
    }
    let mut i: usize = size as usize;
    *buffer.add(i) = 128;
    i = i + 1;
    if i > 56 {
        while i < 64 { *buffer.add(i) = 0; i = i + 1; }
        block(buffer);
        i = 0;
    }
    while i < 56 { *buffer.add(i) = 0; i = i + 1; }
    while i < 64 {
        *buffer.add(i) = (total << 3 >> (63 - i << 3)) as u8;
        i = i + 1;
    }
    block(buffer);
    i = 0;
    while i < 64 {
        let digit: u8 = (*H.add(i >> 3) >> (7 - (i & 7) << 2)) as u8 & 15;
        if digit < 10 { *buffer.add(i) = b'0' + digit; } else { *buffer.add(i) = b'a' + digit - 10; }
        i = i + 1;
    }
    *buffer.add(64) = b'\n';
    if syscall(64, 1, buffer as u64, 65, 0, 0, 0) != 65 { return 1; }
    return 0;
}
