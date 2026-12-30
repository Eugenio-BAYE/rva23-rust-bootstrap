// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// rust1 for RISC-V Linux. Usage: rust1 input output
// Compiles a part of Rust to an executable. Written in the language of rust0.
// The source is read several times: names, fields, functions and statics, the
// types of the numbers, the sizes, then the real code.
// A function cannot be longer than 1 MiB.
//
// Wrong programs that are not refused: overflow, division by 0 (the result has all its bits
// at 1), the use of a moved struct, a match that misses a case (the program stops there), a
// name used twice for the parameters, the fields of a pattern or the numbers of an enum, and
// the rules about mut and about how long a reference is used.
//
// Correct programs that are refused:
// - let without a value, a..b in a pattern, a constant in a pattern without its type, and
//   == between references.
// - When let has no type, the type of the items of an array, or behind a reference, must be
//   known at the let.
// - if c { f() } else { f() }; when f gives a value that nothing uses: write let x = f().
//
// Correct program that gives another result: &5 is a place in the frame of the function, so
// it cannot be used after a loop turn or a return. In Rust it stays until the end.
//
// Generated code: RV64IMC, the result is in a0, s0 is the frame. For a struct or
// an array, a0 is the address of the value. Addresses and places in the frame
// use overflow.

// Numbers of the Linux calls for RISC-V. A static is a constant here: rust0 has no const

static mut LINUX_OPEN: u64 = 56;
static mut LINUX_READ: u64 = 63;
static mut LINUX_WRITE: u64 = 64;
static mut LINUX_EXIT: u64 = 93;
static mut LINUX_MMAP: u64 = 222;

// Memory

static mut HEAP_SIZE: u64 = 0x8000000;
static mut HEAP: *mut u8 = 0 as *mut u8;

unsafe fn alloc(size: usize) -> *mut u8 {
    let start: *mut u8 = HEAP;
    HEAP = HEAP.add((size + 7) >> 3 << 3);
    return start;
}

unsafe fn alloc_words(count: usize) -> *mut u64 {
    return alloc(count << 3) as *mut u64;
}

// Count of words in the tables of types, in the tables of labels and in the other tables
static mut TYPES_MAX: usize = 0x1000;
static mut LABELS_MAX: usize = 0x40000;
static mut TABLE_SIZE: usize = 0x10000;
// The last places of a table are not used
static mut TABLE_MAX: u64 = 0xFFF0;
// number & TABLE_MASK is always a place in a table
static mut TABLE_MASK: u64 = 0xFFFF;

// Source and errors

static mut SOURCE_SIZE: usize = 0x1000000;
// Some zeros stay after the text, they show its end
static mut SOURCE_MAX: usize = 0xFFFFF0;
static mut SOURCE: *mut u8 = 0 as *mut u8;
static mut POSITION: usize = 0;

unsafe fn length(text: *mut u8) -> usize {
    let mut size: usize = 0;
    while *text.add(size) != 0 {
        size = size + 1;
    }
    return size;
}

unsafe fn print(text: *mut u8) {
    syscall(LINUX_WRITE, 2, text as u64, length(text) as u64, 0, 0, 0);
}

unsafe fn times10(number: u64) -> u64 {
    return (number << 3) + (number << 1);
}

unsafe fn print_number(number: u64) {
    let text: *mut u8 = alloc(8);
    let mut rest: u64 = number;
    let mut power: u64 = 1;
    while times10(power) <= number {
        power = times10(power);
    }
    while true {
        let mut digit: u8 = b'0';
        while rest >= power {
            rest = rest - power;
            digit = digit + 1;
        }
        *text = digit;
        print(text);
        if power == 1 {
            return;
        }
        // power / 10
        let mut smaller: u64 = 1;
        while times10(smaller) < power {
            smaller = times10(smaller);
        }
        power = smaller;
    }
}

unsafe fn exit(code: u64) {
    syscall(LINUX_EXIT, code, 0, 0, 0, 0, 0);
}

static mut TOKEN_START: usize = 0;

