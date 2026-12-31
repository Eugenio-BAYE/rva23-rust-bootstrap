// Copyright (C) 2026 Eugenio BAYE

// Write the tokens of a file, or one number made from them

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
            let character = character_value(text, quote_place(text) + 1).value;
            add_number(character as u64, 4);
        }
        TokenKind::Integer => {
            let number_info = integer_value(text);
            add_number(number_info.low, 8);
            add_number(number_info.high, 8);
            add_all_text(&text[number_info.suffix..]);
        }
        _ => {}
    }
    return text_since(start);
}

// The bytes of a number, from the smallest one
unsafe fn add_number(number: u64, size: u32) {
    let mut i: u32 = 0;
    while i < size {
        add_text((number >> (i * 8)) as u8);
        i += 1;
    }
}

unsafe fn mix_token(hash: u64, token_info: &Token, value: &[u8]) -> u64 {
    let with_kind = mix(hash, kind_letter(token_info.kind) as u64);
    let with_start = mix(with_kind, token_info.start as u64);
    let mut new_hash = mix(with_start, token_info.end as u64);
    let mut i: usize = 0;
    while i < value.len() {
        new_hash = mix(new_hash, value[i] as u64);
        i += 1;
    }
    return new_hash;
}

// Kind, start, end, and the bytes of the value
unsafe fn put_token(token_info: &Token, value: &[u8]) {
    put_byte(kind_letter(token_info.kind));
    put(b" ");
    put_number(token_info.start as u64);
    put(b" ");
    put_number(token_info.end as u64);
    put(b" ");
    let mut i: usize = 0;
    while i < value.len() {
        put_byte(b"0123456789ABCDEF"[(value[i] >> 4) as usize]);
        put_byte(b"0123456789ABCDEF"[(value[i] & 0xF) as usize]);
        i += 1;
    }
    put(b"\n");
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
        if with_hash {
            hash = mix_token(hash, token_info, value);
        } else {
            put_token(token_info, value);
        }
        i += 1;
    }
    if with_hash {
        put_number(hash);
        put(b"\n");
    }
}

unsafe fn put_file_tokens(path: *mut u8, with_hash: bool) {
    TOKENS_COUNT = 0;
    FILES_COUNT = 0;
    read_tokens(path, 0);
    put_tokens(with_hash);
}
