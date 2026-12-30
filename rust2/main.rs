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

fn kind_letter(kind: TokenKind) -> u8 {
    match kind {
        TokenKind::Name => b'n',
        TokenKind::RawName => b'r',
        TokenKind::Lifetime => b'l',
        TokenKind::Integer => b'i',
        TokenKind::Float => b'f',
        TokenKind::Character => b'c',
        TokenKind::Byte => b'b',
        TokenKind::Text => b't',
        TokenKind::ByteText => b'u',
        TokenKind::CText => b'v',
        TokenKind::Symbol => b's',
        TokenKind::Open => b'(',
        TokenKind::Close => b')',
        TokenKind::Doc | TokenKind::End => b'e',
    }
}

fn mix(hash: u64, number: u64) -> u64 {
    return (hash ^ number) * 0x100000001B3;
}

// The value of a token as bytes: a name, a text, 4 bytes for a character, or 16
// bytes for an integer and then its type
unsafe fn token_value<'a>(token_info: &Token) -> &'a [u8] {
    let text = token_text(token_info);
    let start = TEXTS_SIZE;
    match token_info.kind {
        TokenKind::Name | TokenKind::RawName | TokenKind::Lifetime => {
            return name_text(token_info.value)
        }
        TokenKind::Text | TokenKind::ByteText | TokenKind::CText => {
            return text_value(token_info.kind, text)
        }
        TokenKind::Character | TokenKind::Byte => {
            let slot = character_value(text, quote_place(text) + 1).value;
            add_number(slot as u64, 4);
        }
        TokenKind::Integer => {
            let number_info = integer_value(text);
            add_number(number_info.low, 8);
            add_number(number_info.high, 8);
            let mut i = number_info.suffix;
            while i < text.len() {
                add_text(text[i]);
                i += 1;
            }
        }
        _ => {}
    }
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}

unsafe fn add_number(number: u64, size: u32) {
    let mut i: u32 = 0;
    while i < size {
        add_text((number >> i * 8) as u8);
        i += 1;
    }
}

unsafe fn put_tokens(with_hash: bool) {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    // Without End
    while i + 1 < TOKENS_COUNT {
        let token_info = token(i);
        if token_info.kind == TokenKind::Doc {
            i += 1;
            continue;
        }
        let texts = TEXTS_SIZE;
        let value = token_value(token_info);
        TEXTS_SIZE = texts;
        if !with_hash {
            put_byte(kind_letter(token_info.kind));
            put(b" ");
            put_number(token_info.start as u64);
            put(b" ");
            put_number(token_info.end as u64);
            put(b" ");
        }
        let with_kind = mix(hash, kind_letter(token_info.kind) as u64);
        hash = mix(
            mix(with_kind, token_info.start as u64),
            token_info.end as u64,
        );
        let mut column: usize = 0;
        while column < value.len() {
            hash = mix(hash, value[column] as u64);
            if !with_hash {
                put_byte(b"0123456789ABCDEF"[(value[column] >> 4) as usize]);
                put_byte(b"0123456789ABCDEF"[(value[column] & 15) as usize]);
            }
            column += 1;
        }
        if !with_hash {
            put(b"\n");
        }
        i += 1;
    }
    if with_hash {
        put_number(hash);
        put(b"\n");
    }
}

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

unsafe fn put_file_tokens(path: *mut u8, with_hash: bool) {
    TOKENS_COUNT = 0;
    FILES_COUNT = 0;
    read_tokens(path, 0);
    put_tokens(with_hash);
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
    let with_shape = same_text(command, b"shape");
    let is_tree_command = with_shape || same_text(command, b"tree");
    if is_tree_command {
        let edition = edition_number(argument(argv, 2));
        let mut i: usize = 3;
        while i < argc as usize {
            put_file_tree(*argv.add(i), edition, with_shape);
            i += 1;
        }
        flush();
        return 0;
    }
    let with_hash = same_text(command, b"hash");
    let is_unknown = !with_hash && !same_text(command, b"tokens");
    if is_unknown {
        stop_with_message(b"unknown command");
    }
    let mut i: usize = 2;
    while i < argc as usize {
        put_file_tokens(*argv.add(i), with_hash);
        i += 1;
    }
    flush();
    return 0;
}
