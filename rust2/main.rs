// Copyright (C) 2026 Eugenio BAYE

// Commands. A program is a text file that crates.rs explains
//   rust2 build program output   write the RISC-V program
//   rust2 run program            write the result of the function test of the last crate
// The other ones are for the tests:
//   rust2 tokens file...         write each token: kind, start, end, and its value
//   rust2 hash file...           write one number for each file, made from its tokens
//   rust2 tree edition file...   write each part of the tree, with the names of rustc
//   rust2 shape edition file...  write the tree without places
//   rust2 expand program         write the tree of the last crate after its macros
//   rust2 resolve program        only read the program and find the names and the types
//   rust2 names program          write what each path means
//   rust2 types program          write the types of the functions
//   rust2 values program         write the type of each value
//   rust2 sizes program          write the size of each type

// Read all the crates. The names are not searched for the command expand
unsafe fn load_program(path: *mut u8, with_names: bool) {
    init_expand();
    read_program(path);
    let mut crate_number: u32 = 1;
    while crate_number <= CRATES_COUNT {
        LAST_CRATE_TREE = TREES_COUNT;
        load_crate(crate_number);
        if with_names {
            resolve_crate(crate_number);
        }
        crate_number += 1;
    }
}

unsafe fn init_tables() {
    TEXTS = reserve_large();
    NAMES = reserve_memory() as *mut Name;
    NAME_FIRST = reserve_memory() as *mut u32;
    TOKENS = reserve_large() as *mut Token;
    ATTRIBUTES = reserve_memory() as *mut u32;
    TREES = reserve_large() as *mut Tree;
    FILES = reserve_memory() as *mut File;
    FILE_LINES = reserve_memory() as *mut *mut u32;
    FILE_LINES_COUNT = reserve_memory() as *mut u32;
    LINE_STARTS = reserve_memory() as *mut u32;
    init_names();
}

unsafe fn argument<'a>(argv: *mut *mut u8, i: usize) -> &'a [u8] {
    let text = *argv.add(i);
    return bytes(text, length(text));
}

// 2021 for b"2021"
unsafe fn edition_number(text: &[u8]) -> u32 {
    if text.len() != 4 {
        stop_with_message(b"wrong edition");
    }
    return 2000 + (text[2] - b'0') as u32 * 10 + (text[3] - b'0') as u32;
}

unsafe fn put_file_tree(path: *mut u8, edition: u32, with_shape: bool) {
    TOKENS_COUNT = 0;
    FILES_COUNT = 0;
    TREES_COUNT = 0;
    read_tokens(path, edition);
    let mut parser = new_parser(0, edition);
    let file = parser.read_file();
    if with_shape {
        put_shape(file, 0);
    } else {
        put_tree(file, 0);
    }
}

// The commands for a program whose bodies are read. False if it is another command
unsafe fn program_command(command: &[u8], program: *mut u8) -> bool {
    let has_output = same_text(command, b"types")
        || same_text(command, b"sizes")
        || same_text(command, b"values")
        || same_text(command, b"names")
        || same_text(command, b"run");
    let is_other_command = !has_output && !same_text(command, b"resolve");
    if is_other_command {
        return false;
    }
    load_program(program, true);
    if same_text(command, b"types") {
        put_signatures();
    } else if same_text(command, b"sizes") {
        put_sizes();
    } else if same_text(command, b"values") {
        put_values();
    } else if same_text(command, b"names") {
        put_names();
    } else if same_text(command, b"run") {
        put_run();
    }
    return true;
}

// The commands for files that are read alone. last is after the last file. False if it is another
// command
unsafe fn file_command(command: &[u8], argv: *mut *mut u8, last: usize) -> bool {
    let with_shape = same_text(command, b"shape");
    let is_tree_command = with_shape || same_text(command, b"tree");
    if is_tree_command {
        let edition = edition_number(argument(argv, 2));
        let mut i: usize = 3;
        while i < last {
            put_file_tree(*argv.add(i), edition, with_shape);
            i += 1;
        }
        return true;
    }
    let with_hash = same_text(command, b"hash");
    let is_token_command = with_hash || same_text(command, b"tokens");
    if !is_token_command {
        return false;
    }
    let mut i: usize = 2;
    while i < last {
        put_file_tokens(*argv.add(i), with_hash);
        i += 1;
    }
    return true;
}

// rust2 build program.txt output second: at the other place
unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc < 3 {
        write(
            2,
            b"usage: rust2 build program.txt output, or a command of main.rs\n",
        );
        return 2;
    }
    let is_second = argc > 4 && same_text(argument(argv, 4), b"second");
    init_program_memory(is_second);
    init_tables();
    ENVIRONMENT = argv.add(argc as usize + 1);
    let command = argument(argv, 1);
    let program = *argv.add(2);
    if same_text(command, b"build") {
        if argc < 4 {
            stop_with_message(b"usage: rust2 build program.txt output");
        }
        load_program(program, true);
        build(*argv.add(3));
        return 0;
    }
    if same_text(command, b"expand") {
        load_program(program, false);
        let root = crate_(CRATES_COUNT).root;
        put_shape(definition(root).tree, 0);
        put_derived();
        flush();
        return 0;
    }
    if program_command(command, program) {
        flush();
        return 0;
    }
    let last = argc as usize;
    if !file_command(command, argv, last) {
        stop_with_message(b"unknown command");
    }
    flush();
    return 0;
}
