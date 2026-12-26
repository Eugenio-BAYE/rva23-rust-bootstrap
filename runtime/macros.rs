// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The start of a program made of procedural macros: the last crate of the list, after the
// crate "program" that has the macros.
//
// A procedural macro is a function that reads tokens and gives other tokens. rust2 starts
// this program once, then asks for each call of a macro. The crate proc_macro is made of two
// sides: the client is what the macros use, and the server answers it. In rustc the server
// is the compiler. Here it is the type Server below, in the same program as the macros: it
// keeps the tokens, and only asks rust2 what it cannot know.
//
// They talk through the file 0, that is open in both directions. A message is its size in 4
// bytes, then numbers of 4 bytes and texts. A text is its size, then its bytes. The other
// side of these messages is in rust2/outside.rs.
#![feature(proc_macro_internals, proc_macro_diagnostic)]

extern crate proc_macro;

use proc_macro::bridge::client::Client;
use proc_macro::bridge::server::SAME_THREAD;
use proc_macro::bridge::{
    DelimSpan, Diagnostic, ExpnGlobals, Group, Ident, LitKind, Literal, Punct, TokenTree,
};
use proc_macro::{Delimiter, Level};
use std::fs::File;
use std::io::{Read, Write};
use std::ops::{Bound, Range};
use std::os::fd::FromRawFd;
use std::process::exit;
use std::rc::Rc;

const LINK: i32 = 0;
const DEFAULT_SIGPIPE: u8 = 0;

// What this program sends: the result of a macro, or a question
const RESULT: u32 = 0;
const ASK_TOKENS: u32 = 1;
const ASK_PLACE: u32 = 2;

// Kinds of tokens in the messages
const NAME: u32 = 0;
const RAW_NAME: u32 = 1;
const LIFETIME: u32 = 2;
const LITERAL: u32 = 3;
const SYMBOL: u32 = 4;
// For a symbol without space before the next one, like the first one of ->
const JOINED_SYMBOL: u32 = 5;
const OPEN: u32 = 6;
const CLOSE: u32 = 7;

// The call of the macro, instead of the number of a token
const CALL: u32 = u32::MAX;
// The same place, but the variables with this name are not the ones of the call
const INSIDE_MACRO: u32 = u32::MAX - 1;

// A token of rust2 for its place in the source, and one for the meaning of its name
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Span {
    place: u32,
    names: u32,
}

const CALL_SPAN: Span = Span {
    place: CALL,
    names: CALL,
};

type Symbol = Rc<str>;
type Tree = TokenTree<Tokens, Span, Symbol>;

#[derive(Clone, Default)]
struct Tokens(Rc<Vec<Tree>>);

pub unsafe fn entry(count: u64, arguments: *mut *mut u8) -> u64 {
    unsafe { runtime::process::start(count as usize, arguments) }
    std::rt::lang_start(
        main,
        count as isize,
        arguments as *const *const u8,
        DEFAULT_SIGPIPE,
    ) as u64
}

fn main() {
    let mut names = Message::default();
    names.number(program::PROC_MACROS.len() as u32);
    for (kind, name, attributes, _) in program::PROC_MACROS {
        names.number(*kind as u32);
        names.text(name);
        names.number(attributes.len() as u32);
        for attribute in *attributes {
            names.text(attribute);
        }
    }
    names.send();
    while let Some(mut call) = Answer::receive() {
        let result = run(&mut call);
        let mut message = Message::default();
        message.number(RESULT);
        message.tokens(&result);
        message.send();
    }
}

// A call: the count of the variables that have changed, their names and values, the number of
// the macro, the count of its lists of tokens, then these lists. There are two for an
// attribute: the tokens after its name, and the item
fn run(call: &mut Answer) -> Tokens {
    for _ in 0..call.number() {
        let name = call.text().to_string();
        // SAFETY: this program has only one thread between two calls
        unsafe { std::env::set_var(name, call.text()) };
    }
    let client: Client = program::PROC_MACROS[call.number() as usize].3;
    let has_two_inputs = call.number() == 2;
    let first = call.tokens();
    let result = if has_two_inputs {
        let item = call.tokens();
        client.run2(&SAME_THREAD, Server, first, item, true)
    } else {
        client.run1(&SAME_THREAD, Server, first, true)
    };
    match result {
        Ok(tokens) => tokens,
        Err(_) => exit(1),
    }
}

