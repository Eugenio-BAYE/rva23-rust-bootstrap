// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// rust1 for RISC-V Linux. Usage: rust1 input output
// Compiles a part of Rust to an executable. Written in the language of rust0.
// The source is read several times: names and types, the types of the numbers,
// the sizes, then the real code.
// Generated code: RV64IMC, the result is in a0, s0 is the frame. Overflow is
// not detected, addresses and places in the frame use it.

// Memory

static mut HEAP: *mut u8 = 0 as *mut u8;

unsafe fn alloc(size: usize) -> *mut u8 {
    let p: *mut u8 = HEAP;
    HEAP = HEAP.add((size + 7) >> 3 << 3);
    return p;
}

unsafe fn alloc_words(count: usize) -> *mut u64 {
    return alloc(count << 3) as *mut u64;
}

// Source and errors

static mut SOURCE: *mut u8 = 0 as *mut u8;
static mut POSITION: usize = 0;

unsafe fn length(text: *mut u8) -> usize {
    let mut n: usize = 0;
    while *text.add(n) != 0 { n = n + 1; }
    return n;
}

unsafe fn print(text: *mut u8) {
    syscall(64, 2, text as u64, length(text) as u64, 0, 0, 0);
}

unsafe fn times10(n: u64) -> u64 {
    return (n << 3) + (n << 1);
}

unsafe fn print_number(n: u64) {
    let text: *mut u8 = alloc(8);
    let mut rest: u64 = n;
    let mut power: u64 = 1;
    while times10(power) <= n { power = times10(power); }
    while true {
        let mut digit: u8 = b'0';
        while rest >= power {
            rest = rest - power;
            digit = digit + 1;
        }
        *text = digit;
        print(text);
        if power == 1 { return; }
        // power / 10
        let mut smaller: u64 = 1;
        while times10(smaller) < power { smaller = times10(smaller); }
        power = smaller;
    }
}

unsafe fn exit(code: u64) {
    syscall(93, code, 0, 0, 0, 0, 0);
}

static mut TOKEN_START: usize = 0;

unsafe fn fail(message: *mut u8) {
    let mut line: u64 = 1;
    let mut i: usize = 0;
    while i < TOKEN_START {
        if *SOURCE.add(i) == b'\n' { line = line + 1; }
        i = i + 1;
    }
    print(b"line \0".as_ptr() as *mut u8);
    print_number(line);
    print(b": \0".as_ptr() as *mut u8);
    print(message);
    print(b"\n\0".as_ptr() as *mut u8);
    exit(1);
}

// Names: each different word has a number, from 1

static mut NAMES: u64 = 0;
static mut NAME_TEXT: *mut *mut u8 = 0 as *mut *mut u8;
static mut NAME_LENGTH: *mut u64 = 0 as *mut u64;
static mut NAME_HASH: *mut u64 = 0 as *mut u64;

unsafe fn same_text(a: *mut u8, b: *mut u8, size: usize) -> bool {
    let mut i: usize = 0;
    while i < size {
        if *a.add(i) != *b.add(i) { return false; }
        i = i + 1;
    }
    return true;
}

unsafe fn name_number(text: *mut u8, size: usize) -> u64 {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    while i < size {
        hash = (hash << 5) + hash + *text.add(i) as u64 & 0xFFFF;
        i = i + 1;
    }
    while *NAME_HASH.add(hash as usize) != 0 {
        let n: u64 = *NAME_HASH.add(hash as usize);
        if *NAME_LENGTH.add(n as usize) == size as u64 {
            if same_text(*NAME_TEXT.add(n as usize), text, size) { return n; }
        }
        hash = hash + 1 & 0xFFFF;
    }
    NAMES = NAMES + 1;
    if NAMES >= 0xC000 { fail(b"too many names\0".as_ptr() as *mut u8); }
    *NAME_HASH.add(hash as usize) = NAMES;
    *NAME_TEXT.add(NAMES as usize) = text;
    *NAME_LENGTH.add(NAMES as usize) = size as u64;
    return NAMES;
}

unsafe fn word(text: *mut u8) -> u64 {
    return name_number(text, length(text));
}

static mut W_FN: u64 = 0;
static mut W_LET: u64 = 0;
static mut W_MUT: u64 = 0;
static mut W_IF: u64 = 0;
static mut W_ELSE: u64 = 0;
static mut W_WHILE: u64 = 0;
static mut W_BREAK: u64 = 0;
static mut W_CONTINUE: u64 = 0;
static mut W_RETURN: u64 = 0;
static mut W_AS: u64 = 0;
static mut W_UNSAFE: u64 = 0;
static mut W_STATIC: u64 = 0;
static mut W_TRUE: u64 = 0;
static mut W_FALSE: u64 = 0;
static mut W_LOOP: u64 = 0;
static mut W_CONST: u64 = 0;
static mut LAST_KEYWORD: u64 = 0;
static mut FIRST_TYPE: u64 = 0;
static mut W_ENTRY: u64 = 0;
static mut W_SYSCALL: u64 = 0;
static mut W_ADD: u64 = 0;
static mut W_AS_PTR: u64 = 0;

unsafe fn init_names() {
    NAME_TEXT = alloc_words(0x10000) as *mut *mut u8;
    NAME_LENGTH = alloc_words(0x10000);
    NAME_HASH = alloc_words(0x10000);
    W_FN = word(b"fn\0".as_ptr() as *mut u8);
    W_LET = word(b"let\0".as_ptr() as *mut u8);
    W_MUT = word(b"mut\0".as_ptr() as *mut u8);
    W_IF = word(b"if\0".as_ptr() as *mut u8);
    W_ELSE = word(b"else\0".as_ptr() as *mut u8);
    W_WHILE = word(b"while\0".as_ptr() as *mut u8);
    W_BREAK = word(b"break\0".as_ptr() as *mut u8);
    W_CONTINUE = word(b"continue\0".as_ptr() as *mut u8);
    W_RETURN = word(b"return\0".as_ptr() as *mut u8);
    W_AS = word(b"as\0".as_ptr() as *mut u8);
    W_UNSAFE = word(b"unsafe\0".as_ptr() as *mut u8);
    W_STATIC = word(b"static\0".as_ptr() as *mut u8);
    W_TRUE = word(b"true\0".as_ptr() as *mut u8);
    W_FALSE = word(b"false\0".as_ptr() as *mut u8);
    W_LOOP = word(b"loop\0".as_ptr() as *mut u8);
    W_CONST = word(b"const\0".as_ptr() as *mut u8);
    LAST_KEYWORD = NAMES;
    // In the order of the types
    FIRST_TYPE = word(b"u8\0".as_ptr() as *mut u8);
    word(b"u16\0".as_ptr() as *mut u8);
    word(b"u32\0".as_ptr() as *mut u8);
    word(b"u64\0".as_ptr() as *mut u8);
    word(b"usize\0".as_ptr() as *mut u8);
    word(b"i8\0".as_ptr() as *mut u8);
    word(b"i16\0".as_ptr() as *mut u8);
    word(b"i32\0".as_ptr() as *mut u8);
    word(b"i64\0".as_ptr() as *mut u8);
    word(b"isize\0".as_ptr() as *mut u8);
    word(b"bool\0".as_ptr() as *mut u8);
    W_ENTRY = word(b"entry\0".as_ptr() as *mut u8);
    W_SYSCALL = word(b"syscall\0".as_ptr() as *mut u8);
    W_ADD = word(b"add\0".as_ptr() as *mut u8);
    W_AS_PTR = word(b"as_ptr\0".as_ptr() as *mut u8);
}

