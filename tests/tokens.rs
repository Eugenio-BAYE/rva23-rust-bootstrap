// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Reference for the lexer of rust2: a procedural macro, because only they can
// use the lexer of rustc. A file is put in "tokens::write!{ number @", a new line
// and "}". Its number and the line that "rust2 hash" writes are added to RESULT.
// With TOKENS, it is the lines of "rust2 tokens". Compile it with
// RUSTC_BOOTSTRAP=1, for the places.

#![feature(proc_macro_span, proc_macro_value)]

extern crate proc_macro;
use proc_macro::{Delimiter, Literal, Span, TokenStream, TokenTree};
use std::io::Write;

struct Token {
    kind: char,
    start: usize,
    end: usize,
    value: Vec<u8>,
}

fn literal_kind(text: &str) -> char {
    let bytes = text.as_bytes();
    if bytes[0].is_ascii_digit() {
        let based = text.starts_with("0x") || text.starts_with("0o") || text.starts_with("0b");
        let digits_end = text
            .find(|c: char| !c.is_ascii_digit() && c != '_')
            .unwrap_or(text.len());
        let rest = &text[digits_end..];
        let exponent =
            rest.starts_with(['e', 'E']) && rest[1..].contains(|c: char| c.is_ascii_digit());
        let is_float = !based && (rest.starts_with('.') || exponent);
        return if is_float { 'f' } else { 'i' };
    }
    match (bytes[0], bytes[1]) {
        (b'\'', _) => 'c',
        (b'b', b'\'') => 'b',
        (b'b', _) => 'u',
        (b'c', _) => 'v',
        _ => 't',
    }
}

fn literal_value(literal: &Literal) -> Vec<u8> {
    let text = literal.to_string();
    match literal_kind(&text) {
        't' => literal.str_value().unwrap().into_bytes(),
        'u' => literal.byte_str_value().unwrap(),
        'v' => literal.cstr_value().unwrap(),
        'c' => (literal.character_value().unwrap() as u32)
            .to_le_bytes()
            .to_vec(),
        'b' => (literal.byte_character_value().unwrap() as u32)
            .to_le_bytes()
            .to_vec(),
        'i' => {
            let (base, digits) = match text.get(..2) {
                Some("0x") => (16, &text[2..]),
                Some("0o") => (8, &text[2..]),
                Some("0b") => (2, &text[2..]),
                _ => (10, &text[..]),
            };
            let end = digits
                .find(|c: char| !c.is_digit(base) && c != '_')
                .unwrap_or(digits.len());
            let value = u128::from_str_radix(&digits[..end].replace('_', ""), base).unwrap();
            [&value.to_le_bytes(), digits[end..].as_bytes()].concat()
        }
        _ => Vec::new(),
    }
}

fn add(kind: char, span: Span, value: Vec<u8>, to: &mut Vec<Token>) {
    let range = span.byte_range();
    to.push(Token {
        kind,
        start: range.start,
        end: range.end,
        value,
    });
}

fn is_comment(span: Span) -> bool {
    span.source_text()
        .is_some_and(|text| text.starts_with("//") || text.starts_with("/*"))
}

fn flatten(stream: TokenStream, to: &mut Vec<Token>) {
    let mut quote = None;
    for tree in stream {
        // Comments of documentation are attributes for rustc
        if is_comment(tree.span()) {
            continue;
        }
        match tree {
            TokenTree::Group(group) => {
                let has_brackets = group.delimiter() != Delimiter::None;
                if has_brackets {
                    add('(', group.span_open(), Vec::new(), to);
                }
                flatten(group.stream(), to);
                if has_brackets {
                    add(')', group.span_close(), Vec::new(), to);
                }
            }
            TokenTree::Ident(name) => {
                let text = name.to_string();
                let plain = text.trim_start_matches("r#").to_string();
                match quote.take() {
                    Some(start) => {
                        let end = name.span().byte_range().end;
                        to.push(Token {
                            kind: 'l',
                            start,
                            end,
                            value: plain.into_bytes(),
                        });
                    }
                    None => add(
                        if text.starts_with("r#") { 'r' } else { 'n' },
                        name.span(),
                        plain.into_bytes(),
                        to,
                    ),
                }
            }
            TokenTree::Punct(symbol) if symbol.as_char() == '\'' => {
                quote = Some(symbol.span().byte_range().start)
            }
            TokenTree::Punct(symbol) => add('s', symbol.span(), Vec::new(), to),
            TokenTree::Literal(literal) => add(
                literal_kind(&literal.to_string()),
                literal.span(),
                literal_value(&literal),
                to,
            ),
        }
    }
}

fn mix(hash: u64, number: u64) -> u64 {
    (hash ^ number).wrapping_mul(0x100000001B3)
}

#[proc_macro]
pub fn write(input: TokenStream) -> TokenStream {
    let mut trees = input.into_iter();
    let number = trees.next().unwrap().to_string();
    let start = trees.next().unwrap().span().byte_range().end + 1;
    let mut tokens = Vec::new();
    flatten(trees.collect(), &mut tokens);
    let mut result = String::new();
    let mut hash = 0;
    for token in &tokens {
        let (from, to) = (token.start - start, token.end - start);
        let value: String = token
            .value
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect();
        result += &format!("{} {from} {to} {value}\n", token.kind);
        hash = mix(hash, token.kind as u64);
        hash = mix(hash, from as u64);
        hash = mix(hash, to as u64);
        for byte in &token.value {
            hash = mix(hash, *byte as u64);
        }
    }
    if std::env::var("TOKENS").is_err() {
        result = format!("{number} {hash}\n");
    }
    let path = std::env::var("RESULT").unwrap();
    let mut file = std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    file.write_all(result.as_bytes()).unwrap();
    TokenStream::new()
}