// Messages

#[derive(Default)]
struct Message(Vec<u8>);

impl Message {
    fn number(&mut self, number: u32) {
        self.0.extend(number.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u32);
        self.0.extend(text.as_bytes());
    }

    fn token(&mut self, kind: u32, span: Span, text: &str) {
        self.number(kind);
        self.number(span.place);
        self.number(span.names);
        self.text(text);
    }

    // The count of tokens is first, but it is only known at the end
    fn tokens(&mut self, tokens: &Tokens) {
        let start = self.0.len();
        self.number(0);
        let count = self.trees(tokens);
        self.0[start..start + 4].copy_from_slice(&count.to_le_bytes());
    }

    fn trees(&mut self, tokens: &Tokens) -> u32 {
        let mut count = 0;
        let mut trees = tokens.0.iter().peekable();
        while let Some(tree) = trees.next() {
            count += 1;
            match tree {
                TokenTree::Group(group) => {
                    let (open, close) = brackets(group.delimiter);
                    self.token(OPEN, group.span.open, open);
                    if let Some(inside) = &group.stream {
                        count += self.trees(inside);
                    }
                    self.token(CLOSE, group.span.close, close);
                    count += 1;
                }
                TokenTree::Punct(punct) => {
                    // proc_macro cuts 'a in two tokens
                    let lifetime = trees
                        .next_if(|next| punct.ch == b'\'' && matches!(next, TokenTree::Ident(_)));
                    if let Some(TokenTree::Ident(name)) = lifetime {
                        self.token(LIFETIME, name.span, &format!("'{}", name_text(name)));
                        continue;
                    }
                    let kind = if punct.joint { JOINED_SYMBOL } else { SYMBOL };
                    self.token(kind, punct.span, &(punct.ch as char).to_string());
                }
                TokenTree::Ident(name) => {
                    let kind = if name.is_raw { RAW_NAME } else { NAME };
                    self.token(kind, name.span, &name.sym);
                }
                TokenTree::Literal(literal) => {
                    self.token(LITERAL, literal.span, &literal_text(literal));
                }
            }
        }
        count
    }

    fn send(self) {
        let mut link = link();
        let size = self.0.len() as u32;
        let is_sent =
            link.write_all(&size.to_le_bytes()).is_ok() && link.write_all(&self.0).is_ok();
        if !is_sent {
            exit(1);
        }
    }

    fn ask(self) -> Answer {
        self.send();
        Answer::receive().unwrap_or_else(|| exit(1))
    }
}

// The file 0 stays open when this value is lost
fn link() -> std::mem::ManuallyDrop<File> {
    std::mem::ManuallyDrop::new(unsafe { File::from_raw_fd(LINK) })
}

struct Answer {
    bytes: Vec<u8>,
    at: usize,
}

impl Answer {
    // None when rust2 has finished
    fn receive() -> Option<Answer> {
        let mut link = link();
        let mut size = [0; 4];
        link.read_exact(&mut size).ok()?;
        let mut bytes = vec![0; u32::from_le_bytes(size) as usize];
        link.read_exact(&mut bytes).ok()?;
        Some(Answer { bytes, at: 0 })
    }

    fn number(&mut self) -> u32 {
        let bytes = self.bytes[self.at..self.at + 4].try_into().unwrap();
        self.at += 4;
        u32::from_le_bytes(bytes)
    }

    fn text(&mut self) -> &str {
        let size = self.number() as usize;
        let start = self.at;
        self.at += size;
        std::str::from_utf8(&self.bytes[start..self.at]).expect("a source file is not in UTF-8")
    }

