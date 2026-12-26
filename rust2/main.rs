// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Commands. For now, only the ones that test the lexer:
//   rust2 tokens file...   write each token: kind, start, end, and its value
//   rust2 hash file...     write one number for each file, made from its tokens
//   rust2 tree edition file...   write each part of the tree, with the names of rustc

fn kind_letter(kind: Kind) -> u8 {
    match kind {
        Kind::Name => b'n',
        Kind::RawName => b'r',
        Kind::Lifetime => b'l',
        Kind::Integer => b'i',
        Kind::Float => b'f',
        Kind::Character => b'c',
        Kind::Byte => b'b',
        Kind::Text => b't',
        Kind::ByteText => b'u',
        Kind::CText => b'v',
        Kind::Symbol => b's',
        Kind::Open => b'(',
        Kind::Close => b')',
        Kind::End => b'e',
    }
}

fn mix(hash: u64, n: u64) -> u64 {
    return (hash ^ n) * 0x100000001B3;
}

// The value of a token as bytes: a name, a text, 4 bytes for a character, or 16
// bytes for an integer and then its type
unsafe fn token_value<'a>(t: &Token, file: &[u8]) -> &'a [u8] {
    let text = &file[t.start as usize..t.end as usize];
    let start = TEXTS_SIZE;
    match t.kind {
        Kind::Name | Kind::RawName | Kind::Lifetime => return name_text(t.value),
        Kind::Text | Kind::ByteText | Kind::CText => return text_value(t.kind, text),
        Kind::Character | Kind::Byte => {
            let c = character_value(text, quote_place(text) + 1).value;
            add_number(c as u64, 4);
        }
        Kind::Integer => {
            let n = integer_value(text);
            add_number(n.low, 8);
            add_number(n.high, 8);
            let mut i = n.suffix;
            while i < text.len() {
                add_text(text[i]);
                i += 1;
            }
        }
        _ => { }
    }
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}

unsafe fn add_number(n: u64, size: u32) {
    let mut i: u32 = 0;
    while i < size {
        add_text((n >> i * 8) as u8);
        i += 1;
    }
}

unsafe fn put_tokens(file: &[u8], with_hash: bool) {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    // Without End
    while i + 1 < TOKENS_COUNT {
        let t = &*TOKENS.add(i);
        let texts = TEXTS_SIZE;
        let value = token_value(t, file);
        TEXTS_SIZE = texts;
        if !with_hash {
            put_byte(kind_letter(t.kind));
            put(b" ");
            put_number(t.start as u64);
            put(b" ");
            put_number(t.end as u64);
            put(b" ");
        }
        hash = mix(mix(mix(hash, kind_letter(t.kind) as u64), t.start as u64), t.end as u64);
        let mut j: usize = 0;
        while j < value.len() {
            hash = mix(hash, value[j] as u64);
            if !with_hash {
                put_byte(b"0123456789ABCDEF"[(value[j] >> 4) as usize]);
                put_byte(b"0123456789ABCDEF"[(value[j] & 15) as usize]);
            }
            j += 1;
        }
        if !with_hash { put(b"\n"); }
        i += 1;
    }
    if with_hash {
        put_number(hash);
        put(b"\n");
    }
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc < 3 {
        write(2, b"usage: rust2 tokens|hash file... or rust2 tree edition file...\n");
        return 2;
    }
    TEXTS = reserve();
    NAMES = reserve() as *mut Name;
    NAME_FIRST = reserve() as *mut u32;
    TOKENS = reserve() as *mut Token;
    TREES = reserve() as *mut Tree;
    init_names();
    let command = bytes(*argv.add(1), length(*argv.add(1)));
    let with_hash = same_text(command, b"hash");
    let with_tree = same_text(command, b"tree");
    let mut edition: u32 = 0;
    let mut i: usize = 2;
    if with_tree {
        let year = *argv.add(2);
        while *year.add(edition as usize) != 0 { edition += 1; }
        if edition != 4 { stop(b"wrong edition"); }
        edition = 2000 + (*year.add(2) - b'0') as u32 * 10 + (*year.add(3) - b'0') as u32;
        i = 3;
    }
    while i < argc as usize {
        let path = *argv.add(i);
        TOKENS_COUNT = 0;
        let text = read_file(path);
        let mut lexer = Lexer { path, text, at: 0, open: 0 };
        lexer.all();
        if with_tree {
            TREES_COUNT = 0;
            let mut parser = Parser { path, text: text.as_ptr() as *mut u8, size: text.len(), at: 0, last: 0, limits: 0, edition };
            put_tree(parser.file(), text);
        } else {
            put_tokens(text, with_hash);
        }
        i += 1;
    }
    flush();
    return 0;
}
