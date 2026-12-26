// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// From tokens to a tree. Each function reads one part of the grammar, and starts
// at its first token

// What is not possible in a value: a struct after if, match, while and for
const NO_STRUCT: u32 = 1;
// At the start of a statement, a value like if { } is complete after its }
const STATEMENT: u32 = 2;

// True if there is nothing between two symbols
fn is_joined(a: &Token, b: &Token) -> bool {
    return b.kind == Kind::Symbol && a.end == b.start && a.file == b.file;
}

// The longest operator that starts at a token, 0 if there is none. The one after
// it in memory always exists, because the End token is not a symbol
unsafe fn operator_of(t: *mut Token) -> u32 {
    let first = &*t;
    if first.kind != Kind::Symbol {
        return 0;
    }
    let a = first.symbol;
    let mut b: u8 = 0;
    let mut c: u8 = 0;
    let second = &*t.add(1);
    if is_joined(first, second) {
        b = second.symbol;
        let third = &*t.add(2);
        if is_joined(second, third) {
            c = third.symbol;
        }
    }
    let is_shift = a == b && (a == b'<' || a == b'>');
    if is_shift {
        return op(a, b, if c == b'=' { c } else { 0 });
    }
    let is_range = a == b'.' && b == b'.';
    if is_range {
        return op(a, b, if c == b'=' || c == b'.' { c } else { 0 });
    }
    let is_double = a == b && (a == b'&' || a == b'|' || a == b':');
    if is_double {
        return op(a, b, 0);
    }
    let is_arrow = a == b'-' && b == b'>' || a == b'=' && b == b'>';
    if is_arrow {
        return op(a, b, 0);
    }
    let with_equal = match a {
        b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'&' | b'|' => {
            b == b'='
        }
        _ => false,
    };
    return op(a, if with_equal { b } else { 0 }, 0);
}

// The parts of a macro that the parser sees
unsafe fn is_part(t: &Token, part: u32) -> bool {
    return t.kind == Kind::Open && t.symbol == 0 && t.end == 1 && t.start == part;
}

struct Parser {
    // Next token
    at: usize,
    // The one after the last token that was read, also if it is hidden
    used: usize,
    // End of the last token
    last: u32,
    limits: u32,
    edition: u32,
}

// Arguments after a name: not possible, a<b> or a::<b>
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    Type,
    Value,
}

// An operator of up to 3 characters is one number
fn op(a: u8, b: u8, c: u8) -> u32 {
    return a as u32 | (b as u32) << 8 | (c as u32) << 16;
}

fn is_hidden(t: &Token) -> bool {
    return t.symbol == 0 && (t.kind == Kind::Open || t.kind == Kind::Close) && t.end == 0;
}

unsafe fn new_parser(first: usize, edition: u32) -> Parser {
    let mut p = Parser {
        at: 0,
        used: first,
        last: 0,
        limits: 0,
        edition,
    };
    p.go(first);
    return p;
}

impl Parser {
    unsafe fn fail(&self, message: &[u8]) {
        let t = self.token(0);
        fail_at(t.file, t.start as usize, message);
    }

    // Tokens

    // Brackets that cannot be seen are not given to the parser, except the ones of
    // a value or of a type
    unsafe fn visible(&self, first: usize) -> usize {
        let mut t = first;
        while is_hidden(token(t)) {
            t += 1;
        }
        return t;
    }

    unsafe fn token<'a>(&self, n: usize) -> &'a mut Token {
        let mut t = self.at;
        let mut i: usize = 0;
        while i < n && token(t).kind != Kind::End {
            t = self.visible(t + 1);
            i += 1;
        }
        return token(t);
    }

    // Go to a token
    unsafe fn go(&mut self, t: usize) {
        self.at = self.visible(t);
    }

    unsafe fn next(&mut self) {
        self.last = self.token(0).end;
        self.used = self.at + 1;
        if self.token(0).kind != Kind::End {
            self.go(self.at + 1);
        }
    }