    fn tokens(&mut self) -> Tokens {
        let count = self.number();
        let mut trees = Vec::new();
        // The lists around the current one, with the place of their open bracket
        let mut outside: Vec<(Vec<Tree>, Span)> = Vec::new();
        for _ in 0..count {
            let kind = self.number();
            let place = self.number();
            let span = Span {
                place,
                names: place,
            };
            let text = self.text();
            match kind {
                NAME | RAW_NAME => trees.push(name_tree(text, kind == RAW_NAME, span)),
                LIFETIME => {
                    trees.push(symbol_tree(b'\'', true, span));
                    let name = &text[1..];
                    let raw_name = name.strip_prefix("r#");
                    trees.push(name_tree(
                        raw_name.unwrap_or(name),
                        raw_name.is_some(),
                        span,
                    ));
                }
                LITERAL => trees.push(TokenTree::Literal(read_literal(text, span))),
                SYMBOL | JOINED_SYMBOL => {
                    trees.push(symbol_tree(text.as_bytes()[0], kind == JOINED_SYMBOL, span));
                }
                OPEN => outside.push((std::mem::take(&mut trees), span)),
                CLOSE => {
                    let delimiter = delimiter_of(text);
                    let (before, open) = outside.pop().expect("a bracket without start");
                    let inside = std::mem::replace(&mut trees, before);
                    trees.push(TokenTree::Group(Group {
                        delimiter,
                        stream: Some(Tokens(Rc::new(inside))),
                        span: DelimSpan {
                            open,
                            close: span,
                            entire: open,
                        },
                    }));
                }
                _ => panic!("unknown kind of token {kind}"),
            }
        }
        Tokens(Rc::new(trees))
    }
}

// Tokens

fn name_tree(text: &str, is_raw: bool, span: Span) -> Tree {
    TokenTree::Ident(Ident {
        sym: text.into(),
        is_raw,
        span,
    })
}

fn symbol_tree(ch: u8, joint: bool, span: Span) -> Tree {
    TokenTree::Punct(Punct { ch, joint, span })
}

fn name_text(name: &Ident<Span, Symbol>) -> String {
    let start = if name.is_raw { "r#" } else { "" };
    format!("{start}{}", name.sym)
}

// A group without brackets is what $a:expr of macro_rules found
fn brackets(delimiter: Delimiter) -> (&'static str, &'static str) {
    match delimiter {
        Delimiter::Parenthesis => ("(", ")"),
        Delimiter::Brace => ("{", "}"),
        Delimiter::Bracket => ("[", "]"),
        Delimiter::None => ("", ""),
    }
}

fn delimiter_of(close: &str) -> Delimiter {
    match close {
        ")" => Delimiter::Parenthesis,
        "}" => Delimiter::Brace,
        "]" => Delimiter::Bracket,
        _ => Delimiter::None,
    }
}

// Cut br##"text"##suffix in its parts
fn read_literal(text: &str, span: Span) -> Literal<Span, Symbol> {
    let is_number = text.starts_with(|c: char| c.is_ascii_digit());
    if is_number {
        let (kind, end) = number_end(text);
        return new_literal(kind, &text[..end], &text[end..], span);
    }
    let first_quote = text.find(['"', '\'']).expect("a literal without quotes");
    let quote = text.as_bytes()[first_quote] as char;
    let last_quote = text.rfind(quote).unwrap();
    let start = &text[..first_quote];
    let hashes = start.bytes().filter(|c| *c == b'#').count();
    let kind = match start.trim_end_matches('#') {
        "" if quote == '\'' => LitKind::Char,
        "b" if quote == '\'' => LitKind::Byte,
        "" => LitKind::Str,
        "r" => LitKind::StrRaw(hashes as u8),
        "b" => LitKind::ByteStr,
        "br" => LitKind::ByteStrRaw(hashes as u8),
        "c" => LitKind::CStr,
        "cr" => LitKind::CStrRaw(hashes as u8),
        _ => panic!("unknown literal {text}"),
    };
    let inside = &text[first_quote + 1..last_quote];
    new_literal(kind, inside, &text[last_quote + 1 + hashes..], span)
}

