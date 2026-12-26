// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The file of the program: a header, jumps to the functions that have an address, the
// functions, and the memory

const PAGE: u64 = 4096;

unsafe fn put_long(p: *mut u8, at: usize, n: u64, size: u64) {
    write_number(p.add(at), n, size);
}

unsafe fn put_segment(header: *mut u8, i: usize, flags: u64, place: u64, address: u64, size: u64) {
    let p = header.add(64 + i * 56);
    put_long(p, 0, 1, 4);
    put_long(p, 4, flags, 4);
    put_long(p, 8, place, 8);
    put_long(p, 16, address, 8);
    put_long(p, 24, address, 8);
    put_long(p, 32, size, 8);
    put_long(p, 40, size, 8);
    put_long(p, 48, PAGE, 8);
}

unsafe fn write_all(file: u64, from: *mut u8, size: u64) {
    let mut done: u64 = 0;
    while done < size {
        let n = syscall(
            64,
            file,
            from.add(done as usize) as u64,
            size - done,
            0,
            0,
            0,
        );
        if n <= 0 {
            stop(b"cannot write the program");
        }
        done += n as u64;
    }
}

unsafe fn write_program(path: *mut u8) {
    // The sizes in the file are whole pages, and the memory is 0 after the last byte
    let first = reserve();
    let functions = first.add(PAGE as usize);
    let mut i: u32 = 0;
    while i < STUBS_COUNT {
        let at = i as u64 * 16;
        let distance = (PROGRAM_START + TEXT_PLACE) as i64
            + *MADE_AT.add(*STUBS.add(i as usize) as usize) as i64
            - (PROGRAM_START + at) as i64;
        let low = (distance << 52) >> 52;
        put_long(
            functions,
            at as usize,
            (AUIPC | T5 << 7) as u64 | (distance - low) as u64 & 0xfffff000,
            4,
        );
        put_long(
            functions,
            at as usize + 4,
            (JALR | T5 << 15) as u64 | (low as u64 & 0xfff) << 20,
            4,
        );
        i += 1;
    }
    let functions_size = round_up(STUBS_COUNT as u64 * 16 + 1, PAGE);
    let text_size = round_up(TEXT_SIZE as u64, PAGE);
    let memory_size = round_up(MEMORY_SIZE + 1, PAGE);
    put_long(first, 0, 0x10102464c457f, 8);
    // Executable, RISC-V
    put_long(first, 16, 2, 2);
    put_long(first, 18, 243, 2);
    put_long(first, 20, 1, 4);
    put_long(first, 24, PROGRAM_START + TEXT_PLACE, 8);
    put_long(first, 32, 64, 8);
    // Compressed instructions and floats of 64 bits can be used
    put_long(first, 48, 5, 4);
    put_long(first, 52, 64, 2);
    put_long(first, 54, 56, 2);
    put_long(first, 56, 3, 2);
    put_segment(first, 0, 5, PAGE, PROGRAM_START, functions_size);
    put_segment(
        first,
        1,
        5,
        PAGE + functions_size,
        PROGRAM_START + TEXT_PLACE,
        text_size,
    );
    put_segment(
        first,
        2,
        6,
        PAGE + functions_size + text_size,
        MEMORY as u64,
        memory_size,
    );
    // Write, create, empty: rwxr-xr-x
    let file = syscall(56, -100 as i64 as u64, path as u64, 577, 493, 0, 0);
    if file < 0 {
        stop(b"cannot write the program");
    }
    write_all(file as u64, first, PAGE + functions_size);
    write_all(file as u64, TEXT, text_size);
    write_all(file as u64, MEMORY, memory_size);
    syscall(57, file as u64, 0, 0, 0, 0, 0);
}

// The program starts with entry(argc: u64, argv: *mut *mut u8) -> u64
unsafe fn build(path: *mut u8) {
    collect_impls();
    find_core();
    init_lower();
    init_machine();
    let b = find_binding(crate_(CRATES_COUNT).root, VALUES, name_number(b"entry"));
    if b == 0 {
        stop(b"the program has no function entry");
    }
    make_program(instance(
        PLAIN,
        definition((*BINDINGS.add(b as usize)).definition).tree,
        UNIT,
    ));
    write_program(path);
}