// Tokens. VALUE is the number of a word, the value of a number or a character,
// or the code of a symbol: first character + second * 256 + third * 65536.
// SUFFIX is the type written after a number, INTEGER if there is none.
// For a string, the text is between TOKEN_START + 2 and POSITION - 1

static mut END: u64 = 0;
static mut WORD: u64 = 1;
static mut NUMBER: u64 = 2;
static mut CHARACTER: u64 = 3;
static mut STRING: u64 = 4;
static mut SYMBOL: u64 = 5;
static mut KIND: u64 = 0;
static mut VALUE: u64 = 0;
static mut SUFFIX: u64 = 0;

unsafe fn is_digit(c: u8) -> bool {
    return c >= b'0' && c <= b'9';
}

unsafe fn is_word(c: u8) -> bool {
    return is_digit(c) || c >= b'a' && c <= b'z' || c >= b'A' && c <= b'Z' || c == b'_';
}

unsafe fn current() -> u8 {
    return *SOURCE.add(POSITION);
}

unsafe fn after() -> u8 {
    return *SOURCE.add(POSITION + 1);
}

// Comments with /* can be inside each other
unsafe fn skip_comment() {
    let mut depth: u64 = 0;
    while true {
        if current() == 0 { fail(b"comment without end\0".as_ptr() as *mut u8); }
        if current() == b'/' && after() == b'*' {
            depth = depth + 1;
            POSITION = POSITION + 2;
        } else if current() == b'*' && after() == b'/' {
            depth = depth - 1;
            POSITION = POSITION + 2;
            if depth == 0 { return; }
        } else {
            POSITION = POSITION + 1;
        }
    }
}

unsafe fn skip_spaces() {
    while true {
        let c: u8 = current();
        if c == b' ' || c == b'\n' || c == b'\t' || c == b'\r' {
            POSITION = POSITION + 1;
        } else if c == b'/' && after() == b'/' {
            while current() != b'\n' && current() != 0 { POSITION = POSITION + 1; }
        } else if c == b'/' && after() == b'*' {
            skip_comment();
        } else {
            return;
        }
    }
}

unsafe fn hex_value(c: u8) -> u64 {
    if is_digit(c) { return (c - b'0') as u64; }
    if c >= b'a' && c <= b'f' { return (c - b'a') as u64 + 10; }
    if c >= b'A' && c <= b'F' { return (c - b'A') as u64 + 10; }
    fail(b"wrong digit\0".as_ptr() as *mut u8);
    return 0;
}

unsafe fn read_number() {
    KIND = NUMBER;
    VALUE = 0;
    SUFFIX = 0;
    let hex: bool = current() == b'0' && after() == b'x';
    if hex { POSITION = POSITION + 2; }
    while is_word(current()) {
        if current() == b'u' || current() == b'i' {
            let start: usize = POSITION;
            while is_word(current()) { POSITION = POSITION + 1; }
            let w: u64 = name_number(SOURCE.add(start), POSITION - start);
            if w < FIRST_TYPE || w >= FIRST_TYPE + 10 { fail(b"wrong digit\0".as_ptr() as *mut u8); }
            SUFFIX = w - FIRST_TYPE + 1;
            return;
        }
        if current() != b'_' {
            let digit: u64 = hex_value(current());
            let old: u64 = VALUE;
            if hex {
                VALUE = (VALUE << 4) + digit;
            } else {
                if digit > 9 { fail(b"wrong digit\0".as_ptr() as *mut u8); }
                VALUE = times10(VALUE) + digit;
            }
            if old >> 61 != 0 || hex && old >> 60 != 0 || VALUE < old << 3 {
                fail(b"number too big\0".as_ptr() as *mut u8);
            }
        }
        POSITION = POSITION + 1;
    }
}

// Read a character of a string or of b'c'
unsafe fn read_character() -> u8 {
    let c: u8 = current();
    if c == 0 { fail(b"text without end\0".as_ptr() as *mut u8); }
    POSITION = POSITION + 1;
    if c != b'\\' { return c; }
    let e: u8 = current();
    POSITION = POSITION + 1;
    if e == b'n' { return b'\n'; }
    if e == b't' { return b'\t'; }
    if e == b'r' { return b'\r'; }
    if e == b'0' { return 0; }
    if e == b'\\' || e == b'\'' || e == b'"' { return e; }
    fail(b"unknown character after \\\0".as_ptr() as *mut u8);
    return 0;
}

unsafe fn two(a: u8, b: u8) -> u64 {
    return a as u64 | (b as u64) << 8;
}

unsafe fn is_pair(a: u8, b: u8) -> bool {
    if b == b'=' {
        return a == b'=' || a == b'!' || a == b'<' || a == b'>' || a == b'+' || a == b'-' || a == b'*' || a == b'/' || a == b'%' || a == b'&' || a == b'|' || a == b'^';
    }
    if a == b'-' && b == b'>' { return true; }
    return a == b && (a == b'&' || a == b'|' || a == b'<' || a == b'>');
}

unsafe fn next() {
    skip_spaces();
    TOKEN_START = POSITION;
    let c: u8 = current();
    if c == 0 {
        KIND = END;
        VALUE = 0;
    } else if c == b'b' && after() == b'\'' {
        POSITION = POSITION + 2;
        KIND = CHARACTER;
        VALUE = read_character() as u64;
        if current() != b'\'' { fail(b"' expected\0".as_ptr() as *mut u8); }
        POSITION = POSITION + 1;
    } else if c == b'b' && after() == b'"' {
        POSITION = POSITION + 2;
        KIND = STRING;
        VALUE = 0;
        while current() != b'"' { read_character(); }
        POSITION = POSITION + 1;
    } else if is_digit(c) {
        read_number();
    } else if is_word(c) {
        KIND = WORD;
        while is_word(current()) { POSITION = POSITION + 1; }
        VALUE = name_number(SOURCE.add(TOKEN_START), POSITION - TOKEN_START);
    } else {
        KIND = SYMBOL;
        VALUE = c as u64;
        POSITION = POSITION + 1;
        if is_pair(c, current()) {
            VALUE = two(c, current());
            POSITION = POSITION + 1;
            if (VALUE == two(b'<', b'<') || VALUE == two(b'>', b'>')) && current() == b'=' {
                VALUE = VALUE | 0x3D0000; // '='
                POSITION = POSITION + 1;
            }
        }
    }
}

// Go back to a token that starts at this position
unsafe fn rewind(position: usize) {
    POSITION = position;
    next();
}

unsafe fn is_symbol(c: u8) -> bool {
    return KIND == SYMBOL && VALUE == c as u64;
}

unsafe fn is_keyword(w: u64) -> bool {
    return KIND == WORD && VALUE == w;
}