fn new_literal(kind: LitKind, text: &str, suffix: &str, span: Span) -> Literal<Span, Symbol> {
    let suffix = if suffix.is_empty() {
        None
    } else {
        Some(suffix.into())
    };
    Literal {
        kind,
        symbol: text.into(),
        suffix,
        span,
    }
}

// Kind of a number, and where its type starts: 3 for 1.5f32
fn number_end(text: &str) -> (LitKind, usize) {
    let bytes = text.as_bytes();
    let base = bytes.get(1).copied().unwrap_or(0);
    let is_hexadecimal = bytes[0] == b'0' && base == b'x';
    let has_base = is_hexadecimal || bytes[0] == b'0' && matches!(base, b'o' | b'b');
    let mut end = if has_base { 2 } else { 0 };
    let mut kind = LitKind::Integer;
    while end < bytes.len() {
        let is_digit = match bytes[end] {
            b'0'..=b'9' | b'_' => true,
            b'a'..=b'f' | b'A'..=b'F' => is_hexadecimal || !has_base && is_exponent(bytes, end),
            b'.' => true,
            b'+' | b'-' => true,
            _ => false,
        };
        if !is_digit {
            break;
        }
        let is_float = !has_base && matches!(bytes[end], b'.' | b'e' | b'E');
        if is_float {
            kind = LitKind::Float;
        }
        end += 1;
    }
    (kind, end)
}

fn is_exponent(bytes: &[u8], place: usize) -> bool {
    let after = bytes.get(place + 1).copied().unwrap_or(0);
    matches!(bytes[place], b'e' | b'E') && matches!(after, b'0'..=b'9' | b'+' | b'-' | b'_')
}

fn literal_text(literal: &Literal<Span, Symbol>) -> String {
    let text = &literal.symbol;
    let suffix = literal.suffix.as_deref().unwrap_or("");
    let raw = |start: &str, count: u8| {
        let hashes = "#".repeat(count as usize);
        format!("{start}{hashes}\"{text}\"{hashes}{suffix}")
    };
    match literal.kind {
        LitKind::Integer | LitKind::Float => format!("{text}{suffix}"),
        LitKind::Char => format!("'{text}'{suffix}"),
        LitKind::Byte => format!("b'{text}'{suffix}"),
        LitKind::Str => format!("\"{text}\"{suffix}"),
        LitKind::ByteStr => format!("b\"{text}\"{suffix}"),
        LitKind::CStr => format!("c\"{text}\"{suffix}"),
        LitKind::StrRaw(count) => raw("r", count),
        LitKind::ByteStrRaw(count) => raw("br", count),
        LitKind::CStrRaw(count) => raw("cr", count),
        LitKind::ErrWithGuar => panic!("wrong literal {text}"),
    }
}

// -1 is a symbol and a number in the source
fn add_tree(trees: &mut Vec<Tree>, tree: Tree) {
    if let TokenTree::Literal(literal) = &tree
        && let Some(number) = literal.symbol.strip_prefix('-')
        && matches!(literal.kind, LitKind::Integer | LitKind::Float)
    {
        trees.push(symbol_tree(b'-', false, literal.span));
        let symbol = number.into();
        trees.push(TokenTree::Literal(Literal {
            symbol,
            ..literal.clone()
        }));
        return;
    }
    trees.push(tree);
}

// Text of tokens with the same spaces as rustc

fn tokens_text(tokens: &Tokens) -> String {
    let mut text = String::new();
    let mut before: Option<&Tree> = None;
    for tree in tokens.0.iter() {
        if before.is_some_and(|before| needs_space(before, tree)) {
            text.push(' ');
        }
        match tree {
            TokenTree::Group(group) => text.push_str(&group_text(group)),
            TokenTree::Punct(punct) => text.push(punct.ch as char),
            TokenTree::Ident(name) => text.push_str(&name_text(name)),
            TokenTree::Literal(literal) => text.push_str(&literal_text(literal)),
        }
        before = Some(tree);
    }
    text
}

