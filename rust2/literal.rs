// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Values of numbers, characters and texts

// Up to 128 bits. suffix is the place of the type in the text, like 2 in 10u8
struct Integer {
    low: u64,
    high: u64,
    suffix: usize,
}

// 255 if it is not a digit
fn digit(c: u8) -> u8 {
    return match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 255,
    };
}

unsafe fn integer_value(text: &[u8]) -> Integer {
    let mut n = Integer {
        low: 0,
        high: 0,
        suffix: 0,
    };
    let mut base: u64 = 10;
    let has_base = text.len() > 2 && text[0] == b'0';
    if has_base {
        base = match text[1] {
            b'x' => 16,
            b'o' => 8,
            b'b' => 2,
            _ => 10,
        };
        if base != 10 {
            n.suffix = 2;
        }
    }
    while n.suffix < text.len() {
        let c = text[n.suffix];
        if c != b'_' {
            let d = digit(c) as u64;
            if d >= base {
                break;
            }
            // By parts of 32 bits, to have what goes from low to high
            let first = (n.low & 0xFFFFFFFF) * base + d;
            let second = (n.low >> 32) * base + (first >> 32);
            if n.high > (!0 - (second >> 32)) / base {
                stop(b"number too large");
            }
            n.low = second << 32 | first & 0xFFFFFFFF;
            n.high = n.high * base + (second >> 32);
        }
        n.suffix += 1;
    }
    return n;
}

struct Escape {
    value: u32,
    // Place after it
    end: usize,
}

// The character at a place of a text, that can be an escape like \n
unsafe fn character_value(text: &[u8], at: usize) -> Escape {
    let byte = text[at];
    if byte >= 0x80 {
        let size: usize = if byte >= 0xF0 {
            4
        } else if byte >= 0xE0 {
            3
        } else {
            2
        };
        let mut value = byte as u32 & (0x7F >> size);
        let mut i: usize = 1;
        while i < size {
            value = value << 6 | text[at + i] as u32 & 0x3F;
            i += 1;
        }
        return Escape {
            value,
            end: at + size,
        };
    }
    if byte != b'\\' {
        return Escape {
            value: byte as u32,
            end: at + 1,
        };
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
            // \u{1F600}
            let mut index: u32 = 0;
            let mut i = at + 3;
            while text[i] != b'}' {
                if text[i] != b'_' {
                    index = index * 16 + digit(text[i]) as u32;
                }
                i += 1;
            }
            return Escape {
                value: index,
                end: i + 1,
            };
        }
        b'\\' | b'\'' | b'"' => text[at + 1] as u32,
        _ => {
            stop(b"unknown character after \\");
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

unsafe fn add_text(c: u8) {
    if TEXTS_SIZE as u64 == TABLE_SIZE {
        stop(b"too much text");
    }
    *TEXTS.add(TEXTS_SIZE) = c;
    TEXTS_SIZE += 1;
}

// In UTF-8
unsafe fn add_character(c: u32) {
    if c < 0x80 {
        add_text(c as u8);
        return;
    }
    if c < 0x800 {
        add_text(0xC0 | (c >> 6) as u8);
    } else {
        if c < 0x10000 {
            add_text(0xE0 | (c >> 12) as u8);
        } else {
            add_text(0xF0 | (c >> 18) as u8);
            add_text(0x80 | (c >> 12) as u8 & 0x3F);
        }
        add_text(0x80 | (c >> 6) as u8 & 0x3F);
    }
    add_text(0x80 | c as u8 & 0x3F);
}

// The bytes of a text, with its escapes replaced, and with 0 at the end for c"".
// They are put in TEXTS
unsafe fn text_value<'a>(kind: Kind, text: &[u8]) -> &'a [u8] {
    let start = TEXTS_SIZE;
    let first = quote_place(text);
    let is_raw = first > 0 && text[first - 1] != b'b' && text[first - 1] != b'c';
    let mut end = text.len() - 1;
    while text[end] != b'"' {
        end -= 1;
    }
    let mut i = first + 1;
    while i < end {
        let c = text[i];
        let is_windows_line = c == b'\r' && text[i + 1] == b'\n';
        if is_windows_line {
            // The end of a line is always one byte
            i += 1;
        } else if is_raw || c != b'\\' {
            add_text(c);
            i += 1;
        } else if text[i + 1] == b'\n' || text[i + 1] == b'\r' {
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
    if kind == Kind::CText {
        add_text(0);
    }
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}