unsafe fn accept(c: u8) -> bool {
    if !is_symbol(c) { return false; }
    next();
    return true;
}

unsafe fn accept_word(w: u64) -> bool {
    if !is_keyword(w) { return false; }
    next();
    return true;
}

unsafe fn expect(c: u8) {
    if accept(c) { return; }
    let text: *mut u8 = alloc(16);
    let mut i: usize = 0;
    *text = c;
    while i < 9 {
        *text.add(i + 1) = *(b" expected".as_ptr() as *mut u8).add(i);
        i = i + 1;
    }
    fail(text);
}

// Read a name that is not a keyword
unsafe fn new_name() -> u64 {
    if KIND != WORD || VALUE <= LAST_KEYWORD { fail(b"name expected\0".as_ptr() as *mut u8); }
    let n: u64 = VALUE;
    next();
    return n;
}

// Types. INTEGER is a number that does not have its type yet. The order is the
// one of init_names

static mut INTEGER: u64 = 0;
static mut U8: u64 = 1;
static mut U64: u64 = 4;
static mut USIZE: u64 = 5;
static mut I8: u64 = 6;
static mut I32: u64 = 8;
static mut I64: u64 = 9;
static mut ISIZE: u64 = 10;
static mut BOOL: u64 = 11;
static mut UNIT: u64 = 12;
static mut TYPES: u64 = 13;
// For a pointer, the type that it points to + 1. 0 for the other types
static mut TYPE_TARGET: *mut u64 = 0 as *mut u64;

unsafe fn pointer_to(t: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES {
        if *TYPE_TARGET.add(i as usize) == t + 1 { return i; }
        i = i + 1;
    }
    if TYPES >= 0x1000 { fail(b"too many types\0".as_ptr() as *mut u8); }
    *TYPE_TARGET.add(TYPES as usize) = t + 1;
    TYPES = TYPES + 1;
    return TYPES - 1;
}

unsafe fn is_pointer(t: u64) -> bool {
    return *TYPE_TARGET.add(t as usize) != 0;
}

unsafe fn target(t: u64) -> u64 {
    if !is_pointer(t) { fail(b"pointer expected\0".as_ptr() as *mut u8); }
    return *TYPE_TARGET.add(t as usize) - 1;
}

unsafe fn is_integer(t: u64) -> bool {
    return t <= ISIZE;
}

unsafe fn is_signed(t: u64) -> bool {
    return t == INTEGER || t >= I8 && t <= ISIZE;
}

// The size of a type is 1 << size_shift bytes
unsafe fn size_shift(t: u64) -> u64 {
    if t == BOOL { return 0; }
    if t >= U8 && t < U8 + 3 { return t - U8; }
    if t >= I8 && t < I8 + 3 { return t - I8; }
    return 3;
}

unsafe fn bits(t: u64) -> u64 {
    return 8 << size_shift(t);
}

// Make sure that a number is not too big for its type
unsafe fn check_number(v: u64, t: u64) {
    let mut max: u64 = !0 >> 64 - bits(t);
    if is_signed(t) { max = max >> 1; }
    if t != INTEGER && v > max { fail(b"number too big\0".as_ptr() as *mut u8); }
}

unsafe fn read_type() -> u64 {
    if accept(b'*') {
        if !accept_word(W_MUT) { fail(b"mut expected\0".as_ptr() as *mut u8); }
        return pointer_to(read_type());
    }
    if KIND != WORD || VALUE < FIRST_TYPE || VALUE > FIRST_TYPE + 10 { fail(b"type expected\0".as_ptr() as *mut u8); }
    let t: u64 = VALUE - FIRST_TYPE + 1;
    next();
    return t;
}

// Make sure that both types are the same, and return it
unsafe fn same_type(a: u64, b: u64) -> u64 {
    if a == b { return a; }
    if a == INTEGER && is_integer(b) { return b; }
    if b == INTEGER && is_integer(a) { return a; }
    fail(b"wrong type\0".as_ptr() as *mut u8);
    return 0;
}

// Symbols: functions, statics and constants first, then the variables of the function

static mut LOCAL: u64 = 1;
static mut FUNCTION: u64 = 2;
static mut STATIC: u64 = 3;
static mut CONSTANT: u64 = 4;
static mut SYMBOLS: usize = 1;
static mut GLOBALS: usize = 1;
static mut SYMBOL_NAME: *mut u64 = 0 as *mut u64;
static mut SYMBOL_KIND: *mut u64 = 0 as *mut u64;
// Type of a variable, or of the result of a function
static mut SYMBOL_TYPE: *mut u64 = 0 as *mut u64;
// Place in the frame, address in the file, place in the statics or, for a
// constant, the place of its value in the source
static mut SYMBOL_VALUE: *mut u64 = 0 as *mut u64;
// First parameter in PARAMETER_TYPE, and count. For a variable, number of its let
static mut SYMBOL_PARAMETERS: *mut u64 = 0 as *mut u64;
static mut SYMBOL_COUNT: *mut u64 = 0 as *mut u64;
static mut PARAMETERS: u64 = 0;
static mut PARAMETER_TYPE: *mut u64 = 0 as *mut u64;
// Function, static or constant of each name, 0 if there is none
static mut GLOBAL_OF_NAME: *mut u64 = 0 as *mut u64;
static mut STATICS: usize = 0;
// Type of each let without a type. INTEGER while it is not known: when the
// variable is used as another type, CHANGED asks to compile again with it
static mut LETS: usize = 0;
static mut LET_TYPE: *mut u64 = 0 as *mut u64;
static mut CHANGED: u64 = 0;
static mut STATIC_VALUE: *mut u64 = 0 as *mut u64;

unsafe fn init_tables() {
    TYPE_TARGET = alloc_words(0x1000);
    SYMBOL_NAME = alloc_words(0x10000);
    SYMBOL_KIND = alloc_words(0x10000);
    SYMBOL_TYPE = alloc_words(0x10000);
    SYMBOL_VALUE = alloc_words(0x10000);
    SYMBOL_PARAMETERS = alloc_words(0x10000);
    SYMBOL_COUNT = alloc_words(0x10000);
    PARAMETER_TYPE = alloc_words(0x10000);
    GLOBAL_OF_NAME = alloc_words(0x10000);
    STATIC_VALUE = alloc_words(0x10000);
    LET_TYPE = alloc_words(0x10000);
}

unsafe fn add_symbol(name: u64, kind: u64, t: u64, value: u64) -> usize {
    if SYMBOLS >= 0xFFF0 { fail(b"too many symbols\0".as_ptr() as *mut u8); }
    *SYMBOL_NAME.add(SYMBOLS) = name;
    *SYMBOL_KIND.add(SYMBOLS) = kind;
    *SYMBOL_TYPE.add(SYMBOLS) = t;
    *SYMBOL_VALUE.add(SYMBOLS) = value;
    SYMBOLS = SYMBOLS + 1;
    return SYMBOLS - 1;
}