fn group_text(group: &Group<Tokens, Span>) -> String {
    let (open, close) = brackets(group.delimiter);
    let inside = group.stream.as_ref().map(tokens_text).unwrap_or_default();
    let has_spaces = group.delimiter == Delimiter::Brace && !inside.is_empty();
    let space = if has_spaces { " " } else { "" };
    format!("{open}{space}{inside}{space}{close}")
}

fn needs_space(left: &Tree, right: &Tree) -> bool {
    let left_symbol = if let TokenTree::Punct(punct) = left {
        punct.ch
    } else {
        0
    };
    let right_symbol = if let TokenTree::Punct(punct) = right {
        punct.ch
    } else {
        0
    };
    let is_joined = matches!(left, TokenTree::Punct(punct) if punct.joint);
    if is_joined {
        return false;
    }
    if left_symbol == b'.' {
        return right_symbol != 0;
    }
    if matches!(right_symbol, b',' | b';' | b'.') {
        return left_symbol != 0;
    }
    let TokenTree::Group(group) = right else {
        return true;
    };
    match left {
        TokenTree::Ident(name) => {
            group.delimiter != Delimiter::Parenthesis || !can_be_function(name)
        }
        TokenTree::Punct(_) => left_symbol != b'#' || group.delimiter != Delimiter::Bracket,
        _ => true,
    }
}

// if (a) has a space, f(a) has none
fn can_be_function(name: &Ident<Span, Symbol>) -> bool {
    const WORDS: [&str; 33] = [
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "ref",
        "return", "static", "struct", "super", "trait", "type", "unsafe", "use", "where", "while",
        "yield",
    ];
    name.is_raw || !WORDS.contains(&&*name.sym)
}

// Questions to rust2

fn ask_tokens(text: &str) -> Tokens {
    let mut question = Message::default();
    question.number(ASK_TOKENS);
    question.text(text);
    question.ask().tokens()
}

struct Place {
    file: String,
    line: usize,
    column: usize,
    range: Range<usize>,
    text: String,
}

fn ask_place(span: Span) -> Place {
    let mut question = Message::default();
    question.number(ASK_PLACE);
    question.number(span.place);
    let mut answer = question.ask();
    Place {
        line: answer.number() as usize,
        column: answer.number() as usize,
        range: answer.number() as usize..answer.number() as usize,
        file: answer.text().to_string(),
        text: answer.text().to_string(),
    }
}

// What the crate proc_macro asks for the macros

struct Server;

impl proc_macro::bridge::server::Server for Server {
    type TokenStream = Tokens;
    type Span = Span;
    type Symbol = Symbol;

    fn globals(&mut self) -> ExpnGlobals<Span> {
        let mixed_site = Span {
            place: CALL,
            names: INSIDE_MACRO,
        };
        ExpnGlobals {
            def_site: mixed_site,
            call_site: CALL_SPAN,
            mixed_site,
        }
    }

    fn intern_symbol(text: &str) -> Symbol {
        text.into()
    }

    fn with_symbol_string(symbol: &Symbol, f: impl FnOnce(&str)) {
        f(symbol)
    }

    // Only cargo uses these two
    fn track_env_var(&mut self, _var: &str, _value: Option<&str>) {}
    fn track_path(&mut self, _path: &str) {}

    fn literal_from_str(&mut self, text: &str) -> Result<Literal<Span, Symbol>, String> {
        let tokens = ask_tokens(text);
        match &tokens.0[..] {
            [TokenTree::Literal(literal)] => Ok(literal.clone()),
            [
                TokenTree::Punct(Punct { ch: b'-', .. }),
                TokenTree::Literal(literal),
            ] => {
                let symbol = format!("-{}", literal.symbol).into();
                Ok(Literal {
                    symbol,
                    ..literal.clone()
                })
            }
            _ => Err(format!("not a literal: {text}")),
        }
    }

    fn emit_diagnostic(&mut self, diagnostic: Diagnostic<Span>) {
        let place = ask_place(diagnostic.spans.first().copied().unwrap_or(CALL_SPAN));
        let word = match diagnostic.level {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Note => "note",
            _ => "help",
        };
        eprintln!(
            "{}:{}: {word}: {}",
            place.file, place.line, diagnostic.message
        );
        let is_error = matches!(diagnostic.level, Level::Error);
        for more in diagnostic.children {
            self.emit_diagnostic(more);
        }
        if is_error {
            exit(1);
        }
    }