    unsafe fn character(&self, n: usize) -> u8 {
        return self.token(n).symbol;
    }

    unsafe fn is_at(&self, n: usize, c: u8) -> bool {
        return self.token(n).symbol == c;
    }

    // One character. It can be the start of an operator
    unsafe fn is(&self, c: u8) -> bool {
        return self.is_at(0, c);
    }

    unsafe fn accept(&mut self, c: u8) -> bool {
        if !self.is(c) {
            return false;
        }
        self.next();
        return true;
    }

    unsafe fn expect(&mut self, c: u8) {
        if self.accept(c) {
            return;
        }
        let message = [
            b'"', c, b'"', b' ', b'e', b'x', b'p', b'e', b'c', b't', b'e', b'd',
        ];
        self.fail(&message);
    }

    unsafe fn operator_at(&self, n: usize) -> u32 {
        return operator_of(self.token(n));
    }

    unsafe fn operator(&self) -> u32 {
        return self.operator_at(0);
    }

    unsafe fn accept_operator(&mut self, o: u32) -> bool {
        if self.operator() != o {
            return false;
        }
        let mut rest = o;
        while rest != 0 {
            self.next();
            rest = rest >> 8;
        }
        return true;
    }

    unsafe fn expect_operator(&mut self, o: u32) {
        if self.accept_operator(o) {
            return;
        }
        if o == op(b':', b':', 0) {
            self.fail(b"\"::\" expected");
        }
        if o == op(b'=', b'>', 0) {
            self.fail(b"\"=>\" expected");
        }
        self.fail(b"operator expected");
    }

    // Number of the name at a place, or 0 if it is not a name
    unsafe fn word_at(&self, n: usize) -> u32 {
        let t = self.token(n);
        return if t.kind == Kind::Name { t.value } else { 0 };
    }

    unsafe fn is_word_at(&self, n: usize, word: u32) -> bool {
        return self.token(n).kind == Kind::Name && self.token(n).value == word;
    }

    unsafe fn is_word(&self, word: u32) -> bool {
        return self.is_word_at(0, word);
    }

    unsafe fn accept_word(&mut self, word: u32) -> bool {
        if !self.is_word(word) {
            return false;
        }
        self.next();
        return true;
    }

    unsafe fn expect_word(&mut self, word: u32) {
        if !self.accept_word(word) {
            self.fail(b"another keyword expected");
        }
    }

    unsafe fn is_reserved(&self, word: u32) -> bool {
        if word > LAST_RESERVED {
            return false;
        }
        if word <= K_YIELD {
            return true;
        }
        if word == K_GEN {
            return self.edition >= 2024;
        }
        return self.edition >= 2018;
    }

    // True for a name that is not a keyword
    unsafe fn is_name_at(&self, n: usize) -> bool {
        let t = self.token(n);
        return t.kind == Kind::RawName || t.kind == Kind::Name && !self.is_reserved(t.value);
    }

    unsafe fn name(&mut self) -> u32 {
        if !self.is_name_at(0) {
            self.fail(b"name expected");
        }
        let name = self.token(0).value;
        self.next();
        return name;
    }

    // Trees

    unsafe fn open(&self, kind: Node) -> u32 {
        let t = new_tree(kind, self.token(0).start);
        tree(t).token = self.at as u32;
        return t;
    }

    // The part is finished: it ends at the last token
    unsafe fn close(&self, t: u32) -> u32 {
        tree(t).end = self.last;
        tree(t).token_end = self.used as u32;
        return t;
    }

    unsafe fn nothing(&self) -> u32 {
        return new_tree(Node::Nothing, self.last);
    }

    unsafe fn add_nothing(&self, t: u32) {
        add_child(t, self.nothing());
    }