unsafe fn add_global(name: u64, kind: u64, t: u64, value: u64) -> usize {
    if *GLOBAL_OF_NAME.add(name as usize) != 0 { fail(b"name used twice\0".as_ptr() as *mut u8); }
    let s: usize = add_symbol(name, kind, t, value);
    *GLOBAL_OF_NAME.add(name as usize) = s as u64;
    GLOBALS = SYMBOLS;
    return s;
}

unsafe fn add_parameter(t: u64) {
    if PARAMETERS >= 0xFFF0 { fail(b"too many parameters\0".as_ptr() as *mut u8); }
    *PARAMETER_TYPE.add(PARAMETERS as usize) = t;
    PARAMETERS = PARAMETERS + 1;
}

unsafe fn find(name: u64) -> usize {
    let mut i: usize = SYMBOLS;
    while i > GLOBALS {
        i = i - 1;
        if *SYMBOL_NAME.add(i) == name { return i; }
    }
    let s: u64 = *GLOBAL_OF_NAME.add(name as usize);
    if s == 0 { fail(b"unknown name\0".as_ptr() as *mut u8); }
    return s as usize;
}

unsafe fn set_let_type(l: u64, t: u64) {
    *LET_TYPE.add(l as usize) = t;
    CHANGED = 1;
}

// Output. The code is loaded at 0x10000. The statics follow it in the file, and
// are loaded 0x1000 further, to be in other pages

static mut CODE: *mut u8 = 0 as *mut u8;
static mut SIZE: usize = 0;
static mut CODE_MAX: usize = 0x2000000;
static mut STATICS_START: usize = 0;
static mut LABELS: usize = 0;
// Places found the last time, and places found now. A part can be compiled again
// at another place, so the places are only used the next time
static mut LABEL_PLACE: *mut u64 = 0 as *mut u64;
static mut LABEL_NEXT: *mut u64 = 0 as *mut u64;

unsafe fn emit_byte(b: u8) {
    if SIZE >= CODE_MAX { fail(b"program too big\0".as_ptr() as *mut u8); }
    *CODE.add(SIZE) = b;
    SIZE = SIZE + 1;
}

unsafe fn emit2(w: u64) {
    emit_byte(w as u8);
    emit_byte((w >> 8) as u8);
}

unsafe fn emit4(w: u64) {
    emit2(w);
    emit2(w >> 16);
}

unsafe fn emit8(w: u64) {
    emit4(w);
    emit4(w >> 32);
}

unsafe fn fits12(v: i64) -> bool {
    return v >= 0 - 2048 && v < 2048;
}

// A number is cut in two: the low 12 bits, signed, for the second instruction
// and the rest for the first one
unsafe fn low(w: u64) -> u64 {
    return (w & 0xFFF) << 20;
}

unsafe fn rest(w: u64) -> u64 {
    return (w + 0x800) >> 12 << 12;
}

// Put a number in a0
unsafe fn emit_number(v: u64) {
    let n: i64 = v as i64;
    if n >= 0 - 32 && n < 32 {
        emit2(0x4501 | (v & 31) << 2 | (v >> 5 & 1) << 12); // c.li a0,n
    } else if fits12(n) {
        emit4(low(v) | 0x513); // addi a0,x0,n
    } else if n >= 0 - 0x7FFFFFFF && n < 0x7FFFF800 {
        emit4(rest(v) | 0x537); // lui a0
        emit4(low(v) | 0x5051B); // addiw a0,a0
    } else {
        emit_number(((n + 0x800) >> 12) as u64);
        emit4(0xC51513); // slli a0,a0,12
        emit4(low(v) | 0x50513); // addi a0,a0
    }
}

unsafe fn emit_push() {
    emit2(0x1161); // c.addi sp,-8
    emit2(0xE02A); // c.sdsp a0,0(sp)
}

// Take the last saved value, in the argument register n
unsafe fn emit_pop(n: u64) {
    emit2(0x6502 + (n << 7)); // c.ldsp a[n],0(sp)
    emit2(0x121); // c.addi sp,8
}

// An instruction with a place in the frame. near: with s0 and an offset of 0,
// far: the same with t0
unsafe fn emit_frame(near: u64, far: u64, place: u64) {
    if fits12(place as i64) {
        emit4(low(place) | near);
    } else {
        emit4(rest(place) | 0x2B7); // lui t0
        emit4(0x8282B3); // add t0,t0,s0
        emit4(low(place) | far);
    }
}

unsafe fn emit_jump(register: u64, to: u64) {
    let d: u64 = to - SIZE as u64;
    let w: u64 = (d >> 20 & 1) << 31 | (d >> 1 & 0x3FF) << 21 | (d >> 11 & 1) << 20 | (d >> 12 & 0xFF) << 12;
    emit4(w | register << 7 | 0x6F); // jal
}

// Put an address of the file in a0
unsafe fn emit_address(to: u64) {
    let d: u64 = to - SIZE as u64;
    emit4(rest(d) | 0x517); // auipc a0
    emit4(low(d) | 0x50513); // addi a0,a0
}

unsafe fn new_label() -> usize {
    LABELS = LABELS + 1;
    if LABELS >= 0x40000 { fail(b"too many labels\0".as_ptr() as *mut u8); }
    return LABELS;
}

unsafe fn set_label(l: usize) {
    *LABEL_NEXT.add(l) = SIZE as u64;
}

unsafe fn emit_goto(l: usize) {
    emit_jump(0, *LABEL_PLACE.add(l));
}

unsafe fn emit_goto_if_false(l: usize) {
    emit2(0xE119); // c.bnez a0,6
    emit_goto(l);
}

unsafe fn emit_goto_if_true(l: usize) {
    emit2(0xC119); // c.beqz a0,6
    emit_goto(l);
}

// Expressions. want is the type that a number must have, INTEGER if it is not
// known. After unary(), PLACE says where the value is: 0 in a0, 1 at the
// address in a0, 2 in the frame at PLACE_VALUE

static mut PLACE: u64 = 0;
static mut PLACE_VALUE: u64 = 0;
// Number of the let of the last variable without a type, 0 if there was none.
// There is none when the source is read for the last time
static mut UNKNOWN_LET: u64 = 0;
// Count of the operators with two sides
static mut OPERATORS: u64 = 0;
static mut CONSTANT_DEPTH: u64 = 0;

// Place of the type in the code of a load or a store
unsafe fn load_code(t: u64) -> u64 {
    let mut code: u64 = size_shift(t);
    if code < 3 && !is_signed(t) { code = code + 4; }
    return code << 12;
}

unsafe fn load(t: u64) {
    if PLACE == 1 { emit4(0x50503 + load_code(t)); } // lb a0,0(a0)
    if PLACE == 2 { emit_frame(0x40503 + load_code(t), 0x28503 + load_code(t), PLACE_VALUE); } // lb a0
    PLACE = 0;
}

unsafe fn load_address() {
    if PLACE == 0 { fail(b"place expected\0".as_ptr() as *mut u8); }
    if PLACE == 2 { emit_frame(0x40513, 0x28513, PLACE_VALUE); } // addi a0
    PLACE = 1;
}

