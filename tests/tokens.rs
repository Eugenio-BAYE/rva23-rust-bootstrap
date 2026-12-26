// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Reference for the lexer of rust2: a procedural macro, because only they can
// use the lexer of rustc. A file is put in "tokens::write!{ number @", a new line
// and "}". Its number and the line that "rust2 hash" writes are added to RESULT.
// With TOKENS, it is the lines of "rust2 tokens". Compile it with
// RUSTC_BOOTSTRAP=1, for the places.

#![feature(proc_macro_span)]

extern crate proc_macro;
use proc_macro::{Delimiter, Span, TokenStream, TokenTree};
use std::io::Write;

struct Token {
    kind: char,
    start: usize,
    end: usize,
    name: String,
}

fn literal_kind(text: &str) -> char {
    let bytes = text.as_bytes();
    if bytes[0].is_ascii_digit() {
        let based = text.starts_with("0x") || text.starts_with("0o") || text.starts_with("0b");
        let digits_end = text.find(|c: char| !c.is_ascii_digit() && c != '_').unwrap_or(text.len());
        let rest = &text[digits_end..];
        let exponent = rest.starts_with(['e', 'E']) && rest[1..].contains(|c: char| c.is_ascii_digit());
        return if !based && (rest.starts_with('.') || exponent) { 'f' } else { 'i' };
    }
    match (bytes[0], bytes[1]) {
        (b'\'', _) => 'c',
        (b'b', b'\'') => 'b',
        (b'b', _) => 'u',
        (b'c', _) => 'v',
        _ => 't',
    }
}

fn add(kind: char, span: Span, name: String, to: &mut Vec<Token>) {
    let range = span.byte_range();
    to.push(Token { kind, start: range.start, end: range.end, name });
}

fn is_comment(span: Span) -> bool {
    span.source_text().is_some_and(|text| text.starts_with("//") || text.starts_with("/*"))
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
                    add('(', group.span_open(), String::new(), to);
                }
                flatten(group.stream(), to);
                if has_brackets {
                    add(')', group.span_close(), String::new(), to);
                }
            }
            TokenTree::Ident(name) => {
                let text = name.to_string();
                let plain = text.trim_start_matches("r#").to_string();
                match quote.take() {
                    Some(start) => {
                        let end = name.span().byte_range().end;
                        to.push(Token { kind: 'l', start, end, name: plain });
                    }
                    None => add(if text.starts_with("r#") { 'r' } else { 'n' }, name.span(), plain, to),
                }
            }
            TokenTree::Punct(symbol) if symbol.as_char() == '\'' => quote = Some(symbol.span().byte_range().start),
            TokenTree::Punct(symbol) => add('s', symbol.span(), String::new(), to),
            TokenTree::Literal(literal) => add(literal_kind(&literal.to_string()), literal.span(), String::new(), to),
        }
    }
}

fn mix(hash: u64, n: u64) -> u64 {
    (hash ^ n).wrapping_mul(0x100000001B3)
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
        let space = if token.name.is_empty() { "" } else { " " };
        result += &format!("{} {from} {to}{space}{}\n", token.kind, token.name);
        hash = mix(mix(mix(hash, token.kind as u64), from as u64), to as u64);
        for byte in token.name.bytes() {
            hash = mix(hash, byte as u64);
        }
    }
    if std::env::var("TOKENS").is_err() {
        result = format!("{number} {hash}\n");
    }
    let path = std::env::var("RESULT").unwrap();
    let mut file = std::fs::File::options().create(true).append(true).open(path).unwrap();
    file.write_all(result.as_bytes()).unwrap();
    TokenStream::new()
}
