// Copyright (C) 2026 Eugenio BAYE

// The tokens that the macros write

unsafe fn copy_token(token_id: usize) -> Token {
    let token_info = token(token_id);
    return Token {
        kind: token_info.kind,
        symbol: token_info.symbol,
        file: token_info.file,
        context: token_info.context,
        start: token_info.start,
        end: token_info.end,
        value: token_info.value,
    };
}

unsafe fn add_token_copy(token_id: usize) {
    add_token(copy_token(token_id));
}

unsafe fn add_part_bracket(kind: TokenKind, part: u32, is_seen: bool) {
    add_token(Token {
        kind,
        symbol: 0,
        file: 0,
        context: 0,
        start: part,
        end: is_seen as u32,
        value: 0,
    });
}

// Link the brackets of new tokens two by two, and add End
unsafe fn finish_tokens(first: usize) {
    let mut open: usize = 0;
    let mut token_id = first;
    while token_id < TOKENS_COUNT {
        let token_info = token(token_id);
        if token_info.kind == TokenKind::Open {
            token_info.value = open as u32;
            open = token_id + 1;
        } else if token_info.kind == TokenKind::Close {
            if open == 0 {
                stop_with_message(b"wrong brackets in a macro");
            }
            let other = open - 1;
            open = token(other).value as usize;
            token(other).value = token_id as u32;
            token_info.value = other as u32;
        }
        token_id += 1;
    }
    let token_info = token(TOKENS_COUNT - 1);
    let file = if TOKENS_COUNT > first {
        token_info.file
    } else {
        0
    };
    let is_after_symbol = TOKENS_COUNT > first && token_info.symbol != 0;
    let place = if is_after_symbol { token_info.end } else { 0 };
    add_token(Token {
        kind: TokenKind::End,
        symbol: 0,
        file,
        context: 0,
        start: place,
        end: place,
        value: 0,
    });
}

unsafe fn has_docs(from: usize, to: usize) -> bool {
    let mut token_id = from;
    while token_id < to && token(token_id).kind != TokenKind::Doc {
        token_id += 1;
    }
    return token_id < to;
}

// Copy tokens, with #[doc = "text"] in place of /// text
unsafe fn copy_with_docs(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        if token(token_id).kind == TokenKind::Doc {
            emit_doc(token_text(token(token_id)));
        } else {
            add_token_copy(token_id);
        }
        token_id += 1;
    }
}

// The text is between r"" with enough # to have any character
unsafe fn emit_doc(comment: &[u8]) {
    let is_inside = comment[2] == b'!';
    let is_block = comment[1] == b'*';
    let end = if is_block {
        comment.len() - 2
    } else {
        comment.len()
    };
    let text = &comment[3..end];
    let hashes = longest_hashes(text) + 1;
    let first = write_source(if is_inside {
        b"#![doc = r"
    } else {
        b"#[doc = r"
    });
    write_hashes(hashes);
    write_source(b"\"");
    write_source(text);
    write_source(b"\"");
    write_hashes(hashes);
    write_source(b"] ");
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: first as usize,
        open: 0,
    };
    lexer.all_open();
}

unsafe fn write_hashes(count: usize) {
    let mut i: usize = 0;
    while i < count {
        write_source(b"#");
        i += 1;
    }
}

fn longest_hashes(text: &[u8]) -> usize {
    let mut longest: usize = 0;
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < text.len() {
        count = if text[i] == b'#' { count + 1 } else { 0 };
        if count > longest {
            longest = count;
        }
        i += 1;
    }
    return longest;
}

unsafe fn write_source(text: &[u8]) -> u32 {
    let file_info = &mut *FILES;
    let start = file_info.size;
    let mut i: usize = 0;
    while i < text.len() {
        *file_info.text.add(file_info.size) = text[i];
        file_info.size += 1;
        i += 1;
    }
    return start as u32;
}

unsafe fn add_source_token(kind: TokenKind, start: u32, value: u32) {
    add_token(Token {
        kind,
        symbol: 0,
        file: 0,
        context: 0,
        start,
        end: (*FILES).size as u32,
        value,
    });
}

// Tokens of a small text. $crate is core
unsafe fn emit(text: &[u8]) {
    let first = TOKENS_COUNT;
    let start = write_source(text);
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: start as usize,
        open: 0,
    };
    lexer.all_open();
    // So that two texts never touch
    write_source(b" ");
    let mut to = first;
    let mut token_id = first;
    while token_id < TOKENS_COUNT {
        *TOKENS.add(to) = copy_token(token_id);
        let is_crate_name = is_symbol(token_id, b'$') && token_id + 1 < TOKENS_COUNT;
        if is_crate_name {
            *TOKENS.add(to) = crate_token(find_crate(K_CORE));
            token_id += 1;
        }
        token_id += 1;
        to += 1;
    }
    TOKENS_COUNT = to;
}

unsafe fn crate_token(owner: u32) -> Token {
    return Token {
        kind: TokenKind::Name,
        symbol: 0,
        file: 0,
        context: 0,
        start: 0,
        end: owner,
        value: K_DOLLAR_CRATE,
    };
}

unsafe fn emit_name(name: u32) {
    let start = write_source(name_text(name));
    let kind = if name > LAST_RESERVED {
        TokenKind::Name
    } else {
        // A field like r#type
        TokenKind::RawName
    };
    add_source_token(kind, start, name);
    write_source(b" ");
}

unsafe fn emit_crate(owner: u32) {
    add_token(crate_token(owner));
}

unsafe fn add_number_token(number: u64, call: u32) {
    let mut digits: [u8; 20] = [0; 20];
    let mut at: usize = 20;
    let mut rest = number;
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest = rest / 10;
        if rest == 0 {
            break;
        }
    }
    let start = write_source(&digits[at..20]);
    add_source_token(TokenKind::Integer, start, 0);
    write_source(b" ");
}

// "text" or b"text"
unsafe fn add_text_token(kind: TokenKind, text: &[u8]) {
    let start = write_source(if kind == TokenKind::Text {
        b"\""
    } else {
        b"b\""
    });
    let digits = b"0123456789ABCDEF";
    let mut i: usize = 0;
    while i < text.len() {
        let character = text[i];
        let needs_backslash = character == b'"' || character == b'\\';
        let is_not_ascii_byte = kind == TokenKind::ByteText && character >= 0x80;
        let needs_code = character == b'\r' || is_not_ascii_byte;
        if needs_backslash {
            write_source(b"\\");
            write_source(&text[i..i + 1]);
        } else if needs_code {
            let code = [
                b'\\',
                b'x',
                digits[(character >> 4) as usize],
                digits[(character & 15) as usize],
            ];
            write_source(&code);
        } else {
            write_source(&text[i..i + 1]);
        }
        i += 1;
    }
    write_source(b"\"");
    add_source_token(kind, start, 0);
    write_source(b" ");
}

unsafe fn copy_tokens(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        add_token_copy(token_id);
        token_id += 1;
    }
}