unsafe fn call(s: usize) -> u64 {
    let first: u64 = *SYMBOL_PARAMETERS.add(s);
    let count: u64 = *SYMBOL_COUNT.add(s);
    let mut n: u64 = 0;
    expect(b'(');
    while !is_symbol(b')') {
        if n >= count { fail(b"too many arguments\0".as_ptr() as *mut u8); }
        let t: u64 = *PARAMETER_TYPE.add((first + n) as usize);
        same_type(t, expression(0, t));
        emit_push();
        n = n + 1;
        if !accept(b',') { break; }
    }
    if n != count { fail(b"missing argument\0".as_ptr() as *mut u8); }
    expect(b')');
    while n > 0 {
        n = n - 1;
        emit_pop(n);
    }
    emit_jump(1, *SYMBOL_VALUE.add(s));
    PLACE = 0;
    return *SYMBOL_TYPE.add(s);
}

// The text is in the code, a jump puts its address in a0 and goes over it
unsafe fn string() -> u64 {
    let end: usize = POSITION - 1;
    let l: usize = new_label();
    emit_jump(10, *LABEL_PLACE.add(l));
    POSITION = TOKEN_START + 2;
    while POSITION < end { emit_byte(read_character()); }
    if SIZE & 1 == 1 { emit_byte(0); }
    set_label(l);
    rewind(end + 1);
    expect(b'.');
    if !accept_word(W_AS_PTR) { fail(b"as_ptr expected\0".as_ptr() as *mut u8); }
    expect(b'(');
    expect(b')');
    return pointer_to(U8);
}

unsafe fn number_type(v: u64, suffix: u64, want: u64) -> u64 {
    let mut t: u64 = INTEGER;
    if is_integer(want) { t = want; }
    if suffix != INTEGER { t = suffix; }
    check_number(v, t);
    return t;
}

// The value of a constant is compiled each time that it is used
unsafe fn constant(s: usize) -> u64 {
    let t: u64 = *SYMBOL_TYPE.add(s);
    let end: usize = TOKEN_START;
    CONSTANT_DEPTH = CONSTANT_DEPTH + 1;
    if CONSTANT_DEPTH > 100 { fail(b"constant that uses itself\0".as_ptr() as *mut u8); }
    rewind(*SYMBOL_VALUE.add(s) as usize);
    same_type(t, expression(0, t));
    CONSTANT_DEPTH = CONSTANT_DEPTH - 1;
    rewind(end);
    return t;
}

unsafe fn variable(s: usize, want: u64) -> u64 {
    let t: u64 = *SYMBOL_TYPE.add(s);
    PLACE = 2;
    PLACE_VALUE = *SYMBOL_VALUE.add(s);
    if t != INTEGER { return t; }
    UNKNOWN_LET = *SYMBOL_PARAMETERS.add(s);
    if want == INTEGER || !is_integer(want) { return t; }
    set_let_type(UNKNOWN_LET, want);
    return want;
}

unsafe fn primary(want: u64) -> u64 {
    let v: u64 = VALUE;
    let suffix: u64 = SUFFIX;
    PLACE = 0;
    if accept(b'(') {
        let t: u64 = expression(0, want);
        expect(b')');
        return t;
    }
    if KIND == NUMBER {
        next();
        emit_number(v);
        return number_type(v, suffix, want);
    }
    if KIND == CHARACTER {
        next();
        emit_number(v);
        return U8;
    }
    if KIND == STRING { return string(); }
    if accept_word(W_TRUE) {
        emit_number(1);
        return BOOL;
    }
    if accept_word(W_FALSE) {
        emit_number(0);
        return BOOL;
    }
    let s: usize = find(new_name());
    let kind: u64 = *SYMBOL_KIND.add(s);
    if kind == FUNCTION { return call(s); }
    if kind == STATIC {
        emit_address(STATICS_START as u64 + 0x1000 + *SYMBOL_VALUE.add(s));
        PLACE = 1;
        return *SYMBOL_TYPE.add(s);
    }
    if kind == CONSTANT { return constant(s); }
    return variable(s, want);
}

unsafe fn postfix(want: u64) -> u64 {
    let t: u64 = primary(want);
    while accept(b'.') {
        load(t);
        if !accept_word(W_ADD) { fail(b"unknown method\0".as_ptr() as *mut u8); }
        let item: u64 = target(t);
        emit_push();
        expect(b'(');
        same_type(USIZE, expression(0, USIZE));
        expect(b')');
        if size_shift(item) > 0 { emit2(0x502 + (size_shift(item) << 2)); } // c.slli a0
        emit_pop(1);
        emit2(0x952E); // c.add a0,a1
    }
    return t;
}

unsafe fn unary(want: u64) -> u64 {
    if accept(b'*') {
        let p: u64 = unary(INTEGER);
        load(p);
        PLACE = 1;
        return target(p);
    }
    if accept(b'!') {
        let t: u64 = unary(want);
        load(t);
        if t == BOOL {
            emit4(0x154513); // xori a0,a0,1
        } else {
            if !is_integer(t) { fail(b"wrong type for !\0".as_ptr() as *mut u8); }
            emit4(low(0xFFF) | 0x54513); // xori a0,a0,-1
            keep_size(t);
        }
        return t;
    }
    if accept(b'-') {
        if KIND == NUMBER {
            // The lowest number is one further than the highest
            let mut v: u64 = VALUE;
            if v > 0 { v = v - 1; }
            let n: u64 = number_type(v, SUFFIX, want);
            if !is_signed(n) { fail(b"wrong type for -\0".as_ptr() as *mut u8); }
            emit_number(0 - VALUE);
            next();
            PLACE = 0;
            return n;
        }
        let t: u64 = unary(want);
        load(t);
        if !is_signed(t) { fail(b"wrong type for -\0".as_ptr() as *mut u8); }
        emit4(0x40A00533); // sub a0,x0,a0
        keep_size(t);
        return t;
    }
    return postfix(want);
}

unsafe fn precedence() -> u64 {
    if KIND != SYMBOL { return 0; }
    if VALUE == two(b'|', b'|') { return 1; }
    if VALUE == two(b'&', b'&') { return 2; }
    if VALUE == two(b'=', b'=') || VALUE == two(b'!', b'=') { return 3; }
    if VALUE == two(b'<', b'=') || VALUE == two(b'>', b'=') { return 3; }
    if VALUE == b'<' as u64 || VALUE == b'>' as u64 { return 3; }
    if VALUE == b'|' as u64 { return 4; }
    if VALUE == b'^' as u64 { return 5; }
    if VALUE == b'&' as u64 { return 6; }
    if VALUE == two(b'<', b'<') || VALUE == two(b'>', b'>') { return 7; }
    if VALUE == b'+' as u64 || VALUE == b'-' as u64 { return 8; }
    if VALUE == b'*' as u64 || VALUE == b'/' as u64 || VALUE == b'%' as u64 { return 9; }
    return 0;
}

// Cut a0 to the size of its type
unsafe fn keep_size(t: u64) {
    let size: u64 = bits(t);
    if t == BOOL || size == 64 { return; }
    if t == U8 {
        emit4(0xFF57513); // andi a0,a0,255
    } else if t == I32 {
        emit2(0x2501); // c.addiw a0,0
    } else {
        emit4((64 - size) << 20 | 0x51513); // slli a0,a0
        if is_signed(t) { emit4((64 - size) << 20 | 0x40055513); } else { emit4((64 - size) << 20 | 0x55513); } // srai, srli
    }
}

