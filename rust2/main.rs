// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Commands. For now, only the ones that test the lexer:
//   rust2 tokens file...   write each token: kind, start, end, and its name
//   rust2 hash file...     write one number for each file, made from its tokens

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

unsafe fn put_tokens() {
    let mut i: usize = 0;
    // Without End
    while i + 1 < TOKENS_COUNT {
        let t = TOKENS.add(i);
        put_byte(kind_letter((*t).kind));
        put(b" ");
        put_number((*t).start as u64);
        put(b" ");
        put_number((*t).end as u64);
        match (*t).kind {
            Kind::Name | Kind::RawName | Kind::Lifetime => {
                put(b" ");
                put(name_text((*t).value));
            }
            _ => { }
        }
        put(b"\n");
        i += 1;
    }
}

unsafe fn hash_tokens() {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    while i + 1 < TOKENS_COUNT {
        let t = TOKENS.add(i);
        hash = mix(mix(mix(hash, kind_letter((*t).kind) as u64), (*t).start as u64), (*t).end as u64);
        match (*t).kind {
            Kind::Name | Kind::RawName | Kind::Lifetime => {
                let name = name_text((*t).value);
                let mut j: usize = 0;
                while j < name.len() {
                    hash = mix(hash, name[j] as u64);
                    j += 1;
                }
            }
            _ => { }
        }
        i += 1;
    }
    put_number(hash);
    put(b"\n");
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc < 3 {
        write(2, b"usage: rust2 tokens|hash file...\n");
        return 2;
    }
    TEXTS = reserve();
    NAMES = reserve() as *mut Name;
    NAME_FIRST = reserve() as *mut u32;
    TOKENS = reserve() as *mut Token;
    let command = *argv.add(1);
    let with_hash = same_text(bytes(command, length(command)), b"hash");
    let mut i: usize = 2;
    while i < argc as usize {
        let path = *argv.add(i);
        TOKENS_COUNT = 0;
        let mut lexer = Lexer { path, text: read_file(path), at: 0, open: 0 };
        lexer.all();
        if with_hash { hash_tokens(); } else { put_tokens(); }
        i += 1;
    }
    flush();
    return 0;
}