    fn ts_drop(&mut self, _stream: Tokens) {}

    fn ts_clone(&mut self, stream: &Tokens) -> Tokens {
        stream.clone()
    }

    fn ts_is_empty(&mut self, stream: &Tokens) -> bool {
        stream.0.is_empty()
    }

    // Not possible: rust2 cannot expand a macro while it waits for another one
    fn ts_expand_expr(&mut self, _stream: &Tokens) -> Result<Tokens, ()> {
        Err(())
    }

    fn ts_from_str(&mut self, text: &str) -> Result<Tokens, String> {
        Ok(ask_tokens(text))
    }

    fn ts_to_string(&mut self, stream: &Tokens) -> String {
        tokens_text(stream)
    }

    fn ts_from_token_tree(&mut self, tree: Tree) -> Tokens {
        self.ts_concat_trees(None, vec![tree])
    }

    fn ts_concat_trees(&mut self, base: Option<Tokens>, trees: Vec<Tree>) -> Tokens {
        let mut all = base
            .map(|base| self.ts_into_trees(base))
            .unwrap_or_default();
        for tree in trees {
            add_tree(&mut all, tree);
        }
        Tokens(Rc::new(all))
    }

    fn ts_concat_streams(&mut self, base: Option<Tokens>, streams: Vec<Tokens>) -> Tokens {
        let mut all = base
            .map(|base| self.ts_into_trees(base))
            .unwrap_or_default();
        for stream in streams {
            all.extend(self.ts_into_trees(stream));
        }
        Tokens(Rc::new(all))
    }

    fn ts_into_trees(&mut self, stream: Tokens) -> Vec<Tree> {
        Rc::try_unwrap(stream.0).unwrap_or_else(|shared| (*shared).clone())
    }

    fn span_debug(&mut self, span: Span) -> String {
        let range = ask_place(span).range;
        format!("bytes({}..{})", range.start, range.end)
    }

    fn span_parent(&mut self, _span: Span) -> Option<Span> {
        None
    }

    fn span_source(&mut self, span: Span) -> Span {
        span
    }

    fn span_byte_range(&mut self, span: Span) -> Range<usize> {
        ask_place(span).range
    }

    fn span_start(&mut self, span: Span) -> Span {
        span
    }

    fn span_end(&mut self, span: Span) -> Span {
        span
    }

    fn span_line(&mut self, span: Span) -> usize {
        ask_place(span).line
    }

    fn span_column(&mut self, span: Span) -> usize {
        ask_place(span).column
    }

    fn span_file(&mut self, span: Span) -> String {
        ask_place(span).file
    }

    fn span_local_file(&mut self, span: Span) -> Option<String> {
        Some(ask_place(span).file)
    }

    // A span is the place of only one token here
    fn span_join(&mut self, _span: Span, _other: Span) -> Option<Span> {
        None
    }

    fn span_subspan(
        &mut self,
        _span: Span,
        _start: Bound<usize>,
        _end: Bound<usize>,
    ) -> Option<Span> {
        None
    }

    fn span_resolved_at(&mut self, span: Span, at: Span) -> Span {
        Span {
            place: span.place,
            names: at.names,
        }
    }

    fn span_source_text(&mut self, span: Span) -> Option<String> {
        Some(ask_place(span).text)
    }

    fn span_save_span(&mut self, _span: Span) -> usize {
        0
    }

    fn span_recover_proc_macro_span(&mut self, _id: usize) -> Span {
        CALL_SPAN
    }

    fn symbol_normalize_and_validate_ident(&mut self, text: &str) -> Result<Symbol, ()> {
        let is_name = text
            .chars()
            .enumerate()
            .all(|(i, c)| c == '_' || c.is_alphabetic() || i > 0 && c.is_alphanumeric());
        if is_name { Ok(text.into()) } else { Err(()) }
    }
}