// Compare a1 with a0
unsafe fn emit_compare(op: u64, t: u64) {
    if op == two(b'=', b'=') || op == two(b'!', b'=') {
        emit4(0x40A58533); // sub a0,a1,a0
        if op == two(b'=', b'=') {
            emit4(0x153513); // sltiu a0,a0,1
        } else {
            emit4(0xA03533); // sltu a0,x0,a0
        }
        return;
    }
    // a <= b is !(b < a)
    let or_equal: bool = op > 255;
    let swap: bool = (op & 255 == b'>' as u64) != or_equal;
    let mut w: u64 = 0xA5A533; // slt a0,a1,a0
    if swap { w = 0xB52533; } // slt a0,a0,a1
    if !is_signed(t) { w = w + 0x1000; } // sltu
    emit4(w);
    if or_equal { emit4(0x154513); } // xori a0,a0,1
}

// Code of a0 = a1 op a0
unsafe fn emit_operator(op: u64, t: u64) {
    let logic: bool = op == b'&' as u64 || op == b'|' as u64 || op == b'^' as u64;
    if !is_integer(t) && (t != BOOL || !logic) { fail(b"wrong type\0".as_ptr() as *mut u8); }
    if op == b'+' as u64 { emit2(0x952E); } // c.add a0,a1
    if op == b'-' as u64 { emit4(0x40A58533); }
    if op == b'*' as u64 { emit4(0x2A58533); }
    if op == b'&' as u64 { emit4(0xA5F533); }
    if op == b'|' as u64 { emit4(0xA5E533); }
    if op == b'^' as u64 { emit4(0xA5C533); }
    if op == two(b'<', b'<') { emit4(0xA59533); }
    if is_signed(t) {
        if op == two(b'>', b'>') { emit4(0x40A5D533); }
        if op == b'/' as u64 { emit4(0x2A5C533); }
        if op == b'%' as u64 { emit4(0x2A5E533); }
    } else {
        if op == two(b'>', b'>') { emit4(0xA5D533); }
        if op == b'/' as u64 { emit4(0x2A5D533); }
        if op == b'%' as u64 { emit4(0x2A5F533); }
    }
    keep_size(t);
}

// Compile a value without operator. If it is made of numbers only, its type is
// the type after "as" or want, and it is compiled again with it. The type of a
// variable does not come from "as", and numbers with an operator are i32
unsafe fn operand(want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let operators: u64 = OPERATORS;
    let mut t: u64 = unary(INTEGER);
    load(t);
    if t != INTEGER { return t; }
    let end: usize = TOKEN_START;
    let mut u: u64 = want;
    if is_keyword(W_AS) {
        next();
        u = read_type();
        if is_integer(u) && operators != OPERATORS { u = I32; }
        if UNKNOWN_LET != 0 { u = INTEGER; }
    }
    if u == INTEGER || !is_integer(u) {
        rewind(end);
        return t;
    }
    SIZE = size;
    LABELS = labels;
    rewind(start);
    t = unary(u);
    load(t);
    return t;
}

// Compile a value, only with the operators of a precedence above min
unsafe fn expression(min: u64, want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let mut t: u64 = operand(want);
    while accept_word(W_AS) {
        if t == UNIT { fail(b"wrong type\0".as_ptr() as *mut u8); }
        t = read_type();
        keep_size(t);
    }
    while precedence() > min {
        let p: u64 = precedence();
        let op: u64 = VALUE;
        OPERATORS = OPERATORS + 1;
        next();
        if p <= 2 {
            let l: usize = new_label();
            if p == 1 { emit_goto_if_true(l); } else { emit_goto_if_false(l); }
            same_type(BOOL, t);
            same_type(BOOL, expression(p, BOOL));
            set_label(l);
        } else {
            emit_push();
            let mut right_want: u64 = t;
            if p == 7 { right_want = INTEGER; }
            let right: u64 = expression(p, right_want);
            if p != 7 && t == INTEGER && right != INTEGER && is_integer(right) {
                // The numbers on the left take the type of the right side
                SIZE = size;
                LABELS = labels;
                rewind(start);
                return expression(min, right);
            }
            if p == 3 && t == INTEGER && right == INTEGER && UNKNOWN_LET == 0 {
                SIZE = size;
                LABELS = labels;
                rewind(start);
                return expression(min, I32);
            }
            emit_pop(1);
            if p == 7 {
                if !is_integer(right) { fail(b"wrong type\0".as_ptr() as *mut u8); }
            } else {
                t = same_type(t, right);
            }
            if p == 3 {
                if t == UNIT { fail(b"wrong type\0".as_ptr() as *mut u8); }
                emit_compare(op, t);
                t = BOOL;
            } else {
                emit_operator(op, t);
            }
        }
    }
    PLACE = 0;
    return t;
}

// Statements. They return true if the code after them is never used, because of
// return, break or continue

static mut FRAME: u64 = 0;
static mut RESULT: u64 = 0;
// Labels of the current loop, 0 outside
static mut LOOP_START: usize = 0;
static mut LOOP_END: usize = 0;
// 1 if the loop can stop
static mut LOOP_BREAKS: u64 = 0;

// Remove the variables after the place FRAME from the stack
unsafe fn emit_drop() {
    emit_frame(0x40113, 0x28113, FRAME); // addi sp
}

unsafe fn emit_return() {
    emit2(0x8122); // c.mv sp,s0
    emit2(0x6402); // c.ldsp s0,0(sp)
    emit2(0x60A2); // c.ldsp ra,8(sp)
    emit2(0x141); // c.addi sp,16
    emit2(0x8082); // c.jr ra
}

unsafe fn new_variable(name: u64, t: u64) {
    FRAME = FRAME - 8;
    add_symbol(name, LOCAL, t, FRAME);
}

unsafe fn let_statement() {
    accept_word(W_MUT);
    let name: u64 = new_name();
    LETS = LETS + 1;
    if LETS >= 0x10000 { fail(b"too many let\0".as_ptr() as *mut u8); }
    let l: usize = LETS;
    let mut t: u64 = *LET_TYPE.add(l);
    let typed: bool = accept(b':');
    if typed { t = read_type(); }
    expect(b'=');
    let found: u64 = expression(0, t);
    if typed || t != INTEGER { same_type(t, found); }
    if t == INTEGER { t = found; }
    *LET_TYPE.add(l) = t;
    if t == UNIT { fail(b"wrong type\0".as_ptr() as *mut u8); }
    emit_push();
    new_variable(name, t);
    *SYMBOL_PARAMETERS.add(SYMBOLS - 1) = l as u64;
    expect(b';');
}

