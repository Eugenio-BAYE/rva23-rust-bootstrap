// Copyright (C) 2026 Eugenio BAYE

// The file of the program: a header, jumps to the functions that have an address, the
// functions, and the memory

const PAGE: u64 = 4096;

// The first 8 bytes: 0x7f, ELF, 64 bits, little endian, version 1
const ELF_64_LITTLE: u64 = 0x10102464c457f;
const ELF_EXECUTABLE: u64 = 2;
const ELF_RISCV: u64 = 243;
// The program can use compressed instructions and floats of 64 bits
const COMPRESSED: u64 = 1;
const FLOATS_64: u64 = 4;
const HEADER_SIZE: u64 = 64;
const SEGMENT_SIZE: u64 = 56;
const CAN_RUN: u64 = 1;
const CAN_WRITE: u64 = 2;
const CAN_READ: u64 = 4;
// AUIPC and JALR, with a free place for the alignment
const STUB_SIZE: u64 = 16;

unsafe fn put_long(place: *mut u8, at: usize, number: u64, size: u64) {
    write_number(place.add(at), number, size);
}

unsafe fn put_segment(header: *mut u8, i: usize, flags: u64, place: u64, address: u64, size: u64) {
    let segment = header.add(HEADER_SIZE as usize + i * SEGMENT_SIZE as usize);
    put_long(segment, 0, 1, 4);
    put_long(segment, 4, flags, 4);
    put_long(segment, 8, place, 8);
    put_long(segment, 16, address, 8);
    put_long(segment, 24, address, 8);
    put_long(segment, 32, size, 8);
    put_long(segment, 40, size, 8);
    put_long(segment, 48, PAGE, 8);
}

unsafe fn write_all(file: u64, from: *mut u8, size: u64) {
    let mut written_size: u64 = 0;
    while written_size < size {
        let written = syscall(
            LINUX_WRITE,
            file,
            from.add(written_size as usize) as u64,
            size - written_size,
            0,
            0,
            0,
        );
        if written <= 0 {
            stop_with_message(b"cannot write the program");
        }
        written_size += written as u64;
    }
}

// The file has three parts, each one starts at a new page: the headers and the stubs, the
// code, then the memory of the constants and of the statics. A stub is a jump to a
// function: its address is the address of the function for the program
unsafe fn write_program(path: *mut u8) {
    // Linux also needs memory to write a large file
    release_large(TREES as *mut u8);
    release_large(TOKENS as *mut u8);
    // The sizes in the file are whole pages, and the memory is 0 after the last byte
    let first = reserve_memory();
    let functions = first.add(PAGE as usize);
    let mut i: u32 = 0;
    while i < STUBS_COUNT {
        let stub_place = i as u64 * STUB_SIZE;
        let distance = (PROGRAM_START + TEXT_PLACE) as i64
            + code_place_of_instance(instance_of_stub(i)) as i64
            - (PROGRAM_START + stub_place) as i64;
        let load_high_part = AUIPC | (T5 << TO_REGISTER_BIT) | high_20_bits(distance);
        let low_part = (low_12_bits(distance) as u32) << NUMBER_BIT;
        let jump = JALR | (T5 << FIRST_REGISTER_BIT) | low_part;
        put_long(functions, stub_place as usize, load_high_part as u64, 4);
        put_long(functions, stub_place as usize + 4, jump as u64, 4);
        i += 1;
    }
    let functions_size = round_up(STUBS_COUNT as u64 * STUB_SIZE + 1, PAGE);
    let text_size = round_up(CODE_SIZE as u64, PAGE);
    let memory_size = round_up(MEMORY_SIZE + 1, PAGE);
    put_long(first, 0, ELF_64_LITTLE, 8);
    put_long(first, 16, ELF_EXECUTABLE, 2);
    put_long(first, 18, ELF_RISCV, 2);
    put_long(first, 20, 1, 4);
    put_long(first, 24, PROGRAM_START + TEXT_PLACE, 8);
    put_long(first, 32, HEADER_SIZE, 8);
    put_long(first, 48, COMPRESSED | FLOATS_64, 4);
    put_long(first, 52, HEADER_SIZE, 2);
    put_long(first, 54, SEGMENT_SIZE, 2);
    put_long(first, 56, 3, 2);
    put_segment(
        first,
        0,
        CAN_READ | CAN_RUN,
        PAGE,
        PROGRAM_START,
        functions_size,
    );
    put_segment(
        first,
        1,
        CAN_READ | CAN_RUN,
        PAGE + functions_size,
        PROGRAM_START + TEXT_PLACE,
        text_size,
    );
    put_segment(
        first,
        2,
        CAN_READ | CAN_WRITE,
        PAGE + functions_size + text_size,
        MEMORY as u64,
        memory_size,
    );
    let file = open_file(path, WRITE_NEW);
    if file < 0 {
        stop_with_message(b"cannot write the program");
    }
    write_all(file as u64, first, PAGE + functions_size);
    write_all(file as u64, CODE, text_size);
    write_all(file as u64, MEMORY, memory_size);
    close_file(file);
}

// The program starts with entry(argc: u64, argv: *mut *mut u8) -> u64
unsafe fn build(path: *mut u8) {
    collect_impls();
    find_core();
    init_lower();
    init_registers();
    init_machine();
    let binding = find_binding(crate_(CRATES_COUNT).root, VALUES, name_number(b"entry"));
    if binding == 0 {
        stop_with_message(b"the program has no function entry");
    }
    let start_function = definition(bound_definition(binding)).tree;
    make_program(instance(PLAIN, start_function, UNIT));
    write_program(path);
}
