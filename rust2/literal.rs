// Copyright (C) 2026 Eugenio BAYE

// Values of numbers, characters and texts

// Up to 128 bits. suffix is the place of the type in the text, like 2 in 10u8
struct Integer {
    low: u64,
    high: u64,
    suffix: usize,
}

impl Integer {
    // 12 and the digit 3 are 123. By parts of 32 bits, to have what goes from low to high
    unsafe fn add_digit(&mut self, base: u64, digit_value: u64) {
        let first = (self.low & 0xFFFFFFFF) * base + digit_value;
        let second = (self.low >> 32) * base + (first >> 32);
        let is_too_large = self.high > (!0 - (second >> 32)) / base;
        if is_too_large {
            stop_with_message(b"number too large");
        }
        self.low = (second << 32) | (first & 0xFFFFFFFF);
        self.high = self.high * base + (second >> 32);
    }
}

// 0x is 16, 0o is 8, 0b is 2
fn base_of(text: &[u8]) -> u64 {
    let can_have_base = text.len() > 2 && text[0] == b'0';
    if !can_have_base {
        return 10;
    }
    return match text[1] {
        b'x' => 16,
        b'o' => 8,
        b'b' => 2,
        _ => 10,
    };
}

// 255 if it is not a digit
fn digit(character: u8) -> u8 {
    return match character {
        b'0'..=b'9' => character - b'0',
        b'a'..=b'f' => character - b'a' + 10,
        b'A'..=b'F' => character - b'A' + 10,
        _ => 255,
    };
}

/// The value of an integer in the source.
///
/// `0xFF_u8` has the base 16: the value is 255, and `suffix` is 5, the place of `u8`.
unsafe fn integer_value(text: &[u8]) -> Integer {
    let base = base_of(text);
    // After 0x, 0o or 0b
    let first_digit = if base == 10 { 0 } else { 2 };
    let mut integer = Integer {
        low: 0,
        high: 0,
        suffix: first_digit,
    };
    while integer.suffix < text.len() {
        let character = text[integer.suffix];
        if character != b'_' {
            let digit_value = digit(character) as u64;
            if digit_value >= base {
                break;
            }
            integer.add_digit(base, digit_value);
        }
        integer.suffix += 1;
    }
    return integer;
}

// One character of a text
struct Escape {
    value: u32,
    // Place after it
    end: usize,
}

unsafe fn utf8_value(text: &[u8], at: usize) -> Escape {
    let byte = text[at];
    let size = character_size(byte);
    // The first byte has fewer bits of the value when the character is longer
    let mut value = byte as u32 & (0x7F >> size);
    let mut i: usize = 1;
    while i < size {
        value = (value << 6) | (text[at + i] as u32 & 0x3F);
        i += 1;
    }
    return Escape {
        value,
        end: at + size,
    };
}

// \u{1F600}
unsafe fn unicode_value(text: &[u8], at: usize) -> Escape {
    let mut value: u32 = 0;
    // After \u{
    let mut i = at + 3;
    while text[i] != b'}' {
        if text[i] != b'_' {
            value = value * 16 + digit(text[i]) as u32;
        }
        i += 1;
    }
    return Escape { value, end: i + 1 };
}

// The character at a place of a text, where \ is a character like the others
unsafe fn plain_character(text: &[u8], at: usize) -> Escape {
    let byte = text[at];
    if byte >= 0x80 {
        return utf8_value(text, at);
    }
    return Escape {
        value: byte as u32,
        end: at + 1,
    };
}

// The character at a place of a text, that can be an escape like \n
unsafe fn character_value(text: &[u8], at: usize) -> Escape {
    if text[at] != b'\\' {
        return plain_character(text, at);
    }
    let value: u32 = match text[at + 1] {
        b'n' => 10,
        b'r' => 13,
        b't' => 9,
        b'0' => 0,
        b'x' => {
            return Escape {
                value: digit(text[at + 2]) as u32 * 16 + digit(text[at + 3]) as u32,
                end: at + 4,
            }
        }
        b'u' => {
            return unicode_value(text, at);
        }
        b'\\' | b'\'' | b'"' => text[at + 1] as u32,
        _ => {
            stop_with_message(b"unknown character after \\");
            0
        }
    };
    return Escape { value, end: at + 2 };
}

// Place of the first ' or " of a token
fn quote_place(text: &[u8]) -> usize {
    let mut i: usize = 0;
    while text[i] != b'"' && text[i] != b'\'' {
        i += 1;
    }
    return i;
}

unsafe fn add_text(character: u8) {
    if TEXTS_SIZE as u64 == TABLE_SIZE {
        stop_with_message(b"too much text");
    }
    *TEXTS.add(TEXTS_SIZE) = character;
    TEXTS_SIZE += 1;
}

// In UTF-8
unsafe fn add_character(code_point: u32) {
    if code_point < 0x80 {
        add_text(code_point as u8);
        return;
    }
    if code_point < 0x800 {
        add_text(0xC0 | (code_point >> 6) as u8);
        add_text(utf8_part(code_point));
        return;
    }
    if code_point < 0x10000 {
        add_text(0xE0 | (code_point >> 12) as u8);
    } else {
        add_text(0xF0 | (code_point >> 18) as u8);
        add_text(utf8_part(code_point >> 12));
    }
    add_text(utf8_part(code_point >> 6));
    add_text(utf8_part(code_point));
}

// A byte after the first one: 10 and the last 6 bits
fn utf8_part(bits: u32) -> u8 {
    return 0x80 | (bits as u8 & 0x3F);
}

// The bytes of a text, with its escapes replaced, and with 0 at the end for c"".
// They are put in TEXTS
unsafe fn text_value<'a>(kind: TokenKind, text: &[u8]) -> &'a [u8] {
    let start = TEXTS_SIZE;
    let first = quote_place(text);
    let is_raw = first > 0 && text[first - 1] != b'b' && text[first - 1] != b'c';
    let mut end = text.len() - 1;
    while text[end] != b'"' {
        end -= 1;
    }
    let mut i = first + 1;
    while i < end {
        let character = text[i];
        let is_windows_line = character == b'\r' && text[i + 1] == b'\n';
        let is_plain = is_raw || character != b'\\';
        let ends_line = text[i + 1] == b'\n' || text[i + 1] == b'\r';
        if is_windows_line {
            // The end of a line is always one byte
            i += 1;
        } else if is_plain {
            add_text(character);
            i += 1;
        } else if ends_line {
            i += 1;
            while text[i] == b' ' || text[i] == b'\n' || text[i] == b'\t' || text[i] == b'\r' {
                i += 1;
            }
        } else {
            let escape = character_value(text, i);
            if text[i + 1] == b'u' {
                add_character(escape.value);
            } else {
                add_text(escape.value as u8);
            }
            i = escape.end;
        }
    }
    if kind == TokenKind::CText {
        add_text(0);
    }
    return text_since(start);
}

// Value of the token "text"
unsafe fn text_in_token<'a>(place: usize) -> &'a [u8] {
    return text_value(TokenKind::Text, token_text(token(place)));
}