unsafe fn fail(message: *mut u8) {
    let mut line: u64 = 1;
    let mut i: usize = 0;
    while i < TOKEN_START {
        if *SOURCE.add(i) == b'\n' {
            line = line + 1;
        }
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

unsafe fn same_text(left: *mut u8, right: *mut u8, size: usize) -> bool {
    let mut i: usize = 0;
    while i < size {
        if *left.add(i) != *right.add(i) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

unsafe fn name_number(text: *mut u8, size: usize) -> u64 {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    while i < size {
        hash = (hash << 5) + hash + *text.add(i) as u64 & TABLE_MASK;
        i = i + 1;
    }
    while *NAME_HASH.add(hash as usize) != 0 {
        let number: u64 = *NAME_HASH.add(hash as usize);
        if *NAME_LENGTH.add(number as usize) == size as u64 {
            if same_text(*NAME_TEXT.add(number as usize), text, size) {
                return number;
            }
        }
        hash = hash + 1 & TABLE_MASK;
    }
    NAMES = NAMES + 1;
    if NAMES >= 0xC000 {
        fail(b"too many names\0".as_ptr() as *mut u8);
    }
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
static mut W_STRUCT: u64 = 0;
static mut W_IMPL: u64 = 0;
static mut W_ENUM: u64 = 0;
static mut W_MATCH: u64 = 0;
static mut W_ANY: u64 = 0;
static mut W_PUB: u64 = 0;
static mut W_OWNER: u64 = 0;
static mut LAST_KEYWORD: u64 = 0;
static mut FIRST_TYPE: u64 = 0;
static mut W_ENTRY: u64 = 0;
static mut W_SYSCALL: u64 = 0;
static mut W_ADD: u64 = 0;
static mut W_AS_PTR: u64 = 0;
static mut W_RAW: u64 = 0;
static mut W_LEN: u64 = 0;
static mut W_SELF: u64 = 0;
static mut W_AS_MUT_PTR: u64 = 0;

unsafe fn init_names() {
    NAME_TEXT = alloc_words(TABLE_SIZE) as *mut *mut u8;
    NAME_LENGTH = alloc_words(TABLE_SIZE);
    NAME_HASH = alloc_words(TABLE_SIZE);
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
    W_STRUCT = word(b"struct\0".as_ptr() as *mut u8);
    W_IMPL = word(b"impl\0".as_ptr() as *mut u8);
    W_ENUM = word(b"enum\0".as_ptr() as *mut u8);
    W_MATCH = word(b"match\0".as_ptr() as *mut u8);
    W_ANY = word(b"_\0".as_ptr() as *mut u8);
    W_PUB = word(b"pub\0".as_ptr() as *mut u8);
    W_OWNER = word(b"Self\0".as_ptr() as *mut u8);
    LAST_KEYWORD = NAMES;
    W_RAW = word(b"raw\0".as_ptr() as *mut u8);
    W_LEN = word(b"len\0".as_ptr() as *mut u8);
    W_SELF = word(b"self\0".as_ptr() as *mut u8);
    W_AS_MUT_PTR = word(b"as_mut_ptr\0".as_ptr() as *mut u8);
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

// Levels of the operators. A higher one is computed first
static mut ANY_LEVEL: u64 = 0;
static mut OR_LEVEL: u64 = 1;
static mut AND_LEVEL: u64 = 2;
static mut COMPARE_LEVEL: u64 = 3;
static mut BIT_OR_LEVEL: u64 = 4;
static mut BIT_XOR_LEVEL: u64 = 5;
static mut BIT_AND_LEVEL: u64 = 6;
static mut SHIFT_LEVEL: u64 = 7;
static mut ADD_LEVEL: u64 = 8;
static mut MULTIPLY_LEVEL: u64 = 9;

static mut END: u64 = 0;
static mut WORD: u64 = 1;
static mut NUMBER: u64 = 2;
static mut CHARACTER: u64 = 3;
static mut STRING: u64 = 4;
static mut SYMBOL: u64 = 5;
static mut KIND: u64 = 0;
static mut VALUE: u64 = 0;
static mut SUFFIX: u64 = 0;

unsafe fn is_digit(character: u8) -> bool {
    return character >= b'0' && character <= b'9';
}

unsafe fn is_word(character: u8) -> bool {
    return is_digit(character)
        || character >= b'a' && character <= b'z'
        || character >= b'A' && character <= b'Z'
        || character == b'_';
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
        if current() == 0 {
            fail(b"comment without end\0".as_ptr() as *mut u8);
        }
        let starts_comment: bool = current() == b'/' && after() == b'*';
        if starts_comment {
            depth = depth + 1;
            POSITION = POSITION + 2;
        } else if current() == b'*' && after() == b'/' {
            depth = depth - 1;
            POSITION = POSITION + 2;
            if depth == 0 {
                return;
            }
        } else {
            POSITION = POSITION + 1;
        }
    }
}

unsafe fn skip_spaces() {
    while true {
        let character: u8 = current();
        let is_space: bool =
            character == b' ' || character == b'\n' || character == b'\t' || character == b'\r';
        if is_space {
            POSITION = POSITION + 1;
        } else if character == b'/' && after() == b'/' {
            while current() != b'\n' && current() != 0 {
                POSITION = POSITION + 1;
            }
        } else if character == b'/' && after() == b'*' {
            skip_comment();
        } else {
            return;
        }
    }
}

unsafe fn hex_value(character: u8) -> u64 {
    if is_digit(character) {
        return (character - b'0') as u64;
    }
    let is_small_letter: bool = character >= b'a' && character <= b'f';
    if is_small_letter {
        return (character - b'a') as u64 + 10;
    }
    let is_large_letter: bool = character >= b'A' && character <= b'F';
    if is_large_letter {
        return (character - b'A') as u64 + 10;
    }
    fail(b"wrong digit\0".as_ptr() as *mut u8);
    return 0;
}

// The type after a number, like u8 in 1u8
unsafe fn read_suffix() {
    let start: usize = POSITION;
    while is_word(current()) {
        POSITION = POSITION + 1;
    }
    let word: u64 = name_number(SOURCE.add(start), POSITION - start);
    let is_other_word: bool = word < FIRST_TYPE || word >= FIRST_TYPE + 10;
    if is_other_word {
        fail(b"wrong digit\0".as_ptr() as *mut u8);
    }
    SUFFIX = word - FIRST_TYPE + 1;
}

unsafe fn add_digit(hex: bool) {
    let digit: u64 = hex_value(current());
    let old: u64 = VALUE;
    if hex {
        VALUE = (VALUE << 4) + digit;
    } else {
        if digit > 9 {
            fail(b"wrong digit\0".as_ptr() as *mut u8);
        }
        VALUE = times10(VALUE) + digit;
    }
    let is_too_large: bool = old >> 61 != 0 || hex && old >> 60 != 0 || VALUE < old << 3;
    if is_too_large {
        fail(b"number too big\0".as_ptr() as *mut u8);
    }
}

unsafe fn read_number() {
    KIND = NUMBER;
    VALUE = 0;
    SUFFIX = 0;
    let hex: bool = current() == b'0' && after() == b'x';
    if hex {
        POSITION = POSITION + 2;
    }
    while is_word(current()) {
        let has_type: bool = current() == b'u' || current() == b'i';
        if has_type {
            read_suffix();
            return;
        }
        if current() != b'_' {
            add_digit(hex);
        }
        POSITION = POSITION + 1;
    }
}

// Read a character of a string or of b'c'
unsafe fn read_character() -> u8 {
    let character: u8 = current();
    if character == 0 {
        fail(b"text without end\0".as_ptr() as *mut u8);
    }
    POSITION = POSITION + 1;
    if character != b'\\' {
        return character;
    }
    let escaped: u8 = current();
    POSITION = POSITION + 1;
    if escaped == b'n' {
        return b'\n';
    }
    if escaped == b't' {
        return b'\t';
    }
    if escaped == b'r' {
        return b'\r';
    }
    if escaped == b'0' {
        return 0;
    }
    let is_same_character: bool = escaped == b'\\' || escaped == b'\'' || escaped == b'"';
    if is_same_character {
        return escaped;
    }
    fail(b"unknown character after \\\0".as_ptr() as *mut u8);
    return 0;
}

unsafe fn two(first: u8, second: u8) -> u64 {
    return first as u64 | (second as u64) << 8;
}

// The same symbol with a third character: =
unsafe fn with_equal(symbol: u64) -> u64 {
    return symbol | (b'=' as u64) << 16;
}

// If two characters make one symbol, like => or +=
unsafe fn is_pair(first: u8, second: u8) -> bool {
    let is_arrow_of_match: bool = first == b'=' && second == b'>';
    if is_arrow_of_match {
        return true;
    }
    if second == b'=' {
        return first == b'='
            || first == b'!'
            || first == b'<'
            || first == b'>'
            || first == b'+'
            || first == b'-'
            || first == b'*'
            || first == b'/'
            || first == b'%'
            || first == b'&'
            || first == b'|'
            || first == b'^';
    }
    let is_arrow_of_result: bool = first == b'-' && second == b'>';
    if is_arrow_of_result {
        return true;
    }
    let is_double: bool = (first == b':' || first == b'.') && second == first;
    if is_double {
        return true;
    }
    return first == second && (first == b'&' || first == b'|' || first == b'<' || first == b'>');
}

// b'c'
unsafe fn read_character_token() {
    POSITION = POSITION + 2;
    KIND = CHARACTER;
    VALUE = read_character() as u64;
    if current() != b'\'' {
        fail(b"' expected\0".as_ptr() as *mut u8);
    }
    POSITION = POSITION + 1;
}

// b"text"
unsafe fn read_string() {
    POSITION = POSITION + 2;
    KIND = STRING;
    VALUE = 0;
    while current() != b'"' {
        read_character();
    }
    POSITION = POSITION + 1;
}

unsafe fn read_word() {
    KIND = WORD;
    while is_word(current()) {
        POSITION = POSITION + 1;
    }
    VALUE = name_number(SOURCE.add(TOKEN_START), POSITION - TOKEN_START);
}

// One, two or three characters
unsafe fn read_symbol() {
    let character: u8 = current();
    KIND = SYMBOL;
    VALUE = character as u64;
    POSITION = POSITION + 1;
    if !is_pair(character, current()) {
        return;
    }
    VALUE = two(character, current());
    POSITION = POSITION + 1;
    let can_have_equal: bool =
        VALUE == two(b'<', b'<') || VALUE == two(b'>', b'>') || VALUE == two(b'.', b'.');
    let has_equal_after: bool = can_have_equal && current() == b'=';
    if has_equal_after {
        VALUE = with_equal(VALUE);
        POSITION = POSITION + 1;
    }
}

// Read the next token of the source: KIND, VALUE and SUFFIX describe it. A symbol of two
// or three characters has the first one in the low byte of VALUE
unsafe fn next() {
    skip_spaces();
    TOKEN_START = POSITION;
    let character: u8 = current();
    if character == 0 {
        KIND = END;
        VALUE = 0;
    } else if character == b'b' && after() == b'\'' {
        read_character_token();
    } else if character == b'b' && after() == b'"' {
        read_string();
    } else if is_digit(character) {
        read_number();
    } else if is_word(character) {
        read_word();
    } else {
        read_symbol();
    }
}

// Go back to a token that starts at this position
unsafe fn rewind(position: usize) {
    POSITION = position;
    next();
}

unsafe fn is_symbol(character: u8) -> bool {
    return KIND == SYMBOL && VALUE == character as u64;
}

unsafe fn is_symbol_of_two(first: u8, second: u8) -> bool {
    return KIND == SYMBOL && VALUE == two(first, second);
}

unsafe fn is_opening() -> bool {
    return is_symbol(b'(') || is_symbol(b'[') || is_symbol(b'{');
}

unsafe fn is_closing() -> bool {
    return is_symbol(b')') || is_symbol(b']') || is_symbol(b'}');
}

unsafe fn is_keyword(word: u64) -> bool {
    return KIND == WORD && VALUE == word;
}

unsafe fn accept(character: u8) -> bool {
    if !is_symbol(character) {
        return false;
    }
    next();
    return true;
}

unsafe fn accept_word(word: u64) -> bool {
    if !is_keyword(word) {
        return false;
    }
    next();
    return true;
}

// The first & of &x or of &&x
unsafe fn accept_and() -> bool {
    let is_double_and: bool = is_symbol_of_two(b'&', b'&');
    if is_double_and {
        rewind(TOKEN_START + 1);
        return true;
    }
    return accept(b'&');
}

unsafe fn expect(character: u8) {
    if accept(character) {
        return;
    }
    let text: *mut u8 = alloc(16);
    let mut i: usize = 0;
    *text = character;
    while i < 9 {
        *text.add(i + 1) = *(b" expected".as_ptr() as *mut u8).add(i);
        i = i + 1;
    }
    fail(text);
}

// Read a name that is not a keyword
unsafe fn new_name() -> u64 {
    let is_not_name: bool = KIND != WORD || VALUE <= LAST_KEYWORD;
    if is_not_name {
        fail(b"name expected\0".as_ptr() as *mut u8);
    }
    let name: u64 = VALUE;
    next();
    return name;
}

// Types. INTEGER is a number that does not have its type yet. The order is the
// one of init_names

static mut INTEGER: u64 = 0;
// Type of the current impl, 0 outside
static mut OWNER: u64 = 0;
static mut U8: u64 = 1;
static mut U64: u64 = 4;
static mut USIZE: u64 = 5;
static mut I8: u64 = 6;
static mut I32: u64 = 8;
static mut I64: u64 = 9;
static mut ISIZE: u64 = 10;
static mut BOOL: u64 = 11;
static mut UNIT: u64 = 12;
// Of return, break and continue: the code after them is never used
static mut NEVER: u64 = 13;
static mut TYPES: u64 = 14;
// For a pointer, the type that it points to + 1. 0 for the other types
static mut TYPE_TARGET: *mut u64 = 0 as *mut u64;
// For an array, the type of its items + 1, and their count
static mut TYPE_ITEM: *mut u64 = 0 as *mut u64;
static mut TYPE_COUNT: *mut u64 = 0 as *mut u64;
// For a struct, its first field, from 1, and TYPE_COUNT is their count
static mut TYPE_FIELDS: *mut u64 = 0 as *mut u64;
static mut TYPE_SIZE: *mut u64 = 0 as *mut u64;
static mut TYPE_ALIGN: *mut u64 = 0 as *mut u64;
// For an enum, its first variant, from 1, and TYPE_COUNT is their count. A value
// is the number of the variant, and 1 in TYPE_DATA says that fields can follow
static mut TYPE_VARIANTS: *mut u64 = 0 as *mut u64;
static mut TYPE_DATA: *mut u64 = 0 as *mut u64;
static mut VARIANTS: u64 = 1;
static mut VARIANT_NAME: *mut u64 = 0 as *mut u64;
static mut VARIANT_VALUE: *mut u64 = 0 as *mut u64;
// The fields of a variant are a struct, that starts after the number. 0 if none
static mut VARIANT_TYPE: *mut u64 = 0 as *mut u64;
// 1 if the struct is a variant
static mut TYPE_INSIDE: *mut u64 = 0 as *mut u64;
// The name of a field without a name is 0
static mut FIELDS: u64 = 1;
static mut FIELD_NAME: *mut u64 = 0 as *mut u64;
static mut FIELD_TYPE: *mut u64 = 0 as *mut u64;
static mut FIELD_PLACE: *mut u64 = 0 as *mut u64;

unsafe fn new_type() -> u64 {
    if TYPES >= TYPES_MAX as u64 {
        fail(b"too many types\0".as_ptr() as *mut u8);
    }
    TYPES = TYPES + 1;
    return TYPES - 1;
}

// Kinds of pointers
static mut RAW_MUT: u64 = 0;
static mut RAW_CONST: u64 = 1;
static mut REF_MUT: u64 = 2;
static mut REF: u64 = 3;
// The place given by a range, before &
static mut NO_KIND: u64 = 4;
static mut TYPE_POINTER: *mut u64 = 0 as *mut u64;
// For a slice, the type of its items + 1. The value is an address and a count
static mut TYPE_SLICE: *mut u64 = 0 as *mut u64;

unsafe fn pointer_type(kind: u64, t: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES {
        let is_same_pointer: bool =
            *TYPE_TARGET.add(i as usize) == t + 1 && *TYPE_POINTER.add(i as usize) == kind;
        if is_same_pointer {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    *TYPE_TARGET.add(i as usize) = t + 1;
    *TYPE_POINTER.add(i as usize) = kind;
    return i;
}

unsafe fn pointer_to(t: u64) -> u64 {
    return pointer_type(RAW_MUT, t);
}

unsafe fn slice_type(kind: u64, item: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES {
        let is_same_slice: bool =
            *TYPE_SLICE.add(i as usize) == item + 1 && *TYPE_POINTER.add(i as usize) == kind;
        if is_same_slice {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    *TYPE_SLICE.add(i as usize) = item + 1;
    *TYPE_POINTER.add(i as usize) = kind;
    return i;
}

unsafe fn is_slice(t: u64) -> bool {
    return *TYPE_SLICE.add(t as usize) != 0;
}

unsafe fn is_reference(t: u64) -> bool {
    return is_pointer(t) && *TYPE_POINTER.add(t as usize) >= REF_MUT;
}

unsafe fn array_of(item: u64, count: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES {
        let is_same_array: bool =
            *TYPE_ITEM.add(i as usize) == item + 1 && *TYPE_COUNT.add(i as usize) == count;
        if is_same_array {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    *TYPE_ITEM.add(i as usize) = item + 1;
    *TYPE_COUNT.add(i as usize) = count;
    return i;
}

unsafe fn is_array(t: u64) -> bool {
    return *TYPE_ITEM.add(t as usize) != 0;
}

unsafe fn is_struct(t: u64) -> bool {
    return *TYPE_FIELDS.add(t as usize) != 0;
}

unsafe fn is_enum(t: u64) -> bool {
    return *TYPE_VARIANTS.add(t as usize) != 0;
}

unsafe fn is_large(t: u64) -> bool {
    if *TYPE_DATA.add(t as usize) == 1 {
        return true;
    }
    return is_array(t) || is_struct(t) || is_slice(t);
}

// The items of an array and the target of a pointer can be without a type until
// the last time
unsafe fn is_known(t: u64) -> bool {
    let is_list: bool = is_array(t) || is_slice(t);
    if is_list {
        return is_known(item_type(t));
    }
    if is_pointer(t) {
        return is_known(target(t));
    }
    return t != INTEGER;
}

unsafe fn item_type(t: u64) -> u64 {
    if is_slice(t) {
        return *TYPE_SLICE.add(t as usize) - 1;
    }
    if !is_array(t) {
        fail(b"array expected\0".as_ptr() as *mut u8);
    }
    return *TYPE_ITEM.add(t as usize) - 1;
}

unsafe fn is_pointer(t: u64) -> bool {
    return *TYPE_TARGET.add(t as usize) != 0;
}

unsafe fn target(t: u64) -> u64 {
    if !is_pointer(t) {
        fail(b"pointer expected\0".as_ptr() as *mut u8);
    }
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
    if t == BOOL {
        return 0;
    }
    let is_unsigned_type: bool = t >= U8 && t < U8 + 3;
    if is_unsigned_type {
        return t - U8;
    }
    let is_signed_type: bool = t >= I8 && t < I8 + 3;
    if is_signed_type {
        return t - I8;
    }
    return 3;
}

unsafe fn bits(t: u64) -> u64 {
    return 8 << size_shift(t);
}

// Make sure that a number is not too big for its type
unsafe fn check_number(v: u64, t: u64) {
    let mut max: u64 = !0 >> 64 - bits(t);
    if is_signed(t) {
        max = max >> 1;
    }
    let does_not_fit: bool = t != INTEGER && v > max;
    if does_not_fit {
        fail(b"number too big\0".as_ptr() as *mut u8);
    }
}

// Make sure that both types are the same, and return it
unsafe fn same_type(first: u64, second: u64) -> u64 {
    let is_accepted: bool = first == second || second == NEVER;
    if is_accepted {
        return first;
    }
    if first == NEVER {
        return second;
    }
    let becomes_second: bool = first == INTEGER && is_integer(second);
    if becomes_second {
        return second;
    }
    let becomes_first: bool = second == INTEGER && is_integer(first);
    if becomes_first {
        return first;
    }
    let are_same_pointers: bool = is_pointer(first)
        && is_pointer(second)
        && *TYPE_POINTER.add(first as usize) == *TYPE_POINTER.add(second as usize);
    if are_same_pointers {
        let kind: u64 = *TYPE_POINTER.add(first as usize);
        let inside: u64 = same_type(target(first), target(second));
        return pointer_type(kind, inside);
    }
    let are_same_arrays: bool = is_array(first)
        && is_array(second)
        && *TYPE_COUNT.add(first as usize) == *TYPE_COUNT.add(second as usize);
    if are_same_arrays {
        let item: u64 = same_type(item_type(first), item_type(second));
        return array_of(item, *TYPE_COUNT.add(first as usize));
    }
    fail(b"wrong type\0".as_ptr() as *mut u8);
    return 0;
}

// Symbols: functions, statics and constants first, then the variables of the function

static mut LOCAL: u64 = 1;
static mut FUNCTION: u64 = 2;
static mut STATIC: u64 = 3;
static mut CONSTANT: u64 = 4;
static mut STRUCT: u64 = 5;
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
// For a function of an impl, its type, and 1 if it starts with self
static mut SYMBOL_OWNER: *mut u64 = 0 as *mut u64;
static mut SYMBOL_SELF: *mut u64 = 0 as *mut u64;
static mut PARAMETERS: u64 = 0;
static mut PARAMETER_TYPE: *mut u64 = 0 as *mut u64;
// Size of the frame of a function, found the last time
static mut SYMBOL_FRAME: *mut u64 = 0 as *mut u64;
// Function, static, constant or struct of each name, 0 if there is none
static mut GLOBAL_OF_NAME: *mut u64 = 0 as *mut u64;
// Bytes of the statics. The zeros at the end are not in the file
static mut STATICS: u64 = 0;
static mut STATICS_USED: u64 = 0;
static mut STATICS_MAX: u64 = 0x1800000;
static mut STATIC_BYTES: *mut u8 = 0 as *mut u8;
// Type of each let without a type. INTEGER while it is not known: when the
// variable is used as another type, CHANGED asks to compile again with it
// The number of a let comes from its place in the source
static mut LET_PLACE: *mut u64 = 0 as *mut u64;
static mut LETS: u64 = 0;
static mut LET_TYPE: *mut u64 = 0 as *mut u64;
static mut CHANGED: u64 = 0;

unsafe fn init_tables() {
    TYPE_TARGET = alloc_words(TYPES_MAX);
    SYMBOL_NAME = alloc_words(TABLE_SIZE);
    SYMBOL_KIND = alloc_words(TABLE_SIZE);
    SYMBOL_TYPE = alloc_words(TABLE_SIZE);
    SYMBOL_VALUE = alloc_words(TABLE_SIZE);
    SYMBOL_PARAMETERS = alloc_words(TABLE_SIZE);
    SYMBOL_COUNT = alloc_words(TABLE_SIZE);
    PARAMETER_TYPE = alloc_words(TABLE_SIZE);
    GLOBAL_OF_NAME = alloc_words(TABLE_SIZE);
    STATIC_BYTES = alloc(STATICS_MAX as usize);
    SYMBOL_FRAME = alloc_words(TABLE_SIZE);
    TYPE_ITEM = alloc_words(TYPES_MAX);
    TYPE_POINTER = alloc_words(TYPES_MAX);
    TYPE_SLICE = alloc_words(TYPES_MAX);
    SYMBOL_OWNER = alloc_words(TABLE_SIZE);
    SYMBOL_SELF = alloc_words(TABLE_SIZE);
    TYPE_COUNT = alloc_words(TYPES_MAX);
    TYPE_FIELDS = alloc_words(TYPES_MAX);
    TYPE_SIZE = alloc_words(TYPES_MAX);
    TYPE_VARIANTS = alloc_words(TYPES_MAX);
    TYPE_DATA = alloc_words(TYPES_MAX);
    TYPE_INSIDE = alloc_words(TYPES_MAX);
    VARIANT_NAME = alloc_words(TABLE_SIZE);
    VARIANT_VALUE = alloc_words(TABLE_SIZE);
    VARIANT_TYPE = alloc_words(TABLE_SIZE);
    TYPE_ALIGN = alloc_words(TYPES_MAX);
    FIELD_NAME = alloc_words(TABLE_SIZE);
    FIELD_TYPE = alloc_words(TABLE_SIZE);
    FIELD_PLACE = alloc_words(TABLE_SIZE);
    LET_TYPE = alloc_words(TABLE_SIZE);
    LET_PLACE = alloc_words(TABLE_SIZE);
}

unsafe fn add_symbol(name: u64, kind: u64, t: u64, value: u64) -> usize {
    if SYMBOLS >= TABLE_MAX as usize {
        fail(b"too many symbols\0".as_ptr() as *mut u8);
    }
    *SYMBOL_NAME.add(SYMBOLS) = name;
    *SYMBOL_KIND.add(SYMBOLS) = kind;
    *SYMBOL_TYPE.add(SYMBOLS) = t;
    *SYMBOL_VALUE.add(SYMBOLS) = value;
    *SYMBOL_OWNER.add(SYMBOLS) = 0;
    SYMBOLS = SYMBOLS + 1;
    return SYMBOLS - 1;
}

unsafe fn add_global(name: u64, kind: u64, t: u64, value: u64) -> usize {
    if *GLOBAL_OF_NAME.add(name as usize) != 0 {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    let symbol: usize = add_symbol(name, kind, t, value);
    *GLOBAL_OF_NAME.add(name as usize) = symbol as u64;
    GLOBALS = SYMBOLS;
    return symbol;
}

// A function of an impl, 0 if there is none
unsafe fn find_method(owner: u64, name: u64) -> usize {
    let mut i: usize = GLOBALS;
    while i > 1 {
        i = i - 1;
        let is_method_of_owner: bool = *SYMBOL_NAME.add(i) == name && *SYMBOL_OWNER.add(i) == owner;
        if is_method_of_owner {
            return i;
        }
    }
    return 0;
}

unsafe fn add_method_symbol(name: u64, t: u64) -> usize {
    if find_method(OWNER, name) != 0 {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    let symbol: usize = add_symbol(name, FUNCTION, t, 0);
    *SYMBOL_OWNER.add(symbol) = OWNER;
    GLOBALS = SYMBOLS;
    return symbol;
}

unsafe fn add_parameter(t: u64) {
    if PARAMETERS >= TABLE_MAX {
        fail(b"too many parameters\0".as_ptr() as *mut u8);
    }
    *PARAMETER_TYPE.add(PARAMETERS as usize) = t;
    PARAMETERS = PARAMETERS + 1;
}

unsafe fn find(name: u64) -> usize {
    let mut i: usize = SYMBOLS;
    while i > GLOBALS {
        i = i - 1;
        if *SYMBOL_NAME.add(i) == name {
            return i;
        }
    }
    let symbol: u64 = *GLOBAL_OF_NAME.add(name as usize);
    if symbol == 0 {
        fail(b"unknown name\0".as_ptr() as *mut u8);
    }
    return symbol as usize;
}

unsafe fn set_let_type(number: u64, t: u64) {
    *LET_TYPE.add(number as usize) = t;
    CHANGED = 1;
}

// Sizes, and types in the source

// rust0 has no operator for it
unsafe fn multiply(left: u64, right: u64) -> u64 {
    let mut result: u64 = 0;
    let mut i: u64 = 0;
    while i < 32 {
        if right >> i & 1 == 1 {
            result = result + (left << i);
        }
        i = i + 1;
    }
    return result;
}

static mut TYPE_SIZE_MAX: u64 = 0x1000000;
static mut TYPE_DEPTH: u64 = 0;

unsafe fn set_measure(t: u64, size: u64, align: u64) {
    *TYPE_SIZE.add(t as usize) = size;
    *TYPE_ALIGN.add(t as usize) = align;
}

unsafe fn measure_array(t: u64) {
    let item: u64 = item_type(t);
    let item_size: u64 = size_of(item);
    let count: u64 = *TYPE_COUNT.add(t as usize);
    // The first two conditions make sure that the multiplication does not overflow
    let is_too_large: bool = item_size > TYPE_SIZE_MAX
        || count > TYPE_SIZE_MAX
        || multiply(item_size, count) > TYPE_SIZE_MAX;
    if is_too_large {
        fail(b"type too big\0".as_ptr() as *mut u8);
    }
    set_measure(t, multiply(item_size, count), align_of(item));
}

// An enum with data has the size of its largest variant
unsafe fn measure_enum(t: u64) {
    let mut size: u64 = 0;
    let mut i: u64 = *TYPE_VARIANTS.add(t as usize);
    let end: u64 = i + *TYPE_COUNT.add(t as usize);
    while i < end {
        let inside: u64 = *VARIANT_TYPE.add(i as usize);
        let is_inside_larger: bool = inside != 0 && size_of(inside) > size;
        if is_inside_larger {
            size = size_of(inside);
        }
        i = i + 1;
    }
    set_measure(t, size, 8);
}

// The next place that is a multiple of align, a power of 2
unsafe fn round_up(place: u64, align: u64) -> u64 {
    return (place + align - 1) & 0 - align;
}

// Each field is at the first place that its alignment allows
unsafe fn measure_struct(t: u64) {
    let mut size: u64 = 0;
    let mut align: u64 = 1;
    let is_variant: bool = *TYPE_INSIDE.add(t as usize) == 1;
    if is_variant {
        // The number of the variant is before its fields
        size = 8;
        align = 8;
    }
    let mut i: u64 = *TYPE_FIELDS.add(t as usize);
    let end: u64 = i + *TYPE_COUNT.add(t as usize);
    while i < end {
        let field: u64 = *FIELD_TYPE.add(i as usize);
        let field_align: u64 = align_of(field);
        if field_align > align {
            align = field_align;
        }
        let place: u64 = round_up(size, field_align);
        *FIELD_PLACE.add(i as usize) = place;
        size = place + size_of(field);
        i = i + 1;
    }
    size = round_up(size, align);
    if size > TYPE_SIZE_MAX {
        fail(b"type too big\0".as_ptr() as *mut u8);
    }
    set_measure(t, size, align);
}

// Compute the size and the alignment of a type that is not a number or an address
unsafe fn measure(t: u64) {
    let is_already_measured: bool = *TYPE_ALIGN.add(t as usize) != 0;
    if is_already_measured {
        return;
    }
    TYPE_DEPTH = TYPE_DEPTH + 1;
    if TYPE_DEPTH > 100 {
        fail(b"type that contains itself\0".as_ptr() as *mut u8);
    }
    if is_array(t) {
        measure_array(t);
    } else if is_slice(t) {
        // An address and a count
        set_measure(t, 16, 8);
    } else if is_enum(t) {
        measure_enum(t);
    } else {
        measure_struct(t);
    }
    TYPE_DEPTH = TYPE_DEPTH - 1;
}

unsafe fn size_of(t: u64) -> u64 {
    if !is_large(t) {
        return 1 << size_shift(t);
    }
    measure(t);
    return *TYPE_SIZE.add(t as usize);
}

unsafe fn align_of(t: u64) -> u64 {
    if !is_large(t) {
        return 1 << size_shift(t);
    }
    measure(t);
    return *TYPE_ALIGN.add(t as usize);
}

// The length of an array is a number, or a constant that is only a number
unsafe fn array_length() -> u64 {
    if KIND == WORD {
        let symbol: usize = find(new_name());
        let end: usize = TOKEN_START;
        if *SYMBOL_KIND.add(symbol) != CONSTANT {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        rewind(*SYMBOL_VALUE.add(symbol) as usize);
        let v: u64 = array_length();
        if !is_symbol(b';') {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        rewind(end);
        return v;
    }
    if KIND != NUMBER {
        fail(b"number expected\0".as_ptr() as *mut u8);
    }
    let v: u64 = VALUE;
    next();
    return v;
}

// The part of an array type after the type of the items
unsafe fn array_end(item: u64) -> u64 {
    expect(b';');
    let count: u64 = array_length();
    expect(b']');
    return array_of(item, count);
}

// Lifetimes change nothing here
unsafe fn accept_lifetime() {
    if accept(b'\'') {
        next();
    }
}

unsafe fn accept_lifetimes() {
    if !accept(b'<') {
        return;
    }
    while is_symbol(b'\'') {
        accept_lifetime();
        if !accept(b',') {
            break;
        }
    }
    expect(b'>');
}

// After *: const T or mut T
unsafe fn raw_pointer_type() -> u64 {
    if accept_word(W_CONST) {
        return pointer_type(RAW_CONST, read_type());
    }
    if !accept_word(W_MUT) {
        fail(b"mut expected\0".as_ptr() as *mut u8);
    }
    return pointer_to(read_type());
}

// After &: T, mut T, [T] or [T; 3]
unsafe fn reference_type() -> u64 {
    accept_lifetime();
    let mut kind: u64 = REF;
    if accept_word(W_MUT) {
        kind = REF_MUT;
    }
    if !accept(b'[') {
        return pointer_type(kind, read_type());
    }
    let item: u64 = read_type();
    if accept(b']') {
        return slice_type(kind, item);
    }
    return pointer_type(kind, array_end(item));
}

// u8, *mut T, &T, &[T], [T; 3], Self or the name of a struct or of an enum
unsafe fn read_type() -> u64 {
    if accept(b'[') {
        return array_end(read_type());
    }
    let is_own_name: bool = KIND == WORD && VALUE > LAST_KEYWORD;
    if is_own_name {
        let symbol: u64 = *GLOBAL_OF_NAME.add(VALUE as usize);
        let is_known_struct: bool = symbol != 0 && *SYMBOL_KIND.add(symbol as usize) == STRUCT;
        if is_known_struct {
            next();
            accept_lifetimes();
            return *SYMBOL_TYPE.add(symbol as usize);
        }
    }
    if accept(b'*') {
        return raw_pointer_type();
    }
    if accept_and() {
        return reference_type();
    }
    let is_owner_name: bool = is_keyword(W_OWNER) && OWNER != 0;
    if is_owner_name {
        next();
        return OWNER;
    }
    let is_not_type: bool = KIND != WORD || VALUE < FIRST_TYPE || VALUE > FIRST_TYPE + 10;
    if is_not_type {
        fail(b"type expected\0".as_ptr() as *mut u8);
    }
    let t: u64 = VALUE - FIRST_TYPE + 1;
    next();
    return t;
}

// Output. The statics follow the code in the file, but they are loaded one page further, to
// be in other pages than the code
static mut CODE_ADDRESS: u64 = 0x10000;
static mut PAGE_SIZE: u64 = 0x1000;
// The ELF header has 64 bytes, then there are two program headers of 56 bytes
static mut HEADERS_SIZE: u64 = 176;

static mut CODE: *mut u8 = 0 as *mut u8;
static mut SIZE: usize = 0;
static mut CODE_MAX: usize = 0x2000000;
static mut STATICS_START: usize = 0;
static mut LABELS: usize = 0;
// Places found the last time, and places found now. A part can be compiled again
// at another place, so the places are only used the next time
static mut LABEL_PLACE: *mut u64 = 0 as *mut u64;
static mut LABEL_NEXT: *mut u64 = 0 as *mut u64;

unsafe fn emit_byte(byte: u8) {
    if SIZE >= CODE_MAX {
        fail(b"program too big\0".as_ptr() as *mut u8);
    }
    *CODE.add(SIZE) = byte;
    SIZE = SIZE + 1;
}

unsafe fn emit2(word: u64) {
    emit_byte(word as u8);
    emit_byte((word >> 8) as u8);
}

unsafe fn emit4(word: u64) {
    emit2(word);
    emit2(word >> 16);
}

unsafe fn emit8(word: u64) {
    emit4(word);
    emit4(word >> 32);
}

unsafe fn fits12(v: i64) -> bool {
    return v >= 0 - 2048 && v < 2048;
}

// A number is cut in two: the low 12 bits, signed, for the second instruction
// and the rest for the first one
unsafe fn low(word: u64) -> u64 {
    return (word & 0xFFF) << 20;
}

unsafe fn rest(word: u64) -> u64 {
    return (word + 0x800) >> 12 << 12;
}

// Put a number in a0
unsafe fn emit_number(v: u64) {
    let signed: i64 = v as i64;
    let fits_in_6_bits: bool = signed >= 0 - 32 && signed < 32;
    if fits_in_6_bits {
        emit2(0x4501 | (v & 31) << 2 | (v >> 5 & 1) << 12); // c.li a0,n
    } else if fits12(signed) {
        emit4(low(v) | 0x513); // addi a0,x0,n
    } else if signed >= 0 - 0x7FFFFFFF && signed < 0x7FFFF800 {
        emit4(rest(v) | 0x537); // lui a0
        emit4(low(v) | 0x5051B); // addiw a0,a0
    } else {
        emit_number(((signed + 0x800) >> 12) as u64);
        emit4(0xC51513); // slli a0,a0,12
        emit4(low(v) | 0x50513); // addi a0,a0
    }
}

// Count of the values saved on the stack
static mut DEPTH: u64 = 0;

unsafe fn emit_push() {
    DEPTH = DEPTH + 1;
    emit2(0x1161); // c.addi sp,-8
    emit2(0xE02A); // c.sdsp a0,0(sp)
}

// Take the last saved value, in the argument register n
unsafe fn emit_pop(register: u64) {
    DEPTH = DEPTH - 1;
    emit2(0x6502 + (register << 7)); // c.ldsp a[register],0(sp)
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

// The addresses are only right when the code is made for the last time
static mut IS_LAST_TIME: u64 = 0;

// A jump inside a function. It cannot go further than 1 MiB
unsafe fn emit_jump(register: u64, to: u64) {
    let distance: u64 = to - SIZE as u64;
    let is_too_far: bool = IS_LAST_TIME == 1 && distance + 0x100000 >= 0x200000;
    if is_too_far {
        fail(b"this function is too long\0".as_ptr() as *mut u8);
    }
    let w: u64 = (distance >> 20 & 1) << 31
        | (distance >> 1 & 0x3FF) << 21
        | (distance >> 11 & 1) << 20
        | (distance >> 12 & 0xFF) << 12;
    emit4(w | register << 7 | 0x6F); // jal
}

// A function can be anywhere in the file
unsafe fn emit_call(to: u64) {
    let distance: u64 = to - SIZE as u64;
    emit4(rest(distance) | 0x97); // auipc ra
    emit4(low(distance) | 0x80E7); // jalr ra,ra
}

// Put an address of the file in a0
unsafe fn emit_address(to: u64) {
    let distance: u64 = to - SIZE as u64;
    emit4(rest(distance) | 0x517); // auipc a0
    emit4(low(distance) | 0x50513); // addi a0,a0
}

unsafe fn new_label() -> usize {
    LABELS = LABELS + 1;
    if LABELS >= LABELS_MAX {
        fail(b"too many labels\0".as_ptr() as *mut u8);
    }
    return LABELS;
}

unsafe fn set_label(label: usize) {
    *LABEL_NEXT.add(label) = SIZE as u64;
}

unsafe fn emit_goto(label: usize) {
    emit_jump(0, *LABEL_PLACE.add(label));
}

unsafe fn emit_goto_if_false(label: usize) {
    emit2(0xE119); // c.bnez a0,6
    emit_goto(label);
}

unsafe fn emit_goto_if_true(label: usize) {
    emit2(0xC119); // c.beqz a0,6
    emit_goto(label);
}

// Expressions. want is the type that a number must have, INTEGER if it is not
// known. After unary(), PLACE says where the value is

// In a0
static mut IN_REGISTER: u64 = 0;
// In memory, and a0 is its address
static mut AT_ADDRESS: u64 = 1;
// In the frame, at PLACE_VALUE
static mut IN_FRAME: u64 = 2;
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
    let needs_unsigned_load: bool = code < 3 && !is_signed(t);
    if needs_unsigned_load {
        code = code + 4;
    }
    return code << 12;
}

unsafe fn load(t: u64) {
    if is_large(t) {
        if PLACE == IN_FRAME {
            load_address();
        }
        PLACE = IN_REGISTER;
        return;
    }
    if PLACE == AT_ADDRESS {
        emit4(0x50503 + load_code(t)); // lb a0,0(a0)
    }
    if PLACE == IN_FRAME {
        emit_frame(0x40503 + load_code(t), 0x28503 + load_code(t), PLACE_VALUE);
    }
    PLACE = IN_REGISTER;
}

unsafe fn load_address() {
    if PLACE == IN_REGISTER {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    if PLACE == IN_FRAME {
        emit_frame(0x40513, 0x28513, PLACE_VALUE); // addi a0
    }
    PLACE = AT_ADDRESS;
}

// Copy bytes from a1 to a0. unit is the shift of the size of each step
unsafe fn emit_copy(size: u64, unit: u64) {
    if size == 0 {
        return;
    }
    emit2(0x872A); // c.mv a4,a0
    emit_number(size);
    emit4(0xE50633); // add a2,a0,a4
    emit4(0x58683 + (unit << 12)); // lb a3,0(a1)
    emit4(0xD70023 + (unit << 12)); // sb a3,0(a4)
    emit4(1 << unit << 20 | 0x58593); // addi a1,a1
    emit4(1 << unit << 20 | 0x70713); // addi a4,a4
    emit4(0xFEC768E3); // bltu a4,a2,-16
}

unsafe fn align_shift(t: u64) -> u64 {
    let mut shift: u64 = 0;
    while 1 << shift < align_of(t) {
        shift = shift + 1;
    }
    return shift;
}

// Write the value in a1, or at a1, to the address in a0
unsafe fn emit_store(t: u64) {
    if is_large(t) {
        emit_copy(size_of(t), align_shift(t));
    } else {
        emit4(0xB50023 + (size_shift(t) << 12)); // sb a1,0(a0)
    }
}

unsafe fn emit_frame_address(place: u64) {
    emit_frame(0x40513, 0x28513, place); // addi a0
}

unsafe fn emit_store_frame(t: u64, place: u64) {
    emit2(0x85AA); // c.mv a1,a0
    emit_frame_address(place);
    emit_store(t);
}

// Keep some bytes in the frame, until the end of the statement or of the block
static mut FRAME: u64 = 0;
static mut FRAME_SIZE: u64 = 0;

unsafe fn reserve(size: u64) -> u64 {
    FRAME = FRAME - ((size + 7) >> 3 << 3);
    if 0 - FRAME > FRAME_SIZE {
        FRAME_SIZE = 0 - FRAME;
    }
    if FRAME_SIZE > 0x40000000 {
        fail(b"frame too big\0".as_ptr() as *mut u8);
    }
    return FRAME;
}

// A struct or an array in a0 is an address, and the value there can change
unsafe fn emit_keep(t: u64) {
    if !is_large(t) {
        return;
    }
    let place: u64 = reserve(size_of(t));
    emit_store_frame(t, place);
    emit_frame_address(place);
}

// Store a slice in the frame: the address is in a1 and the count in a2. Then a0
// is the address of the slice
unsafe fn emit_slice() {
    emit_frame_address(reserve(16));
    emit2(0xE10C); // c.sd a1,0(a0)
    emit2(0xE510); // c.sd a2,8(a0)
}

// The value in a0 is a slice, or a reference to an array
unsafe fn convert_to_slice(to: u64, from: u64) -> u64 {
    if is_slice(from) {
        let item: u64 = same_type(item_type(to), item_type(from));
        return slice_type(*TYPE_POINTER.add(to as usize), item);
    }
    let array: u64 = target(from);
    same_type(item_type(to), item_type(array));
    if !is_array(array) {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    emit2(0x85AA); // c.mv a1,a0
    emit_number(*TYPE_COUNT.add(array as usize));
    emit2(0x862A); // c.mv a2,a0
    emit_slice();
    return to;
}

// Make sure that the value in a0 can be used as another type, and return this
// type. A reference can become one that allows less, or a pointer. A reference
// to an array can become a slice
unsafe fn convert(to: u64, reference: u64) -> u64 {
    let mut from: u64 = reference;
    // Go through references to references
    while is_reference(from) && (is_slice(to) || is_reference(to) && !is_reference(target(to))) {
        let inside: u64 = target(from);
        let mut kind: u64 = *TYPE_POINTER.add(from as usize);
        let is_plain_inside: bool = !is_reference(inside) && !is_slice(inside);
        if is_plain_inside {
            break;
        }
        if *TYPE_POINTER.add(inside as usize) == REF {
            kind = REF;
        }
        if is_slice(inside) {
            // The address of a slice is also its value
            from = slice_type(kind, item_type(inside));
        } else {
            emit2(0x6108); // c.ld a0,0(a0)
            from = pointer_type(kind, target(inside));
        }
    }
    let to_slice: bool = is_slice(to) && (is_slice(from) || is_reference(from));
    let has_no_change: bool = to == from || !to_slice && (!is_pointer(to) || !is_pointer(from));
    if has_no_change {
        return same_type(to, from);
    }
    let to_pointer: u64 = *TYPE_POINTER.add(to as usize);
    let from_pointer: u64 = *TYPE_POINTER.add(from as usize);
    let allowed: bool =
        to_pointer == from_pointer || from_pointer == REF_MUT || to_pointer == RAW_CONST;
    if !allowed {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if to_slice {
        return convert_to_slice(to, from);
    }
    let behind: u64 = same_type(target(to), target(from));
    return pointer_type(to_pointer, behind);
}

// n arguments are already on the stack
unsafe fn call(symbol: usize, already: u64) -> u64 {
    let first: u64 = *SYMBOL_PARAMETERS.add(symbol);
    let count: u64 = *SYMBOL_COUNT.add(symbol);
    let mut index: u64 = already;
    expect(b'(');
    while !is_symbol(b')') {
        if index >= count {
            fail(b"too many arguments\0".as_ptr() as *mut u8);
        }
        let t: u64 = *PARAMETER_TYPE.add((first + index) as usize);
        convert(t, expression(ANY_LEVEL, t));
        emit_keep(t);
        emit_push();
        index = index + 1;
        if !accept(b',') {
            break;
        }
    }
    if index != count {
        fail(b"missing argument\0".as_ptr() as *mut u8);
    }
    expect(b')');
    while index > 0 {
        index = index - 1;
        emit_pop(index);
    }
    emit_call(*SYMBOL_VALUE.add(symbol));
    PLACE = IN_REGISTER;
    // The result is under the stack, nothing used the stack yet
    emit_keep(*SYMBOL_TYPE.add(symbol));
    return *SYMBOL_TYPE.add(symbol);
}

// The text is in the code, a jump puts its address in a0 and goes over it
unsafe fn text_value() -> u64 {
    let end: usize = POSITION - 1;
    let label: usize = new_label();
    emit_jump(10, *LABEL_PLACE.add(label));
    let start: usize = SIZE;
    POSITION = TOKEN_START + 2;
    while POSITION < end {
        emit_byte(read_character());
    }
    let count: usize = SIZE - start;
    if SIZE & 1 == 1 {
        emit_byte(0);
    }
    set_label(label);
    rewind(end + 1);
    return pointer_type(REF, array_of(U8, count as u64));
}

unsafe fn number_type(v: u64, suffix: u64, want: u64) -> u64 {
    let mut t: u64 = INTEGER;
    if is_integer(want) {
        t = want;
    }
    if suffix != INTEGER {
        t = suffix;
    }
    check_number(v, t);
    return t;
}

// The value of a constant is compiled each time that it is used
unsafe fn constant(symbol: usize) -> u64 {
    let t: u64 = *SYMBOL_TYPE.add(symbol);
    let end: usize = TOKEN_START;
    CONSTANT_DEPTH = CONSTANT_DEPTH + 1;
    if CONSTANT_DEPTH > 100 {
        fail(b"constant that uses itself\0".as_ptr() as *mut u8);
    }
    rewind(*SYMBOL_VALUE.add(symbol) as usize);
    same_type(t, expression(ANY_LEVEL, t));
    CONSTANT_DEPTH = CONSTANT_DEPTH - 1;
    rewind(end);
    return t;
}

unsafe fn variable(symbol: usize, want: u64) -> u64 {
    let t: u64 = *SYMBOL_TYPE.add(symbol);
    PLACE = IN_FRAME;
    PLACE_VALUE = *SYMBOL_VALUE.add(symbol);
    if t != INTEGER {
        return t;
    }
    UNKNOWN_LET = *SYMBOL_PARAMETERS.add(symbol);
    let is_type_free: bool = want == INTEGER || !is_integer(want);
    if is_type_free {
        return t;
    }
    set_let_type(UNKNOWN_LET, want);
    return want;
}

// Type::name(values)
unsafe fn path(t: u64) -> u64 {
    let name: u64 = new_name();
    let v: usize = find_variant(t, name);
    if v != 0 {
        return variant_value(t, v);
    }
    let symbol: usize = find_method(t, name);
    if symbol == 0 {
        fail(b"unknown function\0".as_ptr() as *mut u8);
    }
    return call(symbol, 0);
}

unsafe fn is_path() -> bool {
    return is_symbol_of_two(b':', b':');
}

// Name { field: value }, the fields can be in any order
unsafe fn struct_value(t: u64) -> u64 {
    let place: u64 = reserve(size_of(t));
    struct_fields(t, place);
    emit_frame_address(place);
    PLACE = IN_REGISTER;
    return t;
}

// { a: 1, b: 2 } for the struct t, written at a place of the frame
unsafe fn struct_fields(t: u64, place: u64) {
    let first: u64 = *TYPE_FIELDS.add(t as usize);
    let count: u64 = *TYPE_COUNT.add(t as usize);
    let mut seen: u64 = 0;
    let mut read: u64 = 0;
    expect(b'{');
    while !is_symbol(b'}') {
        let start: usize = TOKEN_START;
        let i: u64 = find_field(t, new_name());
        if seen >> (i - first) & 1 == 1 {
            fail(b"field used twice\0".as_ptr() as *mut u8);
        }
        seen = seen | 1 << (i - first);
        read = read + 1;
        // A field alone is also the name of a variable
        if !accept(b':') {
            rewind(start);
        }
        let field: u64 = *FIELD_TYPE.add(i as usize);
        convert(field, expression(ANY_LEVEL, field));
        emit_store_frame(field, place + *FIELD_PLACE.add(i as usize));
        if !accept(b',') {
            break;
        }
    }
    if read != count {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect(b'}');
}

// Fields without a name: (value, value)
unsafe fn tuple_fields(t: u64, place: u64) {
    let mut i: u64 = *TYPE_FIELDS.add(t as usize);
    let end: u64 = i + *TYPE_COUNT.add(t as usize);
    expect(b'(');
    while !is_symbol(b')') {
        if i == end {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        let field: u64 = *FIELD_TYPE.add(i as usize);
        convert(field, expression(ANY_LEVEL, field));
        emit_store_frame(field, place + *FIELD_PLACE.add(i as usize));
        i = i + 1;
        if !accept(b',') {
            break;
        }
    }
    if i != end {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect(b')');
}

unsafe fn is_tuple(t: u64) -> bool {
    return *TYPE_COUNT.add(t as usize) != 0
        && *FIELD_NAME.add(*TYPE_FIELDS.add(t as usize) as usize) == 0;
}

// 0 if there is none
unsafe fn find_variant(t: u64, name: u64) -> usize {
    if !is_enum(t) {
        return 0;
    }
    let mut i: u64 = *TYPE_VARIANTS.add(t as usize);
    let end: u64 = i + *TYPE_COUNT.add(t as usize);
    while i < end {
        if *VARIANT_NAME.add(i as usize) == name {
            return i as usize;
        }
        i = i + 1;
    }
    return 0;
}

unsafe fn variant_value(t: u64, v: usize) -> u64 {
    let inside: u64 = *VARIANT_TYPE.add(v);
    emit_number(*VARIANT_VALUE.add(v));
    PLACE = IN_REGISTER;
    if !is_large(t) {
        return t;
    }
    let place: u64 = reserve(size_of(t));
    emit_store_frame(U64, place);
    if inside != 0 {
        if is_tuple(inside) {
            tuple_fields(inside, place);
        } else {
            struct_fields(inside, place);
        }
    }
    emit_frame_address(place);
    PLACE = IN_REGISTER;
    return t;
}

unsafe fn find_field(t: u64, name: u64) -> u64 {
    if !is_struct(t) {
        fail(b"struct expected\0".as_ptr() as *mut u8);
    }
    let mut i: u64 = *TYPE_FIELDS.add(t as usize);
    let end: u64 = i + *TYPE_COUNT.add(t as usize);
    while i < end {
        if *FIELD_NAME.add(i as usize) == name {
            return i;
        }
        i = i + 1;
    }
    fail(b"unknown field\0".as_ptr() as *mut u8);
    return 0;
}

// The type of the items is the one of the first item. Without other
// information it is i32 for a number
unsafe fn first_item(want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let t: u64 = expression(ANY_LEVEL, want);
    let is_item_known: bool = t != INTEGER || UNKNOWN_LET != 0;
    if is_item_known {
        return t;
    }
    compile_again(start, size, labels, depth);
    return expression(ANY_LEVEL, I32);
}

// The count and ] after [value; and the value is in a0
unsafe fn repeated_value(item: u64) -> u64 {
    let count: u64 = array_length();
    expect(b']');
    let t: u64 = array_of(item, count);
    let place: u64 = reserve(size_of(t));
    if count > 0 {
        emit_store_frame(item, place);
        // Each step copies what the steps before wrote
        emit_frame_address(place);
        emit2(0x85AA); // c.mv a1,a0
        emit_frame_address(place + size_of(item));
        let copied_size: u64 = multiply(size_of(item), count - 1);
        emit_copy(copied_size, align_shift(item));
    }
    emit_frame_address(place);
    return t;
}

// value, value] when the type and the count of the items are known
unsafe fn listed_values(item: u64, count: u64) -> u64 {
    let t: u64 = array_of(item, count);
    let place: u64 = reserve(size_of(t));
    let mut i: u64 = 0;
    while i < count {
        convert(item, expression(ANY_LEVEL, item));
        let offset: u64 = multiply(i, size_of(item));
        emit_store_frame(item, place + offset);
        accept(b',');
        i = i + 1;
    }
    expect(b']');
    emit_frame_address(place);
    return t;
}

// After [: value; count] or value, value]
unsafe fn array_value(want: u64) -> u64 {
    let mut want_item: u64 = INTEGER;
    let is_list_wanted: bool = is_array(want) || is_slice(want);
    if is_list_wanted {
        want_item = item_type(want);
    }
    if accept(b']') {
        if !is_list_wanted {
            fail(b"unknown type\0".as_ptr() as *mut u8);
        }
        return array_of(want_item, 0);
    }
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let mut item: u64 = first_item(want_item);
    if want_item != INTEGER {
        item = convert(want_item, item);
    }
    if item == UNIT {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if accept(b';') {
        return repeated_value(item);
    }
    // Count the items, then compile them again
    let mut count: u64 = 1;
    while accept(b',') {
        if is_symbol(b']') {
            break;
        }
        item = convert(item, expression(ANY_LEVEL, item));
        count = count + 1;
    }
    compile_again(start, size, labels, depth);
    return listed_values(item, count);
}

unsafe fn struct_or_path(t: u64) -> u64 {
    if !is_path() {
        if !is_struct(t) {
            fail(b"struct expected\0".as_ptr() as *mut u8);
        }
        return struct_value(t);
    }
    next();
    return path(t);
}

// If the value before the next ) is only a place, like *p or a.b[1]. Then &mut (a.b) is the
// address of a.b and not of a copy
unsafe fn is_place_until_end() -> bool {
    let start: usize = TOKEN_START;
    let mut depth: u64 = 0;
    let mut is_place: bool = true;
    while accept(b'*') {}
    while is_place && (depth > 0 || !is_symbol(b')')) {
        let is_part: bool = KIND == WORD && VALUE > LAST_KEYWORD || KIND == NUMBER;
        if is_opening() {
            depth = depth + 1;
        } else if is_closing() {
            depth = depth - 1;
        } else if depth == 0 && !is_part && !is_symbol(b'.') || KIND == END {
            is_place = false;
        }
        next();
    }
    rewind(start);
    return is_place;
}

// A number, a character, a text, true or false
unsafe fn literal(want: u64) -> u64 {
    let v: u64 = VALUE;
    let suffix: u64 = SUFFIX;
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
    if KIND == STRING {
        return text_value();
    }
    if accept_word(W_TRUE) {
        emit_number(1);
        return BOOL;
    }
    if accept_word(W_FALSE) {
        emit_number(0);
        return BOOL;
    }
    fail(b"name expected\0".as_ptr() as *mut u8);
    return 0;
}

// A call, a static, a constant, a struct, an enum or a variable
unsafe fn named_value(want: u64) -> u64 {
    let symbol: usize = find(new_name());
    let kind: u64 = *SYMBOL_KIND.add(symbol);
    if kind == FUNCTION {
        return call(symbol, 0);
    }
    if kind == STATIC {
        emit_address(STATICS_START as u64 + PAGE_SIZE + *SYMBOL_VALUE.add(symbol));
        PLACE = AT_ADDRESS;
        return *SYMBOL_TYPE.add(symbol);
    }
    if kind == CONSTANT {
        return constant(symbol);
    }
    if kind == STRUCT {
        return struct_or_path(*SYMBOL_TYPE.add(symbol));
    }
    return variable(symbol, want);
}

// A value without operator before it: a number, a name, a call, a block or ( )
unsafe fn primary(want: u64) -> u64 {
    PLACE = IN_REGISTER;
    let is_statement_word: bool =
        starts_block() || is_keyword(W_RETURN) || is_keyword(W_BREAK) || is_keyword(W_CONTINUE);
    if is_statement_word {
        let t: u64 = block_value(want);
        PLACE = IN_REGISTER;
        // Before as, the numbers inside are i32
        OPERATORS = OPERATORS + 1;
        return t;
    }
    if accept(b'(') {
        let mut t: u64 = UNIT;
        if is_place_until_end() {
            t = unary(want);
        } else {
            t = expression(ANY_LEVEL, want);
        }
        expect(b')');
        return t;
    }
    if accept(b'[') {
        let t: u64 = array_value(want);
        PLACE = IN_REGISTER;
        return t;
    }
    let is_literal: bool = KIND != WORD || is_keyword(W_TRUE) || is_keyword(W_FALSE);
    if is_literal {
        return literal(want);
    }
    let is_owner_value: bool = OWNER != 0 && accept_word(W_OWNER);
    if is_owner_value {
        return struct_or_path(OWNER);
    }
    return named_value(want);
}

// Multiply a0 by the size of a type
unsafe fn emit_scale(t: u64) {
    if is_large(t) {
        emit2(0x85AA); // c.mv a1,a0
        emit_number(size_of(t));
        emit4(0x2A58533); // mul a0,a1,a0
    } else if size_shift(t) > 0 {
        emit2(0x502 + (size_shift(t) << 2)); // c.slli a0
    }
}

unsafe fn add_method(t: u64) {
    load(t);
    emit_push();
    expect(b'(');
    same_type(USIZE, expression(ANY_LEVEL, USIZE));
    expect(b')');
    emit_scale(target(t));
    emit_pop(1);
    emit2(0x952E); // c.add a0,a1
}

// Go through the references, to the place that they point to
unsafe fn follow(t: u64) -> u64 {
    let mut result: u64 = t;
    while is_reference(result) {
        load(result);
        PLACE = AT_ADDRESS;
        result = target(result);
    }
    return result;
}

// Put the address of the value in a0. A value without a place gets one
unsafe fn value_address(t: u64) {
    let needs_place: bool = PLACE == IN_REGISTER && !is_large(t);
    if needs_place {
        let place: u64 = reserve(8);
        emit_store_frame(t, place);
        emit_frame_address(place);
    } else if PLACE == IN_FRAME {
        load_address();
    }
    PLACE = IN_REGISTER;
}

unsafe fn method(t: u64, name: u64) -> u64 {
    let symbol: usize = find_method(t, name);
    let is_not_method: bool = symbol == 0 || *SYMBOL_SELF.add(symbol) == 0;
    if is_not_method {
        fail(b"unknown method\0".as_ptr() as *mut u8);
    }
    if *PARAMETER_TYPE.add(*SYMBOL_PARAMETERS.add(symbol) as usize) == t {
        load(t);
        emit_keep(t);
    } else {
        value_address(t);
    }
    emit_push();
    return call(symbol, 1);
}

unsafe fn field(t: u64) -> u64 {
    let name: u64 = new_name();
    if is_symbol(b'(') {
        return method(t, name);
    }
    let i: u64 = find_field(t, name);
    // For the place of the fields
    size_of(t);
    let place: u64 = *FIELD_PLACE.add(i as usize);
    if PLACE == IN_FRAME {
        PLACE_VALUE = PLACE_VALUE + place;
    } else {
        PLACE = AT_ADDRESS;
        if place > 0 {
            emit2(0x85AA); // c.mv a1,a0
            emit_number(place);
            emit2(0x952E); // c.add a0,a1
        }
    }
    return *FIELD_TYPE.add(i as usize);
}

// After [ of an array or a slice: value] or start..end], both can be missing
unsafe fn index(t: u64) -> u64 {
    let item: u64 = item_type(t);
    load(t);
    // Save the address of the items, then their count
    if is_slice(t) {
        emit2(0x862A); // c.mv a2,a0
        emit2(0x6208); // c.ld a0,0(a2)
        emit_push();
        emit2(0x6608); // c.ld a0,8(a2)
    } else {
        emit_push();
        emit_number(*TYPE_COUNT.add(t as usize));
    }
    emit_push();
    if is_range() {
        emit_number(0);
    } else {
        same_type(USIZE, expression(ANY_LEVEL, USIZE));
    }
    if is_range() {
        return range(item);
    }
    expect(b']');
    emit_pop(1);
    emit4(0xB56363); // bltu a0,a1,6
    emit2(0x9002); // c.ebreak, the index is too big
    emit_scale(item);
    emit_pop(1);
    emit2(0x952E); // c.add a0,a1
    PLACE = AT_ADDRESS;
    return item;
}

unsafe fn is_range() -> bool {
    return is_symbol_of_two(b'.', b'.');
}

unsafe fn range(item: u64) -> u64 {
    next();
    emit_push();
    if is_symbol(b']') {
        emit2(0x6522); // c.ldsp a0,8(sp)
    } else {
        same_type(USIZE, expression(ANY_LEVEL, USIZE));
    }
    expect(b']');
    emit_pop(1);
    emit_pop(2);
    emit4(0xA67363); // bgeu a2,a0,6
    emit2(0x9002); // c.ebreak, the end is too big
    emit4(0xB57363); // bgeu a0,a1,6
    emit2(0x9002); // c.ebreak, the start is after the end
    emit4(0x40B50533); // sub a0,a0,a1
    emit_push();
    emit2(0x852E); // c.mv a0,a1
    emit_scale(item);
    emit_pop(2);
    emit_pop(1);
    emit2(0x95AA); // c.add a1,a0
    emit_slice();
    PLACE = IN_REGISTER;
    return slice_type(NO_KIND, item);
}

// Methods of arrays and slices
unsafe fn array_method(t: u64) -> u64 {
    let mut result: u64 = USIZE;
    load(t);
    if accept_word(W_LEN) {
        if is_slice(t) {
            emit2(0x6508); // c.ld a0,8(a0)
        } else {
            emit_number(*TYPE_COUNT.add(t as usize));
        }
    } else {
        if accept_word(W_AS_PTR) {
            result = pointer_type(RAW_CONST, item_type(t));
        } else if accept_word(W_AS_MUT_PTR) {
            result = pointer_to(item_type(t));
        } else {
            fail(b"unknown method\0".as_ptr() as *mut u8);
        }
        if is_slice(t) {
            emit2(0x6108); // c.ld a0,0(a0)
        }
    }
    expect(b'(');
    expect(b')');
    return result;
}

unsafe fn postfix(want: u64) -> u64 {
    let mut t: u64 = primary(want);
    while true {
        if accept(b'[') {
            t = index(follow(t));
        } else if !accept(b'.') {
            return t;
        } else if is_pointer(t) && !is_reference(t) {
            if !accept_word(W_ADD) {
                fail(b"unknown method\0".as_ptr() as *mut u8);
            }
            add_method(t);
        } else {
            t = follow(t);
            let has_items: bool = is_array(t) || is_slice(t);
            if has_items {
                t = array_method(t);
            } else {
                t = field(t);
            }
        }
    }
    return t;
}

// After &: raw mut, raw const, mut or nothing
unsafe fn read_address_kind() -> u64 {
    if accept_word(W_MUT) {
        return REF_MUT;
    }
    let start: usize = TOKEN_START;
    if !accept_word(W_RAW) {
        return REF;
    }
    if accept_word(W_MUT) {
        return RAW_MUT;
    }
    if accept_word(W_CONST) {
        return RAW_CONST;
    }
    // raw is the name of a variable here
    rewind(start);
    return REF;
}

// After &: raw mut place, raw const place, mut value or value
unsafe fn address_value(want: u64) -> u64 {
    let mut inside: u64 = INTEGER;
    if is_pointer(want) {
        inside = target(want);
    }
    if is_slice(want) {
        inside = want;
    }
    let kind: u64 = read_address_kind();
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let mut t: u64 = unary(inside);
    let is_type_missing: bool = t == INTEGER && UNKNOWN_LET == 0;
    if is_type_missing {
        compile_again(start, size, labels, depth);
        t = unary(I32);
    }
    if t == UNIT {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_unsized: bool = is_slice(t) && *TYPE_POINTER.add(t as usize) == NO_KIND;
    if is_unsized {
        if kind < REF_MUT {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        PLACE = IN_REGISTER;
        return slice_type(kind, item_type(t));
    }
    let needs_new_place: bool = PLACE == IN_REGISTER && kind < REF_MUT;
    if needs_new_place {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    value_address(t);
    return pointer_type(kind, t);
}

// The number after -
unsafe fn negative_number(want: u64) -> u64 {
    // The lowest number is one further than the highest: -128 and 127 for i8
    let mut checked: u64 = VALUE;
    if checked > 0 {
        checked = checked - 1;
    }
    let t: u64 = number_type(checked, SUFFIX, want);
    if !is_signed(t) {
        fail(b"wrong type for -\0".as_ptr() as *mut u8);
    }
    emit_number(0 - VALUE);
    next();
    PLACE = IN_REGISTER;
    return t;
}

// * & ! and - before a value
unsafe fn unary(want: u64) -> u64 {
    if accept(b'*') {
        let pointer: u64 = unary(INTEGER);
        load(pointer);
        PLACE = AT_ADDRESS;
        return target(pointer);
    }
    if accept_and() {
        return address_value(want);
    }
    if accept(b'!') {
        let t: u64 = unary(want);
        load(t);
        if t == BOOL {
            emit4(0x154513); // xori a0,a0,1
        } else {
            if !is_integer(t) {
                fail(b"wrong type for !\0".as_ptr() as *mut u8);
            }
            emit4(low(0xFFF) | 0x54513); // xori a0,a0,-1
            keep_size(t);
        }
        return t;
    }
    if accept(b'-') {
        if KIND == NUMBER {
            return negative_number(want);
        }
        let t: u64 = unary(want);
        load(t);
        if !is_signed(t) {
            fail(b"wrong type for -\0".as_ptr() as *mut u8);
        }
        emit4(0x40A00533); // sub a0,x0,a0
        keep_size(t);
        return t;
    }
    return postfix(want);
}

// Level of the operator that is the current token, or ANY_LEVEL if it is not one. A
// higher level is done first: * before +
unsafe fn precedence() -> u64 {
    if KIND != SYMBOL {
        return ANY_LEVEL;
    }
    if VALUE == two(b'|', b'|') {
        return OR_LEVEL;
    }
    if VALUE == two(b'&', b'&') {
        return AND_LEVEL;
    }
    let is_equality: bool = VALUE == two(b'=', b'=') || VALUE == two(b'!', b'=');
    if is_equality {
        return COMPARE_LEVEL;
    }
    let is_comparison_with_equal: bool = VALUE == two(b'<', b'=') || VALUE == two(b'>', b'=');
    if is_comparison_with_equal {
        return COMPARE_LEVEL;
    }
    let is_comparison: bool = VALUE == b'<' as u64 || VALUE == b'>' as u64;
    if is_comparison {
        return COMPARE_LEVEL;
    }
    if VALUE == b'|' as u64 {
        return BIT_OR_LEVEL;
    }
    if VALUE == b'^' as u64 {
        return BIT_XOR_LEVEL;
    }
    if VALUE == b'&' as u64 {
        return BIT_AND_LEVEL;
    }
    let is_shift: bool = VALUE == two(b'<', b'<') || VALUE == two(b'>', b'>');
    if is_shift {
        return SHIFT_LEVEL;
    }
    let is_addition: bool = VALUE == b'+' as u64 || VALUE == b'-' as u64;
    if is_addition {
        return ADD_LEVEL;
    }
    let is_multiplication: bool =
        VALUE == b'*' as u64 || VALUE == b'/' as u64 || VALUE == b'%' as u64;
    if is_multiplication {
        return MULTIPLY_LEVEL;
    }
    return ANY_LEVEL;
}

// Cut a0 to the size of its type
unsafe fn keep_size(t: u64) {
    let size: u64 = bits(t);
    let has_right_size: bool = t == BOOL || size == 64;
    if has_right_size {
        return;
    }
    if t == U8 {
        emit4(0xFF57513); // andi a0,a0,255
    } else if t == I32 {
        emit2(0x2501); // c.addiw a0,0
    } else {
        emit4((64 - size) << 20 | 0x51513); // slli a0,a0
        if is_signed(t) {
            emit4((64 - size) << 20 | 0x40055513); // srai a0,a0
        } else {
            emit4((64 - size) << 20 | 0x55513); // srli a0,a0
        }
    }
}

// Compare a1 with a0
unsafe fn emit_compare(op: u64, t: u64) {
    let is_equality: bool = op == two(b'=', b'=') || op == two(b'!', b'=');
    if is_equality {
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
    let mut code: u64 = 0xA5A533; // slt a0,a1,a0
    if swap {
        code = 0xB52533; // slt a0,a0,a1
    }
    if !is_signed(t) {
        code = code + 0x1000; // sltu
    }
    emit4(code);
    if or_equal {
        emit4(0x154513); // xori a0,a0,1
    }
}

// Code of a0 = a1 op a0
unsafe fn emit_operator(op: u64, t: u64) {
    let logic: bool = op == b'&' as u64 || op == b'|' as u64 || op == b'^' as u64;
    let is_wrong_type: bool = !is_integer(t) && (t != BOOL || !logic);
    if is_wrong_type {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if op == b'+' as u64 {
        emit2(0x952E); // c.add a0,a1
    }
    if op == b'-' as u64 {
        emit4(0x40A58533); // sub a0,a1,a0
    }
    if op == b'*' as u64 {
        emit4(0x2A58533); // mul a0,a1,a0
    }
    if op == b'&' as u64 {
        emit4(0xA5F533); // and a0,a1,a0
    }
    if op == b'|' as u64 {
        emit4(0xA5E533); // or a0,a1,a0
    }
    if op == b'^' as u64 {
        emit4(0xA5C533); // xor a0,a1,a0
    }
    if op == two(b'<', b'<') {
        emit4(0xA59533); // sll a0,a1,a0
    }
    if is_signed(t) {
        if op == two(b'>', b'>') {
            emit4(0x40A5D533); // sra a0,a1,a0
        }
        if op == b'/' as u64 {
            emit4(0x2A5C533); // div a0,a1,a0
        }
        if op == b'%' as u64 {
            emit4(0x2A5E533); // rem a0,a1,a0
        }
    } else {
        if op == two(b'>', b'>') {
            emit4(0xA5D533); // srl a0,a1,a0
        }
        if op == b'/' as u64 {
            emit4(0x2A5D533); // divu a0,a1,a0
        }
        if op == b'%' as u64 {
            emit4(0x2A5F533); // remu a0,a1,a0
        }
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
    let depth: u64 = DEPTH;
    let operators: u64 = OPERATORS;
    let mut first_want: u64 = INTEGER;
    let has_useful_type: bool = is_large(want) || is_pointer(want);
    if has_useful_type {
        first_want = want;
    }
    let mut t: u64 = unary(first_want);
    load(t);
    if t != INTEGER {
        return t;
    }
    let end: usize = TOKEN_START;
    let mut useful: u64 = want;
    if is_keyword(W_AS) {
        next();
        useful = read_type();
        let has_found_type: bool = is_integer(useful) && operators != OPERATORS;
        if has_found_type {
            useful = I32;
        }
        if UNKNOWN_LET != 0 {
            useful = INTEGER;
        }
    }
    let is_not_useful: bool = useful == INTEGER || !is_integer(useful);
    if is_not_useful {
        rewind(end);
        return t;
    }
    compile_again(start, size, labels, depth);
    t = unary(useful);
    load(t);
    return t;
}

// Stop if a value of the type from cannot have "as to"
unsafe fn check_cast(to: u64, from: u64) {
    let is_impossible: bool = to == UNIT || from == UNIT || is_large(to) || is_large(from);
    if is_impossible {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_wrong_bool: bool = to == BOOL && from != BOOL || from == BOOL && is_pointer(to);
    if is_wrong_bool {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_wrong_enum: bool = is_enum(to) || is_enum(from) && !is_integer(to);
    if is_wrong_enum {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if is_reference(to) {
        if to != from {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
    } else if is_reference(from) {
        // A reference to an array can become a pointer to its items
        if !is_pointer(to) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        let is_array_cast: bool = is_array(target(from)) && !is_array(target(to));
        if is_array_cast {
            let kind: u64 = *TYPE_POINTER.add(from as usize);
            let item: u64 = item_type(target(from));
            convert(to, pointer_type(kind, item));
        } else {
            convert(to, from);
        }
    }
}

// Go back to a place in the source, and forget what was compiled after it
unsafe fn compile_again(start: usize, size: usize, labels: usize, depth: u64) {
    SIZE = size;
    LABELS = labels;
    DEPTH = depth;
    rewind(start);
}

// && and ||: the right side runs only if the left side does not give the result
unsafe fn logical_operator(level: u64, left: u64) {
    let label: usize = new_label();
    if level == OR_LEVEL {
        emit_goto_if_true(label);
    } else {
        emit_goto_if_false(label);
    }
    same_type(BOOL, left);
    same_type(BOOL, expression(level, BOOL));
    set_label(label);
}

// The other operators: the left value is in a1, the right one in a0
unsafe fn binary_operator(level: u64, op: u64, left: u64, right: u64) -> u64 {
    if level == SHIFT_LEVEL {
        if !is_integer(right) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        emit_operator(op, left);
        return left;
    }
    let t: u64 = same_type(left, right);
    if level != COMPARE_LEVEL {
        emit_operator(op, t);
        return t;
    }
    let is_wrong_for_enum: bool = is_enum(t) && op != two(b'=', b'=') && op != two(b'!', b'=');
    let cannot_compare: bool = t == UNIT || is_large(t) || is_reference(t);
    let is_wrong: bool = is_wrong_for_enum || cannot_compare;
    if is_wrong {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    emit_compare(op, t);
    return BOOL;
}

// Compile a value, only with the operators of a precedence above min
unsafe fn expression(min: u64, want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let mut t: u64 = operand(want);
    while accept_word(W_AS) {
        let to: u64 = read_type();
        check_cast(to, t);
        t = to;
        keep_size(t);
    }
    while precedence() > min {
        let level: u64 = precedence();
        let op: u64 = VALUE;
        OPERATORS = OPERATORS + 1;
        next();
        if level <= AND_LEVEL {
            logical_operator(level, t);
        } else {
            emit_push();
            let mut right_want: u64 = t;
            if level == SHIFT_LEVEL {
                right_want = INTEGER;
            }
            let right: u64 = expression(level, right_want);
            let takes_right_type: bool =
                level != SHIFT_LEVEL && t == INTEGER && right != INTEGER && is_integer(right);
            if takes_right_type {
                // The numbers on the left take the type of the right side
                compile_again(start, size, labels, depth);
                return expression(min, right);
            }
            let are_types_missing: bool =
                level == COMPARE_LEVEL && t == INTEGER && right == INTEGER && UNKNOWN_LET == 0;
            if are_types_missing {
                compile_again(start, size, labels, depth);
                return expression(min, I32);
            }
            emit_pop(1);
            t = binary_operator(level, op, t, right);
        }
    }
    PLACE = IN_REGISTER;
    return t;
}

// Statements, and values that contain statements

static mut RESULT: u64 = 0;
// Labels of the current loop, 0 outside
static mut LOOP_START: usize = 0;
static mut LOOP_END: usize = 0;
// 1 if the loop can stop
static mut LOOP_BREAKS: u64 = 0;
// DEPTH at the start of the loop
static mut LOOP_DEPTH: u64 = 0;

unsafe fn emit_return() {
    emit2(0x8122); // c.mv sp,s0
    emit2(0x6402); // c.ldsp s0,0(sp)
    emit2(0x60A2); // c.ldsp ra,8(sp)
    emit2(0x141); // c.addi sp,16
    emit2(0x8082); // c.jr ra
}

unsafe fn let_number() -> usize {
    let mut number: usize = TOKEN_START & TABLE_MASK as usize;
    while number == 0 || *LET_PLACE.add(number) != 0 && *LET_PLACE.add(number) != TOKEN_START as u64
    {
        number = number + 1 & TABLE_MASK as usize;
    }
    if *LET_PLACE.add(number) == 0 {
        LETS = LETS + 1;
        if LETS >= 0xF000 {
            fail(b"too many let\0".as_ptr() as *mut u8);
        }
        *LET_PLACE.add(number) = TOKEN_START as u64;
    }
    return number;
}

// The type of a let without type can come from the code after it. It is kept in LET_TYPE
// for the next time that the function is read
unsafe fn let_statement() {
    UNKNOWN_LET = 0;
    accept_word(W_MUT);
    let number: usize = let_number();
    let name: u64 = new_name();
    let mut t: u64 = *LET_TYPE.add(number);
    let typed: bool = accept(b':');
    if typed {
        t = read_type();
    }
    expect(b'=');
    let frame: u64 = FRAME;
    let found: u64 = expression(ANY_LEVEL, t);
    let is_type_known: bool = typed || t != INTEGER;
    if is_type_known {
        convert(t, found);
    }
    if t == INTEGER {
        t = found;
    }
    if is_known(t) {
        *LET_TYPE.add(number) = t;
    }
    let has_no_size: bool = t == UNIT || is_slice(t) && *TYPE_POINTER.add(t as usize) == NO_KIND;
    if has_no_size {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    // The value can be in the frame after this place
    let is_plain_value: bool = !is_large(t) && !is_pointer(t);
    if is_plain_value {
        FRAME = frame;
    }
    let place: u64 = reserve(size_of(t));
    emit_store_frame(t, place);
    add_symbol(name, LOCAL, t, place);
    *SYMBOL_PARAMETERS.add(SYMBOLS - 1) = number as u64;
    expect(b';');
}

static mut NO_OPERATOR: u64 = 0;

// The operator of the current token: + for +=, << for <<=. NO_OPERATOR for = and for the
// tokens that are not an assignment
unsafe fn assignment_operator() -> u64 {
    if KIND != SYMBOL {
        return NO_OPERATOR;
    }
    let is_shift_with_equal: bool = VALUE >> 16 == b'=' as u64;
    if is_shift_with_equal {
        return VALUE & 0xFFFF;
    }
    // == != <= and >= also end with =, but they have a precedence
    let is_operator_with_equal: bool = VALUE >> 8 == b'=' as u64 && precedence() == ANY_LEVEL;
    if is_operator_with_equal {
        return VALUE & 255;
    }
    return NO_OPERATOR;
}

// The place on the left has the type t and is in the source at start. It was read once, the
// current token is the operator. Rust computes the value first, then the place
unsafe fn assignment(start: usize, t: u64, op: u64) -> u64 {
    let place: u64 = PLACE;
    let unknown: u64 = UNKNOWN_LET;
    if place == IN_REGISTER {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    next();
    let is_shift: bool = op == two(b'<', b'<') || op == two(b'>', b'>');
    if is_shift {
        if !is_integer(expression(ANY_LEVEL, INTEGER)) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
    } else {
        let found: u64 = convert(t, expression(ANY_LEVEL, t));
        let is_type_missing: bool = t == INTEGER && t != found && place == IN_FRAME;
        if is_type_missing {
            set_let_type(unknown, found);
        }
    }
    emit_keep(t);
    emit_push();
    let end: usize = TOKEN_START;
    rewind(start);
    unary(INTEGER);
    load_address();
    emit_pop(1);
    if op == NO_OPERATOR {
        emit_store(t);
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
    return UNIT;
}

// place = value, place += value, or value
unsafe fn statement_value(want: u64) -> u64 {
    if starts_block() {
        return block_value(want);
    }
    let is_exit_word: bool = is_keyword(W_RETURN) || is_keyword(W_BREAK) || is_keyword(W_CONTINUE);
    if is_exit_word {
        return expression(ANY_LEVEL, want);
    }
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let mut first_want: u64 = INTEGER;
    let has_useful_type: bool = is_large(want) || is_pointer(want);
    if has_useful_type {
        first_want = want;
    }
    let t: u64 = unary(first_want);
    SIZE = size;
    LABELS = labels;
    DEPTH = depth;
    let op: u64 = assignment_operator();
    let is_not_assignment: bool = !is_symbol(b'=') && op == NO_OPERATOR;
    if is_not_assignment {
        rewind(start);
        return expression(ANY_LEVEL, want);
    }
    return assignment(start, t, op);
}

unsafe fn starts_block() -> bool {
    return is_symbol(b'{')
        || is_keyword(W_UNSAFE)
        || is_keyword(W_IF)
        || is_keyword(W_MATCH)
        || is_keyword(W_WHILE)
        || is_keyword(W_LOOP);
}

unsafe fn block_value(want: u64) -> u64 {
    if is_keyword(W_IF) {
        return if_value(want);
    }
    if is_keyword(W_MATCH) {
        return match_value(want);
    }
    if accept_word(W_WHILE) {
        return loop_value(true);
    }
    if accept_word(W_LOOP) {
        return loop_value(false);
    }
    if accept_word(W_RETURN) {
        return return_value();
    }
    let is_loop_exit: bool = is_keyword(W_BREAK) || is_keyword(W_CONTINUE);
    if is_loop_exit {
        return leave_loop();
    }
    accept_word(W_UNSAFE);
    return block(want);
}

unsafe fn return_value() -> u64 {
    let mut t: u64 = UNIT;
    let has_value: bool =
        !is_symbol(b';') && !is_symbol(b',') && !is_symbol(b'}') && !is_symbol(b')');
    if has_value {
        t = expression(ANY_LEVEL, RESULT);
    }
    convert(RESULT, t);
    emit_return();
    return NEVER;
}

unsafe fn leave_loop() -> u64 {
    if LOOP_START == 0 {
        fail(b"not in a loop\0".as_ptr() as *mut u8);
    }
    let count: u64 = (DEPTH - LOOP_DEPTH) << 3;
    if count > 2000 {
        fail(b"too many values around break\0".as_ptr() as *mut u8);
    }
    if count > 0 {
        emit4(count << 20 | 0x10113); // addi sp,sp
    }
    if is_keyword(W_BREAK) {
        LOOP_BREAKS = 1;
        emit_goto(LOOP_END);
    } else {
        emit_goto(LOOP_START);
    }
    next();
    return NEVER;
}

// Release the places used in the frame since the start of a block, but not if
// its value can be there
unsafe fn release(frame: u64, t: u64) {
    let is_plain_value: bool = !is_large(t) && !is_pointer(t);
    if is_plain_value {
        FRAME = frame;
    }
}

// The type of a block is the type of its last value, UNIT without one, and NEVER if the
// code does not reach the end
unsafe fn block(want: u64) -> u64 {
    let mut result: u64 = UNIT;
    let mut leaves: bool = false;
    let frame: u64 = FRAME;
    let symbols: usize = SYMBOLS;
    expect(b'{');
    while !is_symbol(b'}') {
        if accept_word(W_LET) {
            let_statement();
        } else if !accept(b';') {
            let start: u64 = FRAME;
            let with_block: bool = starts_block();
            let t: u64 = statement_value(want);
            if t == NEVER {
                leaves = true;
            }
            if is_symbol(b'}') {
                result = t;
                break;
            }
            let is_end_of_block: bool = !with_block || t != UNIT && t != NEVER;
            if is_end_of_block {
                expect(b';');
            }
            FRAME = start;
        }
    }
    expect(b'}');
    SYMBOLS = symbols;
    release(frame, result);
    let never_ends: bool = leaves && result == UNIT;
    if never_ends {
        return NEVER;
    }
    return result;
}

// Type of a value with several cases
unsafe fn merge(total: u64, t: u64, want: u64) -> u64 {
    let mut found: u64 = t;
    // After &, the type can be the one of a slice for an array
    let hint: bool = is_slice(want) && is_array(t);
    let is_type_lost: bool =
        want != INTEGER && t != NEVER && t != UNIT && !is_integer(want) && !hint;
    if is_type_lost {
        found = convert(want, t);
    }
    if total == NEVER {
        return found;
    }
    return same_type(total, found);
}

// Go to a label if a condition is false, or if a pattern is not the right one
unsafe fn condition(label: usize) {
    if !accept_word(W_LET) {
        same_type(BOOL, expression(ANY_LEVEL, BOOL));
        emit_goto_if_false(label);
        return;
    }
    let start: usize = TOKEN_START;
    skip_to(b'=');
    next();
    let t: u64 = first_item(INTEGER);
    let place: u64 = keep_subject(t);
    let end: usize = TOKEN_START;
    rewind(start);
    patterns(place, 0, t, NO_KIND, label);
    if !is_symbol(b'=') {
        fail(b"= expected\0".as_ptr() as *mut u8);
    }
    rewind(end);
}

// want is the type that the code around needs, INTEGER if it is not known
unsafe fn if_value(want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let frame: u64 = FRAME;
    let symbols: usize = SYMBOLS;
    let other: usize = new_label();
    let end: usize = new_label();
    let mut second: u64 = UNIT;
    next();
    condition(other);
    let first: u64 = merge(NEVER, block(want), want);
    SYMBOLS = symbols;
    if accept_word(W_ELSE) {
        let mut second_want: u64 = want;
        let has_new_type: bool = want == INTEGER && is_integer(first);
        if has_new_type {
            second_want = first;
        }
        emit_goto(end);
        set_label(other);
        if is_keyword(W_IF) {
            second = if_value(second_want);
        } else {
            second = block(second_want);
        }
        second = merge(NEVER, second, want);
    } else {
        set_label(other);
    }
    set_label(end);
    let t: u64 = merge(first, second, INTEGER);
    release(frame, t);
    let must_read_again: bool = first == INTEGER && t != INTEGER && t != want;
    if must_read_again {
        // The numbers of the first part take the type of the second one
        compile_again(start, size, labels, depth);
        return if_value(t);
    }
    return t;
}

// while and loop. The type of a loop without condition and without break is NEVER
unsafe fn loop_value(with_condition: bool) -> u64 {
    let old_start: usize = LOOP_START;
    let old_end: usize = LOOP_END;
    let old_breaks: u64 = LOOP_BREAKS;
    let old_depth: u64 = LOOP_DEPTH;
    let symbols: usize = SYMBOLS;
    let frame: u64 = FRAME;
    let start: usize = new_label();
    let end: usize = new_label();
    set_label(start);
    if with_condition {
        condition(end);
    }
    LOOP_START = start;
    LOOP_END = end;
    LOOP_BREAKS = with_condition as u64;
    LOOP_DEPTH = DEPTH;
    same_type(UNIT, block(INTEGER));
    emit_goto(start);
    set_label(end);
    let breaks: bool = LOOP_BREAKS != 0;
    LOOP_START = old_start;
    LOOP_END = old_end;
    LOOP_BREAKS = old_breaks;
    LOOP_DEPTH = old_depth;
    SYMBOLS = symbols;
    FRAME = frame;
    if breaks {
        return UNIT;
    }
    return NEVER;
}

// match and patterns. The subject is at an address kept in the frame, plus
// an offset

unsafe fn keep_subject(t: u64) -> u64 {
    if !is_large(t) {
        let value: u64 = reserve(8);
        emit_store_frame(t, value);
        emit_frame_address(value);
    }
    let place: u64 = reserve(8);
    emit_store_frame(U64, place);
    return place;
}

// Put the address of the subject in a0
unsafe fn emit_subject(place: u64, offset: u64) {
    emit_frame(0x43503, 0x2B503, place); // ld a0
    if offset > 0 {
        emit2(0x85AA); // c.mv a1,a0
        emit_number(offset);
        emit2(0x952E); // c.add a0,a1
    }
}

unsafe fn load_subject(place: u64, offset: u64, t: u64) {
    emit_subject(place, offset);
    PLACE = AT_ADDRESS;
    load(t);
}

// pattern => or pattern if condition =>
unsafe fn arm_test(place: u64, subject: u64, other: usize) {
    accept(b'|');
    patterns(place, 0, subject, NO_KIND, other);
    if accept_word(W_IF) {
        same_type(BOOL, expression(ANY_LEVEL, BOOL));
        emit_goto_if_false(other);
    }
    let is_arrow_missing: bool = !is_symbol_of_two(b'=', b'>');
    if is_arrow_missing {
        fail(b"=> expected\0".as_ptr() as *mut u8);
    }
    next();
}

// Each arm is: test the patterns, go to the next arm if they are wrong, write the value, go
// to the end
unsafe fn match_value(want: u64) -> u64 {
    let start: usize = TOKEN_START;
    let size: usize = SIZE;
    let labels: usize = LABELS;
    let depth: u64 = DEPTH;
    let frame: u64 = FRAME;
    let symbols: usize = SYMBOLS;
    let end: usize = new_label();
    let mut total: u64 = NEVER;
    let mut again: bool = false;
    next();
    let subject: u64 = first_item(INTEGER);
    let place: u64 = keep_subject(subject);
    expect(b'{');
    while !is_symbol(b'}') {
        let other: usize = new_label();
        let arm: u64 = FRAME;
        arm_test(place, subject, other);
        let mut arm_want: u64 = want;
        let has_new_type: bool = want == INTEGER && total != NEVER && is_integer(total);
        if has_new_type {
            arm_want = total;
        }
        let with_block: bool = is_symbol(b'{');
        let t: u64 = merge(NEVER, statement_value(arm_want), want);
        total = merge(total, t, INTEGER);
        if t == INTEGER {
            again = true;
        }
        emit_goto(end);
        set_label(other);
        SYMBOLS = symbols;
        release(arm, t);
        let is_comma_missing: bool = !accept(b',') && !with_block;
        if is_comma_missing {
            break;
        }
    }
    expect(b'}');
    emit2(0x9002); // c.ebreak, no case for this value
    set_label(end);
    release(frame, total);
    let must_read_again: bool = again && total != INTEGER && total != want;
    if must_read_again {
        compile_again(start, size, labels, depth);
        return match_value(total);
    }
    return total;
}

// pattern | pattern. There can be no variable in them if there are several
unsafe fn patterns(place: u64, offset: u64, t: u64, kind: u64, fail_label: usize) {
    let done: usize = new_label();
    let symbols: usize = SYMBOLS;
    let start: usize = TOKEN_START;
    let mut other: usize = fail_label;
    let mut several: bool = false;
    skip_pattern();
    if is_symbol(b'|') {
        several = true;
        other = new_label();
    }
    rewind(start);
    pattern(place, offset, t, kind, other);
    while accept(b'|') {
        emit_goto(done);
        set_label(other);
        let here: usize = TOKEN_START;
        skip_pattern();
        other = fail_label;
        if is_symbol(b'|') {
            other = new_label();
        }
        rewind(here);
        pattern(place, offset, t, kind, other);
    }
    let has_new_names: bool = several && SYMBOLS != symbols;
    if has_new_names {
        fail(b"a variable cannot be in one of several patterns\0".as_ptr() as *mut u8);
    }
    set_label(done);
}

// Go after a pattern
unsafe fn skip_pattern() {
    let mut depth: u64 = 0;
    while KIND != END {
        let is_end_of_pattern: bool = depth == 0
            && KIND == SYMBOL
            && (VALUE == two(b'=', b'>')
                || VALUE == b'|' as u64
                || VALUE == b'=' as u64
                || VALUE == b',' as u64);
        if is_end_of_pattern {
            return;
        }
        let is_condition_or_end: bool = depth == 0 && (is_keyword(W_IF) || is_closing());
        if is_condition_or_end {
            return;
        }
        if is_opening() {
            depth = depth + 1;
        }
        if is_closing() {
            depth = depth - 1;
        }
        next();
    }
}

// Go to a label if the subject is not like the pattern. kind is the kind of
// reference that a variable gets, NO_KIND for the value itself
unsafe fn pattern(place: u64, offset: u64, t: u64, kind: u64, fail_label: usize) {
    if accept_word(W_ANY) {
        return;
    }
    if accept_and() {
        if !is_reference(t) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        accept_word(W_MUT);
        load_subject(place, offset, t);
        let inside: u64 = reserve(8);
        emit_store_frame(U64, inside);
        pattern(inside, 0, target(t), NO_KIND, fail_label);
        return;
    }
    if accept(b'(') {
        patterns(place, offset, t, kind, fail_label);
        expect(b')');
        return;
    }
    if is_binding() {
        pattern_variable(place, offset, t, kind);
        return;
    }
    if is_reference(t) {
        // The pattern is for the target, its variables are references
        let mut inside_kind: u64 = *TYPE_POINTER.add(t as usize);
        if kind == REF {
            inside_kind = REF;
        }
        load_subject(place, offset, t);
        let inside: u64 = reserve(8);
        emit_store_frame(U64, inside);
        pattern(inside, 0, target(t), inside_kind, fail_label);
        return;
    }
    let has_a_name: bool = is_struct(t) || is_enum(t);
    if has_a_name {
        type_pattern(place, offset, t, kind, fail_label);
        return;
    }
    if is_large(t) {
        fail(b"wrong pattern\0".as_ptr() as *mut u8);
    }
    number_pattern(place, offset, t, fail_label);
}

unsafe fn is_binding() -> bool {
    if is_keyword(W_MUT) {
        return true;
    }
    let is_not_name: bool = KIND != WORD || VALUE <= LAST_KEYWORD;
    if is_not_name {
        return false;
    }
    let symbol: u64 = *GLOBAL_OF_NAME.add(VALUE as usize);
    return symbol == 0 || *SYMBOL_KIND.add(symbol as usize) == FUNCTION;
}

unsafe fn pattern_variable(place: u64, offset: u64, t: u64, kind: u64) {
    accept_word(W_MUT);
    let name: u64 = new_name();
    let mut found: u64 = t;
    if kind == NO_KIND {
        load_subject(place, offset, t);
    } else {
        emit_subject(place, offset);
        found = pointer_type(kind, t);
    }
    let value: u64 = reserve(size_of(found));
    emit_store_frame(found, value);
    add_symbol(name, LOCAL, found, value);
    // Without a type, it follows the variable that the subject comes from
    *SYMBOL_PARAMETERS.add(SYMBOLS - 1) = UNKNOWN_LET;
}

// number or number..=number
unsafe fn number_pattern(place: u64, offset: u64, t: u64, fail_label: usize) {
    load_subject(place, offset, t);
    emit_push();
    same_type(t, unary(t));
    PLACE = IN_REGISTER;
    emit_pop(1);
    let is_not_range: bool = KIND != SYMBOL || VALUE != with_equal(two(b'.', b'.'));
    if is_not_range {
        emit_compare(two(b'=', b'='), t);
        emit_goto_if_false(fail_label);
        return;
    }
    next();
    emit_compare(two(b'>', b'='), t);
    emit_goto_if_false(fail_label);
    load_subject(place, offset, t);
    emit_push();
    same_type(t, unary(t));
    PLACE = IN_REGISTER;
    emit_pop(1);
    emit_compare(two(b'<', b'='), t);
    emit_goto_if_false(fail_label);
}

// (pattern, pattern, ..) for the fields of a variant
unsafe fn tuple_pattern(place: u64, offset: u64, inside: u64, kind: u64, fail_label: usize) {
    let mut i: u64 = *TYPE_FIELDS.add(inside as usize);
    let end: u64 = i + *TYPE_COUNT.add(inside as usize);
    expect(b'(');
    while !is_symbol(b')') {
        if is_range() {
            next();
            i = end;
            break;
        }
        if i == end {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        patterns(
            place,
            offset + *FIELD_PLACE.add(i as usize),
            *FIELD_TYPE.add(i as usize),
            kind,
            fail_label,
        );
        i = i + 1;
        if !accept(b',') {
            break;
        }
    }
    if i != end {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect(b')');
}

// Type::Variant, with its fields, or Type { fields }
unsafe fn type_pattern(place: u64, offset: u64, t: u64, kind: u64, fail_label: usize) {
    if read_type() != t {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if !is_enum(t) {
        fields_pattern(place, offset, t, kind, fail_label);
        return;
    }
    if !is_path() {
        fail(b"variant expected\0".as_ptr() as *mut u8);
    }
    next();
    let v: usize = find_variant(t, new_name());
    if v == 0 {
        fail(b"unknown variant\0".as_ptr() as *mut u8);
    }
    load_subject(place, offset, U64);
    emit2(0x85AA); // c.mv a1,a0
    emit_number(*VARIANT_VALUE.add(v));
    emit_compare(two(b'=', b'='), U64);
    emit_goto_if_false(fail_label);
    let inside: u64 = *VARIANT_TYPE.add(v);
    if inside == 0 {
        return;
    }
    if !is_tuple(inside) {
        fields_pattern(place, offset, inside, kind, fail_label);
        return;
    }
    // For the place of the fields
    size_of(t);
    tuple_pattern(place, offset, inside, kind, fail_label);
}

// { name, name: pattern, .. }
unsafe fn fields_pattern(place: u64, offset: u64, t: u64, kind: u64, fail_label: usize) {
    let mut read: u64 = 0;
    size_of(t);
    expect(b'{');
    while !is_symbol(b'}') {
        if is_range() {
            next();
            read = *TYPE_COUNT.add(t as usize);
            break;
        }
        let start: usize = TOKEN_START;
        accept_word(W_MUT);
        let i: usize = find_field(t, new_name()) as usize;
        if accept(b':') {
            patterns(
                place,
                offset + *FIELD_PLACE.add(i),
                *FIELD_TYPE.add(i),
                kind,
                fail_label,
            );
        } else {
            rewind(start);
            pattern_variable(
                place,
                offset + *FIELD_PLACE.add(i),
                *FIELD_TYPE.add(i),
                kind,
            );
        }
        read = read + 1;
        if !accept(b',') {
            break;
        }
    }
    if read != *TYPE_COUNT.add(t as usize) {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect(b'}');
}

// Functions and statics

unsafe fn skip_block() {
    let mut depth: u64 = 0;
    while true {
        if KIND == END {
            fail(b"} expected\0".as_ptr() as *mut u8);
        }
        if is_symbol(b'{') {
            depth = depth + 1;
        }
        if is_symbol(b'}') {
            depth = depth - 1;
        }
        next();
        if depth == 0 {
            return;
        }
    }
}

// Go to a symbol that is not inside ( ), [ ] or { }
unsafe fn skip_to(character: u8) {
    let mut depth: u64 = 0;
    while depth > 0 || !is_symbol(character) {
        if KIND == END {
            fail(b"unexpected end\0".as_ptr() as *mut u8);
        }
        if is_opening() {
            depth = depth + 1;
        }
        if is_closing() {
            depth = depth - 1;
        }
        next();
    }
}

// Steps for the items: names of structs and constants, fields, functions and
// statics, then the code

// The items are read once for each of these steps

// Names of the structs and of the enums
static mut READ_NAMES: u64 = 0;
// Their fields and their variants
static mut READ_FIELDS: u64 = 1;
// Types of the functions, values of the statics
static mut READ_FUNCTIONS: u64 = 2;
// Code of the functions. This step is done several times, see compile
static mut WRITE_CODE: u64 = 3;

unsafe fn emit_save(register: u64) {
    let place: u64 = reserve(8);
    emit4((place >> 5 & 127) << 25 | (register + 10) << 20 | 0x43023 | (place & 31) << 7);
    // sd a[register],place(s0)
}

// The parameters are saved in the frame, like variables. For a struct or an
// array, it is an address that is saved first, then the value
unsafe fn copy_large_parameters() {
    let mut i: usize = GLOBALS;
    while i < SYMBOLS {
        let t: u64 = *SYMBOL_TYPE.add(i);
        if is_large(t) {
            emit_frame(0x43503, 0x2B503, *SYMBOL_VALUE.add(i)); // ld a0
            *SYMBOL_VALUE.add(i) = reserve(size_of(t));
            emit_store_frame(t, *SYMBOL_VALUE.add(i));
        }
        i = i + 1;
    }
}

// self, &self, &mut self or name: Type. The result is true for the first three
unsafe fn read_parameter(step: u64, number: u64) -> bool {
    let mut parameter: u64 = W_SELF;
    let mut t: u64 = OWNER;
    let is_self_by_reference: bool = number == 0 && OWNER != 0 && accept(b'&');
    if is_self_by_reference {
        accept_lifetime();
        if accept_word(W_MUT) {
            t = pointer_type(REF_MUT, OWNER);
        } else {
            t = pointer_type(REF, OWNER);
        }
        if !accept_word(W_SELF) {
            fail(b"self expected\0".as_ptr() as *mut u8);
        }
    } else {
        accept_word(W_MUT);
        parameter = new_name();
        let is_plain_parameter: bool = number > 0 || OWNER == 0 || parameter != W_SELF;
        if is_plain_parameter {
            expect(b':');
            t = read_type();
        }
    }
    if number == 8 {
        fail(b"too many parameters\0".as_ptr() as *mut u8);
    }
    if step == READ_FUNCTIONS {
        add_parameter(t);
    } else {
        emit_save(number);
        add_symbol(parameter, LOCAL, t, FRAME);
    }
    return parameter == W_SELF;
}

// The start and the parameters are already done
unsafe fn function_code(symbol: usize) {
    copy_large_parameters();
    LOOP_START = 0;
    DEPTH = 0;
    let t: u64 = block(RESULT);
    let is_result_missing: bool = t == UNIT && RESULT != UNIT;
    if is_result_missing {
        fail(b"return missing in the function before this line\0".as_ptr() as *mut u8);
    }
    if t != NEVER {
        convert(RESULT, t);
    }
    emit_return();
    *SYMBOL_FRAME.add(symbol) = FRAME_SIZE;
}

// Keep the return address and the frame of the caller, then make the new frame
unsafe fn function_start(symbol: usize) {
    *SYMBOL_VALUE.add(symbol) = SIZE as u64;
    emit2(0x1141); // c.addi sp,-16
    emit2(0xE406); // c.sdsp ra,8(sp)
    emit2(0xE022); // c.sdsp s0,0(sp)
    emit2(0x840A); // c.mv s0,sp
    emit_frame(0x40113, 0x28113, 0 - *SYMBOL_FRAME.add(symbol)); // addi sp
}

// (name: type, name: type). The result is true if the first one is self
unsafe fn read_parameters(step: u64) -> bool {
    let mut has_self: bool = false;
    let mut number: u64 = 0;
    expect(b'(');
    while !is_symbol(b')') {
        if read_parameter(step, number) {
            has_self = true;
        }
        number = number + 1;
        if !accept(b',') {
            break;
        }
    }
    expect(b')');
    return has_self;
}

// The parameters are the ones after first in PARAMETER_TYPE
unsafe fn add_function(name: u64, first: u64, has_self: bool) {
    let mut symbol: usize = 0;
    if OWNER == 0 {
        symbol = add_global(name, FUNCTION, RESULT, 0);
    } else {
        symbol = add_method_symbol(name, RESULT);
    }
    *SYMBOL_SELF.add(symbol) = has_self as u64;
    *SYMBOL_PARAMETERS.add(symbol) = first;
    *SYMBOL_COUNT.add(symbol) = PARAMETERS - first;
}

// Read a function. A step before READ_FUNCTIONS only goes over it
unsafe fn function(step: u64) {
    let name: u64 = new_name();
    let first: u64 = PARAMETERS;
    let mut symbol: usize = *GLOBAL_OF_NAME.add(name as usize) as usize;
    if OWNER != 0 {
        symbol = find_method(OWNER, name);
    }
    if step < READ_FUNCTIONS {
        skip_to(b'{');
        skip_block();
        return;
    }
    FRAME = 0;
    FRAME_SIZE = 0;
    if step == WRITE_CODE {
        function_start(symbol);
    }
    accept_lifetimes();
    let has_self: bool = read_parameters(step);
    RESULT = UNIT;
    let has_result: bool = is_symbol_of_two(b'-', b'>');
    if has_result {
        next();
        RESULT = read_type();
    }
    if step == WRITE_CODE {
        function_code(symbol);
        return;
    }
    add_function(name, first, has_self);
    skip_block();
}

unsafe fn impl_item(step: u64) {
    accept_lifetimes();
    if step < READ_FUNCTIONS {
        skip_to(b'{');
        skip_block();
        return;
    }
    let t: u64 = read_type();
    let cannot_have_methods: bool = !is_struct(t) && !is_enum(t);
    if cannot_have_methods {
        fail(b"struct expected\0".as_ptr() as *mut u8);
    }
    OWNER = t;
    expect(b'{');
    while !accept(b'}') {
        SYMBOLS = GLOBALS;
        accept_word(W_PUB);
        accept_word(W_UNSAFE);
        if !accept_word(W_FN) {
            fail(b"fn expected\0".as_ptr() as *mut u8);
        }
        function(step);
    }
    OWNER = 0;
}

unsafe fn struct_item(step: u64) {
    let name: u64 = new_name();
    accept_lifetimes();
    if step == READ_NAMES {
        let t: u64 = new_type();
        // Not 0: the type is a struct
        *TYPE_FIELDS.add(t as usize) = 1;
        add_global(name, STRUCT, t, 0);
    }
    if step != READ_FIELDS {
        skip_block();
        return;
    }
    read_fields(*SYMBOL_TYPE.add(*GLOBAL_OF_NAME.add(name as usize) as usize));
}

unsafe fn add_field(first: u64, name: u64) {
    let has_too_many_fields: bool = FIELDS >= TABLE_MAX || FIELDS - first == 64;
    if has_too_many_fields {
        fail(b"too many fields\0".as_ptr() as *mut u8);
    }
    *FIELD_NAME.add(FIELDS as usize) = name;
    *FIELD_TYPE.add(FIELDS as usize) = read_type();
    FIELDS = FIELDS + 1;
}

// (type, type)
unsafe fn read_tuple(t: u64) {
    let first: u64 = FIELDS;
    expect(b'(');
    while !is_symbol(b')') {
        add_field(first, 0);
        if !accept(b',') {
            break;
        }
    }
    expect(b')');
    if FIELDS == first {
        fail(b"type expected\0".as_ptr() as *mut u8);
    }
    *TYPE_FIELDS.add(t as usize) = first;
    *TYPE_COUNT.add(t as usize) = FIELDS - first;
}

// Name, Name = 3, Name(type) or Name { field: type }. next_number is the number of a variant
// that does not give one. The result is the number of the variant
unsafe fn read_variant(t: usize, next_number: u64) -> u64 {
    let mut number: u64 = next_number;
    let v: usize = VARIANTS as usize;
    if v >= TABLE_MAX as usize {
        fail(b"too many variants\0".as_ptr() as *mut u8);
    }
    let variant: u64 = new_name();
    if find_variant(t as u64, variant) != 0 {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    *VARIANT_NAME.add(v) = variant;
    let has_fields: bool = is_symbol(b'(') || is_symbol(b'{');
    if has_fields {
        let inside: u64 = new_type();
        *VARIANT_TYPE.add(v) = inside;
        *TYPE_INSIDE.add(inside as usize) = 1;
        *TYPE_DATA.add(t) = 1;
        if is_symbol(b'(') {
            read_tuple(inside);
        } else {
            read_fields(inside);
        }
    }
    if accept(b'=') {
        let negative: bool = accept(b'-');
        if KIND != NUMBER {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        number = VALUE;
        if negative {
            number = 0 - number;
        }
        next();
    }
    *VARIANT_VALUE.add(v) = number;
    VARIANTS = VARIANTS + 1;
    *TYPE_COUNT.add(t) = VARIANTS - *TYPE_VARIANTS.add(t);
    return number;
}

// A variant without a number has the one before it, plus 1
unsafe fn enum_item(step: u64) {
    let name: u64 = new_name();
    accept_lifetimes();
    if step == READ_NAMES {
        let t: u64 = new_type();
        // Not 0: the type is an enum
        *TYPE_VARIANTS.add(t as usize) = 1;
        add_global(name, STRUCT, t, 0);
    }
    if step != READ_FIELDS {
        skip_block();
        return;
    }
    let t: usize = *SYMBOL_TYPE.add(*GLOBAL_OF_NAME.add(name as usize) as usize) as usize;
    let mut value: u64 = 0;
    *TYPE_VARIANTS.add(t) = VARIANTS;
    expect(b'{');
    while !is_symbol(b'}') {
        value = read_variant(t, value) + 1;
        if !accept(b',') {
            break;
        }
    }
    expect(b'}');
}

unsafe fn read_fields(t: u64) {
    let first: u64 = FIELDS;
    expect(b'{');
    while !is_symbol(b'}') {
        accept_word(W_PUB);
        let field_name: u64 = new_name();
        let mut i: u64 = first;
        while i < FIELDS {
            if *FIELD_NAME.add(i as usize) == field_name {
                fail(b"field used twice\0".as_ptr() as *mut u8);
            }
            i = i + 1;
        }
        expect(b':');
        add_field(first, field_name);
        if !accept(b',') {
            break;
        }
    }
    expect(b'}');
    *TYPE_FIELDS.add(t as usize) = first;
    *TYPE_COUNT.add(t as usize) = FIELDS - first;
}

// The value of a static is made of numbers only

unsafe fn static_bytes(v: u64, size: u64, place: u64) {
    let mut value: u64 = v;
    let mut i: u64 = 0;
    let is_out_of_place: bool = value != 0 && place + size > STATICS_USED;
    if is_out_of_place {
        STATICS_USED = place + size;
    }
    while i < size {
        *STATIC_BYTES.add((place + i) as usize) = value as u8;
        value = value >> 8;
        i = i + 1;
    }
}

// Write a number, a character or a bool in the bytes of the statics
unsafe fn static_number(t: u64, place: u64) {
    let negative: bool = accept(b'-');
    let mut value: u64 = VALUE;
    let mut found: u64 = INTEGER;
    if KIND == CHARACTER {
        found = U8;
    } else if is_keyword(W_TRUE) || is_keyword(W_FALSE) {
        found = BOOL;
        value = 0;
        if is_keyword(W_TRUE) {
            value = 1;
        }
    } else if KIND != NUMBER {
        fail(b"number expected\0".as_ptr() as *mut u8);
    } else if SUFFIX != INTEGER {
        found = SUFFIX;
    }
    next();
    if accept_word(W_AS) {
        found = read_type();
    }
    same_type(t, found);
    if negative {
        if !is_signed(t) {
            fail(b"wrong type for -\0".as_ptr() as *mut u8);
        }
        if value > 0 {
            check_number(value - 1, t);
        }
        value = 0 - value;
    } else if is_integer(t) {
        check_number(value, t);
    }
    static_bytes(value, size_of(t), place);
}

// [1, 2, 3] or [0; 3]. For the second form, the value is read again for each item
unsafe fn static_array(t: u64, place: u64) {
    let item: u64 = item_type(t);
    let count: u64 = *TYPE_COUNT.add(t as usize);
    let size: u64 = size_of(item);
    let start: usize = TOKEN_START;
    let mut done: u64 = 0;
    while !is_symbol(b']') {
        let has_too_many: bool = done == count && !is_symbol(b';');
        if has_too_many {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        static_value(item, place + multiply(done, size));
        done = done + 1;
        let is_repeated: bool = done == 1 && accept(b';');
        if is_repeated {
            if array_length() != count {
                fail(b"wrong type\0".as_ptr() as *mut u8);
            }
            let end: usize = TOKEN_START;
            // The statics are 0 at the start
            while done < count && STATICS_USED > place {
                rewind(start);
                static_value(item, place + multiply(done, size));
                done = done + 1;
            }
            rewind(end);
            done = count;
            break;
        }
        if !accept(b',') {
            break;
        }
    }
    if done != count {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect(b']');
}

unsafe fn static_struct(t: u64, place: u64) {
    if read_type() != t {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    static_fields(t, place);
}

// The number of the variant is in the first 8 bytes, its fields are at their own places
unsafe fn static_enum(t: u64, place: u64) {
    if read_type() != t {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if !is_path() {
        fail(b"variant expected\0".as_ptr() as *mut u8);
    }
    next();
    let v: usize = find_variant(t, new_name());
    if v == 0 {
        fail(b"unknown variant\0".as_ptr() as *mut u8);
    }
    static_bytes(*VARIANT_VALUE.add(v), 8, place);
    let inside: u64 = *VARIANT_TYPE.add(v);
    if inside == 0 {
        return;
    }
    if !is_tuple(inside) {
        static_fields(inside, place);
        return;
    }
    let mut i: u64 = *TYPE_FIELDS.add(inside as usize);
    let end: u64 = i + *TYPE_COUNT.add(inside as usize);
    expect(b'(');
    while !is_symbol(b')') {
        if i == end {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        static_value(
            *FIELD_TYPE.add(i as usize),
            place + *FIELD_PLACE.add(i as usize),
        );
        i = i + 1;
        if !accept(b',') {
            break;
        }
    }
    if i != end {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect(b')');
}

unsafe fn static_fields(t: u64, place: u64) {
    let first: u64 = *TYPE_FIELDS.add(t as usize);
    let mut seen: u64 = 0;
    let mut read: u64 = 0;
    expect(b'{');
    while !is_symbol(b'}') {
        let i: u64 = find_field(t, new_name());
        if seen >> (i - first) & 1 == 1 {
            fail(b"field used twice\0".as_ptr() as *mut u8);
        }
        seen = seen | 1 << (i - first);
        read = read + 1;
        expect(b':');
        static_value(
            *FIELD_TYPE.add(i as usize),
            place + *FIELD_PLACE.add(i as usize),
        );
        if !accept(b',') {
            break;
        }
    }
    if read != *TYPE_COUNT.add(t as usize) {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect(b'}');
}

unsafe fn static_value(t: u64, place: u64) {
    if is_struct(t) {
        static_struct(t, place);
    } else if is_enum(t) {
        static_enum(t, place);
    } else if !is_array(t) {
        static_number(t, place);
    } else {
        expect(b'[');
        static_array(t, place);
    }
}

unsafe fn static_item(step: u64) {
    if step != READ_FUNCTIONS {
        skip_to(b';');
        next();
        return;
    }
    if !accept_word(W_MUT) {
        fail(b"mut expected\0".as_ptr() as *mut u8);
    }
    let name: u64 = new_name();
    expect(b':');
    let t: u64 = read_type();
    expect(b'=');
    let place: u64 = STATICS;
    STATICS = (STATICS + size_of(t) + 7) >> 3 << 3;
    if STATICS > STATICS_MAX {
        fail(b"statics too big\0".as_ptr() as *mut u8);
    }
    static_value(t, place);
    expect(b';');
    add_global(name, STATIC, t, place);
}

unsafe fn constant_item(step: u64) {
    let name: u64 = new_name();
    if step == READ_NAMES {
        skip_to(b'=');
        next();
        add_global(name, CONSTANT, UNIT, TOKEN_START as u64);
    }
    if step < READ_FUNCTIONS {
        skip_to(b';');
        next();
        return;
    }
    expect(b':');
    let t: u64 = read_type();
    *SYMBOL_TYPE.add(*GLOBAL_OF_NAME.add(name as usize) as usize) = t;
    expect(b'=');
    if step == READ_FUNCTIONS {
        skip_to(b';');
    } else {
        // Only to find errors
        let size: usize = SIZE;
        same_type(t, expression(ANY_LEVEL, t));
        SIZE = size;
    }
    expect(b';');
}

// Read the whole source once for a step
unsafe fn items(step: u64) {
    rewind(0);
    while KIND != END {
        SYMBOLS = GLOBALS;
        FRAME = 0;
        accept_word(W_PUB);
        if accept(b'#') {
            // #[derive(Clone, Copy)] changes nothing here
            expect(b'[');
            skip_to(b']');
            next();
        } else if accept_word(W_STATIC) {
            static_item(step);
        } else if accept_word(W_CONST) {
            constant_item(step);
        } else if accept_word(W_STRUCT) {
            struct_item(step);
        } else if accept_word(W_ENUM) {
            enum_item(step);
        } else if accept_word(W_IMPL) {
            impl_item(step);
        } else {
            accept_word(W_UNSAFE);
            if !accept_word(W_FN) {
                fail(b"fn, static, const, struct, enum or impl expected\0".as_ptr() as *mut u8);
            }
            function(step);
        }
    }
}

unsafe fn measure_types() {
    let mut t: u64 = 0;
    while t < TYPES {
        size_of(t);
        t = t + 1;
    }
}

unsafe fn add_syscall() {
    let mut i: u64 = 0;
    let symbol: usize = add_global(W_SYSCALL, FUNCTION, I64, 0);
    *SYMBOL_COUNT.add(symbol) = 7;
    while i < 7 {
        add_parameter(U64);
        i = i + 1;
    }
}

unsafe fn emit_start() {
    let main: u64 = *GLOBAL_OF_NAME.add(W_ENTRY as usize);
    if main == 0 {
        fail(b"no function entry\0".as_ptr() as *mut u8);
    }
    emit2(0x6502); // c.ldsp a0,0(sp)
    emit2(0x2C); // c.addi4spn a1,sp,8
    emit_call(*SYMBOL_VALUE.add(main as usize));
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

unsafe fn emit_segment(flags: u64, start: u64, address: u64, size: u64, memory: u64) {
    emit4(1); // PT_LOAD
    emit4(flags);
    emit8(start); // p_offset
    emit8(address); // p_vaddr
    emit8(address); // p_paddr
    emit8(size); // p_filesz
    emit8(memory); // p_memsz
    emit8(PAGE_SIZE); // p_align
}

unsafe fn emit_header() {
    let start: u64 = STATICS_START as u64;
    emit4(0x464C457F); // magic
    emit4(0x3010102); // 64-bit, little-endian, version 1, Linux
    emit8(0);
    emit4(0xF30002); // executable, RISC-V
    emit4(1);
    emit8(CODE_ADDRESS + HEADERS_SIZE); // e_entry
    emit8(64); // e_phoff
    emit8(0); // e_shoff
    emit4(1); // e_flags: EF_RISCV_RVC
    emit4(0x380040); // e_ehsize, e_phentsize
    emit8(2); // e_phnum
    emit_segment(5, 0, CODE_ADDRESS, start, start); // read, execute
    let statics_address: u64 = CODE_ADDRESS + PAGE_SIZE + start;
    emit_segment(6, start, statics_address, STATICS_USED, STATICS); // read, write
}

unsafe fn compile() {
    let places: *mut u64 = LABEL_PLACE;
    LABEL_PLACE = LABEL_NEXT;
    LABEL_NEXT = places;
    SIZE = 0;
    LABELS = 0;
    UNKNOWN_LET = 0;
    CHANGED = 0;
    emit_header();
    emit_start();
    items(WRITE_CODE);
    while SIZE & 7 != 0 {
        emit_byte(0);
    }
}

unsafe fn open(path: *mut u8, flags: u64) -> u64 {
    // openat, from the current directory, with the mode 0700
    let fd: i64 = syscall(LINUX_OPEN, (0 - 100) as u64, path as u64, flags, 448, 0, 0);
    if fd < 0 {
        fail(b"cannot open a file\0".as_ptr() as *mut u8);
    }
    return fd as u64;
}

unsafe fn read_source(path: *mut u8) {
    let fd: u64 = open(path, 0);
    let mut size: usize = 0;
    let mut read_now: i64 = 1;
    SOURCE = alloc(SOURCE_SIZE);
    while read_now > 0 {
        read_now = syscall(
            LINUX_READ,
            fd,
            SOURCE.add(size) as u64,
            (SOURCE_MAX - size) as u64,
            0,
            0,
            0,
        );
        if read_now < 0 {
            fail(b"cannot read the input\0".as_ptr() as *mut u8);
        }
        size = size + read_now as usize;
    }
    if size >= SOURCE_MAX {
        fail(b"input too big\0".as_ptr() as *mut u8);
    }
}

unsafe fn write_output(path: *mut u8) {
    let fd: u64 = open(path, 577); // O_WRONLY|O_CREAT|O_TRUNC
    let mut done: usize = 0;
    while done < SIZE {
        let written: i64 = syscall(
            LINUX_WRITE,
            fd,
            CODE.add(done) as u64,
            (SIZE - done) as u64,
            0,
            0,
            0,
        );
        if written <= 0 {
            fail(b"cannot write the output\0".as_ptr() as *mut u8);
        }
        done = done + written as usize;
    }
}

// A number that never needed another type is an i32
unsafe fn set_unknown_types() {
    let mut number: usize = 1;
    while number < TABLE_SIZE {
        if *LET_TYPE.add(number) == INTEGER {
            *LET_TYPE.add(number) = I32;
        }
        number = number + 1;
    }
}

unsafe fn emit_statics() {
    let mut i: usize = 0;
    while i < STATICS_USED as usize {
        emit_byte(*STATIC_BYTES.add(i));
        i = i + 1;
    }
}

// The functions are compiled until no type of a let changes. Then the sizes of the frames
// and the places of the labels are known one time later, so the code is made again
unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    // Read and write, private, without a file, not counted in advance
    HEAP = syscall(LINUX_MMAP, 0, HEAP_SIZE, 3, 0x4022, (0 - 1) as u64, 0) as *mut u8;
    if argc != 3 {
        print(b"usage: rust1 input output\n\0".as_ptr() as *mut u8);
        return 2;
    }
    read_source(*argv.add(1));
    init_names();
    init_tables();
    LABEL_PLACE = alloc_words(LABELS_MAX);
    LABEL_NEXT = alloc_words(LABELS_MAX);
    CODE = alloc(CODE_MAX);
    add_syscall();
    items(READ_NAMES);
    items(READ_FIELDS);
    measure_types();
    items(READ_FUNCTIONS);
    compile();
    while CHANGED != 0 {
        compile();
    }
    set_unknown_types();
    // The sizes of the frames, then the places of the labels
    compile();
    compile();
    STATICS_START = SIZE;
    IS_LAST_TIME = 1;
    compile();
    if SIZE != STATICS_START {
        fail(b"internal error: the size changed\0".as_ptr() as *mut u8);
    }
    emit_statics();
    write_output(*argv.add(2));
    return 0;
}