// place = value; place += value; or value;
unsafe fn expression_statement() {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let t: u64 = unary(INTEGER);
    SIZE = size;
    LABELS = labels;
    let place: u64 = PLACE;
    let unknown: u64 = UNKNOWN_LET;
    let symbol: u64 = VALUE;
    let mut op: u64 = 0;
    if KIND == SYMBOL && symbol >> 8 & 255 == b'=' as u64 && precedence() == 0 { op = symbol & 255; }
    if KIND == SYMBOL && symbol >> 16 == b'=' as u64 { op = symbol & 0xFFFF; }
    if !is_symbol(b'=') && op == 0 {
        rewind(start);
        expression(0, INTEGER);
        expect(b';');
        return;
    }
    if place == 0 { fail(b"place expected\0".as_ptr() as *mut u8); }
    // Rust computes the value first, then the place
    next();
    if op == two(b'<', b'<') || op == two(b'>', b'>') {
        if !is_integer(expression(0, INTEGER)) { fail(b"wrong type\0".as_ptr() as *mut u8); }
    } else {
        let found: u64 = same_type(t, expression(0, t));
        if t != found { set_let_type(unknown, found); }
    }
    emit_push();
    let end: usize = TOKEN_START;
    rewind(start);
    unary(INTEGER);
    load_address();
    emit_pop(1);
    if op == 0 {
        emit4(0xB50023 + (size_shift(t) << 12)); // sb a1,0(a0)
    } else {
        emit2(0x862A); // c.mv a2,a0
        emit2(0x86AE); // c.mv a3,a1
        load(t);
        emit2(0x85AA); // c.mv a1,a0
        emit2(0x8536); // c.mv a0,a3
        emit_operator(op, t);
        emit4(0xA60023 + (size_shift(t) << 12)); // sb a0,0(a2)
    }
    rewind(end);
    expect(b';');
}

unsafe fn if_statement() -> bool {
    let mut leaves: bool = false;
    let other: usize = new_label();
    let end: usize = new_label();
    same_type(BOOL, expression(0, BOOL));
    emit_goto_if_false(other);
    let first: bool = block();
    if accept_word(W_ELSE) {
        emit_goto(end);
        set_label(other);
        if accept_word(W_IF) { leaves = if_statement(); } else { leaves = block(); }
    } else {
        set_label(other);
    }
    set_label(end);
    return first && leaves;
}

// The code after a loop without condition and without break is never used
unsafe fn loop_statement(condition: bool) -> bool {
    let old_start: usize = LOOP_START;
    let old_end: usize = LOOP_END;
    let old_breaks: u64 = LOOP_BREAKS;
    LOOP_START = new_label();
    LOOP_END = new_label();
    LOOP_BREAKS = condition as u64;
    set_label(LOOP_START);
    emit_drop();
    if condition {
        same_type(BOOL, expression(0, BOOL));
        emit_goto_if_false(LOOP_END);
    }
    block();
    emit_goto(LOOP_START);
    set_label(LOOP_END);
    emit_drop();
    let leaves: bool = LOOP_BREAKS == 0;
    LOOP_START = old_start;
    LOOP_END = old_end;
    LOOP_BREAKS = old_breaks;
    return leaves;
}

unsafe fn statement() -> bool {
    if accept_word(W_LET) {
        let_statement();
    } else if accept_word(W_IF) {
        return if_statement();
    } else if accept_word(W_WHILE) {
        return loop_statement(true);
    } else if accept_word(W_LOOP) {
        return loop_statement(false);
    } else if accept_word(W_RETURN) {
        let mut t: u64 = UNIT;
        if !is_symbol(b';') { t = expression(0, RESULT); }
        same_type(RESULT, t);
        emit_return();
        expect(b';');
        return true;
    } else if is_keyword(W_BREAK) || is_keyword(W_CONTINUE) {
        if LOOP_START == 0 { fail(b"not in a loop\0".as_ptr() as *mut u8); }
        if is_keyword(W_BREAK) { LOOP_BREAKS = 1; }
        if is_keyword(W_BREAK) { emit_goto(LOOP_END); } else { emit_goto(LOOP_START); }
        next();
        expect(b';');
        return true;
    } else {
        expression_statement();
    }
    return false;
}

unsafe fn block() -> bool {
    let mut leaves: bool = false;
    let frame: u64 = FRAME;
    let symbols: usize = SYMBOLS;
    expect(b'{');
    while !accept(b'}') {
        if statement() { leaves = true; }
    }
    SYMBOLS = symbols;
    if FRAME != frame {
        FRAME = frame;
        emit_drop();
    }
    return leaves;
}

// Functions and statics

unsafe fn skip_block() {
    let mut depth: u64 = 0;
    while true {
        if KIND == END { fail(b"} expected\0".as_ptr() as *mut u8); }
        if is_symbol(b'{') { depth = depth + 1; }
        if is_symbol(b'}') { depth = depth - 1; }
        next();
        if depth == 0 { return; }
    }
}

// First time: only the name and the types. Then the parameters are saved in the
// frame, like variables
unsafe fn function(first_time: bool) {
    let name: u64 = new_name();
    let first: u64 = PARAMETERS;
    let mut n: u64 = 0;
    SYMBOLS = GLOBALS;
    FRAME = 0;
    if !first_time {
        *SYMBOL_VALUE.add(*GLOBAL_OF_NAME.add(name as usize) as usize) = SIZE as u64;
        emit2(0x1141); // c.addi sp,-16
        emit2(0xE406); // c.sdsp ra,8(sp)
        emit2(0xE022); // c.sdsp s0,0(sp)
        emit2(0x840A); // c.mv s0,sp
    }
    expect(b'(');
    while !is_symbol(b')') {
        accept_word(W_MUT);
        let parameter: u64 = new_name();
        expect(b':');
        let t: u64 = read_type();
        if n == 8 { fail(b"too many parameters\0".as_ptr() as *mut u8); }
        if first_time {
            add_parameter(t);
        } else {
            emit2(0x1161); // c.addi sp,-8
            emit2(0xE02A + (n << 2)); // c.sdsp a[n],0(sp)
            new_variable(parameter, t);
        }
        n = n + 1;
        if !accept(b',') { break; }
    }
    expect(b')');
    RESULT = UNIT;
    if KIND == SYMBOL && VALUE == two(b'-', b'>') {
        next();
        RESULT = read_type();
    }
    if first_time {
        let s: usize = add_global(name, FUNCTION, RESULT, 0);
        *SYMBOL_PARAMETERS.add(s) = first;
        *SYMBOL_COUNT.add(s) = n;
        skip_block();
    } else {
        LOOP_START = 0;
        if !block() && RESULT != UNIT { fail(b"return missing in the function before this line\0".as_ptr() as *mut u8); }
        emit_return();
    }
}

unsafe fn static_item(first_time: bool) {
    if !accept_word(W_MUT) { fail(b"mut expected\0".as_ptr() as *mut u8); }
    let name: u64 = new_name();
    expect(b':');
    let t: u64 = read_type();
    expect(b'=');
    let negative: bool = accept(b'-');
    let mut value: u64 = VALUE;
    let mut found: u64 = INTEGER;
    if KIND == CHARACTER {
        found = U8;
    } else if is_keyword(W_TRUE) || is_keyword(W_FALSE) {
        found = BOOL;
        value = 0;
        if is_keyword(W_TRUE) { value = 1; }
    } else if KIND != NUMBER {
        fail(b"number expected\0".as_ptr() as *mut u8);
    } else if SUFFIX != INTEGER {
        found = SUFFIX;
    }
    next();
    if accept_word(W_AS) { found = read_type(); }
    same_type(t, found);
    if negative {
        if !is_signed(t) { fail(b"wrong type for -\0".as_ptr() as *mut u8); }
        check_number(value - 1, t);
        value = 0 - value;
    } else if is_integer(t) {
        check_number(value, t);
    }
    expect(b';');
    if first_time {
        add_global(name, STATIC, t, (STATICS as u64) << 3);
        *STATIC_VALUE.add(STATICS) = value;
        STATICS = STATICS + 1;
    }
}