    // After the token that opens, go to the one after the token that closes
    unsafe fn skip_group(&mut self) -> u32 {
        if self.token(0).kind != Kind::Open {
            self.fail(b"( [ or { expected");
        }
        let start = self.at;
        self.go(self.token(0).value as usize);
        self.next();
        return start as u32;
    }

    unsafe fn is_attribute(&self, inner: bool) -> bool {
        if !self.is(b'#') {
            return false;
        }
        if inner {
            return self.is_at(1, b'!') && self.is_at(2, b'[');
        }
        return self.is_at(1, b'[');
    }

    // The first of a list of attributes, 0 if there is none
    unsafe fn attributes(&mut self, inner: bool) -> u32 {
        let mut first: u32 = 0;
        let mut last: u32 = 0;
        while self.is_attribute(inner) {
            let a = self.open(Node::Attribute);
            self.next();
            if inner {
                self.next();
                tree(a).flags = FLAG_INNER;
            }
            tree(a).other = self.skip_group() + 1;
            self.close(a);
            if first == 0 {
                first = a;
            } else {
                tree(last).next = a;
            }
            last = a;
        }
        return first;
    }

    unsafe fn add_inner_attributes(&mut self, t: u32) {
        let inner = self.attributes(true);
        if inner == 0 {
            return;
        }
        let mut last = tree(t).attributes;
        if last == 0 {
            tree(t).attributes = inner;
            return;
        }
        while tree(last).next != 0 {
            last = tree(last).next;
        }
        tree(last).next = inner;
    }

    // Paths

    unsafe fn is_path_word_at(&self, n: usize) -> bool {
        // $crate is a name for the parser
        if self.is_name_at(n) {
            return true;
        }
        return self.is_word_at(n, K_SELF)
            || self.is_word_at(n, K_SELF_TYPE)
            || self.is_word_at(n, K_SUPER)
            || self.is_word_at(n, K_CRATE);
    }

    // The value or the type inside the brackets of a macro
    unsafe fn part(&mut self) -> u32 {
        let is_type = is_part(self.token(0), K_TY);
        self.next();
        let inside = if is_type { self.type_() } else { self.value() };
        let is_not_finished = self.token(0).kind != Kind::Close || self.token(0).symbol != 0;
        if is_not_finished {
            self.fail(b"end of the part of a macro expected");
        }
        self.next();
        return inside;
    }

    // $type::name, or $type alone if it is a path
    unsafe fn part_path(&mut self, style: Style) -> u32 {
        let q = self.open(Node::QualifiedPath);
        let inside = self.part();
        if self.operator() != op(b':', b':', 0) {
            if tree(inside).kind != Node::TypePath {
                self.fail(b"path expected");
            }
            return tree(inside).first;
        }
        self.next();
        self.next();
        add_child(q, inside);
        let path = self.open(Node::Path);
        self.add_segments(path, style);
        add_child(q, self.close(path));
        return self.close(q);
    }

    unsafe fn starts_path(&self) -> bool {
        return self.is_path_word_at(0)
            || is_part(self.token(0), K_TY)
            || self.operator() == op(b':', b':', 0)
            || self.is_qualified();
    }

    unsafe fn is_qualified(&self) -> bool {
        return self.is(b'<') && self.operator() != op(b'<', b'=', 0);
    }

    // Style: how arguments are written after a name
    unsafe fn segment(&mut self, style: Style) -> u32 {
        let s = self.open(Node::Segment);
        if !self.is_path_word_at(0) {
            self.fail(b"name expected");
        }
        tree(s).value = self.token(0).value;
        self.next();
        let mut with_arguments = false;
        if style == Style::Type {
            with_arguments = self.is(b'<') && self.operator() != op(b'<', b'=', 0)
                || self.is(b'(')
                || self.operator() == op(b':', b':', 0)
                    && (self.is_at(2, b'<') || self.is_at(2, b'('));
        } else if style == Style::Value {
            with_arguments = self.operator() == op(b':', b':', 0)
                && (self.is_at(2, b'<') || self.is_at(2, b'('));
        }
        if !with_arguments {
            self.add_nothing(s);
            return self.close(s);
        }
        self.accept_operator(op(b':', b':', 0));
        add_child(
            s,
            if self.is(b'<') {
                self.generic_arguments()
            } else {
                self.paren_arguments()
            },
        );
        return self.close(s);
    }

