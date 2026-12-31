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
const SEGMENTS_COUNT: u64 = 3;
const ELF_VERSION: u64 = 1;
const COPIED_TO_MEMORY: u64 = 1;
const CAN_RUN: u64 = 1;
const CAN_WRITE: u64 = 2;
const CAN_READ: u64 = 4;
// AUIPC and JALR, with a free place for the alignment
const STUB_SIZE: u64 = 16;

unsafe fn write_field(place: *mut u8, offset: u64, number: u64, size: u64) {
    write_number(place.add(offset as usize), number, size);
}

// One part of the file, that Linux copies to the memory
struct Segment {
    flags: u64,
    place_in_file: u64,
    address: u64,
    size: u64,
}

unsafe fn write_segment(header: *mut u8, number: u64, segment: &Segment) {
    let place = header.add((HEADER_SIZE + number * SEGMENT_SIZE) as usize);
    write_field(place, 0, COPIED_TO_MEMORY, 4);
    write_field(place, 4, segment.flags, 4);
    write_field(place, 8, segment.place_in_file, 8);
    // The address for the program, then the physical one, that Linux does not use
    write_field(place, 16, segment.address, 8);
    write_field(place, 24, segment.address, 8);
    // The size in the file, then in the memory
    write_field(place, 32, segment.size, 8);
    write_field(place, 40, segment.size, 8);
    write_field(place, 48, PAGE, 8);
}

unsafe fn write_all(file: u64, source: *mut u8, size: u64) {
    let mut written_size: u64 = 0;
    while written_size < size {
        let rest = source.add(written_size as usize) as u64;
        let rest_size = size - written_size;
        let written = syscall(LINUX_WRITE, file, rest, rest_size, 0, 0, 0);
        if written <= 0 {
            stop_with_message(b"cannot write the program");
        }
        written_size += written as u64;
    }
}

// A stub is a jump to a function. Its address is the address of the function for the program
unsafe fn write_stubs(stubs: *mut u8) {
    let mut i: u32 = 0;
    while i < STUBS_COUNT {
        let stub_place = i as u64 * STUB_SIZE;
        let function_place = code_place_of_instance(instance_of_stub(i)) as u64;
        let stub_address = PROGRAM_START + stub_place;
        let function_address = PROGRAM_START + TEXT_PLACE + function_place;
        let distance = function_address as i64 - stub_address as i64;
        let load_high_part = AUIPC | (T5 << TO_REGISTER_BIT) | high_20_bits(distance);
        let low_part = (low_12_bits(distance) as u32) << NUMBER_BIT;
        let jump = JALR | (T5 << FIRST_REGISTER_BIT) | low_part;
        write_field(stubs, stub_place, load_high_part as u64, 4);
        write_field(stubs, stub_place + 4, jump as u64, 4);
        i += 1;
    }
}

unsafe fn write_header(header: *mut u8) {
    write_field(header, 0, ELF_64_LITTLE, 8);
    write_field(header, 16, ELF_EXECUTABLE, 2);
    write_field(header, 18, ELF_RISCV, 2);
    write_field(header, 20, ELF_VERSION, 4);
    let first_instruction = PROGRAM_START + TEXT_PLACE;
    write_field(header, 24, first_instruction, 8);
    let segments_place = HEADER_SIZE;
    write_field(header, 32, segments_place, 8);
    write_field(header, 48, COMPRESSED | FLOATS_64, 4);
    write_field(header, 52, HEADER_SIZE, 2);
    write_field(header, 54, SEGMENT_SIZE, 2);
    write_field(header, 56, SEGMENTS_COUNT, 2);
}

/// Writes the file of the program.
///
/// It has four parts, and each one starts at a new page: the headers, the stubs, the code, then the
/// memory of the constants and of the statics.
unsafe fn write_program(path: *mut u8) {
    // Linux also needs memory to write a large file
    release_large(TREES as *mut u8);
    release_large(TOKENS as *mut u8);
    let header = reserve_memory();
    write_header(header);
    write_stubs(header.add(PAGE as usize));
    // The sizes in the file are whole pages, and the memory is 0 after the last byte
    let stubs = Segment {
        flags: CAN_READ | CAN_RUN,
        place_in_file: PAGE,
        address: PROGRAM_START,
        size: round_up(STUBS_COUNT as u64 * STUB_SIZE + 1, PAGE),
    };
    let code = Segment {
        flags: CAN_READ | CAN_RUN,
        place_in_file: stubs.place_in_file + stubs.size,
        address: PROGRAM_START + TEXT_PLACE,
        size: round_up(CODE_SIZE as u64, PAGE),
    };
    let memory = Segment {
        flags: CAN_READ | CAN_WRITE,
        place_in_file: code.place_in_file + code.size,
        address: MEMORY as u64,
        size: round_up(MEMORY_SIZE + 1, PAGE),
    };
    write_segment(header, 0, &stubs);
    write_segment(header, 1, &code);
    write_segment(header, 2, &memory);
    let file = open_file(path, WRITE_NEW);
    if file < 0 {
        stop_with_message(b"cannot write the program");
    }
    write_all(file as u64, header, PAGE + stubs.size);
    write_all(file as u64, CODE, code.size);
    write_all(file as u64, MEMORY, memory.size);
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