unsafe fn constant_item(first_time: bool) {
    let name: u64 = new_name();
    expect(b':');
    let t: u64 = read_type();
    expect(b'=');
    if first_time {
        add_global(name, CONSTANT, t, TOKEN_START as u64);
        while !is_symbol(b';') && KIND != END { next(); }
    } else {
        // Only to find errors
        let size: usize = SIZE;
        same_type(t, expression(0, t));
        SIZE = size;
    }
    expect(b';');
}

unsafe fn items(first_time: bool) {
    rewind(0);
    while KIND != END {
        if accept_word(W_STATIC) {
            SYMBOLS = GLOBALS;
            static_item(first_time);
        } else if accept_word(W_CONST) {
            SYMBOLS = GLOBALS;
            constant_item(first_time);
        } else {
            accept_word(W_UNSAFE);
            if !accept_word(W_FN) { fail(b"fn or static expected\0".as_ptr() as *mut u8); }
            function(first_time);
        }
    }
}

unsafe fn add_syscall() {
    let mut i: u64 = 0;
    let s: usize = add_global(W_SYSCALL, FUNCTION, I64, 0);
    *SYMBOL_COUNT.add(s) = 7;
    while i < 7 {
        add_parameter(U64);
        i = i + 1;
    }
}

unsafe fn emit_start() {
    let main: u64 = *GLOBAL_OF_NAME.add(W_ENTRY as usize);
    if main == 0 { fail(b"no function entry\0".as_ptr() as *mut u8); }
    emit2(0x6502); // c.ldsp a0,0(sp)
    emit2(0x2C); // c.addi4spn a1,sp,8
    emit_jump(1, *SYMBOL_VALUE.add(main as usize));
    emit4(0x5D00893); // addi a7,x0,93
    emit4(0x73); // ecall
    *SYMBOL_VALUE.add(*GLOBAL_OF_NAME.add(W_SYSCALL as usize) as usize) = SIZE as u64;
    emit2(0x88AA); // c.mv a7,a0
    emit2(0x852E); // c.mv a0,a1
    emit2(0x85B2); // c.mv a1,a2
    emit2(0x8636); // c.mv a2,a3
    emit2(0x86BA); // c.mv a3,a4
    emit2(0x873E); // c.mv a4,a5
    emit2(0x87C2); // c.mv a5,a6
    emit4(0x73); // ecall
    emit2(0x8082); // c.jr ra
}

unsafe fn emit_segment(flags: u64, start: u64, address: u64, size: u64) {
    emit4(1); // PT_LOAD
    emit4(flags);
    emit8(start); // p_offset
    emit8(address); // p_vaddr
    emit8(address); // p_paddr
    emit8(size); // p_filesz
    emit8(size); // p_memsz
    emit8(0x1000); // p_align
}

unsafe fn emit_header() {
    let start: u64 = STATICS_START as u64;
    emit4(0x464C457F); // magic
    emit4(0x3010102); // 64-bit, little-endian, version 1, Linux
    emit8(0);
    emit4(0xF30002); // executable, RISC-V
    emit4(1);
    emit8(0x100B0); // e_entry
    emit8(64); // e_phoff
    emit8(0); // e_shoff
    emit4(1); // e_flags: EF_RISCV_RVC
    emit4(0x380040); // e_ehsize, e_phentsize
    emit8(2); // e_phnum
    emit_segment(5, 0, 0x10000, start); // read, execute
    emit_segment(6, start, start + 0x11000, (STATICS as u64) << 3); // read, write
}

unsafe fn compile() {
    let places: *mut u64 = LABEL_PLACE;
    LABEL_PLACE = LABEL_NEXT;
    LABEL_NEXT = places;
    SIZE = 0;
    LABELS = 0;
    LETS = 0;
    UNKNOWN_LET = 0;
    CHANGED = 0;
    emit_header();
    emit_start();
    items(false);
    while SIZE & 7 != 0 { emit_byte(0); }
}

unsafe fn open(path: *mut u8, flags: u64) -> u64 {
    // The first argument is AT_FDCWD, the mode is 0700
    let fd: i64 = syscall(56, (0 - 100) as u64, path as u64, flags, 448, 0, 0);
    if fd < 0 { fail(b"cannot open a file\0".as_ptr() as *mut u8); }
    return fd as u64;
}

unsafe fn read_source(path: *mut u8) {
    let fd: u64 = open(path, 0);
    let mut size: usize = 0;
    let mut n: i64 = 1;
    SOURCE = alloc(0x1000000);
    while n > 0 {
        n = syscall(63, fd, SOURCE.add(size) as u64, 0xFFFFF0 - size as u64, 0, 0, 0);
        if n < 0 { fail(b"cannot read the input\0".as_ptr() as *mut u8); }
        size = size + n as usize;
    }
    if size >= 0xFFFFF0 { fail(b"input too big\0".as_ptr() as *mut u8); }
}

unsafe fn write_output(path: *mut u8) {
    let fd: u64 = open(path, 577); // O_WRONLY|O_CREAT|O_TRUNC
    let mut done: usize = 0;
    while done < SIZE {
        let n: i64 = syscall(64, fd, CODE.add(done) as u64, (SIZE - done) as u64, 0, 0, 0);
        if n <= 0 { fail(b"cannot write the output\0".as_ptr() as *mut u8); }
        done = done + n as usize;
    }
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    // mmap, 128 MiB, private and without a file
    HEAP = syscall(222, 0, 0x8000000, 3, 0x4022, (0 - 1) as u64, 0) as *mut u8;
    if argc != 3 {
        print(b"usage: rust1 input output\n\0".as_ptr() as *mut u8);
        return 2;
    }
    read_source(*argv.add(1));
    init_names();
    init_tables();
    LABEL_PLACE = alloc_words(0x40000);
    LABEL_NEXT = alloc_words(0x40000);
    CODE = alloc(CODE_MAX);
    add_syscall();
    items(true);
    compile();
    while CHANGED != 0 { compile(); }
    // A number that never needed another type is an i32
    let mut l: usize = 1;
    while l <= LETS {
        if *LET_TYPE.add(l) == INTEGER { *LET_TYPE.add(l) = I32; }
        l = l + 1;
    }
    compile();
    STATICS_START = SIZE;
    compile();
    if SIZE != STATICS_START { fail(b"internal error: the size changed\0".as_ptr() as *mut u8); }
    let mut i: usize = 0;
    while i < STATICS {
        emit8(*STATIC_VALUE.add(i));
        i = i + 1;
    }
    write_output(*argv.add(2));
    return 0;
}