    unsafe fn add_segments(&mut self, path: u32, style: Style) {
        loop {
            add_child(path, self.segment(style));
            // In use a::{b, c} and a::*, the path ends before ::
            let is_last_segment =
                self.operator() != op(b':', b':', 0) || self.is_at(2, b'{') || self.is_at(2, b'*');
            if is_last_segment {
                break;
            }
            self.accept_operator(op(b':', b':', 0));
        }
    }

    // Path or QualifiedPath
    unsafe fn path(&mut self, style: Style) -> u32 {
        if self.is(b'<') {
            return self.qualified_path(style);
        }
        if is_part(self.token(0), K_TY) {
            return self.part_path(style);
        }
        let path = self.open(Node::Path);
        if self.accept_operator(op(b':', b':', 0)) {
            tree(path).flags = FLAG_GLOBAL;
        }
        self.add_segments(path, style);
        return self.close(path);
    }

    // <type as trait>::name
    unsafe fn qualified_path(&mut self, style: Style) -> u32 {
        let q = self.open(Node::QualifiedPath);
        self.expect(b'<');
        add_child(q, self.type_());
        let path = self.open(Node::Path);
        if self.accept_word(K_AS) {
            tree(path).start = self.token(0).start;
            if self.accept_operator(op(b':', b':', 0)) {
                tree(path).flags = FLAG_GLOBAL;
            }
            self.add_segments(path, Style::Type);
            let mut s = tree(path).first;
            while s != 0 {
                tree(q).value += 1;
                s = tree(s).next;
            }
        }
        self.expect(b'>');
        self.expect_operator(op(b':', b':', 0));
        self.add_segments(path, style);
        add_child(q, self.close(path));
        return self.close(q);
    }

    unsafe fn lifetime(&mut self) -> u32 {
        let l = self.open(Node::Lifetime);
        if self.token(0).kind != Kind::Lifetime {
            self.fail(b"lifetime expected");
        }
        tree(l).value = self.token(0).value;
        self.next();
        return self.close(l);
    }

    // <'a, type, value, name = type, name: bounds>
    unsafe fn generic_arguments(&mut self) -> u32 {
        let list = self.open(Node::GenericArguments);
        self.expect(b'<');
        while !self.is(b'>') {
            self.attributes(false);
            add_child(list, self.generic_argument());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.close(list);
    }

    unsafe fn is_literal(&self) -> bool {
        return match self.token(0).kind {
            Kind::Integer
            | Kind::Float
            | Kind::Character
            | Kind::Byte
            | Kind::Text
            | Kind::ByteText
            | Kind::CText => true,
            _ => self.is_word(K_TRUE) || self.is_word(K_FALSE),
        };
    }

    // A value where a type is also possible: number, -number or { }
    unsafe fn starts_constant(&self) -> bool {
        return self.is_literal()
            || is_part(self.token(0), K_EXPR)
            || self.is(b'-')
            || self.is(b'{')
            || self.is_word(K_CONST) && self.is_at(1, b'{');
    }

    unsafe fn constant_argument(&mut self) -> u32 {
        if self.is(b'-') {
            return self.unary();
        }
        let is_whole_value =
            self.is(b'{') || self.is_word(K_CONST) || is_part(self.token(0), K_EXPR);
        if is_whole_value {
            return self.primary();
        }
        if self.is_literal() {
            return self.literal();
        }
        let v = self.open(Node::ValuePath);
        add_child(v, self.path(Style::Type));
        return self.close(v);
    }

    unsafe fn generic_argument(&mut self) -> u32 {
        let is_lifetime = self.token(0).kind == Kind::Lifetime && !self.is_at(1, b'+');
        if is_lifetime {
            return self.lifetime();
        }
        if self.starts_constant() {
            return self.constant_argument();
        }
        let start = self.token(0).start;
        let t = self.type_();
        let is_equal = self.operator() == op(b'=', 0, 0);
        let is_only_type = !is_equal && self.operator() != op(b':', 0, 0);
        if is_only_type {
            return t;
        }
        // It was not a type, but the name of a type of a trait
        let has_no_name = tree(t).kind != Node::TypePath || tree(tree(t).first).kind != Node::Path;
        if has_no_name {
            self.fail(b"\",\" expected");
        }
        let s = tree(tree(t).first).first;
        let c = new_tree(Node::Constraint, start);
        tree(c).value = tree(s).value;
        let arguments = tree(s).first;
        add_child(c, arguments);
        self.next();
        if !is_equal {
            add_child(c, self.bounds());
        } else if self.starts_constant() {
            add_child(c, self.constant_argument());
        } else {
            add_child(c, self.type_());
        }
        return self.close(c);
    }

    // (type, type) -> type, or (..)
    unsafe fn paren_arguments(&mut self) -> u32 {
        let list = self.open(Node::ParenArguments);
        self.expect(b'(');
        if self.accept_operator(op(b'.', b'.', 0)) {
            tree(list).flags = FLAG_REST;
            self.expect(b')');
            return self.close(list);
        }
        let types = self.open(Node::Parameters);
        while !self.is(b')') {
            self.attributes(false);
            add_child(types, self.type_());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(list, self.close(types));
        add_child(list, self.result_type(false));
        return self.close(list);
    }

    // -> type, or nothing
    unsafe fn result_type(&mut self, with_plus: bool) -> u32 {
        if !self.accept_operator(op(b'-', b'>', 0)) {
            return self.nothing();
        }
        return if with_plus {
            self.type_()
        } else {
            self.type_without_plus()
        };
    }

    // Types

    unsafe fn type_(&mut self) -> u32 {
        let start = self.token(0).start;
        let t = self.type_without_plus();
        // A trait without dyn, in old sources
        let kind = tree(t).kind;
        let has_no_more_bounds = !self.is(b'+')
            || self.operator() != op(b'+', 0, 0)
            || kind != Node::TypePath && kind != Node::TypeParen && kind != Node::TypeDyn;
        if has_no_more_bounds {
            return t;
        }
        let dyn_type = new_tree(Node::TypeDyn, start);
        let bounds = new_tree(Node::Bounds, start);
        if kind == Node::TypeDyn {
            // The start was for<'a> Trait
            add_child(bounds, tree(tree(t).first).first);
        } else {
            let bound = new_tree(Node::TraitBound, start);
            self.add_nothing(bound);
            let mut inside = t;
            while tree(inside).kind == Node::TypeParen {
                inside = tree(inside).first;
            }
            add_child(bound, tree(inside).first);
            add_child(bounds, self.close(bound));
        }
        while self.accept(b'+') {
            if !self.starts_bound() {
                break;
            }
            add_child(bounds, self.bound());
        }
        add_child(dyn_type, self.close(bounds));
        return self.close(dyn_type);
    }

    unsafe fn is_function_type(&self) -> bool {
        let mut n: usize = 0;
        let has_safety_word = self.is_word_at(n, K_UNSAFE) || self.is_word_at(n, K_SAFE);
        if has_safety_word {
            n += 1;
        }
        if self.is_word_at(n, K_EXTERN) {
            n += 1;
            if self.token(n).kind == Kind::Text {
                n += 1;
            }
        }
        return self.is_word_at(n, K_FN);
    }

    // $type::name
    unsafe fn is_part_of_path(&self) -> bool {
        return operator_of(TOKENS.add(self.visible(self.token(0).value as usize + 1)))
            == op(b':', b':', 0);
    }

    unsafe fn type_without_plus(&mut self) -> u32 {
        let t = self.open(Node::TypePath);
        if self.is(b'(') {
            return self.tuple_type(t);
        }
        let is_macro_part = is_part(self.token(0), K_TY) && !self.is_part_of_path();
        if is_macro_part {
            return self.part();
        }
        if self.accept(b'!') {
            tree(t).kind = Node::TypeNever;
        } else if self.accept(b'*') {
            tree(t).kind = Node::TypePointer;
            if self.accept_word(K_MUT) {
                tree(t).flags = FLAG_MUT;
            } else {
                self.expect_word(K_CONST);
            }
            add_child(t, self.type_without_plus());
        } else if self.accept(b'[') {
            add_child(t, self.type_());
            tree(t).kind = Node::TypeSlice;
            if self.accept(b';') {
                tree(t).kind = Node::TypeArray;
                add_child(t, self.value());
            }
            self.expect(b']');
        } else if self.accept(b'&') {
            tree(t).kind = Node::TypeReference;
            add_child(
                t,
                if self.token(0).kind == Kind::Lifetime {
                    self.lifetime()
                } else {
                    self.nothing()
                },
            );
            let is_pinned =
                self.is_word(K_PIN) && (self.is_word_at(1, K_MUT) || self.is_word_at(1, K_CONST));
            if is_pinned {
                self.next();
                tree(t).other = 1;
                self.accept_word(K_CONST);
            }
            if self.accept_word(K_MUT) {
                tree(t).flags = FLAG_MUT;
            }
            add_child(t, self.type_without_plus());
        } else if self.accept_word(K_IMPL) {
            tree(t).kind = Node::TypeImpl;
            add_child(t, self.bounds());
        } else if self.is_word(K_DYN) && self.is_dyn() {
            self.next();
            tree(t).kind = Node::TypeDyn;
            add_child(t, self.bounds());
        } else if self.is_word(K__) {
            self.next();
            tree(t).kind = Node::TypeInfer;
        } else if self.is_function_type() {
            return self.function_type(t, self.nothing());
        } else if self.is_word(K_FOR) {
            self.next();
            let generics = self.generics();
            if self.is_function_type() {
                return self.function_type(t, generics);
            }
            // for<'a> Trait
            let bounds = new_tree(Node::Bounds, tree(t).start);
            let bound = new_tree(Node::TraitBound, tree(t).start);
            add_child(bound, generics);
            add_child(bound, self.path(Style::Type));
            add_child(bounds, self.close(bound));
            add_child(t, self.close(bounds));
            tree(t).kind = Node::TypeDyn;
        } else if self.is_word(K_UNSAFE) && self.is_at(1, b'<') {
            self.next();
            tree(t).kind = Node::TypeBinder;
            add_child(t, self.generics());
            add_child(t, self.type_());
        } else if self.operator() == op(b'.', b'.', b'.') {
            self.accept_operator(op(b'.', b'.', b'.'));
            tree(t).kind = Node::TypeVariadic;
        } else if self.starts_path() {
            add_child(t, self.path(Style::Type));
            let is_macro_call = self.is(b'!')
                && self.operator() == op(b'!', 0, 0)
                && self.token(1).kind == Kind::Open;
            if is_macro_call {
                self.next();
                tree(t).kind = Node::TypeMacro;
                tree(t).other = self.skip_group();
            }
        } else if self.is(b'?') || self.token(0).kind == Kind::Lifetime {
            tree(t).kind = Node::TypeDyn;
            add_child(t, self.bounds());
        } else {
            self.fail(b"type expected");
        }
        return self.close(t);
    }

    // In the edition 2015, dyn can be a name
    unsafe fn is_dyn(&self) -> bool {
        if self.edition >= 2018 {
            return true;
        }
        let next = self.token(1).kind;
        return next == Kind::Lifetime
            || self.is_path_word_at(1) && !self.is_word_at(1, K_AS)
            || self.is_at(1, b'?')
            || self.is_word_at(1, K_FOR)
            || self.is_at(1, b'(');
    }

    unsafe fn tuple_type(&mut self, t: u32) -> u32 {
        let mut comma = false;
        self.expect(b'(');
        while !self.is(b')') {
            add_child(t, self.type_());
            comma = self.accept(b',');
            if !comma {
                break;
            }
        }
        self.expect(b')');
        let is_one = tree(t).first != 0 && tree(t).first == tree(t).last && !comma;
        tree(t).kind = if is_one {
            Node::TypeParen
        } else {
            Node::TypeTuple
        };
        return self.close(t);
    }

    unsafe fn function_type(&mut self, t: u32, generics: u32) -> u32 {
        tree(t).kind = Node::TypeFunction;
        add_child(t, generics);
        if self.accept_word(K_UNSAFE) {
            tree(t).flags = FLAG_UNSAFE;
        }
        self.extern_abi(t);
        self.expect_word(K_FN);
        let list = self.open(Node::Parameters);
        self.expect(b'(');
        while !self.is(b')') {
            let attributes = self.attributes(false);
            let p = self.open(Node::Parameter);
            tree(p).attributes = attributes;
            // The names are not needed
            let mut n: usize = 0;
            if self.is_word(K_MUT) {
                n = 1;
            }
            let has_parameter_name =
                (self.is_name_at(n) || self.is_word_at(n, K__) || self.is_word_at(n, K_SELF))
                    && self.operator_at(n + 1) == op(b':', 0, 0);
            if has_parameter_name {
                add_child(p, self.pattern_without_or());
                self.expect(b':');
            } else {
                self.add_nothing(p);
            }
            add_child(p, self.type_());
            add_child(list, self.close(p));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(t, self.close(list));
        add_child(t, self.result_type(false));
        return self.close(t);
    }

    unsafe fn extern_abi(&mut self, t: u32) {
        if !self.accept_word(K_EXTERN) {
            return;
        }
        tree(t).flags |= FLAG_EXTERN;
        if self.token(0).kind == Kind::Text {
            tree(t).other = self.at as u32;
            self.next();
        }
    }

    // Bounds and generics

    unsafe fn starts_bound(&self) -> bool {
        let can_be_bound = self.token(0).kind == Kind::Lifetime || self.starts_path();
        if can_be_bound {
            return true;
        }
        if self.is(b'[') {
            return self.is_word_at(1, K_CONST) && self.is_at(2, b']');
        }
        return self.is(b'?')
            || self.is(b'~')
            || self.is(b'!')
            || self.is(b'(')
            || self.is_word(K_FOR)
            || self.is_word(K_CONST)
            || self.is_word(K_ASYNC)
            || self.is_word(K_USE);
    }

    unsafe fn bounds(&mut self) -> u32 {
        let list = self.open(Node::Bounds);
        while self.starts_bound() {
            add_child(list, self.bound());
            if self.operator() != op(b'+', 0, 0) {
                break;
            }
            self.next();
        }
        return self.close(list);
    }

    unsafe fn bound(&mut self) -> u32 {
        if self.token(0).kind == Kind::Lifetime {
            return self.lifetime();
        }
        let bound_tree = self.open(Node::TraitBound);
        if self.accept_word(K_USE) {
            tree(bound_tree).kind = Node::UseBound;
            add_child(bound_tree, self.capture_list());
            return self.close(bound_tree);
        }
        let with_paren = self.accept(b'(');
        let mut generics: u32 = 0;
        if self.is_word(K_FOR) {
            self.next();
            generics = self.generics();
        }
        loop {
            if self.accept(b'?') {
                tree(bound_tree).flags |= FLAG_MAYBE;
            } else if self.accept(b'!') {
                tree(bound_tree).flags |= FLAG_NOT;
            } else if self.accept(b'~') {
                self.expect_word(K_CONST);
                tree(bound_tree).flags |= FLAG_MAYBE_CONST;
            } else if self.accept(b'[') {
                self.expect_word(K_CONST);
                self.expect(b']');
                tree(bound_tree).flags |= FLAG_MAYBE_CONST;
            } else if self.accept_word(K_CONST) {
                tree(bound_tree).flags |= FLAG_CONST;
            } else if self.is_word(K_ASYNC) && self.edition >= 2018 {
                self.next();
                tree(bound_tree).flags |= FLAG_ASYNC;
            } else {
                break;
            }
        }
        if self.is_word(K_FOR) {
            self.next();
            generics = self.generics();
        }
        if generics == 0 {
            generics = self.nothing();
        }
        add_child(bound_tree, generics);
        add_child(bound_tree, self.path(Style::Type));
        if with_paren {
            self.expect(b')');
        }
        return self.close(bound_tree);
    }

    // use<'a, T>
    unsafe fn capture_list(&mut self) -> u32 {
        let list = self.open(Node::GenericArguments);
        self.expect(b'<');
        while !self.is(b'>') {
            if self.token(0).kind == Kind::Lifetime {
                add_child(list, self.lifetime());
            } else {
                add_child(list, self.path(Style::Plain));
            }
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.close(list);
    }

    // <'a: 'b, T: Trait = type, const N: type = value>, or nothing inside
    unsafe fn generics(&mut self) -> u32 {
        let list = self.open(Node::Generics);
        if !self.is(b'<') {
            tree(list).end = tree(list).start;
            return list;
        }
        self.next();
        while !self.is(b'>') {
            let attributes = self.attributes(false);
            let parameter = self.open(Node::TypeParameter);
            tree(parameter).attributes = attributes;
            if self.token(0).kind == Kind::Lifetime {
                tree(parameter).kind = Node::LifetimeParameter;
                tree(parameter).value = self.token(0).value;
                self.next();
                add_child(
                    parameter,
                    if self.accept(b':') {
                        self.bounds()
                    } else {
                        self.nothing()
                    },
                );
            } else if self.accept_word(K_CONST) {
                tree(parameter).kind = Node::ConstParameter;
                tree(parameter).value = self.name();
                self.expect(b':');
                add_child(parameter, self.type_());
                add_child(
                    parameter,
                    if self.accept(b'=') {
                        self.constant_argument()
                    } else {
                        self.nothing()
                    },
                );
            } else {
                tree(parameter).value = self.name();
                add_child(
                    parameter,
                    if self.accept(b':') {
                        self.bounds()
                    } else {
                        self.nothing()
                    },
                );
                add_child(
                    parameter,
                    if self.accept(b'=') {
                        self.type_()
                    } else {
                        self.nothing()
                    },
                );
            }
            add_child(list, self.close(parameter));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.close(list);
    }

    unsafe fn ends_where(&self) -> bool {
        return self.is(b'{')
            || self.is(b';')
            || self.operator() == op(b'=', 0, 0)
            || self.token(0).kind == Kind::End;
    }

    unsafe fn where_clause(&mut self) -> u32 {
        if !self.is_word(K_WHERE) {
            return self.nothing();
        }
        let list = self.open(Node::Where);
        self.next();
        while !self.ends_where() {
            let attributes = self.attributes(false);
            let p = self.open(Node::Predicate);
            tree(p).attributes = attributes;
            if self.token(0).kind == Kind::Lifetime {
                self.add_nothing(p);
                add_child(p, self.lifetime());
            } else {
                if self.accept_word(K_FOR) {
                    add_child(p, self.generics());
                } else {
                    self.add_nothing(p);
                }
                add_child(p, self.type_without_plus());
            }
            self.expect(b':');
            add_child(p, self.bounds());
            add_child(list, self.close(p));
            if !self.accept(b',') {
                break;
            }
        }
        return self.close(list);
    }
}
