// Copyright (C) 2026 Eugenio BAYE

// rust1 for RISC-V Linux. Usage: rust1 input output
// Compiles a part of Rust to an executable. Written in the language of rust0.
//
// Words used in this file:
// - compile_...: a function that reads a piece of the source and writes the instructions that
//   compute it. It returns the type of the value, not the value.
// - emit_...: a function that only writes instructions.
// - a0, a1, sp, s0...: registers of the processor, when the compiled program runs.
// - type_id, and all the names with type: each type has a number, like 1 for u8.
// - expected type: the type that the code around needs. In "let x: u8 = 42", it is u8 for 42.
// - frame: the memory of a function for its variables. s0 has the address of its end, and a
//   frame offset is the distance from s0.
// - token: a word, a number, a text or a symbol of the source.
//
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
// it cannot be used after a loop turn or a return, or after the statement r = &5; that gives it
// to a variable made before. In Rust it stays until the end.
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

// No symbol, no variant, no type, no let, no label: the first one has the number 1
static mut NONE: u64 = 0;

// Memory

static mut MEMORY_SIZE: u64 = 0x8000000;
static mut FREE_MEMORY: *mut u8 = 0 as *mut u8;

// The address of new memory. It contains only zeros, and it is never given back
unsafe fn alloc(bytes_count: u64) -> *mut u8 {
    let start_address: *mut u8 = FREE_MEMORY;
    FREE_MEMORY = address_of_byte(FREE_MEMORY, round_up(bytes_count, 8));
    return start_address;
}

// rust0 has no arrays. A table is the address of its first number, and each number has 8 bytes
unsafe fn alloc_table(numbers_count: u64) -> *mut u64 {
    return alloc(numbers_count << 3) as *mut u64;
}

unsafe fn number_in_table(table: *mut u64, index: u64) -> u64 {
    return *table.add(index as usize);
}

unsafe fn write_in_table(table: *mut u64, index: u64, number: u64) {
    *table.add(index as usize) = number;
}

unsafe fn address_of_byte(start_address: *mut u8, index: u64) -> *mut u8 {
    return start_address.add(index as usize);
}

unsafe fn byte_at(start_address: *mut u8, index: u64) -> u8 {
    return *start_address.add(index as usize);
}

unsafe fn write_byte(start_address: *mut u8, index: u64, byte: u8) {
    *start_address.add(index as usize) = byte;
}

// Count of words in the tables of types, in the tables of labels and in the other tables
static mut TYPES_MAX: u64 = 0x1000;
static mut LABELS_MAX: u64 = 0x40000;
static mut TABLE_SIZE: u64 = 0x10000;
// The last places of a table are not used
static mut TABLE_MAX: u64 = 0xFFF0;
// number & TABLE_MASK is always a place in a table
static mut TABLE_MASK: u64 = 0xFFFF;

// Source and errors

static mut SOURCE_SIZE: u64 = 0x1000000;
// Some zeros stay after the text, they show its end
static mut SOURCE_MAX: u64 = 0xFFFFF0;
static mut SOURCE: *mut u8 = 0 as *mut u8;
static mut SOURCE_POSITION: u64 = 0;

// For a text in memory that ends with a 0, the number of characters before this 0
unsafe fn length_before_zero(text_address: *mut u8) -> u64 {
    let mut length: u64 = 0;
    while byte_at(text_address, length) != 0 {
        length = length + 1;
    }
    return length;
}

// Shows a text that ends with a 0. It goes to the standard error, like all the messages
unsafe fn print(text_address: *mut u8) {
    syscall(
        LINUX_WRITE,
        2,
        text_address as u64,
        length_before_zero(text_address),
        0,
        0,
        0,
    );
}

// rust0 has no multiplication: 8 times the number, plus 2 times the number
unsafe fn times10(number: u64) -> u64 {
    return (number << 3) + (number << 1);
}

// rust0 has no division: count how many times 10 fits in the number. 42 gives 4
unsafe fn divide_by_10(number: u64) -> u64 {
    let mut count: u64 = 0;
    while times10(count + 1) <= number {
        count = count + 1;
    }
    return count;
}

unsafe fn print_character(character: u8) {
    // print stops at the first 0, and new memory contains only zeros
    let character_address: *mut u8 = alloc(2);
    *character_address = character;
    print(character_address);
}

// Shows a number on the screen: the line number of an error, as in "line 42: name expected".
// For 42, it first shows 4, then the last digit, 2
unsafe fn print_number(number: u64) {
    let number_without_last_digit: u64 = divide_by_10(number);
    if number_without_last_digit != 0 {
        print_number(number_without_last_digit);
    }
    let last_digit: u64 = number - times10(number_without_last_digit);
    print_character(b'0' + last_digit as u8);
}

unsafe fn exit(code: u64) {
    syscall(LINUX_EXIT, code, 0, 0, 0, 0, 0);
}

static mut TOKEN_START: u64 = 0;

// Stops the program with a message: "line 42: name expected". The line is the one of the
// current token
unsafe fn fail(message_address: *mut u8) {
    let mut line: u64 = 1;
    let mut i: u64 = 0;
    while i < TOKEN_START {
        if byte_at(SOURCE, i) == b'\n' {
            line = line + 1;
        }
        i = i + 1;
    }
    print(b"line \0".as_ptr() as *mut u8);
    print_number(line);
    print(b": \0".as_ptr() as *mut u8);
    print(message_address);
    print(b"\n\0".as_ptr() as *mut u8);
    exit(1);
}

// Words: each different word of the source has a number, from 1

static mut WORDS_COUNT: u64 = 0;
static mut WORDS_MAX: u64 = 0xC000;
// By number of the word: where it starts in the source, and its count of characters
static mut WORD_ADDRESSES: *mut u64 = 0 as *mut u64;
static mut WORD_LENGTHS: *mut u64 = 0 as *mut u64;
// Boxes with the numbers of the words, to find them. An empty box contains NONE
static mut WORDS_TABLE: *mut u64 = 0 as *mut u64;

unsafe fn is_same_text(left_address: *mut u8, right_address: *mut u8, length: u64) -> bool {
    let mut i: u64 = 0;
    while i < length {
        if byte_at(left_address, i) != byte_at(right_address, i) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

unsafe fn word_in_box(box_number: u64) -> u64 {
    return number_in_table(WORDS_TABLE, box_number);
}

unsafe fn next_box(box_number: u64) -> u64 {
    return box_number + 1 & TABLE_MASK;
}

// The characters of a word give the box where it goes, so a known word is found without a
// comparison with all the others
unsafe fn first_box_to_try(word_address: *mut u8, word_length: u64) -> u64 {
    let mut box_number: u64 = 0;
    let mut i: u64 = 0;
    while i < word_length {
        let character: u8 = byte_at(word_address, i);
        // box_number * 33 + character
        box_number = (box_number << 5) + box_number + character as u64 & TABLE_MASK;
        i = i + 1;
    }
    return box_number;
}

unsafe fn is_same_word(known_word: u64, word_address: *mut u8, word_length: u64) -> bool {
    if number_in_table(WORD_LENGTHS, known_word) != word_length {
        return false;
    }
    let known_address: *mut u8 = number_in_table(WORD_ADDRESSES, known_word) as *mut u8;
    return is_same_text(known_address, word_address, word_length);
}

unsafe fn add_word(box_number: u64, word_address: *mut u8, word_length: u64) -> u64 {
    WORDS_COUNT = WORDS_COUNT + 1;
    if WORDS_COUNT >= WORDS_MAX {
        fail(b"too many names\0".as_ptr() as *mut u8);
    }
    write_in_table(WORDS_TABLE, box_number, WORDS_COUNT);
    write_in_table(WORD_ADDRESSES, WORDS_COUNT, word_address as u64);
    write_in_table(WORD_LENGTHS, WORDS_COUNT, word_length);
    return WORDS_COUNT;
}

// Each different word of the source has a number: 1 for the first one, 2 for the second one...
// Returns the number of this word. If it is the first time that the word is here, it gets a new
// number. So two names are compared as two numbers.
//
// The word is not copied: word_address is where it starts in the source. Its number is in the
// first box, or in one of the next ones if other words were there before
unsafe fn find_or_add_word(word_address: *mut u8, word_length: u64) -> u64 {
    let mut box_number: u64 = first_box_to_try(word_address, word_length);
    while word_in_box(box_number) != NONE {
        let known_word: u64 = word_in_box(box_number);
        if is_same_word(known_word, word_address, word_length) {
            return known_word;
        }
        box_number = next_box(box_number);
    }
    return add_word(box_number, word_address, word_length);
}

// find_or_add_word, for a word that is written in this file and ends with a 0
unsafe fn number_of_word(word_address: *mut u8) -> u64 {
    return find_or_add_word(word_address, length_before_zero(word_address));
}

static mut WORD_FN: u64 = 0;
static mut WORD_LET: u64 = 0;
static mut WORD_MUT: u64 = 0;
static mut WORD_IF: u64 = 0;
static mut WORD_ELSE: u64 = 0;
static mut WORD_WHILE: u64 = 0;
static mut WORD_BREAK: u64 = 0;
static mut WORD_CONTINUE: u64 = 0;
static mut WORD_RETURN: u64 = 0;
static mut WORD_AS: u64 = 0;
static mut WORD_UNSAFE: u64 = 0;
static mut WORD_STATIC: u64 = 0;
static mut WORD_TRUE: u64 = 0;
static mut WORD_FALSE: u64 = 0;
static mut WORD_LOOP: u64 = 0;
static mut WORD_CONST: u64 = 0;
static mut WORD_STRUCT: u64 = 0;
static mut WORD_IMPL: u64 = 0;
static mut WORD_ENUM: u64 = 0;
static mut WORD_MATCH: u64 = 0;
static mut WORD_UNDERSCORE: u64 = 0;
static mut WORD_PUB: u64 = 0;
static mut WORD_IMPL_TYPE: u64 = 0;
static mut LAST_KEYWORD: u64 = 0;
static mut FIRST_TYPE: u64 = 0;
static mut WORD_ENTRY: u64 = 0;
static mut WORD_SYSCALL: u64 = 0;
static mut WORD_ADD: u64 = 0;
static mut WORD_AS_PTR: u64 = 0;
static mut WORD_RAW: u64 = 0;
static mut WORD_LEN: u64 = 0;
static mut WORD_SELF: u64 = 0;
static mut WORD_AS_MUT_PTR: u64 = 0;

unsafe fn init_names() {
    WORD_ADDRESSES = alloc_table(TABLE_SIZE);
    WORD_LENGTHS = alloc_table(TABLE_SIZE);
    WORDS_TABLE = alloc_table(TABLE_SIZE);
    WORD_FN = number_of_word(b"fn\0".as_ptr() as *mut u8);
    WORD_LET = number_of_word(b"let\0".as_ptr() as *mut u8);
    WORD_MUT = number_of_word(b"mut\0".as_ptr() as *mut u8);
    WORD_IF = number_of_word(b"if\0".as_ptr() as *mut u8);
    WORD_ELSE = number_of_word(b"else\0".as_ptr() as *mut u8);
    WORD_WHILE = number_of_word(b"while\0".as_ptr() as *mut u8);
    WORD_BREAK = number_of_word(b"break\0".as_ptr() as *mut u8);
    WORD_CONTINUE = number_of_word(b"continue\0".as_ptr() as *mut u8);
    WORD_RETURN = number_of_word(b"return\0".as_ptr() as *mut u8);
    WORD_AS = number_of_word(b"as\0".as_ptr() as *mut u8);
    WORD_UNSAFE = number_of_word(b"unsafe\0".as_ptr() as *mut u8);
    WORD_STATIC = number_of_word(b"static\0".as_ptr() as *mut u8);
    WORD_TRUE = number_of_word(b"true\0".as_ptr() as *mut u8);
    WORD_FALSE = number_of_word(b"false\0".as_ptr() as *mut u8);
    WORD_LOOP = number_of_word(b"loop\0".as_ptr() as *mut u8);
    WORD_CONST = number_of_word(b"const\0".as_ptr() as *mut u8);
    WORD_STRUCT = number_of_word(b"struct\0".as_ptr() as *mut u8);
    WORD_IMPL = number_of_word(b"impl\0".as_ptr() as *mut u8);
    WORD_ENUM = number_of_word(b"enum\0".as_ptr() as *mut u8);
    WORD_MATCH = number_of_word(b"match\0".as_ptr() as *mut u8);
    WORD_UNDERSCORE = number_of_word(b"_\0".as_ptr() as *mut u8);
    WORD_PUB = number_of_word(b"pub\0".as_ptr() as *mut u8);
    WORD_IMPL_TYPE = number_of_word(b"Self\0".as_ptr() as *mut u8);
    LAST_KEYWORD = WORDS_COUNT;
    WORD_RAW = number_of_word(b"raw\0".as_ptr() as *mut u8);
    WORD_LEN = number_of_word(b"len\0".as_ptr() as *mut u8);
    WORD_SELF = number_of_word(b"self\0".as_ptr() as *mut u8);
    WORD_AS_MUT_PTR = number_of_word(b"as_mut_ptr\0".as_ptr() as *mut u8);
    // In the order of the types
    FIRST_TYPE = number_of_word(b"u8\0".as_ptr() as *mut u8);
    number_of_word(b"u16\0".as_ptr() as *mut u8);
    number_of_word(b"u32\0".as_ptr() as *mut u8);
    number_of_word(b"u64\0".as_ptr() as *mut u8);
    number_of_word(b"usize\0".as_ptr() as *mut u8);
    number_of_word(b"i8\0".as_ptr() as *mut u8);
    number_of_word(b"i16\0".as_ptr() as *mut u8);
    number_of_word(b"i32\0".as_ptr() as *mut u8);
    number_of_word(b"i64\0".as_ptr() as *mut u8);
    number_of_word(b"isize\0".as_ptr() as *mut u8);
    number_of_word(b"bool\0".as_ptr() as *mut u8);
    WORD_ENTRY = number_of_word(b"entry\0".as_ptr() as *mut u8);
    WORD_SYSCALL = number_of_word(b"syscall\0".as_ptr() as *mut u8);
    WORD_ADD = number_of_word(b"add\0".as_ptr() as *mut u8);
    WORD_AS_PTR = number_of_word(b"as_ptr\0".as_ptr() as *mut u8);
}

// Tokens. TOKEN_VALUE is the number of a word, the value of a number or a character,
// or the code of a symbol: first character + second * 256 + third * 65536.
// TOKEN_NUMBER_TYPE is the type written after a number, UNTYPED_NUMBER if there is none.
// For a string, the text is between TOKEN_START + 2 and SOURCE_POSITION - 1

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

static mut TOKEN_END: u64 = 0;
static mut TOKEN_WORD: u64 = 1;
static mut TOKEN_NUMBER: u64 = 2;
static mut TOKEN_CHARACTER: u64 = 3;
static mut TOKEN_STRING: u64 = 4;
static mut TOKEN_SYMBOL: u64 = 5;
static mut TOKEN_KIND: u64 = 0;
static mut TOKEN_VALUE: u64 = 0;
static mut TOKEN_NUMBER_TYPE: u64 = 0;

unsafe fn is_digit(character: u8) -> bool {
    return character >= b'0' && character <= b'9';
}

unsafe fn is_word_character(character: u8) -> bool {
    return is_digit(character)
        || character >= b'a' && character <= b'z'
        || character >= b'A' && character <= b'Z'
        || character == b'_';
}

unsafe fn current_character() -> u8 {
    return byte_at(SOURCE, SOURCE_POSITION);
}

unsafe fn following_character() -> u8 {
    return byte_at(SOURCE, SOURCE_POSITION + 1);
}

// Comments that start with /* can be inside each other
unsafe fn skip_comment() {
    let mut nesting: u64 = 0;
    while true {
        if current_character() == 0 {
            fail(b"comment without end\0".as_ptr() as *mut u8);
        }
        let starts_comment: bool = current_character() == b'/' && following_character() == b'*';
        if starts_comment {
            nesting = nesting + 1;
            SOURCE_POSITION = SOURCE_POSITION + 2;
        } else if current_character() == b'*' && following_character() == b'/' {
            nesting = nesting - 1;
            SOURCE_POSITION = SOURCE_POSITION + 2;
            if nesting == 0 {
                return;
            }
        } else {
            SOURCE_POSITION = SOURCE_POSITION + 1;
        }
    }
}

unsafe fn skip_spaces() {
    while true {
        let character: u8 = current_character();
        let is_space: bool =
            character == b' ' || character == b'\n' || character == b'\t' || character == b'\r';
        if is_space {
            SOURCE_POSITION = SOURCE_POSITION + 1;
        } else if character == b'/' && following_character() == b'/' {
            while current_character() != b'\n' && current_character() != 0 {
                SOURCE_POSITION = SOURCE_POSITION + 1;
            }
        } else if character == b'/' && following_character() == b'*' {
            skip_comment();
        } else {
            return;
        }
    }
}

// The value of a digit: 7 for 7, 10 for a or A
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

// Reads the type written after a number, like u8 in 1u8
unsafe fn read_suffix() {
    let start: u64 = SOURCE_POSITION;
    while is_word_character(current_character()) {
        SOURCE_POSITION = SOURCE_POSITION + 1;
    }
    let suffix_word: u64 =
        find_or_add_word(address_of_byte(SOURCE, start), SOURCE_POSITION - start);
    let is_other_word: bool = suffix_word < FIRST_TYPE || suffix_word >= FIRST_TYPE + 10;
    if is_other_word {
        fail(b"wrong digit\0".as_ptr() as *mut u8);
    }
    TOKEN_NUMBER_TYPE = suffix_word - FIRST_TYPE + 1;
}

// Adds one digit at the end of TOKEN_VALUE: 4, then 2, give 42
unsafe fn add_digit(is_hexadecimal: bool) {
    let digit: u64 = hex_value(current_character());
    let value_before: u64 = TOKEN_VALUE;
    if is_hexadecimal {
        TOKEN_VALUE = (TOKEN_VALUE << 4) + digit;
    } else {
        if digit > 9 {
            fail(b"wrong digit\0".as_ptr() as *mut u8);
        }
        TOKEN_VALUE = times10(TOKEN_VALUE) + digit;
    }
    let is_too_large: bool = value_before >> 61 != 0
        || is_hexadecimal && value_before >> 60 != 0
        || TOKEN_VALUE < value_before << 3;
    if is_too_large {
        fail(b"number too big\0".as_ptr() as *mut u8);
    }
}

unsafe fn read_number() {
    TOKEN_KIND = TOKEN_NUMBER;
    TOKEN_VALUE = 0;
    TOKEN_NUMBER_TYPE = 0;
    let is_hexadecimal: bool = current_character() == b'0' && following_character() == b'x';
    if is_hexadecimal {
        SOURCE_POSITION = SOURCE_POSITION + 2;
    }
    while is_word_character(current_character()) {
        let has_type: bool = current_character() == b'u' || current_character() == b'i';
        if has_type {
            read_suffix();
            return;
        }
        if current_character() != b'_' {
            add_digit(is_hexadecimal);
        }
        SOURCE_POSITION = SOURCE_POSITION + 1;
    }
}

// Reads one character of b"text" or of b'c'. \n is one character here, not two
unsafe fn read_character() -> u8 {
    let character: u8 = current_character();
    if character == 0 {
        fail(b"text without end\0".as_ptr() as *mut u8);
    }
    SOURCE_POSITION = SOURCE_POSITION + 1;
    if character != b'\\' {
        return character;
    }
    let escaped: u8 = current_character();
    SOURCE_POSITION = SOURCE_POSITION + 1;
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

// The code of a symbol of two characters, like == or ->. See TOKEN_VALUE
unsafe fn symbol_of_two(first: u8, second: u8) -> u64 {
    return first as u64 | (second as u64) << 8;
}

// The code of the same symbol with = after it: << gives <<=
unsafe fn symbol_with_equal(symbol: u64) -> u64 {
    return symbol | (b'=' as u64) << 16;
}

// Says if two characters make one symbol, like => or +=
unsafe fn is_symbol_pair(first: u8, second: u8) -> bool {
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

// Reads b'c'
unsafe fn read_character_token() {
    SOURCE_POSITION = SOURCE_POSITION + 2;
    TOKEN_KIND = TOKEN_CHARACTER;
    TOKEN_VALUE = read_character() as u64;
    if current_character() != b'\'' {
        fail(b"' expected\0".as_ptr() as *mut u8);
    }
    SOURCE_POSITION = SOURCE_POSITION + 1;
}

// Reads b"text", only to find its end. compile_text reads it again
unsafe fn read_string() {
    SOURCE_POSITION = SOURCE_POSITION + 2;
    TOKEN_KIND = TOKEN_STRING;
    TOKEN_VALUE = 0;
    while current_character() != b'"' {
        read_character();
    }
    SOURCE_POSITION = SOURCE_POSITION + 1;
}

unsafe fn read_word() {
    TOKEN_KIND = TOKEN_WORD;
    while is_word_character(current_character()) {
        SOURCE_POSITION = SOURCE_POSITION + 1;
    }
    TOKEN_VALUE = find_or_add_word(
        address_of_byte(SOURCE, TOKEN_START),
        SOURCE_POSITION - TOKEN_START,
    );
}

// Reads a symbol of one, two or three characters
unsafe fn read_symbol() {
    let character: u8 = current_character();
    TOKEN_KIND = TOKEN_SYMBOL;
    TOKEN_VALUE = character as u64;
    SOURCE_POSITION = SOURCE_POSITION + 1;
    if !is_symbol_pair(character, current_character()) {
        return;
    }
    TOKEN_VALUE = symbol_of_two(character, current_character());
    SOURCE_POSITION = SOURCE_POSITION + 1;
    let can_have_equal: bool = TOKEN_VALUE == symbol_of_two(b'<', b'<')
        || TOKEN_VALUE == symbol_of_two(b'>', b'>')
        || TOKEN_VALUE == symbol_of_two(b'.', b'.');
    let has_equal_after: bool = can_have_equal && current_character() == b'=';
    if has_equal_after {
        TOKEN_VALUE = symbol_with_equal(TOKEN_VALUE);
        SOURCE_POSITION = SOURCE_POSITION + 1;
    }
}

// Reads the next token of the source. TOKEN_KIND, TOKEN_VALUE and TOKEN_NUMBER_TYPE describe it
unsafe fn read_next_token() {
    skip_spaces();
    TOKEN_START = SOURCE_POSITION;
    let character: u8 = current_character();
    if character == 0 {
        TOKEN_KIND = TOKEN_END;
        TOKEN_VALUE = 0;
    } else if character == b'b' && following_character() == b'\'' {
        read_character_token();
    } else if character == b'b' && following_character() == b'"' {
        read_string();
    } else if is_digit(character) {
        read_number();
    } else if is_word_character(character) {
        read_word();
    } else {
        read_symbol();
    }
}

// Continues from another place of the source, before or after the current one. The token there
// becomes the current token
unsafe fn read_token_at(position: u64) {
    SOURCE_POSITION = position;
    read_next_token();
}

unsafe fn is_symbol(character: u8) -> bool {
    return TOKEN_KIND == TOKEN_SYMBOL && TOKEN_VALUE == character as u64;
}

unsafe fn is_symbol_of_two(first: u8, second: u8) -> bool {
    return TOKEN_KIND == TOKEN_SYMBOL && TOKEN_VALUE == symbol_of_two(first, second);
}

unsafe fn is_opening() -> bool {
    return is_symbol(b'(') || is_symbol(b'[') || is_symbol(b'{');
}

unsafe fn is_closing() -> bool {
    return is_symbol(b')') || is_symbol(b']') || is_symbol(b'}');
}

unsafe fn is_keyword(word: u64) -> bool {
    return TOKEN_KIND == TOKEN_WORD && TOKEN_VALUE == word;
}

// If the current token is this symbol, goes to the next token and returns true
unsafe fn accept_symbol(character: u8) -> bool {
    if !is_symbol(character) {
        return false;
    }
    read_next_token();
    return true;
}

// If the current token is this keyword, goes to the next token and returns true
unsafe fn accept_word(word: u64) -> bool {
    if !is_keyword(word) {
        return false;
    }
    read_next_token();
    return true;
}

// Goes over one &. In &&x the two & are one token, so the second one is read again alone
unsafe fn accept_and() -> bool {
    let is_double_and: bool = is_symbol_of_two(b'&', b'&');
    if is_double_and {
        read_token_at(TOKEN_START + 1);
        return true;
    }
    return accept_symbol(b'&');
}

// Goes over this symbol, or stops with an error like ") expected"
unsafe fn expect_symbol(character: u8) {
    if accept_symbol(character) {
        return;
    }
    // The character, then the ending
    let message_address: *mut u8 = alloc(16);
    let ending_address: *mut u8 = b" expected\0".as_ptr() as *mut u8;
    let ending_length: u64 = length_before_zero(ending_address);
    write_byte(message_address, 0, character);
    let mut i: u64 = 0;
    while i < ending_length {
        write_byte(message_address, i + 1, byte_at(ending_address, i));
        i = i + 1;
    }
    fail(message_address);
}

// Reads a name that is not a keyword, and returns its number
unsafe fn read_name() -> u64 {
    let is_not_name: bool = TOKEN_KIND != TOKEN_WORD || TOKEN_VALUE <= LAST_KEYWORD;
    if is_not_name {
        fail(b"name expected\0".as_ptr() as *mut u8);
    }
    let name: u64 = TOKEN_VALUE;
    read_next_token();
    return name;
}

// Types. UNTYPED_NUMBER is a number that does not have its type yet. The order is the
// one of init_names

static mut UNTYPED_NUMBER: u64 = 0;
// Type of the current impl, 0 outside
static mut IMPL_TYPE: u64 = 0;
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
static mut TYPES_COUNT: u64 = 14;
// For a pointer, the type that it points to + 1. 0 for the other types
static mut TYPE_POINTED_PLUS_1: *mut u64 = 0 as *mut u64;
// For an array, the type of its items + 1, and their count
static mut TYPE_ITEM_PLUS_1: *mut u64 = 0 as *mut u64;
static mut TYPE_PARTS_COUNT: *mut u64 = 0 as *mut u64;
// For a struct, its first field, from 1, and TYPE_PARTS_COUNT is their count
static mut TYPE_FIRST_FIELD: *mut u64 = 0 as *mut u64;
static mut TYPE_SIZE: *mut u64 = 0 as *mut u64;
static mut TYPE_ALIGN: *mut u64 = 0 as *mut u64;
// For an enum, its first variant, from 1, and TYPE_PARTS_COUNT is their count. A value
// is the number of the variant, and 1 in TYPE_HAS_DATA says that fields can follow
static mut TYPE_FIRST_VARIANT: *mut u64 = 0 as *mut u64;
static mut TYPE_HAS_DATA: *mut u64 = 0 as *mut u64;
static mut VARIANTS_COUNT: u64 = 1;
static mut VARIANT_NAME: *mut u64 = 0 as *mut u64;
static mut VARIANT_NUMBER: *mut u64 = 0 as *mut u64;
// The fields of a variant are a struct, that starts after the number. 0 if none
static mut VARIANT_FIELDS_TYPE: *mut u64 = 0 as *mut u64;
// 1 if the struct is a variant
static mut TYPE_IS_VARIANT: *mut u64 = 0 as *mut u64;
// The name of a field without a name is 0
static mut FIELDS_COUNT: u64 = 1;
static mut FIELD_NAME: *mut u64 = 0 as *mut u64;
static mut FIELD_TYPE: *mut u64 = 0 as *mut u64;
static mut FIELD_OFFSET: *mut u64 = 0 as *mut u64;

unsafe fn new_type() -> u64 {
    if TYPES_COUNT >= TYPES_MAX {
        fail(b"too many types\0".as_ptr() as *mut u8);
    }
    TYPES_COUNT = TYPES_COUNT + 1;
    return TYPES_COUNT - 1;
}

// Kinds of pointers
static mut RAW_MUT: u64 = 0;
static mut RAW_CONST: u64 = 1;
static mut REF_MUT: u64 = 2;
static mut REF: u64 = 3;
// The place given by a range, before &
static mut NO_POINTER_KIND: u64 = 4;
static mut TYPE_POINTER_KIND: *mut u64 = 0 as *mut u64;
// For a slice, the type of its items + 1. The value is an address and a count
static mut TYPE_SLICE_ITEM_PLUS_1: *mut u64 = 0 as *mut u64;

// What the tables say about a type, a field or a variant

// The count of the items of an array, of the fields of a struct or of the variants of an enum
unsafe fn parts_count_of(type_id: u64) -> u64 {
    return number_in_table(TYPE_PARTS_COUNT, type_id);
}

unsafe fn pointer_kind_of(type_id: u64) -> u64 {
    return number_in_table(TYPE_POINTER_KIND, type_id);
}

unsafe fn first_field_of(struct_type: u64) -> u64 {
    return number_in_table(TYPE_FIRST_FIELD, struct_type);
}

unsafe fn first_variant_of(enum_type: u64) -> u64 {
    return number_in_table(TYPE_FIRST_VARIANT, enum_type);
}

unsafe fn name_of_field(field: u64) -> u64 {
    return number_in_table(FIELD_NAME, field);
}

unsafe fn type_of_field(field: u64) -> u64 {
    return number_in_table(FIELD_TYPE, field);
}

// Bytes between the start of the struct and the field
unsafe fn offset_of_field(field: u64) -> u64 {
    return number_in_table(FIELD_OFFSET, field);
}

unsafe fn name_of_variant(variant: u64) -> u64 {
    return number_in_table(VARIANT_NAME, variant);
}

unsafe fn number_of_variant(variant: u64) -> u64 {
    return number_in_table(VARIANT_NUMBER, variant);
}

// The fields of a variant are like a struct. NONE if it has no fields
unsafe fn fields_type_of_variant(variant: u64) -> u64 {
    return number_in_table(VARIANT_FIELDS_TYPE, variant);
}

// The number of the type "pointer to this type". It is made if it does not exist yet, so the
// same type always has the same number
unsafe fn pointer_type(pointer_kind: u64, pointed_type_id: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES_COUNT {
        let is_same_pointer: bool = number_in_table(TYPE_POINTED_PLUS_1, i) == pointed_type_id + 1
            && pointer_kind_of(i) == pointer_kind;
        if is_same_pointer {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    write_in_table(TYPE_POINTED_PLUS_1, i, pointed_type_id + 1);
    write_in_table(TYPE_POINTER_KIND, i, pointer_kind);
    return i;
}

// The type *mut T
unsafe fn pointer_to(pointed_type_id: u64) -> u64 {
    return pointer_type(RAW_MUT, pointed_type_id);
}

// The type &[T] or &mut [T]. As for pointer_type, it is made only one time
unsafe fn slice_type(pointer_kind: u64, item_type_id: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES_COUNT {
        let is_same_slice: bool = number_in_table(TYPE_SLICE_ITEM_PLUS_1, i) == item_type_id + 1
            && pointer_kind_of(i) == pointer_kind;
        if is_same_slice {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    write_in_table(TYPE_SLICE_ITEM_PLUS_1, i, item_type_id + 1);
    write_in_table(TYPE_POINTER_KIND, i, pointer_kind);
    return i;
}

unsafe fn is_slice(type_id: u64) -> bool {
    return number_in_table(TYPE_SLICE_ITEM_PLUS_1, type_id) != 0;
}

unsafe fn is_reference(type_id: u64) -> bool {
    return is_pointer(type_id) && pointer_kind_of(type_id) >= REF_MUT;
}

// The type [T; count]. As for pointer_type, it is made only one time
unsafe fn array_of(item_type_id: u64, count: u64) -> u64 {
    let mut i: u64 = 0;
    while i < TYPES_COUNT {
        let is_same_array: bool =
            number_in_table(TYPE_ITEM_PLUS_1, i) == item_type_id + 1 && parts_count_of(i) == count;
        if is_same_array {
            return i;
        }
        i = i + 1;
    }
    i = new_type();
    write_in_table(TYPE_ITEM_PLUS_1, i, item_type_id + 1);
    write_in_table(TYPE_PARTS_COUNT, i, count);
    return i;
}

unsafe fn is_array(type_id: u64) -> bool {
    return number_in_table(TYPE_ITEM_PLUS_1, type_id) != 0;
}

unsafe fn is_struct(type_id: u64) -> bool {
    return first_field_of(type_id) != 0;
}

unsafe fn is_enum(type_id: u64) -> bool {
    return first_variant_of(type_id) != 0;
}

// Says if a value of this type is too large for a register: a0 then has its address
unsafe fn is_large(type_id: u64) -> bool {
    if number_in_table(TYPE_HAS_DATA, type_id) == 1 {
        return true;
    }
    return is_array(type_id) || is_struct(type_id) || is_slice(type_id);
}

// Says if the type contains no UNTYPED_NUMBER. An array of numbers can be waiting for the type
// of its items until the last time
unsafe fn is_known(type_id: u64) -> bool {
    let is_list: bool = is_array(type_id) || is_slice(type_id);
    if is_list {
        return is_known(item_type(type_id));
    }
    if is_pointer(type_id) {
        return is_known(pointed_type(type_id));
    }
    return type_id != UNTYPED_NUMBER;
}

// For [T; 3] or &[T], the type T
unsafe fn item_type(type_id: u64) -> u64 {
    if is_slice(type_id) {
        return number_in_table(TYPE_SLICE_ITEM_PLUS_1, type_id) - 1;
    }
    if !is_array(type_id) {
        fail(b"array expected\0".as_ptr() as *mut u8);
    }
    return number_in_table(TYPE_ITEM_PLUS_1, type_id) - 1;
}

unsafe fn is_pointer(type_id: u64) -> bool {
    return number_in_table(TYPE_POINTED_PLUS_1, type_id) != 0;
}

// For &T or *mut T, the type T
unsafe fn pointed_type(type_id: u64) -> u64 {
    if !is_pointer(type_id) {
        fail(b"pointer expected\0".as_ptr() as *mut u8);
    }
    return number_in_table(TYPE_POINTED_PLUS_1, type_id) - 1;
}

unsafe fn is_integer(type_id: u64) -> bool {
    return type_id <= ISIZE;
}

unsafe fn is_signed(type_id: u64) -> bool {
    return type_id == UNTYPED_NUMBER || type_id >= I8 && type_id <= ISIZE;
}

// The size of a number or of an address is 1 << size_shift bytes: 0 for u8, 3 for u64
unsafe fn size_shift(type_id: u64) -> u64 {
    if type_id == BOOL {
        return 0;
    }
    let is_unsigned_type: bool = type_id >= U8 && type_id < U8 + 3;
    if is_unsigned_type {
        return type_id - U8;
    }
    let is_signed_type: bool = type_id >= I8 && type_id < I8 + 3;
    if is_signed_type {
        return type_id - I8;
    }
    return 3;
}

unsafe fn bits_of_type(type_id: u64) -> u64 {
    return 8 << size_shift(type_id);
}

// Stops if a number is too large for its type, like 300 for u8
unsafe fn check_number(number: u64, type_id: u64) {
    let mut largest_number: u64 = !0 >> 64 - bits_of_type(type_id);
    if is_signed(type_id) {
        largest_number = largest_number >> 1;
    }
    let does_not_fit: bool = type_id != UNTYPED_NUMBER && number > largest_number;
    if does_not_fit {
        fail(b"number too big\0".as_ptr() as *mut u8);
    }
}

// Stops if the two types are different, and returns the type. A number without a type takes the
// type of the other one: for "x + 1", if x is a u8, 1 becomes a u8 too
unsafe fn same_type(first: u64, second: u64) -> u64 {
    let is_accepted: bool = first == second || second == NEVER;
    if is_accepted {
        return first;
    }
    if first == NEVER {
        return second;
    }
    let becomes_second: bool = first == UNTYPED_NUMBER && is_integer(second);
    if becomes_second {
        return second;
    }
    let becomes_first: bool = second == UNTYPED_NUMBER && is_integer(first);
    if becomes_first {
        return first;
    }
    let are_same_pointers: bool = is_pointer(first)
        && is_pointer(second)
        && pointer_kind_of(first) == pointer_kind_of(second);
    if are_same_pointers {
        let pointer_kind: u64 = pointer_kind_of(first);
        let inside_type: u64 = same_type(pointed_type(first), pointed_type(second));
        return pointer_type(pointer_kind, inside_type);
    }
    let are_same_arrays: bool =
        is_array(first) && is_array(second) && parts_count_of(first) == parts_count_of(second);
    if are_same_arrays {
        let item_type_id: u64 = same_type(item_type(first), item_type(second));
        return array_of(item_type_id, parts_count_of(first));
    }
    fail(b"wrong type\0".as_ptr() as *mut u8);
    return 0;
}

// Symbols: functions, statics and constants first, then the variables of the function

static mut SYMBOL_LOCAL: u64 = 1;
static mut SYMBOL_FUNCTION: u64 = 2;
static mut SYMBOL_STATIC: u64 = 3;
static mut SYMBOL_CONSTANT: u64 = 4;
static mut SYMBOL_STRUCT_OR_ENUM: u64 = 5;
static mut SYMBOLS_COUNT: u64 = 1;
static mut GLOBALS_COUNT: u64 = 1;
static mut SYMBOL_NAME: *mut u64 = 0 as *mut u64;
static mut SYMBOL_KIND: *mut u64 = 0 as *mut u64;
// Type of a variable, or of the result of a function
static mut SYMBOL_TYPE: *mut u64 = 0 as *mut u64;
// Place in the frame, address in the file, place in the statics or, for a
// constant, the place of its value in the source
static mut SYMBOL_VALUE: *mut u64 = 0 as *mut u64;
// First parameter in PARAMETER_TYPE, and count. For a variable, number of its let
static mut SYMBOL_FIRST_PARAMETER: *mut u64 = 0 as *mut u64;
static mut SYMBOL_PARAMETERS_COUNT: *mut u64 = 0 as *mut u64;
// For a function of an impl, its type, and 1 if it starts with self
static mut SYMBOL_IMPL_TYPE: *mut u64 = 0 as *mut u64;
static mut SYMBOL_HAS_SELF: *mut u64 = 0 as *mut u64;
static mut PARAMETERS_COUNT: u64 = 0;
static mut PARAMETER_TYPE: *mut u64 = 0 as *mut u64;
// Size of the frame of a function, found the last time
static mut SYMBOL_FRAME_SIZE: *mut u64 = 0 as *mut u64;
// Function, static, constant or struct of each name, NONE if there is none
static mut GLOBAL_OF_NAME: *mut u64 = 0 as *mut u64;
// Bytes of the statics. The zeros at the end are not in the file
static mut STATICS_SIZE: u64 = 0;
static mut STATICS_SIZE_IN_FILE: u64 = 0;
static mut STATICS_SIZE_MAX: u64 = 0x1800000;
static mut STATIC_BYTES: *mut u8 = 0 as *mut u8;
// Type of each let without a type. UNTYPED_NUMBER while it is not known: when the
// variable is used as another type, HAS_NEW_LET_TYPE asks to compile again with it
// The number of a let comes from its place in the source
static mut LET_SOURCE_POSITION: *mut u64 = 0 as *mut u64;
static mut LETS_COUNT: u64 = 0;
static mut LET_TYPE: *mut u64 = 0 as *mut u64;
static mut HAS_NEW_LET_TYPE: u64 = 0;

unsafe fn init_tables() {
    TYPE_POINTED_PLUS_1 = alloc_table(TYPES_MAX);
    SYMBOL_NAME = alloc_table(TABLE_SIZE);
    SYMBOL_KIND = alloc_table(TABLE_SIZE);
    SYMBOL_TYPE = alloc_table(TABLE_SIZE);
    SYMBOL_VALUE = alloc_table(TABLE_SIZE);
    SYMBOL_FIRST_PARAMETER = alloc_table(TABLE_SIZE);
    SYMBOL_PARAMETERS_COUNT = alloc_table(TABLE_SIZE);
    PARAMETER_TYPE = alloc_table(TABLE_SIZE);
    GLOBAL_OF_NAME = alloc_table(TABLE_SIZE);
    STATIC_BYTES = alloc(STATICS_SIZE_MAX);
    SYMBOL_FRAME_SIZE = alloc_table(TABLE_SIZE);
    TYPE_ITEM_PLUS_1 = alloc_table(TYPES_MAX);
    TYPE_POINTER_KIND = alloc_table(TYPES_MAX);
    TYPE_SLICE_ITEM_PLUS_1 = alloc_table(TYPES_MAX);
    SYMBOL_IMPL_TYPE = alloc_table(TABLE_SIZE);
    SYMBOL_HAS_SELF = alloc_table(TABLE_SIZE);
    TYPE_PARTS_COUNT = alloc_table(TYPES_MAX);
    TYPE_FIRST_FIELD = alloc_table(TYPES_MAX);
    TYPE_SIZE = alloc_table(TYPES_MAX);
    TYPE_FIRST_VARIANT = alloc_table(TYPES_MAX);
    TYPE_HAS_DATA = alloc_table(TYPES_MAX);
    TYPE_IS_VARIANT = alloc_table(TYPES_MAX);
    VARIANT_NAME = alloc_table(TABLE_SIZE);
    VARIANT_NUMBER = alloc_table(TABLE_SIZE);
    VARIANT_FIELDS_TYPE = alloc_table(TABLE_SIZE);
    TYPE_ALIGN = alloc_table(TYPES_MAX);
    FIELD_NAME = alloc_table(TABLE_SIZE);
    FIELD_TYPE = alloc_table(TABLE_SIZE);
    FIELD_OFFSET = alloc_table(TABLE_SIZE);
    LET_TYPE = alloc_table(TABLE_SIZE);
    LET_SOURCE_POSITION = alloc_table(TABLE_SIZE);
}

// What the tables say about a symbol, a parameter, a let or a label

unsafe fn name_of_symbol(symbol: u64) -> u64 {
    return number_in_table(SYMBOL_NAME, symbol);
}

unsafe fn kind_of_symbol(symbol: u64) -> u64 {
    return number_in_table(SYMBOL_KIND, symbol);
}

unsafe fn type_of_symbol(symbol: u64) -> u64 {
    return number_in_table(SYMBOL_TYPE, symbol);
}

unsafe fn value_of_symbol(symbol: u64) -> u64 {
    return number_in_table(SYMBOL_VALUE, symbol);
}

unsafe fn first_parameter_of(function_symbol: u64) -> u64 {
    return number_in_table(SYMBOL_FIRST_PARAMETER, function_symbol);
}

unsafe fn parameters_count_of(function_symbol: u64) -> u64 {
    return number_in_table(SYMBOL_PARAMETERS_COUNT, function_symbol);
}

// A variable has no parameters, so this place contains the number of its let
unsafe fn let_of_variable(variable_symbol: u64) -> u64 {
    return number_in_table(SYMBOL_FIRST_PARAMETER, variable_symbol);
}

unsafe fn impl_type_of(function_symbol: u64) -> u64 {
    return number_in_table(SYMBOL_IMPL_TYPE, function_symbol);
}

unsafe fn has_self(function_symbol: u64) -> bool {
    return number_in_table(SYMBOL_HAS_SELF, function_symbol) == 1;
}

unsafe fn frame_size_of(function_symbol: u64) -> u64 {
    return number_in_table(SYMBOL_FRAME_SIZE, function_symbol);
}

// The function, static, constant or struct with this name. NONE if there is none
unsafe fn global_with_name(name: u64) -> u64 {
    return number_in_table(GLOBAL_OF_NAME, name);
}

unsafe fn type_of_parameter(parameter: u64) -> u64 {
    return number_in_table(PARAMETER_TYPE, parameter);
}

unsafe fn type_of_let(let_number: u64) -> u64 {
    return number_in_table(LET_TYPE, let_number);
}

unsafe fn position_of_let(let_number: u64) -> u64 {
    return number_in_table(LET_SOURCE_POSITION, let_number);
}

unsafe fn add_symbol(name: u64, kind: u64, type_id: u64, value: u64) -> u64 {
    if SYMBOLS_COUNT >= TABLE_MAX {
        fail(b"too many symbols\0".as_ptr() as *mut u8);
    }
    write_in_table(SYMBOL_NAME, SYMBOLS_COUNT, name);
    write_in_table(SYMBOL_KIND, SYMBOLS_COUNT, kind);
    write_in_table(SYMBOL_TYPE, SYMBOLS_COUNT, type_id);
    write_in_table(SYMBOL_VALUE, SYMBOLS_COUNT, value);
    write_in_table(SYMBOL_IMPL_TYPE, SYMBOLS_COUNT, 0);
    SYMBOLS_COUNT = SYMBOLS_COUNT + 1;
    return SYMBOLS_COUNT - 1;
}

unsafe fn add_global(name: u64, kind: u64, type_id: u64, value: u64) -> u64 {
    if global_with_name(name) != NONE {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    let symbol: u64 = add_symbol(name, kind, type_id, value);
    write_in_table(GLOBAL_OF_NAME, name, symbol);
    GLOBALS_COUNT = SYMBOLS_COUNT;
    return symbol;
}

// Finds a function in impl blocks: for Point::new, "new" for the type Point. NONE if there is none
unsafe fn find_method(owner: u64, name: u64) -> u64 {
    let mut i: u64 = GLOBALS_COUNT;
    while i > 1 {
        i = i - 1;
        let is_method_of_owner: bool = name_of_symbol(i) == name && impl_type_of(i) == owner;
        if is_method_of_owner {
            return i;
        }
    }
    return NONE;
}

unsafe fn add_method_symbol(name: u64, type_id: u64) -> u64 {
    if find_method(IMPL_TYPE, name) != NONE {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    let symbol: u64 = add_symbol(name, SYMBOL_FUNCTION, type_id, 0);
    write_in_table(SYMBOL_IMPL_TYPE, symbol, IMPL_TYPE);
    GLOBALS_COUNT = SYMBOLS_COUNT;
    return symbol;
}

unsafe fn add_parameter(type_id: u64) {
    if PARAMETERS_COUNT >= TABLE_MAX {
        fail(b"too many parameters\0".as_ptr() as *mut u8);
    }
    write_in_table(PARAMETER_TYPE, PARAMETERS_COUNT, type_id);
    PARAMETERS_COUNT = PARAMETERS_COUNT + 1;
}

// Finds a variable of the current function, or something that the whole program can use
unsafe fn find_symbol(name: u64) -> u64 {
    let mut i: u64 = SYMBOLS_COUNT;
    while i > GLOBALS_COUNT {
        i = i - 1;
        if name_of_symbol(i) == name {
            return i;
        }
    }
    let symbol: u64 = global_with_name(name);
    if symbol == NONE {
        fail(b"unknown name\0".as_ptr() as *mut u8);
    }
    return symbol;
}

// Remembers the type of a let that had none. The code before it used the wrong type, so the
// whole program is compiled again, see entry
unsafe fn set_let_type(let_number: u64, type_id: u64) {
    write_in_table(LET_TYPE, let_number, type_id);
    HAS_NEW_LET_TYPE = 1;
}

// Sizes, and types in the source

// left * right. rust0 has no multiplication: add left one time for each bit of right that is 1,
// at the place of this bit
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
static mut MEASURE_DEPTH: u64 = 0;

unsafe fn set_size_and_alignment(type_id: u64, size: u64, align: u64) {
    write_in_table(TYPE_SIZE, type_id, size);
    write_in_table(TYPE_ALIGN, type_id, align);
}

unsafe fn measure_array(type_id: u64) {
    let item_type_id: u64 = item_type(type_id);
    let item_size: u64 = size_of(item_type_id);
    let items_count: u64 = parts_count_of(type_id);
    // The first two conditions make sure that the multiplication does not overflow
    let is_too_large: bool = item_size > TYPE_SIZE_MAX
        || items_count > TYPE_SIZE_MAX
        || multiply(item_size, items_count) > TYPE_SIZE_MAX;
    if is_too_large {
        fail(b"type too big\0".as_ptr() as *mut u8);
    }
    set_size_and_alignment(
        type_id,
        multiply(item_size, items_count),
        align_of(item_type_id),
    );
}

// An enum with data has 8 bytes for the number of its variant, then the fields of the variant.
// Its size is the one of the largest variant
unsafe fn measure_enum(type_id: u64) {
    let mut largest_size: u64 = 0;
    let mut i: u64 = first_variant_of(type_id);
    let end_of_variants: u64 = i + parts_count_of(type_id);
    while i < end_of_variants {
        let inside_type: u64 = fields_type_of_variant(i);
        let is_inside_larger: bool = inside_type != NONE && size_of(inside_type) > largest_size;
        if is_inside_larger {
            largest_size = size_of(inside_type);
        }
        i = i + 1;
    }
    set_size_and_alignment(type_id, largest_size, 8);
}

// The next position that is a multiple of alignment, a power of 2: 13 and 8 give 16
unsafe fn round_up(position: u64, align: u64) -> u64 {
    return (position + align - 1) & 0 - align;
}

// Finds the place of each field. An address must be a multiple of the alignment of its type, so
// some bytes can be lost between two fields
unsafe fn measure_struct(type_id: u64) {
    let mut size: u64 = 0;
    let mut align: u64 = 1;
    let is_variant: bool = number_in_table(TYPE_IS_VARIANT, type_id) == 1;
    if is_variant {
        // The number of the variant is before its fields
        size = 8;
        align = 8;
    }
    let mut i: u64 = first_field_of(type_id);
    let end_of_fields: u64 = i + parts_count_of(type_id);
    while i < end_of_fields {
        let field_type: u64 = type_of_field(i);
        let field_align: u64 = align_of(field_type);
        if field_align > align {
            align = field_align;
        }
        let field_offset: u64 = round_up(size, field_align);
        write_in_table(FIELD_OFFSET, i, field_offset);
        size = field_offset + size_of(field_type);
        i = i + 1;
    }
    size = round_up(size, align);
    if size > TYPE_SIZE_MAX {
        fail(b"type too big\0".as_ptr() as *mut u8);
    }
    set_size_and_alignment(type_id, size, align);
}

// Computes the size and the alignment of a type, one time only
unsafe fn measure_type(type_id: u64) {
    let is_already_measured: bool = number_in_table(TYPE_ALIGN, type_id) != 0;
    if is_already_measured {
        return;
    }
    MEASURE_DEPTH = MEASURE_DEPTH + 1;
    if MEASURE_DEPTH > 100 {
        fail(b"type that contains itself\0".as_ptr() as *mut u8);
    }
    if is_array(type_id) {
        measure_array(type_id);
    } else if is_slice(type_id) {
        // An address and a count
        set_size_and_alignment(type_id, 16, 8);
    } else if is_enum(type_id) {
        measure_enum(type_id);
    } else {
        measure_struct(type_id);
    }
    MEASURE_DEPTH = MEASURE_DEPTH - 1;
}

unsafe fn size_of(type_id: u64) -> u64 {
    if !is_large(type_id) {
        return 1 << size_shift(type_id);
    }
    measure_type(type_id);
    return number_in_table(TYPE_SIZE, type_id);
}

unsafe fn align_of(type_id: u64) -> u64 {
    if !is_large(type_id) {
        return 1 << size_shift(type_id);
    }
    measure_type(type_id);
    return number_in_table(TYPE_ALIGN, type_id);
}

// Reads the length of an array type: a number, or the name of a constant that is only a number
unsafe fn read_array_length() -> u64 {
    if TOKEN_KIND == TOKEN_WORD {
        let symbol: u64 = find_symbol(read_name());
        let source_end: u64 = TOKEN_START;
        if kind_of_symbol(symbol) != SYMBOL_CONSTANT {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        read_token_at(value_of_symbol(symbol));
        let length: u64 = read_array_length();
        if !is_symbol(b';') {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        read_token_at(source_end);
        return length;
    }
    if TOKEN_KIND != TOKEN_NUMBER {
        fail(b"number expected\0".as_ptr() as *mut u8);
    }
    let length: u64 = TOKEN_VALUE;
    read_next_token();
    return length;
}

// Reads the end of an array type, after the type of its items: "; 3]"
unsafe fn read_array_type_end(item_type_id: u64) -> u64 {
    expect_symbol(b';');
    let count: u64 = read_array_length();
    expect_symbol(b']');
    return array_of(item_type_id, count);
}

// Goes over 'a. Lifetimes change nothing here
unsafe fn accept_lifetime() {
    if accept_symbol(b'\'') {
        read_next_token();
    }
}

// Goes over <'a, 'b>
unsafe fn accept_lifetimes() {
    if !accept_symbol(b'<') {
        return;
    }
    while is_symbol(b'\'') {
        accept_lifetime();
        if !accept_symbol(b',') {
            break;
        }
    }
    expect_symbol(b'>');
}

// Reads the type after *: const T or mut T
unsafe fn read_raw_pointer_type() -> u64 {
    if accept_word(WORD_CONST) {
        return pointer_type(RAW_CONST, read_type());
    }
    if !accept_word(WORD_MUT) {
        fail(b"mut expected\0".as_ptr() as *mut u8);
    }
    return pointer_to(read_type());
}

// Reads the type after &: T, mut T, [T] or [T; 3]
unsafe fn read_reference_type() -> u64 {
    accept_lifetime();
    let mut pointer_kind: u64 = REF;
    if accept_word(WORD_MUT) {
        pointer_kind = REF_MUT;
    }
    if !accept_symbol(b'[') {
        return pointer_type(pointer_kind, read_type());
    }
    let item_type_id: u64 = read_type();
    if accept_symbol(b']') {
        return slice_type(pointer_kind, item_type_id);
    }
    return pointer_type(pointer_kind, read_array_type_end(item_type_id));
}

// Reads a type: u8, *mut T, &T, &[T], [T; 3], Self or the name of a struct or of an enum.
// The first types have their numbers in the order of init_names
unsafe fn read_type() -> u64 {
    if accept_symbol(b'[') {
        return read_array_type_end(read_type());
    }
    let is_own_name: bool = TOKEN_KIND == TOKEN_WORD && TOKEN_VALUE > LAST_KEYWORD;
    if is_own_name {
        let symbol: u64 = global_with_name(TOKEN_VALUE);
        let is_known_struct: bool =
            symbol != NONE && kind_of_symbol(symbol) == SYMBOL_STRUCT_OR_ENUM;
        if is_known_struct {
            read_next_token();
            accept_lifetimes();
            return type_of_symbol(symbol);
        }
    }
    if accept_symbol(b'*') {
        return read_raw_pointer_type();
    }
    if accept_and() {
        return read_reference_type();
    }
    let is_owner_name: bool = is_keyword(WORD_IMPL_TYPE) && IMPL_TYPE != NONE;
    if is_owner_name {
        read_next_token();
        return IMPL_TYPE;
    }
    let is_not_type: bool =
        TOKEN_KIND != TOKEN_WORD || TOKEN_VALUE < FIRST_TYPE || TOKEN_VALUE > FIRST_TYPE + 10;
    if is_not_type {
        fail(b"type expected\0".as_ptr() as *mut u8);
    }
    let type_id: u64 = TOKEN_VALUE - FIRST_TYPE + 1;
    read_next_token();
    return type_id;
}

// Output. The statics follow the code in the file, but they are loaded one page further, to
// be in other pages than the code
static mut CODE_ADDRESS: u64 = 0x10000;
static mut PAGE_SIZE: u64 = 0x1000;
// The ELF header has 64 bytes, then there are two program headers of 56 bytes
static mut HEADERS_SIZE: u64 = 176;

static mut CODE: *mut u8 = 0 as *mut u8;
static mut CODE_SIZE: u64 = 0;
static mut CODE_SIZE_MAX: u64 = 0x2000000;
static mut STATICS_START: u64 = 0;
static mut LABELS_COUNT: u64 = 0;
// Places found the last time, and places found now. A part can be compiled again
// at another place, so the places are only used the next time
static mut LABEL_POSITION_LAST_TIME: *mut u64 = 0 as *mut u64;
static mut LABEL_POSITION_THIS_TIME: *mut u64 = 0 as *mut u64;

unsafe fn emit_byte(byte: u8) {
    if CODE_SIZE >= CODE_SIZE_MAX {
        fail(b"program too big\0".as_ptr() as *mut u8);
    }
    write_byte(CODE, CODE_SIZE, byte);
    CODE_SIZE = CODE_SIZE + 1;
}

unsafe fn emit_2_bytes(bytes: u64) {
    emit_byte(bytes as u8);
    emit_byte((bytes >> 8) as u8);
}

unsafe fn emit_4_bytes(bytes: u64) {
    emit_2_bytes(bytes);
    emit_2_bytes(bytes >> 16);
}

unsafe fn emit_8_bytes(bytes: u64) {
    emit_4_bytes(bytes);
    emit_4_bytes(bytes >> 32);
}

unsafe fn fits_in_12_bits(number: i64) -> bool {
    return number >= 0 - 2048 && number < 2048;
}

// An instruction has no space for a number of 32 bits, so the number is cut in two. The second
// instruction adds the low 12 bits. They have a sign, from -2048 to 2047
unsafe fn low_12_bits(number: u64) -> u64 {
    return (number & 0xFFF) << 20;
}

// The first instruction gives the rest of the number. 0x800 corrects the sign of the low part
unsafe fn high_20_bits(number: u64) -> u64 {
    return (number + 0x800) >> 12 << 12;
}

// Writes the instructions that put a number in a0. A small number needs a shorter instruction
unsafe fn emit_number(number: u64) {
    let signed_number: i64 = number as i64;
    let fits_in_6_bits: bool = signed_number >= 0 - 32 && signed_number < 32;
    if fits_in_6_bits {
        emit_2_bytes(0x4501 | (number & 31) << 2 | (number >> 5 & 1) << 12); // c.li a0,n
    } else if fits_in_12_bits(signed_number) {
        emit_4_bytes(low_12_bits(number) | 0x513); // addi a0,x0,n
    } else if signed_number >= 0 - 0x7FFFFFFF && signed_number < 0x7FFFF800 {
        emit_4_bytes(high_20_bits(number) | 0x537); // lui a0
        emit_4_bytes(low_12_bits(number) | 0x5051B); // addiw a0,a0
    } else {
        emit_number(((signed_number + 0x800) >> 12) as u64);
        emit_4_bytes(0xC51513); // slli a0,a0,12
        emit_4_bytes(low_12_bits(number) | 0x50513); // addi a0,a0
    }
}

// Count of the values saved on the stack
static mut STACK_DEPTH: u64 = 0;

// Saves a0 on the stack
unsafe fn emit_push() {
    STACK_DEPTH = STACK_DEPTH + 1;
    emit_2_bytes(0x1161); // c.addi sp,-8
    emit_2_bytes(0xE02A); // c.sdsp a0,0(sp)
}

// Takes back the last value saved on the stack. It goes in the register a0 + argument_register
unsafe fn emit_pop(argument_register: u64) {
    STACK_DEPTH = STACK_DEPTH - 1;
    emit_2_bytes(0x6502 + (argument_register << 7)); // c.ldsp a[register],0(sp)
    emit_2_bytes(0x121); // c.addi sp,8
}

// Writes an instruction that uses a place of the frame. The caller gives the instruction in two
// forms: the near one uses s0, and the far one uses t0, for a place at more than 2048 bytes
unsafe fn emit_with_frame_offset(near_instruction: u64, far_instruction: u64, frame_offset: u64) {
    if fits_in_12_bits(frame_offset as i64) {
        emit_4_bytes(low_12_bits(frame_offset) | near_instruction);
    } else {
        emit_4_bytes(high_20_bits(frame_offset) | 0x2B7); // lui t0
        emit_4_bytes(0x8282B3); // add t0,t0,s0
        emit_4_bytes(low_12_bits(frame_offset) | far_instruction);
    }
}

// The addresses are only right when the code is made for the last time
static mut IS_LAST_TIME: u64 = 0;

// Jumps inside a function, 1 MiB at most. The distance is cut in 4 pieces, in the order that
// the instruction jal needs. The register keeps the address after the jump, 0 for none
unsafe fn emit_jump(register: u64, target_position: u64) {
    let distance: u64 = target_position - CODE_SIZE;
    let is_too_far: bool = IS_LAST_TIME == 1 && distance + 0x100000 >= 0x200000;
    if is_too_far {
        fail(b"this function is too long\0".as_ptr() as *mut u8);
    }
    let distance_bits: u64 = (distance >> 20 & 1) << 31
        | (distance >> 1 & 0x3FF) << 21
        | (distance >> 11 & 1) << 20
        | (distance >> 12 & 0xFF) << 12;
    emit_4_bytes(distance_bits | register << 7 | 0x6F); // jal
}

// Calls a function. It can be anywhere in the file
unsafe fn emit_call(target_position: u64) {
    let distance: u64 = target_position - CODE_SIZE;
    emit_4_bytes(high_20_bits(distance) | 0x97); // auipc ra
    emit_4_bytes(low_12_bits(distance) | 0x80E7); // jalr ra,ra
}

// Puts in a0 the address of something in the file
unsafe fn emit_address(target_position: u64) {
    let distance: u64 = target_position - CODE_SIZE;
    emit_4_bytes(high_20_bits(distance) | 0x517); // auipc a0
    emit_4_bytes(low_12_bits(distance) | 0x50513); // addi a0,a0
}

// A label is a place in the code where a jump can go. It is made before its position is known
unsafe fn new_label() -> u64 {
    LABELS_COUNT = LABELS_COUNT + 1;
    if LABELS_COUNT >= LABELS_MAX {
        fail(b"too many labels\0".as_ptr() as *mut u8);
    }
    return LABELS_COUNT;
}

// The label is here
unsafe fn set_label(label: u64) {
    write_in_table(LABEL_POSITION_THIS_TIME, label, CODE_SIZE);
}

unsafe fn position_of_label(label: u64) -> u64 {
    return number_in_table(LABEL_POSITION_LAST_TIME, label);
}

unsafe fn emit_goto(label: u64) {
    emit_jump(0, position_of_label(label));
}

unsafe fn emit_goto_if_false(label: u64) {
    emit_2_bytes(0xE119); // c.bnez a0,6
    emit_goto(label);
}

unsafe fn emit_goto_if_true(label: u64) {
    emit_2_bytes(0xC119); // c.beqz a0,6
    emit_goto(label);
}

// Expressions

// Where the last compiled value is, when the program runs. A variable stays in the frame until
// its value is needed: for &x or x = 1, only its place is needed

// The value is in a0
static mut IN_REGISTER_A0: u64 = 0;
// In memory, and a0 is its address
static mut AT_ADDRESS: u64 = 1;
// In the frame, at VALUE_FRAME_OFFSET
static mut IN_FRAME: u64 = 2;
static mut VALUE_LOCATION: u64 = 0;
static mut VALUE_FRAME_OFFSET: u64 = 0;
// Number of the let of the last variable without a type, 0 if there was none.
// There is none when the source is read for the last time
static mut UNKNOWN_LET: u64 = 0;
// Count of the operators with two sides
static mut OPERATORS_COUNT: u64 = 0;
static mut CONSTANT_DEPTH: u64 = 0;

// The bits that say the size and the sign, in the instructions that read memory
unsafe fn load_instruction_bits(type_id: u64) -> u64 {
    let mut load_kind: u64 = size_shift(type_id);
    let needs_unsigned_load: bool = load_kind < 3 && !is_signed(type_id);
    if needs_unsigned_load {
        load_kind = load_kind + 4;
    }
    return load_kind << 12;
}

// The last value can be in memory, see VALUE_LOCATION. Puts it in a0. For a large type, a0 gets
// the address of the value
unsafe fn emit_load(type_id: u64) {
    if is_large(type_id) {
        if VALUE_LOCATION == IN_FRAME {
            emit_load_address();
        }
        VALUE_LOCATION = IN_REGISTER_A0;
        return;
    }
    if VALUE_LOCATION == AT_ADDRESS {
        emit_4_bytes(0x50503 + load_instruction_bits(type_id)); // lb a0,0(a0)
    }
    if VALUE_LOCATION == IN_FRAME {
        emit_with_frame_offset(
            0x40503 + load_instruction_bits(type_id),
            0x28503 + load_instruction_bits(type_id),
            VALUE_FRAME_OFFSET,
        );
    }
    VALUE_LOCATION = IN_REGISTER_A0;
}

// Puts in a0 the address of the last value, which must be in memory: 1 = 2 is an error
unsafe fn emit_load_address() {
    if VALUE_LOCATION == IN_REGISTER_A0 {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    if VALUE_LOCATION == IN_FRAME {
        emit_with_frame_offset(0x40513, 0x28513, VALUE_FRAME_OFFSET); // addi a0
    }
    VALUE_LOCATION = AT_ADDRESS;
}

// Copies bytes from the address a1 to the address a0. Each step copies 1 << step_shift bytes
unsafe fn emit_copy(size: u64, step_shift: u64) {
    if size == 0 {
        return;
    }
    emit_2_bytes(0x872A); // c.mv a4,a0
    emit_number(size);
    emit_4_bytes(0xE50633); // add a2,a0,a4
    emit_4_bytes(0x58683 + (step_shift << 12)); // lb a3,0(a1)
    emit_4_bytes(0xD70023 + (step_shift << 12)); // sb a3,0(a4)
    emit_4_bytes(1 << step_shift << 20 | 0x58593); // addi a1,a1
    emit_4_bytes(1 << step_shift << 20 | 0x70713); // addi a4,a4
    emit_4_bytes(0xFEC768E3); // bltu a4,a2,-16
}

// The alignment of a type is 1 << align_shift bytes
unsafe fn align_shift(type_id: u64) -> u64 {
    let mut shift: u64 = 0;
    while 1 << shift < align_of(type_id) {
        shift = shift + 1;
    }
    return shift;
}

// Writes a value to the address a0. The value is in a1, or at the address a1 for a large type
unsafe fn emit_store(type_id: u64) {
    if is_large(type_id) {
        emit_copy(size_of(type_id), align_shift(type_id));
    } else {
        emit_4_bytes(0xB50023 + (size_shift(type_id) << 12)); // sb a1,0(a0)
    }
}

unsafe fn emit_frame_address(frame_offset: u64) {
    emit_with_frame_offset(0x40513, 0x28513, frame_offset); // addi a0
}

// Writes a0 in the frame
unsafe fn emit_store_frame(type_id: u64, frame_offset: u64) {
    emit_2_bytes(0x85AA); // c.mv a1,a0
    emit_frame_address(frame_offset);
    emit_store(type_id);
}

// Keep some bytes in the frame, until the end of the statement or of the block
static mut FRAME_OFFSET: u64 = 0;
static mut FRAME_SIZE: u64 = 0;

// Keeps some bytes in the frame of the function. Returns their place, a distance from s0. It is
// negative because the frame is under s0
unsafe fn reserve_in_frame(size: u64) -> u64 {
    FRAME_OFFSET = FRAME_OFFSET - ((size + 7) >> 3 << 3);
    if 0 - FRAME_OFFSET > FRAME_SIZE {
        FRAME_SIZE = 0 - FRAME_OFFSET;
    }
    if FRAME_SIZE > 0x40000000 {
        fail(b"frame too big\0".as_ptr() as *mut u8);
    }
    return FRAME_OFFSET;
}

// A large value in a0 is only an address, and the bytes there can change later. Copies them to
// a new place, and puts this place in a0. Does nothing for a small value
unsafe fn emit_copy_to_frame(type_id: u64) {
    if !is_large(type_id) {
        return;
    }
    let frame_offset: u64 = reserve_in_frame(size_of(type_id));
    emit_store_frame(type_id, frame_offset);
    emit_frame_address(frame_offset);
}

// Makes a slice in the frame: the address of the items is in a1, and their count in a2. Then a0
// is the address of the slice
unsafe fn emit_slice() {
    emit_frame_address(reserve_in_frame(16));
    emit_2_bytes(0xE10C); // c.sd a1,0(a0)
    emit_2_bytes(0xE510); // c.sd a2,8(a0)
}

// Makes a slice from the reference to an array that is in a0. If a0 is already a slice, only
// the types are compared
unsafe fn emit_slice_of_array(slice_type_id: u64, given_type: u64) -> u64 {
    if is_slice(given_type) {
        let item_type_id: u64 = same_type(item_type(slice_type_id), item_type(given_type));
        return slice_type(pointer_kind_of(slice_type_id), item_type_id);
    }
    let array_type_id: u64 = pointed_type(given_type);
    same_type(item_type(slice_type_id), item_type(array_type_id));
    if !is_array(array_type_id) {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    emit_2_bytes(0x85AA); // c.mv a1,a0
    emit_number(parts_count_of(array_type_id));
    emit_2_bytes(0x862A); // c.mv a2,a0
    emit_slice();
    return slice_type_id;
}

// Makes sure that the value in a0 can be used where another type is needed, and returns the
// type that it has then. Like Rust, it accepts:
// - &mut T for &T, and a reference for a pointer
// - &&T for &T: the instructions go through the first reference
// - &[T; 3] for &[T]: the instructions make a slice
unsafe fn convert_value(needed_type: u64, given_type: u64) -> u64 {
    let mut current_type: u64 = given_type;
    // Go through references to references
    while is_reference(current_type)
        && (is_slice(needed_type)
            || is_reference(needed_type) && !is_reference(pointed_type(needed_type)))
    {
        let inside_type: u64 = pointed_type(current_type);
        let mut pointer_kind: u64 = pointer_kind_of(current_type);
        let is_plain_inside: bool = !is_reference(inside_type) && !is_slice(inside_type);
        if is_plain_inside {
            break;
        }
        if pointer_kind_of(inside_type) == REF {
            pointer_kind = REF;
        }
        if is_slice(inside_type) {
            // The address of a slice is also its value
            current_type = slice_type(pointer_kind, item_type(inside_type));
        } else {
            emit_2_bytes(0x6108); // c.ld a0,0(a0)
            current_type = pointer_type(pointer_kind, pointed_type(inside_type));
        }
    }
    let is_to_slice: bool =
        is_slice(needed_type) && (is_slice(current_type) || is_reference(current_type));
    let has_no_change: bool = needed_type == current_type
        || !is_to_slice && (!is_pointer(needed_type) || !is_pointer(current_type));
    if has_no_change {
        return same_type(needed_type, current_type);
    }
    let needed_pointer_kind: u64 = pointer_kind_of(needed_type);
    let current_pointer_kind: u64 = pointer_kind_of(current_type);
    let is_allowed: bool = needed_pointer_kind == current_pointer_kind
        || current_pointer_kind == REF_MUT
        || needed_pointer_kind == RAW_CONST;
    if !is_allowed {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if is_to_slice {
        return emit_slice_of_array(needed_type, current_type);
    }
    let new_pointed_type: u64 = same_type(pointed_type(needed_type), pointed_type(current_type));
    return pointer_type(needed_pointer_kind, new_pointed_type);
}

// Compiles a call, from "(". The arguments are saved on the stack one after the other, then they
// go in a0, a1, a2... For a.f(b), a is already on the stack: arguments_on_stack is 1
unsafe fn compile_call(symbol: u64, arguments_on_stack: u64) -> u64 {
    let first_parameter: u64 = first_parameter_of(symbol);
    let parameters_count: u64 = parameters_count_of(symbol);
    let mut argument: u64 = arguments_on_stack;
    expect_symbol(b'(');
    while !is_symbol(b')') {
        if argument >= parameters_count {
            fail(b"too many arguments\0".as_ptr() as *mut u8);
        }
        let parameter_type: u64 = type_of_parameter(first_parameter + argument);
        convert_value(
            parameter_type,
            compile_expression(ANY_LEVEL, parameter_type),
        );
        emit_copy_to_frame(parameter_type);
        emit_push();
        argument = argument + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    if argument != parameters_count {
        fail(b"missing argument\0".as_ptr() as *mut u8);
    }
    expect_symbol(b')');
    while argument > 0 {
        argument = argument - 1;
        emit_pop(argument);
    }
    emit_call(value_of_symbol(symbol));
    VALUE_LOCATION = IN_REGISTER_A0;
    // The result is under the stack, nothing used the stack yet
    emit_copy_to_frame(type_of_symbol(symbol));
    return type_of_symbol(symbol);
}

// Compiles b"text". The bytes of the text are inside the code. The jump goes over them, and it
// gives their address: it is the address after the jump
unsafe fn compile_text() -> u64 {
    let text_end: u64 = SOURCE_POSITION - 1;
    let label_after_text: u64 = new_label();
    emit_jump(10, position_of_label(label_after_text));
    let text_start: u64 = CODE_SIZE;
    SOURCE_POSITION = TOKEN_START + 2;
    while SOURCE_POSITION < text_end {
        emit_byte(read_character());
    }
    let text_size: u64 = CODE_SIZE - text_start;
    if CODE_SIZE & 1 == 1 {
        emit_byte(0);
    }
    set_label(label_after_text);
    read_token_at(text_end + 1);
    return pointer_type(REF, array_of(U8, text_size));
}

// The type of a number: the one written after it, then the expected one if it is for numbers.
// UNTYPED_NUMBER if nothing gives a type
unsafe fn type_of_number(number: u64, written_type: u64, expected_type: u64) -> u64 {
    let mut type_id: u64 = UNTYPED_NUMBER;
    if is_integer(expected_type) {
        type_id = expected_type;
    }
    if written_type != UNTYPED_NUMBER {
        type_id = written_type;
    }
    check_number(number, type_id);
    return type_id;
}

// Compiles the name of a constant. Its value is read and compiled again each time
unsafe fn compile_constant(symbol: u64) -> u64 {
    let constant_type: u64 = type_of_symbol(symbol);
    let source_end: u64 = TOKEN_START;
    CONSTANT_DEPTH = CONSTANT_DEPTH + 1;
    if CONSTANT_DEPTH > 100 {
        fail(b"constant that uses itself\0".as_ptr() as *mut u8);
    }
    read_token_at(value_of_symbol(symbol));
    same_type(constant_type, compile_expression(ANY_LEVEL, constant_type));
    CONSTANT_DEPTH = CONSTANT_DEPTH - 1;
    read_token_at(source_end);
    return constant_type;
}

// Compiles the name of a variable. If its let has no type yet, the expected type becomes the
// type of the let
unsafe fn compile_variable(symbol: u64, expected_type: u64) -> u64 {
    let variable_type: u64 = type_of_symbol(symbol);
    VALUE_LOCATION = IN_FRAME;
    VALUE_FRAME_OFFSET = value_of_symbol(symbol);
    if variable_type != UNTYPED_NUMBER {
        return variable_type;
    }
    UNKNOWN_LET = let_of_variable(symbol);
    let is_type_free: bool = expected_type == UNTYPED_NUMBER || !is_integer(expected_type);
    if is_type_free {
        return variable_type;
    }
    set_let_type(UNKNOWN_LET, expected_type);
    return expected_type;
}

// Compiles what follows Type:: a variant, or a call of a function of its impl
unsafe fn compile_path(owner_type: u64) -> u64 {
    let name: u64 = read_name();
    let variant: u64 = find_variant(owner_type, name);
    if variant != NONE {
        return compile_variant(owner_type, variant);
    }
    let symbol: u64 = find_method(owner_type, name);
    if symbol == NONE {
        fail(b"unknown function\0".as_ptr() as *mut u8);
    }
    return compile_call(symbol, 0);
}

// The symbol :: is here
unsafe fn is_path_separator() -> bool {
    return is_symbol_of_two(b':', b':');
}

// Compiles Name { field: value }, after the name. The fields can be in any order
unsafe fn compile_struct(struct_type: u64) -> u64 {
    let frame_offset: u64 = reserve_in_frame(size_of(struct_type));
    compile_struct_fields(struct_type, frame_offset);
    emit_frame_address(frame_offset);
    VALUE_LOCATION = IN_REGISTER_A0;
    return struct_type;
}

// Compiles { a: 1, b: 2 } and writes each field at its place, from frame_offset
unsafe fn compile_struct_fields(struct_type: u64, frame_offset: u64) {
    let first_field: u64 = first_field_of(struct_type);
    let fields_count: u64 = parts_count_of(struct_type);
    let mut seen_fields: u64 = 0;
    let mut read_count: u64 = 0;
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        let source_start: u64 = TOKEN_START;
        let field: u64 = find_field(struct_type, read_name());
        if seen_fields >> (field - first_field) & 1 == 1 {
            fail(b"field used twice\0".as_ptr() as *mut u8);
        }
        seen_fields = seen_fields | 1 << (field - first_field);
        read_count = read_count + 1;
        // A field alone is also the name of a variable
        if !accept_symbol(b':') {
            read_token_at(source_start);
        }
        let field_type: u64 = type_of_field(field);
        convert_value(field_type, compile_expression(ANY_LEVEL, field_type));
        emit_store_frame(field_type, frame_offset + offset_of_field(field));
        if !accept_symbol(b',') {
            break;
        }
    }
    if read_count != fields_count {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect_symbol(b'}');
}

// Compiles (value, value) for a variant, and writes each field at its place
unsafe fn compile_tuple_fields(struct_type: u64, frame_offset: u64) {
    let mut field: u64 = first_field_of(struct_type);
    let end_of_fields: u64 = field + parts_count_of(struct_type);
    expect_symbol(b'(');
    while !is_symbol(b')') {
        if field == end_of_fields {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        let field_type: u64 = type_of_field(field);
        convert_value(field_type, compile_expression(ANY_LEVEL, field_type));
        emit_store_frame(field_type, frame_offset + offset_of_field(field));
        field = field + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    if field != end_of_fields {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect_symbol(b')');
}

unsafe fn has_fields_without_names(type_id: u64) -> bool {
    return parts_count_of(type_id) != 0 && name_of_field(first_field_of(type_id)) == 0;
}

// Finds a variant of an enum from its name. NONE if there is none
unsafe fn find_variant(enum_type: u64, name: u64) -> u64 {
    if !is_enum(enum_type) {
        return 0;
    }
    let mut variant: u64 = first_variant_of(enum_type);
    let end_of_variants: u64 = variant + parts_count_of(enum_type);
    while variant < end_of_variants {
        if name_of_variant(variant) == name {
            return variant;
        }
        variant = variant + 1;
    }
    return NONE;
}

// Compiles a variant, after its name. Without data, it is only the number of the variant
unsafe fn compile_variant(enum_type: u64, variant: u64) -> u64 {
    let fields_type: u64 = fields_type_of_variant(variant);
    emit_number(number_of_variant(variant));
    VALUE_LOCATION = IN_REGISTER_A0;
    if !is_large(enum_type) {
        return enum_type;
    }
    let frame_offset: u64 = reserve_in_frame(size_of(enum_type));
    emit_store_frame(U64, frame_offset);
    if fields_type != NONE {
        if has_fields_without_names(fields_type) {
            compile_tuple_fields(fields_type, frame_offset);
        } else {
            compile_struct_fields(fields_type, frame_offset);
        }
    }
    emit_frame_address(frame_offset);
    VALUE_LOCATION = IN_REGISTER_A0;
    return enum_type;
}

// Finds a field of a struct from its name
unsafe fn find_field(struct_type: u64, name: u64) -> u64 {
    if !is_struct(struct_type) {
        fail(b"struct expected\0".as_ptr() as *mut u8);
    }
    let mut field: u64 = first_field_of(struct_type);
    let end_of_fields: u64 = field + parts_count_of(struct_type);
    while field < end_of_fields {
        if name_of_field(field) == name {
            return field;
        }
        field = field + 1;
    }
    fail(b"unknown field\0".as_ptr() as *mut u8);
    return 0;
}

// Compiles the first item of an array. If nothing gives a type to its number, it is an i32
unsafe fn compile_first_item(expected_type: u64) -> u64 {
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let value_type: u64 = compile_expression(ANY_LEVEL, expected_type);
    let is_item_known: bool = value_type != UNTYPED_NUMBER || UNKNOWN_LET != NONE;
    if is_item_known {
        return value_type;
    }
    forget_code_and_go_back(
        source_start,
        code_size_before,
        labels_before,
        stack_depth_before,
    );
    return compile_expression(ANY_LEVEL, I32);
}

// Compiles the end of [value; count]. The value is in a0
unsafe fn compile_repeated_items(item_type_id: u64) -> u64 {
    let items_count: u64 = read_array_length();
    expect_symbol(b']');
    let array_type: u64 = array_of(item_type_id, items_count);
    let frame_offset: u64 = reserve_in_frame(size_of(array_type));
    if items_count > 0 {
        emit_store_frame(item_type_id, frame_offset);
        // Each step copies what the steps before wrote
        emit_frame_address(frame_offset);
        emit_2_bytes(0x85AA); // c.mv a1,a0
        emit_frame_address(frame_offset + size_of(item_type_id));
        let copied_size: u64 = multiply(size_of(item_type_id), items_count - 1);
        emit_copy(copied_size, align_shift(item_type_id));
    }
    emit_frame_address(frame_offset);
    return array_type;
}

// Compiles the items of [value, value], when their type and their count are known
unsafe fn compile_listed_items(item_type_id: u64, items_count: u64) -> u64 {
    let array_type: u64 = array_of(item_type_id, items_count);
    let frame_offset: u64 = reserve_in_frame(size_of(array_type));
    let mut i: u64 = 0;
    while i < items_count {
        convert_value(item_type_id, compile_expression(ANY_LEVEL, item_type_id));
        let item_offset: u64 = multiply(i, size_of(item_type_id));
        emit_store_frame(item_type_id, frame_offset + item_offset);
        accept_symbol(b',');
        i = i + 1;
    }
    expect_symbol(b']');
    emit_frame_address(frame_offset);
    return array_type;
}

// Compiles an array, after "[". The source is read two times for a list of values: the first
// time only gives the type and the count of the items
unsafe fn compile_array(expected_type: u64) -> u64 {
    let mut expected_item_type: u64 = UNTYPED_NUMBER;
    let is_list_wanted: bool = is_array(expected_type) || is_slice(expected_type);
    if is_list_wanted {
        expected_item_type = item_type(expected_type);
    }
    if accept_symbol(b']') {
        if !is_list_wanted {
            fail(b"unknown type\0".as_ptr() as *mut u8);
        }
        return array_of(expected_item_type, 0);
    }
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let mut item_type_id: u64 = compile_first_item(expected_item_type);
    if expected_item_type != UNTYPED_NUMBER {
        item_type_id = convert_value(expected_item_type, item_type_id);
    }
    if item_type_id == UNIT {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if accept_symbol(b';') {
        return compile_repeated_items(item_type_id);
    }
    // Count the items, then compile them again
    let mut items_count: u64 = 1;
    while accept_symbol(b',') {
        if is_symbol(b']') {
            break;
        }
        item_type_id = convert_value(item_type_id, compile_expression(ANY_LEVEL, item_type_id));
        items_count = items_count + 1;
    }
    forget_code_and_go_back(
        source_start,
        code_size_before,
        labels_before,
        stack_depth_before,
    );
    return compile_listed_items(item_type_id, items_count);
}

// Compiles Name { ... } or Name::something, after the name
unsafe fn compile_struct_or_path(owner_type: u64) -> u64 {
    if !is_path_separator() {
        if !is_struct(owner_type) {
            fail(b"struct expected\0".as_ptr() as *mut u8);
        }
        return compile_struct(owner_type);
    }
    read_next_token();
    return compile_path(owner_type);
}

// After "(", says if what is before ")" is only a place in memory, like *p or a.b[1]. Then
// &mut (a.b) is the address of a.b and not of a copy
unsafe fn is_place_until_end() -> bool {
    let source_start: u64 = TOKEN_START;
    let mut nesting: u64 = 0;
    let mut is_place: bool = true;
    while accept_symbol(b'*') {}
    while is_place && (nesting > 0 || !is_symbol(b')')) {
        let is_part: bool =
            TOKEN_KIND == TOKEN_WORD && TOKEN_VALUE > LAST_KEYWORD || TOKEN_KIND == TOKEN_NUMBER;
        if is_opening() {
            nesting = nesting + 1;
        } else if is_closing() {
            nesting = nesting - 1;
        } else if nesting == 0 && !is_part && !is_symbol(b'.') || TOKEN_KIND == TOKEN_END {
            is_place = false;
        }
        read_next_token();
    }
    read_token_at(source_start);
    return is_place;
}

unsafe fn starts_literal() -> bool {
    return TOKEN_KIND != TOKEN_WORD || is_keyword(WORD_TRUE) || is_keyword(WORD_FALSE);
}

// Compiles a number, a character, a text, true or false
unsafe fn compile_literal(expected_type: u64) -> u64 {
    let token_value: u64 = TOKEN_VALUE;
    let written_type: u64 = TOKEN_NUMBER_TYPE;
    if TOKEN_KIND == TOKEN_NUMBER {
        read_next_token();
        emit_number(token_value);
        return type_of_number(token_value, written_type, expected_type);
    }
    if TOKEN_KIND == TOKEN_CHARACTER {
        read_next_token();
        emit_number(token_value);
        return U8;
    }
    if TOKEN_KIND == TOKEN_STRING {
        return compile_text();
    }
    if accept_word(WORD_TRUE) {
        emit_number(1);
        return BOOL;
    }
    if accept_word(WORD_FALSE) {
        emit_number(0);
        return BOOL;
    }
    fail(b"name expected\0".as_ptr() as *mut u8);
    return 0;
}

// Compiles a name: a call, a static, a constant, a struct, an enum or a variable
unsafe fn compile_name(expected_type: u64) -> u64 {
    let symbol: u64 = find_symbol(read_name());
    let kind: u64 = kind_of_symbol(symbol);
    if kind == SYMBOL_FUNCTION {
        return compile_call(symbol, 0);
    }
    if kind == SYMBOL_STATIC {
        emit_address(STATICS_START + PAGE_SIZE + value_of_symbol(symbol));
        VALUE_LOCATION = AT_ADDRESS;
        return type_of_symbol(symbol);
    }
    if kind == SYMBOL_CONSTANT {
        return compile_constant(symbol);
    }
    if kind == SYMBOL_STRUCT_OR_ENUM {
        return compile_struct_or_path(type_of_symbol(symbol));
    }
    return compile_variable(symbol, expected_type);
}

// Compiles ( ), after "("
unsafe fn compile_parentheses(expected_type: u64) -> u64 {
    let mut value_type: u64 = UNIT;
    if is_place_until_end() {
        value_type = compile_value_with_prefixes(expected_type);
    } else {
        value_type = compile_expression(ANY_LEVEL, expected_type);
    }
    expect_symbol(b')');
    return value_type;
}

// Compiles one piece of an expression, without what is before and after it: in "a + 42", it is
// called for "a", then for "42". The first token is enough to know what the piece is
unsafe fn compile_one_value(expected_type: u64) -> u64 {
    VALUE_LOCATION = IN_REGISTER_A0;
    if starts_block_or_exit() {
        let block_type: u64 = compile_block_or_exit(expected_type);
        VALUE_LOCATION = IN_REGISTER_A0;
        // In "{ 1 } as u8", 1 is an i32 and not a u8, like a number with an operator. So this
        // counts as an operator, see compile_operand
        OPERATORS_COUNT = OPERATORS_COUNT + 1;
        return block_type;
    }
    if accept_symbol(b'(') {
        return compile_parentheses(expected_type);
    }
    if accept_symbol(b'[') {
        let array_type: u64 = compile_array(expected_type);
        VALUE_LOCATION = IN_REGISTER_A0;
        return array_type;
    }
    if starts_literal() {
        return compile_literal(expected_type);
    }
    let is_impl_type: bool = IMPL_TYPE != NONE && accept_word(WORD_IMPL_TYPE);
    if is_impl_type {
        return compile_struct_or_path(IMPL_TYPE);
    }
    return compile_name(expected_type);
}

// In a list, the item number n is at n * size of an item. Multiplies a0 by this size
unsafe fn emit_multiply_by_size(type_id: u64) {
    if is_large(type_id) {
        emit_2_bytes(0x85AA); // c.mv a1,a0
        emit_number(size_of(type_id));
        emit_4_bytes(0x2A58533); // mul a0,a1,a0
    } else if size_shift(type_id) > 0 {
        emit_2_bytes(0x502 + (size_shift(type_id) << 2)); // c.slli a0
    }
}

// Compiles pointer.add(count), from "("
unsafe fn compile_pointer_add(pointer_type_id: u64) {
    emit_load(pointer_type_id);
    emit_push();
    expect_symbol(b'(');
    same_type(USIZE, compile_expression(ANY_LEVEL, USIZE));
    expect_symbol(b')');
    emit_multiply_by_size(pointed_type(pointer_type_id));
    emit_pop(1);
    emit_2_bytes(0x952E); // c.add a0,a1
}

// For a.b when a is a reference, goes to the value that it points to. Also for references to
// references
unsafe fn emit_follow_references(type_id: u64) -> u64 {
    let mut final_type: u64 = type_id;
    while is_reference(final_type) {
        emit_load(final_type);
        VALUE_LOCATION = AT_ADDRESS;
        final_type = pointed_type(final_type);
    }
    return final_type;
}

// Puts in a0 the address of the last value. A value that is only in a register gets a place in
// the frame first
unsafe fn emit_address_of_value(type_id: u64) {
    let needs_place: bool = VALUE_LOCATION == IN_REGISTER_A0 && !is_large(type_id);
    if needs_place {
        let frame_offset: u64 = reserve_in_frame(8);
        emit_store_frame(type_id, frame_offset);
        emit_frame_address(frame_offset);
    } else if VALUE_LOCATION == IN_FRAME {
        emit_load_address();
    }
    VALUE_LOCATION = IN_REGISTER_A0;
}

// Compiles value.name(...). The value is the first argument, or its address if the function has
// &self
unsafe fn compile_method_call(self_type: u64, name: u64) -> u64 {
    let symbol: u64 = find_method(self_type, name);
    let is_not_method: bool = symbol == NONE || !has_self(symbol);
    if is_not_method {
        fail(b"unknown method\0".as_ptr() as *mut u8);
    }
    if type_of_parameter(first_parameter_of(symbol)) == self_type {
        emit_load(self_type);
        emit_copy_to_frame(self_type);
    } else {
        emit_address_of_value(self_type);
    }
    emit_push();
    return compile_call(symbol, 1);
}

// Compiles what follows a point: a field, or a method if there is a "(" after the name
unsafe fn compile_field(struct_type: u64) -> u64 {
    let name: u64 = read_name();
    if is_symbol(b'(') {
        return compile_method_call(struct_type, name);
    }
    let field: u64 = find_field(struct_type, name);
    // For the place of the fields
    size_of(struct_type);
    let field_offset: u64 = offset_of_field(field);
    if VALUE_LOCATION == IN_FRAME {
        VALUE_FRAME_OFFSET = VALUE_FRAME_OFFSET + field_offset;
    } else {
        VALUE_LOCATION = AT_ADDRESS;
        if field_offset > 0 {
            emit_2_bytes(0x85AA); // c.mv a1,a0
            emit_number(field_offset);
            emit_2_bytes(0x952E); // c.add a0,a1
        }
    }
    return type_of_field(field);
}

// Compiles what follows "[" for an array or a slice: "index]" or "start..end]". The program
// stops if the index is too large
unsafe fn compile_index(list_type: u64) -> u64 {
    let item_type_id: u64 = item_type(list_type);
    emit_load(list_type);
    // Save the address of the items, then their count
    if is_slice(list_type) {
        emit_2_bytes(0x862A); // c.mv a2,a0
        emit_2_bytes(0x6208); // c.ld a0,0(a2)
        emit_push();
        emit_2_bytes(0x6608); // c.ld a0,8(a2)
    } else {
        emit_push();
        emit_number(parts_count_of(list_type));
    }
    emit_push();
    if is_range() {
        emit_number(0);
    } else {
        same_type(USIZE, compile_expression(ANY_LEVEL, USIZE));
    }
    if is_range() {
        return compile_range(item_type_id);
    }
    expect_symbol(b']');
    emit_pop(1);
    emit_4_bytes(0xB56363); // bltu a0,a1,6
    emit_2_bytes(0x9002); // c.ebreak, the index is too big
    emit_multiply_by_size(item_type_id);
    emit_pop(1);
    emit_2_bytes(0x952E); // c.add a0,a1
    VALUE_LOCATION = AT_ADDRESS;
    return item_type_id;
}

// The symbol .. is here
unsafe fn is_range() -> bool {
    return is_symbol_of_two(b'.', b'.');
}

// Compiles the end of list[start..end], from "..". The start and the end can be missing. The
// address of the items, their count and the start are on the stack
unsafe fn compile_range(item_type_id: u64) -> u64 {
    read_next_token();
    emit_push();
    if is_symbol(b']') {
        emit_2_bytes(0x6522); // c.ldsp a0,8(sp)
    } else {
        same_type(USIZE, compile_expression(ANY_LEVEL, USIZE));
    }
    expect_symbol(b']');
    emit_pop(1);
    emit_pop(2);
    emit_4_bytes(0xA67363); // bgeu a2,a0,6
    emit_2_bytes(0x9002); // c.ebreak, the end is too big
    emit_4_bytes(0xB57363); // bgeu a0,a1,6
    emit_2_bytes(0x9002); // c.ebreak, the start is after the end
    emit_4_bytes(0x40B50533); // sub a0,a0,a1
    emit_push();
    emit_2_bytes(0x852E); // c.mv a0,a1
    emit_multiply_by_size(item_type_id);
    emit_pop(2);
    emit_pop(1);
    emit_2_bytes(0x95AA); // c.add a1,a0
    emit_slice();
    VALUE_LOCATION = IN_REGISTER_A0;
    return slice_type(NO_POINTER_KIND, item_type_id);
}

// Compiles .len(), .as_ptr() and .as_mut_ptr() for an array or a slice
unsafe fn compile_array_method(list_type: u64) -> u64 {
    let mut result_type: u64 = USIZE;
    emit_load(list_type);
    if accept_word(WORD_LEN) {
        if is_slice(list_type) {
            emit_2_bytes(0x6508); // c.ld a0,8(a0)
        } else {
            emit_number(parts_count_of(list_type));
        }
    } else {
        if accept_word(WORD_AS_PTR) {
            result_type = pointer_type(RAW_CONST, item_type(list_type));
        } else if accept_word(WORD_AS_MUT_PTR) {
            result_type = pointer_to(item_type(list_type));
        } else {
            fail(b"unknown method\0".as_ptr() as *mut u8);
        }
        if is_slice(list_type) {
            emit_2_bytes(0x6108); // c.ld a0,0(a0)
        }
    }
    expect_symbol(b'(');
    expect_symbol(b')');
    return result_type;
}

// Compiles a value and all that follows it directly, as in list[1].field.method()
unsafe fn compile_value_with_suffixes(expected_type: u64) -> u64 {
    let mut value_type: u64 = compile_one_value(expected_type);
    while true {
        if accept_symbol(b'[') {
            value_type = compile_index(emit_follow_references(value_type));
        } else if !accept_symbol(b'.') {
            return value_type;
        } else if is_pointer(value_type) && !is_reference(value_type) {
            if !accept_word(WORD_ADD) {
                fail(b"unknown method\0".as_ptr() as *mut u8);
            }
            compile_pointer_add(value_type);
        } else {
            value_type = emit_follow_references(value_type);
            let has_items: bool = is_array(value_type) || is_slice(value_type);
            if has_items {
                value_type = compile_array_method(value_type);
            } else {
                value_type = compile_field(value_type);
            }
        }
    }
    return value_type;
}

// Reads what follows &: raw mut, raw const, mut or nothing
unsafe fn read_address_kind() -> u64 {
    if accept_word(WORD_MUT) {
        return REF_MUT;
    }
    let source_start: u64 = TOKEN_START;
    if !accept_word(WORD_RAW) {
        return REF;
    }
    if accept_word(WORD_MUT) {
        return RAW_MUT;
    }
    if accept_word(WORD_CONST) {
        return RAW_CONST;
    }
    // raw is the name of a variable here
    read_token_at(source_start);
    return REF;
}

// Compiles what follows &: raw mut place, raw const place, mut value or value
unsafe fn compile_reference(expected_type: u64) -> u64 {
    let mut expected_pointed_type: u64 = UNTYPED_NUMBER;
    if is_pointer(expected_type) {
        expected_pointed_type = pointed_type(expected_type);
    }
    if is_slice(expected_type) {
        expected_pointed_type = expected_type;
    }
    let pointer_kind: u64 = read_address_kind();
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let mut value_type: u64 = compile_value_with_prefixes(expected_pointed_type);
    let is_type_missing: bool = value_type == UNTYPED_NUMBER && UNKNOWN_LET == NONE;
    if is_type_missing {
        forget_code_and_go_back(
            source_start,
            code_size_before,
            labels_before,
            stack_depth_before,
        );
        value_type = compile_value_with_prefixes(I32);
    }
    if value_type == UNIT {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_unsized: bool = is_slice(value_type) && pointer_kind_of(value_type) == NO_POINTER_KIND;
    if is_unsized {
        if pointer_kind < REF_MUT {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        VALUE_LOCATION = IN_REGISTER_A0;
        return slice_type(pointer_kind, item_type(value_type));
    }
    let needs_new_place: bool = VALUE_LOCATION == IN_REGISTER_A0 && pointer_kind < REF_MUT;
    if needs_new_place {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    emit_address_of_value(value_type);
    return pointer_type(pointer_kind, value_type);
}

// Compiles the number after -
unsafe fn compile_negative_number(expected_type: u64) -> u64 {
    // The lowest number is one further than the highest: -128 and 127 for i8
    let mut number_to_check: u64 = TOKEN_VALUE;
    if number_to_check > 0 {
        number_to_check = number_to_check - 1;
    }
    let value_type: u64 = type_of_number(number_to_check, TOKEN_NUMBER_TYPE, expected_type);
    if !is_signed(value_type) {
        fail(b"wrong type for -\0".as_ptr() as *mut u8);
    }
    emit_number(0 - TOKEN_VALUE);
    read_next_token();
    VALUE_LOCATION = IN_REGISTER_A0;
    return value_type;
}

// Compiles a value and what is before it: *p, &x, !x or -x. The value can stay in memory:
// VALUE_LOCATION says where it is
unsafe fn compile_value_with_prefixes(expected_type: u64) -> u64 {
    if accept_symbol(b'*') {
        let pointer_type_id: u64 = compile_value_with_prefixes(UNTYPED_NUMBER);
        emit_load(pointer_type_id);
        VALUE_LOCATION = AT_ADDRESS;
        return pointed_type(pointer_type_id);
    }
    if accept_and() {
        return compile_reference(expected_type);
    }
    if accept_symbol(b'!') {
        let value_type: u64 = compile_value_with_prefixes(expected_type);
        emit_load(value_type);
        if value_type == BOOL {
            emit_4_bytes(0x154513); // xori a0,a0,1
        } else {
            if !is_integer(value_type) {
                fail(b"wrong type for !\0".as_ptr() as *mut u8);
            }
            emit_4_bytes(low_12_bits(0xFFF) | 0x54513); // xori a0,a0,-1
            emit_cut_to_type_size(value_type);
        }
        return value_type;
    }
    if accept_symbol(b'-') {
        if TOKEN_KIND == TOKEN_NUMBER {
            return compile_negative_number(expected_type);
        }
        let value_type: u64 = compile_value_with_prefixes(expected_type);
        emit_load(value_type);
        if !is_signed(value_type) {
            fail(b"wrong type for -\0".as_ptr() as *mut u8);
        }
        emit_4_bytes(0x40A00533); // sub a0,x0,a0
        emit_cut_to_type_size(value_type);
        return value_type;
    }
    return compile_value_with_suffixes(expected_type);
}

// How strong an operator is. In 1 + 2 * 3, * is stronger than +, so it is computed first.
// ANY_LEVEL if the current token is not an operator
unsafe fn operator_level() -> u64 {
    if TOKEN_KIND != TOKEN_SYMBOL {
        return ANY_LEVEL;
    }
    if TOKEN_VALUE == symbol_of_two(b'|', b'|') {
        return OR_LEVEL;
    }
    if TOKEN_VALUE == symbol_of_two(b'&', b'&') {
        return AND_LEVEL;
    }
    let is_equality: bool =
        TOKEN_VALUE == symbol_of_two(b'=', b'=') || TOKEN_VALUE == symbol_of_two(b'!', b'=');
    if is_equality {
        return COMPARE_LEVEL;
    }
    let is_comparison_with_equal: bool =
        TOKEN_VALUE == symbol_of_two(b'<', b'=') || TOKEN_VALUE == symbol_of_two(b'>', b'=');
    if is_comparison_with_equal {
        return COMPARE_LEVEL;
    }
    let is_comparison: bool = TOKEN_VALUE == b'<' as u64 || TOKEN_VALUE == b'>' as u64;
    if is_comparison {
        return COMPARE_LEVEL;
    }
    if TOKEN_VALUE == b'|' as u64 {
        return BIT_OR_LEVEL;
    }
    if TOKEN_VALUE == b'^' as u64 {
        return BIT_XOR_LEVEL;
    }
    if TOKEN_VALUE == b'&' as u64 {
        return BIT_AND_LEVEL;
    }
    let is_shift: bool =
        TOKEN_VALUE == symbol_of_two(b'<', b'<') || TOKEN_VALUE == symbol_of_two(b'>', b'>');
    if is_shift {
        return SHIFT_LEVEL;
    }
    let is_addition: bool = TOKEN_VALUE == b'+' as u64 || TOKEN_VALUE == b'-' as u64;
    if is_addition {
        return ADD_LEVEL;
    }
    let is_multiplication: bool =
        TOKEN_VALUE == b'*' as u64 || TOKEN_VALUE == b'/' as u64 || TOKEN_VALUE == b'%' as u64;
    if is_multiplication {
        return MULTIPLY_LEVEL;
    }
    return ANY_LEVEL;
}

// a0 has 64 bits, but the type can be smaller. Removes the bits that do not fit: 255 + 1 is 0
// for a u8
unsafe fn emit_cut_to_type_size(type_id: u64) {
    let type_bits: u64 = bits_of_type(type_id);
    let has_right_size: bool = type_id == BOOL || type_bits == 64;
    if has_right_size {
        return;
    }
    if type_id == U8 {
        emit_4_bytes(0xFF57513); // andi a0,a0,255
    } else if type_id == I32 {
        emit_2_bytes(0x2501); // c.addiw a0,0
    } else {
        emit_4_bytes((64 - type_bits) << 20 | 0x51513); // slli a0,a0
        if is_signed(type_id) {
            emit_4_bytes((64 - type_bits) << 20 | 0x40055513); // srai a0,a0
        } else {
            emit_4_bytes((64 - type_bits) << 20 | 0x55513); // srli a0,a0
        }
    }
}

// Compares a1 with a0. The result in a0 is 1 for true, 0 for false
unsafe fn emit_compare(operator: u64, type_id: u64) {
    let is_equality: bool =
        operator == symbol_of_two(b'=', b'=') || operator == symbol_of_two(b'!', b'=');
    if is_equality {
        emit_4_bytes(0x40A58533); // sub a0,a1,a0
        if operator == symbol_of_two(b'=', b'=') {
            emit_4_bytes(0x153513); // sltiu a0,a0,1
        } else {
            emit_4_bytes(0xA03533); // sltu a0,x0,a0
        }
        return;
    }
    // a <= b is !(b < a)
    let accepts_equal: bool = operator > 255;
    let is_swapped: bool = (operator & 255 == b'>' as u64) != accepts_equal;
    let mut instruction: u64 = 0xA5A533; // slt a0,a1,a0
    if is_swapped {
        instruction = 0xB52533; // slt a0,a0,a1
    }
    if !is_signed(type_id) {
        instruction = instruction + 0x1000; // sltu
    }
    emit_4_bytes(instruction);
    if accepts_equal {
        emit_4_bytes(0x154513); // xori a0,a0,1
    }
}

// Computes a0 = a1 operator a0
unsafe fn emit_operator(operator: u64, type_id: u64) {
    let is_logic: bool =
        operator == b'&' as u64 || operator == b'|' as u64 || operator == b'^' as u64;
    let is_wrong_type: bool = !is_integer(type_id) && (type_id != BOOL || !is_logic);
    if is_wrong_type {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if operator == b'+' as u64 {
        emit_2_bytes(0x952E); // c.add a0,a1
    }
    if operator == b'-' as u64 {
        emit_4_bytes(0x40A58533); // sub a0,a1,a0
    }
    if operator == b'*' as u64 {
        emit_4_bytes(0x2A58533); // mul a0,a1,a0
    }
    if operator == b'&' as u64 {
        emit_4_bytes(0xA5F533); // and a0,a1,a0
    }
    if operator == b'|' as u64 {
        emit_4_bytes(0xA5E533); // or a0,a1,a0
    }
    if operator == b'^' as u64 {
        emit_4_bytes(0xA5C533); // xor a0,a1,a0
    }
    if operator == symbol_of_two(b'<', b'<') {
        emit_4_bytes(0xA59533); // sll a0,a1,a0
    }
    if is_signed(type_id) {
        if operator == symbol_of_two(b'>', b'>') {
            emit_4_bytes(0x40A5D533); // sra a0,a1,a0
        }
        if operator == b'/' as u64 {
            emit_4_bytes(0x2A5C533); // div a0,a1,a0
        }
        if operator == b'%' as u64 {
            emit_4_bytes(0x2A5E533); // rem a0,a1,a0
        }
    } else {
        if operator == symbol_of_two(b'>', b'>') {
            emit_4_bytes(0xA5D533); // srl a0,a1,a0
        }
        if operator == b'/' as u64 {
            emit_4_bytes(0x2A5D533); // divu a0,a1,a0
        }
        if operator == b'%' as u64 {
            emit_4_bytes(0x2A5F533); // remu a0,a1,a0
        }
    }
    emit_cut_to_type_size(type_id);
}

// Compiles one value of an expression, with its prefixes and suffixes: "-a.b" in "-a.b + 1".
//
// When it is made of numbers only, its type can come from the code after it: in "1 as u8", 1 is
// a u8. The value is then compiled a second time with this type. There are two exceptions: a
// variable does not take its type from "as", and numbers with an operator are i32
unsafe fn compile_operand(expected_type: u64) -> u64 {
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let operators_before: u64 = OPERATORS_COUNT;
    let mut first_expected_type: u64 = UNTYPED_NUMBER;
    let has_useful_type: bool = is_large(expected_type) || is_pointer(expected_type);
    if has_useful_type {
        first_expected_type = expected_type;
    }
    let mut value_type: u64 = compile_value_with_prefixes(first_expected_type);
    emit_load(value_type);
    if value_type != UNTYPED_NUMBER {
        return value_type;
    }
    let source_end: u64 = TOKEN_START;
    let mut useful_type: u64 = expected_type;
    if is_keyword(WORD_AS) {
        read_next_token();
        useful_type = read_type();
        let has_found_type: bool = is_integer(useful_type) && operators_before != OPERATORS_COUNT;
        if has_found_type {
            useful_type = I32;
        }
        if UNKNOWN_LET != NONE {
            useful_type = UNTYPED_NUMBER;
        }
    }
    let is_not_useful: bool = useful_type == UNTYPED_NUMBER || !is_integer(useful_type);
    if is_not_useful {
        read_token_at(source_end);
        return value_type;
    }
    forget_code_and_go_back(
        source_start,
        code_size_before,
        labels_before,
        stack_depth_before,
    );
    value_type = compile_value_with_prefixes(useful_type);
    emit_load(value_type);
    return value_type;
}

// Stops if "value as type" is not possible
unsafe fn check_cast(new_type: u64, old_type: u64) {
    let is_impossible: bool =
        new_type == UNIT || old_type == UNIT || is_large(new_type) || is_large(old_type);
    if is_impossible {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_wrong_bool: bool =
        new_type == BOOL && old_type != BOOL || old_type == BOOL && is_pointer(new_type);
    if is_wrong_bool {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    let is_wrong_enum: bool = is_enum(new_type) || is_enum(old_type) && !is_integer(new_type);
    if is_wrong_enum {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if is_reference(new_type) {
        if new_type != old_type {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
    } else if is_reference(old_type) {
        // A reference to an array can become a pointer to its items
        if !is_pointer(new_type) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        let is_array_cast: bool =
            is_array(pointed_type(old_type)) && !is_array(pointed_type(new_type));
        if is_array_cast {
            let pointer_kind: u64 = pointer_kind_of(old_type);
            let item_type_id: u64 = item_type(pointed_type(old_type));
            convert_value(new_type, pointer_type(pointer_kind, item_type_id));
        } else {
            convert_value(new_type, old_type);
        }
    }
}

// A value is compiled again when its type was wrong the first time. Goes back to its start in
// the source, and forgets the code written since then
unsafe fn forget_code_and_go_back(
    source_start: u64,
    code_size_before: u64,
    labels_before: u64,
    stack_depth_before: u64,
) {
    CODE_SIZE = code_size_before;
    LABELS_COUNT = labels_before;
    STACK_DEPTH = stack_depth_before;
    read_token_at(source_start);
}

// Compiles the end of a && b or a || b. The code of b runs only if a does not give the result
unsafe fn compile_and_or(level: u64, left_type: u64) {
    let end_label: u64 = new_label();
    if level == OR_LEVEL {
        emit_goto_if_true(end_label);
    } else {
        emit_goto_if_false(end_label);
    }
    same_type(BOOL, left_type);
    same_type(BOOL, compile_expression(level, BOOL));
    set_label(end_label);
}

// Checks the types, then computes a0 = a1 operator a0. Returns the type of the result
unsafe fn emit_checked_operator(level: u64, operator: u64, left_type: u64, right_type: u64) -> u64 {
    if level == SHIFT_LEVEL {
        if !is_integer(right_type) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        emit_operator(operator, left_type);
        return left_type;
    }
    let common: u64 = same_type(left_type, right_type);
    if level != COMPARE_LEVEL {
        emit_operator(operator, common);
        return common;
    }
    let is_wrong_for_enum: bool = is_enum(common)
        && operator != symbol_of_two(b'=', b'=')
        && operator != symbol_of_two(b'!', b'=');
    let cannot_compare: bool = common == UNIT || is_large(common) || is_reference(common);
    let is_wrong: bool = is_wrong_for_enum || cannot_compare;
    if is_wrong {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    emit_compare(operator, common);
    return BOOL;
}

// Compiles an expression, and stops before an operator that is not stronger than lowest_level.
// For 1 * 2 + 3, the right side of * is compiled with the level of *, so it stops before +
unsafe fn compile_expression(lowest_level: u64, expected_type: u64) -> u64 {
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let mut value_type: u64 = compile_operand(expected_type);
    while accept_word(WORD_AS) {
        let new_type: u64 = read_type();
        check_cast(new_type, value_type);
        value_type = new_type;
        emit_cut_to_type_size(value_type);
    }
    while operator_level() > lowest_level {
        let level: u64 = operator_level();
        let operator: u64 = TOKEN_VALUE;
        OPERATORS_COUNT = OPERATORS_COUNT + 1;
        read_next_token();
        if level <= AND_LEVEL {
            compile_and_or(level, value_type);
        } else {
            emit_push();
            let mut right_expected_type: u64 = value_type;
            if level == SHIFT_LEVEL {
                right_expected_type = UNTYPED_NUMBER;
            }
            let right_type: u64 = compile_expression(level, right_expected_type);
            let takes_right_type: bool = level != SHIFT_LEVEL
                && value_type == UNTYPED_NUMBER
                && right_type != UNTYPED_NUMBER
                && is_integer(right_type);
            if takes_right_type {
                // The numbers on the left take the type of the right side
                forget_code_and_go_back(
                    source_start,
                    code_size_before,
                    labels_before,
                    stack_depth_before,
                );
                return compile_expression(lowest_level, right_type);
            }
            let are_types_missing: bool = level == COMPARE_LEVEL
                && value_type == UNTYPED_NUMBER
                && right_type == UNTYPED_NUMBER
                && UNKNOWN_LET == NONE;
            if are_types_missing {
                forget_code_and_go_back(
                    source_start,
                    code_size_before,
                    labels_before,
                    stack_depth_before,
                );
                return compile_expression(lowest_level, I32);
            }
            emit_pop(1);
            value_type = emit_checked_operator(level, operator, value_type, right_type);
        }
    }
    VALUE_LOCATION = IN_REGISTER_A0;
    return value_type;
}

// Statements, and values that contain statements

static mut FUNCTION_RESULT_TYPE: u64 = 0;
// Labels of the current loop, 0 outside
static mut LOOP_START_LABEL: u64 = 0;
static mut LOOP_END_LABEL: u64 = 0;
// 1 if the loop can stop
static mut LOOP_CAN_STOP: u64 = 0;
// STACK_DEPTH at the start of the loop
static mut LOOP_STACK_DEPTH: u64 = 0;

// Writes the end of a function: gives back its frame, then returns to the caller
unsafe fn emit_return() {
    emit_2_bytes(0x8122); // c.mv sp,s0
    emit_2_bytes(0x6402); // c.ldsp s0,0(sp)
    emit_2_bytes(0x60A2); // c.ldsp ra,8(sp)
    emit_2_bytes(0x141); // c.addi sp,16
    emit_2_bytes(0x8082); // c.jr ra
}

// Each let has a number, found from its position in the source. So a let has the same number
// each time that the source is read
unsafe fn number_of_let() -> u64 {
    let mut let_number: u64 = TOKEN_START & TABLE_MASK;
    while let_number == NONE
        || position_of_let(let_number) != NONE && position_of_let(let_number) != TOKEN_START
    {
        let_number = let_number + 1 & TABLE_MASK;
    }
    if position_of_let(let_number) == NONE {
        LETS_COUNT = LETS_COUNT + 1;
        if LETS_COUNT >= 0xF000 {
            fail(b"too many let\0".as_ptr() as *mut u8);
        }
        write_in_table(LET_SOURCE_POSITION, let_number, TOKEN_START);
    }
    return let_number;
}

// Compiles let name: type = value; after "let". Without a type, the type can come from the code
// after it: LET_TYPE keeps it for the next time that the source is read
unsafe fn compile_let() {
    UNKNOWN_LET = 0;
    accept_word(WORD_MUT);
    let let_number: u64 = number_of_let();
    let name: u64 = read_name();
    let mut variable_type: u64 = type_of_let(let_number);
    let has_written_type: bool = accept_symbol(b':');
    if has_written_type {
        variable_type = read_type();
    }
    expect_symbol(b'=');
    let frame_offset_before: u64 = FRAME_OFFSET;
    let found_type: u64 = compile_expression(ANY_LEVEL, variable_type);
    let is_type_known: bool = has_written_type || variable_type != UNTYPED_NUMBER;
    if is_type_known {
        convert_value(variable_type, found_type);
    }
    if variable_type == UNTYPED_NUMBER {
        variable_type = found_type;
    }
    if is_known(variable_type) {
        write_in_table(LET_TYPE, let_number, variable_type);
    }
    let has_no_size: bool = variable_type == UNIT
        || is_slice(variable_type) && pointer_kind_of(variable_type) == NO_POINTER_KIND;
    if has_no_size {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    // The value can be in the frame after this place
    let is_plain_value: bool = !is_large(variable_type) && !is_pointer(variable_type);
    if is_plain_value {
        FRAME_OFFSET = frame_offset_before;
    }
    let frame_offset: u64 = reserve_in_frame(size_of(variable_type));
    emit_store_frame(variable_type, frame_offset);
    add_symbol(name, SYMBOL_LOCAL, variable_type, frame_offset);
    write_in_table(SYMBOL_FIRST_PARAMETER, SYMBOLS_COUNT - 1, let_number);
    expect_symbol(b';');
}

static mut NO_OPERATOR: u64 = 0;

// The operator inside an assignment: + for +=, << for <<=. NO_OPERATOR for = and for a token
// that is not an assignment
unsafe fn operator_of_assignment() -> u64 {
    if TOKEN_KIND != TOKEN_SYMBOL {
        return NO_OPERATOR;
    }
    let is_shift_with_equal: bool = TOKEN_VALUE >> 16 == b'=' as u64;
    if is_shift_with_equal {
        return TOKEN_VALUE & 0xFFFF;
    }
    // == != <= and >= also end with =, but they have a precedence
    let is_operator_with_equal: bool =
        TOKEN_VALUE >> 8 == b'=' as u64 && operator_level() == ANY_LEVEL;
    if is_operator_with_equal {
        return TOKEN_VALUE & 255;
    }
    return NO_OPERATOR;
}

// Compiles place = value, or place += value. The place starts at source_start, it was read once
// only for its type, and the current token is = or +=. Rust computes the value first, then the
// place, so the place is read again after the value
unsafe fn compile_assignment(source_start: u64, place_type: u64, operator: u64) -> u64 {
    let place_location: u64 = VALUE_LOCATION;
    let unknown_let: u64 = UNKNOWN_LET;
    if place_location == IN_REGISTER_A0 {
        fail(b"place expected\0".as_ptr() as *mut u8);
    }
    read_next_token();
    let is_shift: bool =
        operator == symbol_of_two(b'<', b'<') || operator == symbol_of_two(b'>', b'>');
    if is_shift {
        if !is_integer(compile_expression(ANY_LEVEL, UNTYPED_NUMBER)) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
    } else {
        let found_type: u64 = convert_value(place_type, compile_expression(ANY_LEVEL, place_type));
        let is_type_missing: bool =
            place_type == UNTYPED_NUMBER && place_type != found_type && place_location == IN_FRAME;
        if is_type_missing {
            set_let_type(unknown_let, found_type);
        }
    }
    emit_copy_to_frame(place_type);
    emit_push();
    let source_end: u64 = TOKEN_START;
    read_token_at(source_start);
    compile_value_with_prefixes(UNTYPED_NUMBER);
    emit_load_address();
    emit_pop(1);
    if operator == NO_OPERATOR {
        emit_store(place_type);
    } else {
        emit_2_bytes(0x862A); // c.mv a2,a0
        emit_2_bytes(0x86AE); // c.mv a3,a1
        emit_load(place_type);
        emit_2_bytes(0x85AA); // c.mv a1,a0
        emit_2_bytes(0x8536); // c.mv a0,a3
        emit_operator(operator, place_type);
        emit_4_bytes(0xA60023 + (size_shift(place_type) << 12)); // sb a0,0(a2)
    }
    read_token_at(source_end);
    return UNIT;
}

// Compiles a statement: an assignment, or a value. The start is the same for both, so a place
// is read first, then compiled again if there is no = after it
unsafe fn compile_statement(expected_type: u64) -> u64 {
    if starts_block() {
        return compile_block_or_exit(expected_type);
    }
    if is_exit_word() {
        return compile_expression(ANY_LEVEL, expected_type);
    }
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let mut first_expected_type: u64 = UNTYPED_NUMBER;
    let has_useful_type: bool = is_large(expected_type) || is_pointer(expected_type);
    if has_useful_type {
        first_expected_type = expected_type;
    }
    let value_type: u64 = compile_value_with_prefixes(first_expected_type);
    CODE_SIZE = code_size_before;
    LABELS_COUNT = labels_before;
    STACK_DEPTH = stack_depth_before;
    let operator: u64 = operator_of_assignment();
    let is_not_assignment: bool = !is_symbol(b'=') && operator == NO_OPERATOR;
    if is_not_assignment {
        read_token_at(source_start);
        return compile_expression(ANY_LEVEL, expected_type);
    }
    return compile_assignment(source_start, value_type, operator);
}

// Says if a value that starts with a word like if, or with "{", is here
unsafe fn starts_block() -> bool {
    return is_symbol(b'{')
        || is_keyword(WORD_UNSAFE)
        || is_keyword(WORD_IF)
        || is_keyword(WORD_MATCH)
        || is_keyword(WORD_WHILE)
        || is_keyword(WORD_LOOP);
}

unsafe fn is_exit_word() -> bool {
    return is_keyword(WORD_RETURN) || is_keyword(WORD_BREAK) || is_keyword(WORD_CONTINUE);
}

unsafe fn starts_block_or_exit() -> bool {
    return starts_block() || is_exit_word();
}

// Compiles a value that contains statements (if, match, while, loop, { }), or return, break
// and continue
unsafe fn compile_block_or_exit(expected_type: u64) -> u64 {
    if is_keyword(WORD_IF) {
        return compile_if(expected_type);
    }
    if is_keyword(WORD_MATCH) {
        return compile_match(expected_type);
    }
    if accept_word(WORD_WHILE) {
        return compile_loop(true);
    }
    if accept_word(WORD_LOOP) {
        return compile_loop(false);
    }
    if accept_word(WORD_RETURN) {
        return compile_return();
    }
    let is_loop_exit: bool = is_keyword(WORD_BREAK) || is_keyword(WORD_CONTINUE);
    if is_loop_exit {
        return compile_break_or_continue();
    }
    accept_word(WORD_UNSAFE);
    return compile_block(expected_type);
}

// Compiles return, after the word
unsafe fn compile_return() -> u64 {
    let mut value_type: u64 = UNIT;
    let has_value: bool =
        !is_symbol(b';') && !is_symbol(b',') && !is_symbol(b'}') && !is_symbol(b')');
    if has_value {
        value_type = compile_expression(ANY_LEVEL, FUNCTION_RESULT_TYPE);
    }
    convert_value(FUNCTION_RESULT_TYPE, value_type);
    emit_return();
    return NEVER;
}

// Compiles break or continue. Values can be waiting on the stack, so they are removed first
unsafe fn compile_break_or_continue() -> u64 {
    if LOOP_START_LABEL == NONE {
        fail(b"not in a loop\0".as_ptr() as *mut u8);
    }
    let stack_bytes: u64 = (STACK_DEPTH - LOOP_STACK_DEPTH) << 3;
    if stack_bytes > 2000 {
        fail(b"too many values around break\0".as_ptr() as *mut u8);
    }
    if stack_bytes > 0 {
        emit_4_bytes(stack_bytes << 20 | 0x10113); // addi sp,sp
    }
    if is_keyword(WORD_BREAK) {
        LOOP_CAN_STOP = 1;
        emit_goto(LOOP_END_LABEL);
    } else {
        emit_goto(LOOP_START_LABEL);
    }
    read_next_token();
    return NEVER;
}

// At the end of a block, its places in the frame can be used again. But not if the value of the
// block can be there
unsafe fn release_frame(frame_offset_before: u64, type_id: u64) {
    let is_plain_value: bool = !is_large(type_id) && !is_pointer(type_id);
    if is_plain_value {
        FRAME_OFFSET = frame_offset_before;
    }
}

// Compiles { ... }. Its type is the one of its last value, UNIT if there is none, and NEVER if
// the code always leaves before the end
unsafe fn compile_block(expected_type: u64) -> u64 {
    let mut block_type: u64 = UNIT;
    let mut never_reaches_end: bool = false;
    let frame_offset_before: u64 = FRAME_OFFSET;
    let symbols_before: u64 = SYMBOLS_COUNT;
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        if accept_word(WORD_LET) {
            compile_let();
        } else if !accept_symbol(b';') {
            let statement_frame_offset: u64 = FRAME_OFFSET;
            let starts_with_block: bool = starts_block();
            let statement_type: u64 = compile_statement(expected_type);
            if statement_type == NEVER {
                never_reaches_end = true;
            }
            if is_symbol(b'}') {
                block_type = statement_type;
                break;
            }
            let is_end_of_block: bool =
                !starts_with_block || statement_type != UNIT && statement_type != NEVER;
            if is_end_of_block {
                expect_symbol(b';');
            }
            FRAME_OFFSET = statement_frame_offset;
        }
    }
    expect_symbol(b'}');
    SYMBOLS_COUNT = symbols_before;
    release_frame(frame_offset_before, block_type);
    let never_ends: bool = never_reaches_end && block_type == UNIT;
    if never_ends {
        return NEVER;
    }
    return block_type;
}

// The type of an if or of a match, when the types of its first cases and of a new case are
// known. NEVER at the start
unsafe fn common_type(type_before: u64, type_id: u64, expected_type: u64) -> u64 {
    let mut new_type: u64 = type_id;
    // After &, the type can be the one of a slice for an array
    let is_only_a_hint: bool = is_slice(expected_type) && is_array(type_id);
    let is_type_lost: bool = expected_type != UNTYPED_NUMBER
        && type_id != NEVER
        && type_id != UNIT
        && !is_integer(expected_type)
        && !is_only_a_hint;
    if is_type_lost {
        new_type = convert_value(expected_type, type_id);
    }
    if type_before == NEVER {
        return new_type;
    }
    return same_type(type_before, new_type);
}

// Compiles the condition of if and while: a bool, or let pattern = value. The code goes to the
// label if it is false
unsafe fn compile_condition(false_label: u64) {
    if !accept_word(WORD_LET) {
        same_type(BOOL, compile_expression(ANY_LEVEL, BOOL));
        emit_goto_if_false(false_label);
        return;
    }
    let source_start: u64 = TOKEN_START;
    skip_to(b'=');
    read_next_token();
    let subject_type: u64 = compile_first_item(UNTYPED_NUMBER);
    let subject_slot: u64 = emit_keep_subject(subject_type);
    let source_end: u64 = TOKEN_START;
    read_token_at(source_start);
    compile_patterns(subject_slot, 0, subject_type, NO_POINTER_KIND, false_label);
    if !is_symbol(b'=') {
        fail(b"= expected\0".as_ptr() as *mut u8);
    }
    read_token_at(source_end);
}

// Compiles if, else if and else
unsafe fn compile_if(expected_type: u64) -> u64 {
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let frame_offset_before: u64 = FRAME_OFFSET;
    let symbols_before: u64 = SYMBOLS_COUNT;
    let else_label: u64 = new_label();
    let end_label: u64 = new_label();
    let mut else_type: u64 = UNIT;
    read_next_token();
    compile_condition(else_label);
    let then_type: u64 = common_type(NEVER, compile_block(expected_type), expected_type);
    SYMBOLS_COUNT = symbols_before;
    if accept_word(WORD_ELSE) {
        let mut second_expected_type: u64 = expected_type;
        let has_new_type: bool = expected_type == UNTYPED_NUMBER && is_integer(then_type);
        if has_new_type {
            second_expected_type = then_type;
        }
        emit_goto(end_label);
        set_label(else_label);
        if is_keyword(WORD_IF) {
            else_type = compile_if(second_expected_type);
        } else {
            else_type = compile_block(second_expected_type);
        }
        else_type = common_type(NEVER, else_type, expected_type);
    } else {
        set_label(else_label);
    }
    set_label(end_label);
    let if_type: u64 = common_type(then_type, else_type, UNTYPED_NUMBER);
    release_frame(frame_offset_before, if_type);
    let must_read_again: bool =
        then_type == UNTYPED_NUMBER && if_type != UNTYPED_NUMBER && if_type != expected_type;
    if must_read_again {
        // The numbers of the first part take the type of the second one
        forget_code_and_go_back(
            source_start,
            code_size_before,
            labels_before,
            stack_depth_before,
        );
        return compile_if(if_type);
    }
    return if_type;
}

// Compiles while and loop, after the word. A loop without condition and without break never
// ends: its type is NEVER
unsafe fn compile_loop(with_condition: bool) -> u64 {
    let old_start: u64 = LOOP_START_LABEL;
    let old_end: u64 = LOOP_END_LABEL;
    let old_breaks: u64 = LOOP_CAN_STOP;
    let old_depth: u64 = LOOP_STACK_DEPTH;
    let symbols_before: u64 = SYMBOLS_COUNT;
    let frame_offset_before: u64 = FRAME_OFFSET;
    let start_label: u64 = new_label();
    let end_label: u64 = new_label();
    set_label(start_label);
    if with_condition {
        compile_condition(end_label);
    }
    LOOP_START_LABEL = start_label;
    LOOP_END_LABEL = end_label;
    LOOP_CAN_STOP = with_condition as u64;
    LOOP_STACK_DEPTH = STACK_DEPTH;
    same_type(UNIT, compile_block(UNTYPED_NUMBER));
    emit_goto(start_label);
    set_label(end_label);
    let can_stop: bool = LOOP_CAN_STOP != 0;
    LOOP_START_LABEL = old_start;
    LOOP_END_LABEL = old_end;
    LOOP_CAN_STOP = old_breaks;
    LOOP_STACK_DEPTH = old_depth;
    SYMBOLS_COUNT = symbols_before;
    FRAME_OFFSET = frame_offset_before;
    if can_stop {
        return UNIT;
    }
    return NEVER;
}

// match and patterns. For "match point { Point { x: 0, y } => y, _ => 1 }", the subject is point.
// A pattern looks at one part of it, at offset_in_subject bytes from its start

// A match looks at the parts of one value, the subject. Keeps its address in the frame, and
// returns the place of this address: the subject slot
unsafe fn emit_keep_subject(subject_type: u64) -> u64 {
    if !is_large(subject_type) {
        let value_offset: u64 = reserve_in_frame(8);
        emit_store_frame(subject_type, value_offset);
        emit_frame_address(value_offset);
    }
    let subject_slot: u64 = reserve_in_frame(8);
    emit_store_frame(U64, subject_slot);
    return subject_slot;
}

// Puts in a0 the address of a part of the subject
unsafe fn emit_subject_address(subject_slot: u64, offset_in_subject: u64) {
    emit_with_frame_offset(0x43503, 0x2B503, subject_slot); // ld a0
    if offset_in_subject > 0 {
        emit_2_bytes(0x85AA); // c.mv a1,a0
        emit_number(offset_in_subject);
        emit_2_bytes(0x952E); // c.add a0,a1
    }
}

// Puts in a0 a part of the subject
unsafe fn emit_load_subject(subject_slot: u64, offset_in_subject: u64, type_id: u64) {
    emit_subject_address(subject_slot, offset_in_subject);
    VALUE_LOCATION = AT_ADDRESS;
    emit_load(type_id);
}

// Compiles the start of an arm of match: "pattern =>" or "pattern if condition =>". The code
// goes to the next arm if the subject is different
unsafe fn compile_arm_start(subject_slot: u64, subject_type: u64, next_arm_label: u64) {
    accept_symbol(b'|');
    compile_patterns(
        subject_slot,
        0,
        subject_type,
        NO_POINTER_KIND,
        next_arm_label,
    );
    if accept_word(WORD_IF) {
        same_type(BOOL, compile_expression(ANY_LEVEL, BOOL));
        emit_goto_if_false(next_arm_label);
    }
    let is_arrow_missing: bool = !is_symbol_of_two(b'=', b'>');
    if is_arrow_missing {
        fail(b"=> expected\0".as_ptr() as *mut u8);
    }
    read_next_token();
}

// Compiles match. The code of each arm is: go to the next arm if the pattern is different,
// compute the value, go to the end
unsafe fn compile_match(expected_type: u64) -> u64 {
    let source_start: u64 = TOKEN_START;
    let code_size_before: u64 = CODE_SIZE;
    let labels_before: u64 = LABELS_COUNT;
    let stack_depth_before: u64 = STACK_DEPTH;
    let frame_offset_before: u64 = FRAME_OFFSET;
    let symbols_before: u64 = SYMBOLS_COUNT;
    let end_label: u64 = new_label();
    let mut match_type: u64 = NEVER;
    let mut has_untyped_arm: bool = false;
    read_next_token();
    let subject_type: u64 = compile_first_item(UNTYPED_NUMBER);
    let subject_slot: u64 = emit_keep_subject(subject_type);
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        let next_arm_label: u64 = new_label();
        let arm_frame_offset: u64 = FRAME_OFFSET;
        compile_arm_start(subject_slot, subject_type, next_arm_label);
        let mut arm_expected_type: u64 = expected_type;
        let has_new_type: bool =
            expected_type == UNTYPED_NUMBER && match_type != NEVER && is_integer(match_type);
        if has_new_type {
            arm_expected_type = match_type;
        }
        let starts_with_block: bool = is_symbol(b'{');
        let arm_type: u64 = common_type(NEVER, compile_statement(arm_expected_type), expected_type);
        match_type = common_type(match_type, arm_type, UNTYPED_NUMBER);
        if arm_type == UNTYPED_NUMBER {
            has_untyped_arm = true;
        }
        emit_goto(end_label);
        set_label(next_arm_label);
        SYMBOLS_COUNT = symbols_before;
        release_frame(arm_frame_offset, arm_type);
        let is_comma_missing: bool = !accept_symbol(b',') && !starts_with_block;
        if is_comma_missing {
            break;
        }
    }
    expect_symbol(b'}');
    emit_2_bytes(0x9002); // c.ebreak, no case for this value
    set_label(end_label);
    release_frame(frame_offset_before, match_type);
    let must_read_again: bool =
        has_untyped_arm && match_type != UNTYPED_NUMBER && match_type != expected_type;
    if must_read_again {
        forget_code_and_go_back(
            source_start,
            code_size_before,
            labels_before,
            stack_depth_before,
        );
        return compile_match(match_type);
    }
    return match_type;
}

// Compiles pattern | pattern. The code goes to fail_label if the subject is like none of them.
// If there are several patterns, they cannot contain variables
unsafe fn compile_patterns(
    subject_slot: u64,
    offset_in_subject: u64,
    subject_type: u64,
    reference_kind: u64,
    fail_label: u64,
) {
    let matched_label: u64 = new_label();
    let symbols_before: u64 = SYMBOLS_COUNT;
    let source_start: u64 = TOKEN_START;
    let mut next_pattern_label: u64 = fail_label;
    let mut has_several: bool = false;
    skip_pattern();
    if is_symbol(b'|') {
        has_several = true;
        next_pattern_label = new_label();
    }
    read_token_at(source_start);
    compile_pattern(
        subject_slot,
        offset_in_subject,
        subject_type,
        reference_kind,
        next_pattern_label,
    );
    while accept_symbol(b'|') {
        emit_goto(matched_label);
        set_label(next_pattern_label);
        let pattern_start: u64 = TOKEN_START;
        skip_pattern();
        next_pattern_label = fail_label;
        if is_symbol(b'|') {
            next_pattern_label = new_label();
        }
        read_token_at(pattern_start);
        compile_pattern(
            subject_slot,
            offset_in_subject,
            subject_type,
            reference_kind,
            next_pattern_label,
        );
    }
    let has_new_names: bool = has_several && SYMBOLS_COUNT != symbols_before;
    if has_new_names {
        fail(b"a variable cannot be in one of several patterns\0".as_ptr() as *mut u8);
    }
    set_label(matched_label);
}

// Goes after a pattern, without compiling it
unsafe fn skip_pattern() {
    let mut nesting: u64 = 0;
    while TOKEN_KIND != TOKEN_END {
        let is_end_of_pattern: bool = nesting == 0
            && TOKEN_KIND == TOKEN_SYMBOL
            && (TOKEN_VALUE == symbol_of_two(b'=', b'>')
                || TOKEN_VALUE == b'|' as u64
                || TOKEN_VALUE == b'=' as u64
                || TOKEN_VALUE == b',' as u64);
        if is_end_of_pattern {
            return;
        }
        let is_condition_or_end: bool = nesting == 0 && (is_keyword(WORD_IF) || is_closing());
        if is_condition_or_end {
            return;
        }
        if is_opening() {
            nesting = nesting + 1;
        }
        if is_closing() {
            nesting = nesting - 1;
        }
        read_next_token();
    }
}

// Compiles one pattern. The code goes to fail_label if the subject is different.
// reference_kind is for the variables: if the subject is behind a reference, they are references
// to its parts. NO_POINTER_KIND if they are the values themselves
unsafe fn compile_pattern(
    subject_slot: u64,
    offset_in_subject: u64,
    subject_type: u64,
    reference_kind: u64,
    fail_label: u64,
) {
    if accept_word(WORD_UNDERSCORE) {
        return;
    }
    if accept_and() {
        if !is_reference(subject_type) {
            fail(b"wrong type\0".as_ptr() as *mut u8);
        }
        accept_word(WORD_MUT);
        emit_load_subject(subject_slot, offset_in_subject, subject_type);
        let inside_slot: u64 = reserve_in_frame(8);
        emit_store_frame(U64, inside_slot);
        compile_pattern(
            inside_slot,
            0,
            pointed_type(subject_type),
            NO_POINTER_KIND,
            fail_label,
        );
        return;
    }
    if accept_symbol(b'(') {
        compile_patterns(
            subject_slot,
            offset_in_subject,
            subject_type,
            reference_kind,
            fail_label,
        );
        expect_symbol(b')');
        return;
    }
    if is_new_variable() {
        compile_pattern_variable(
            subject_slot,
            offset_in_subject,
            subject_type,
            reference_kind,
        );
        return;
    }
    if is_reference(subject_type) {
        // The pattern is for the target, its variables are references
        let mut inside_kind: u64 = pointer_kind_of(subject_type);
        if reference_kind == REF {
            inside_kind = REF;
        }
        emit_load_subject(subject_slot, offset_in_subject, subject_type);
        let inside_slot: u64 = reserve_in_frame(8);
        emit_store_frame(U64, inside_slot);
        compile_pattern(
            inside_slot,
            0,
            pointed_type(subject_type),
            inside_kind,
            fail_label,
        );
        return;
    }
    let has_a_name: bool = is_struct(subject_type) || is_enum(subject_type);
    if has_a_name {
        compile_type_pattern(
            subject_slot,
            offset_in_subject,
            subject_type,
            reference_kind,
            fail_label,
        );
        return;
    }
    if is_large(subject_type) {
        fail(b"wrong pattern\0".as_ptr() as *mut u8);
    }
    compile_number_pattern(subject_slot, offset_in_subject, subject_type, fail_label);
}

// In a pattern, a name that nothing else has is a new variable
unsafe fn is_new_variable() -> bool {
    if is_keyword(WORD_MUT) {
        return true;
    }
    let is_not_name: bool = TOKEN_KIND != TOKEN_WORD || TOKEN_VALUE <= LAST_KEYWORD;
    if is_not_name {
        return false;
    }
    let symbol: u64 = global_with_name(TOKEN_VALUE);
    return symbol == NONE || kind_of_symbol(symbol) == SYMBOL_FUNCTION;
}

// Compiles a name in a pattern: a new variable that gets this part of the subject
unsafe fn compile_pattern_variable(
    subject_slot: u64,
    offset_in_subject: u64,
    subject_type: u64,
    reference_kind: u64,
) {
    accept_word(WORD_MUT);
    let name: u64 = read_name();
    let mut variable_type: u64 = subject_type;
    if reference_kind == NO_POINTER_KIND {
        emit_load_subject(subject_slot, offset_in_subject, subject_type);
    } else {
        emit_subject_address(subject_slot, offset_in_subject);
        variable_type = pointer_type(reference_kind, subject_type);
    }
    let variable_offset: u64 = reserve_in_frame(size_of(variable_type));
    emit_store_frame(variable_type, variable_offset);
    add_symbol(name, SYMBOL_LOCAL, variable_type, variable_offset);
    // Without a type, it follows the variable that the subject comes from
    write_in_table(SYMBOL_FIRST_PARAMETER, SYMBOLS_COUNT - 1, UNKNOWN_LET);
}

// Compiles 1 or 1..=9 in a pattern
unsafe fn compile_number_pattern(
    subject_slot: u64,
    offset_in_subject: u64,
    subject_type: u64,
    fail_label: u64,
) {
    emit_load_subject(subject_slot, offset_in_subject, subject_type);
    emit_push();
    same_type(subject_type, compile_value_with_prefixes(subject_type));
    VALUE_LOCATION = IN_REGISTER_A0;
    emit_pop(1);
    let is_not_range: bool =
        TOKEN_KIND != TOKEN_SYMBOL || TOKEN_VALUE != symbol_with_equal(symbol_of_two(b'.', b'.'));
    if is_not_range {
        emit_compare(symbol_of_two(b'=', b'='), subject_type);
        emit_goto_if_false(fail_label);
        return;
    }
    read_next_token();
    emit_compare(symbol_of_two(b'>', b'='), subject_type);
    emit_goto_if_false(fail_label);
    emit_load_subject(subject_slot, offset_in_subject, subject_type);
    emit_push();
    same_type(subject_type, compile_value_with_prefixes(subject_type));
    VALUE_LOCATION = IN_REGISTER_A0;
    emit_pop(1);
    emit_compare(symbol_of_two(b'<', b'='), subject_type);
    emit_goto_if_false(fail_label);
}

// Compiles (pattern, pattern, ..) for the fields of a variant
unsafe fn compile_tuple_pattern(
    subject_slot: u64,
    offset_in_subject: u64,
    fields_type: u64,
    reference_kind: u64,
    fail_label: u64,
) {
    let mut field: u64 = first_field_of(fields_type);
    let end_of_fields: u64 = field + parts_count_of(fields_type);
    expect_symbol(b'(');
    while !is_symbol(b')') {
        if is_range() {
            read_next_token();
            field = end_of_fields;
            break;
        }
        if field == end_of_fields {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        compile_patterns(
            subject_slot,
            offset_in_subject + offset_of_field(field),
            type_of_field(field),
            reference_kind,
            fail_label,
        );
        field = field + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    if field != end_of_fields {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect_symbol(b')');
}

// Compiles Type::Variant with its fields, or Type { fields }, in a pattern
unsafe fn compile_type_pattern(
    subject_slot: u64,
    offset_in_subject: u64,
    subject_type: u64,
    reference_kind: u64,
    fail_label: u64,
) {
    if read_type() != subject_type {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if !is_enum(subject_type) {
        compile_fields_pattern(
            subject_slot,
            offset_in_subject,
            subject_type,
            reference_kind,
            fail_label,
        );
        return;
    }
    if !is_path_separator() {
        fail(b"variant expected\0".as_ptr() as *mut u8);
    }
    read_next_token();
    let variant: u64 = find_variant(subject_type, read_name());
    if variant == NONE {
        fail(b"unknown variant\0".as_ptr() as *mut u8);
    }
    emit_load_subject(subject_slot, offset_in_subject, U64);
    emit_2_bytes(0x85AA); // c.mv a1,a0
    emit_number(number_of_variant(variant));
    emit_compare(symbol_of_two(b'=', b'='), U64);
    emit_goto_if_false(fail_label);
    let fields_type: u64 = fields_type_of_variant(variant);
    if fields_type == NONE {
        return;
    }
    if !has_fields_without_names(fields_type) {
        compile_fields_pattern(
            subject_slot,
            offset_in_subject,
            fields_type,
            reference_kind,
            fail_label,
        );
        return;
    }
    // For the place of the fields
    size_of(subject_type);
    compile_tuple_pattern(
        subject_slot,
        offset_in_subject,
        fields_type,
        reference_kind,
        fail_label,
    );
}

// Compiles { name, name: pattern, .. } in a pattern
unsafe fn compile_fields_pattern(
    subject_slot: u64,
    offset_in_subject: u64,
    struct_type: u64,
    reference_kind: u64,
    fail_label: u64,
) {
    let mut read_count: u64 = 0;
    size_of(struct_type);
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        if is_range() {
            read_next_token();
            read_count = parts_count_of(struct_type);
            break;
        }
        let source_start: u64 = TOKEN_START;
        accept_word(WORD_MUT);
        let field: u64 = find_field(struct_type, read_name());
        if accept_symbol(b':') {
            compile_patterns(
                subject_slot,
                offset_in_subject + offset_of_field(field),
                type_of_field(field),
                reference_kind,
                fail_label,
            );
        } else {
            read_token_at(source_start);
            compile_pattern_variable(
                subject_slot,
                offset_in_subject + offset_of_field(field),
                type_of_field(field),
                reference_kind,
            );
        }
        read_count = read_count + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    if read_count != parts_count_of(struct_type) {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect_symbol(b'}');
}

// Functions and statics

// Goes after the } of the block that starts here
unsafe fn skip_block() {
    let mut nesting: u64 = 0;
    while true {
        if TOKEN_KIND == TOKEN_END {
            fail(b"} expected\0".as_ptr() as *mut u8);
        }
        if is_symbol(b'{') {
            nesting = nesting + 1;
        }
        if is_symbol(b'}') {
            nesting = nesting - 1;
        }
        read_next_token();
        if nesting == 0 {
            return;
        }
    }
}

// Goes to a symbol that is not inside ( ), [ ] or { }
unsafe fn skip_to(character: u8) {
    let mut nesting: u64 = 0;
    while nesting > 0 || !is_symbol(character) {
        if TOKEN_KIND == TOKEN_END {
            fail(b"unexpected end\0".as_ptr() as *mut u8);
        }
        if is_opening() {
            nesting = nesting + 1;
        }
        if is_closing() {
            nesting = nesting - 1;
        }
        read_next_token();
    }
}

// The items are read once for each of these steps

// Names of the structs and of the enums
static mut READ_NAMES: u64 = 0;
// Their fields and their variants
static mut READ_FIELDS: u64 = 1;
// Types of the functions, values of the statics
static mut READ_FUNCTIONS: u64 = 2;
// Code of the functions. This step is done several times, see compile_program
static mut WRITE_CODE: u64 = 3;

// Writes a parameter in the frame, like a variable. The first ones are in a0, a1, a2...
unsafe fn emit_save_parameter(register: u64) {
    let frame_offset: u64 = reserve_in_frame(8);
    emit_4_bytes(
        (frame_offset >> 5 & 127) << 25
            | (register + 10) << 20
            | 0x43023
            | (frame_offset & 31) << 7,
    );
    // sd a[register],place(s0)
}

// For a struct or an array, the caller gives only an address. Copies the value itself, because
// the function can change it
unsafe fn emit_copy_large_parameters() {
    let mut i: u64 = GLOBALS_COUNT;
    while i < SYMBOLS_COUNT {
        let type_id: u64 = type_of_symbol(i);
        if is_large(type_id) {
            emit_with_frame_offset(0x43503, 0x2B503, value_of_symbol(i)); // ld a0
            write_in_table(SYMBOL_VALUE, i, reserve_in_frame(size_of(type_id)));
            emit_store_frame(type_id, value_of_symbol(i));
        }
        i = i + 1;
    }
}

// Reads a parameter: self, &self, &mut self or name: type. Returns true for the first three
unsafe fn read_parameter(step: u64, parameter_number: u64) -> bool {
    let mut parameter_name: u64 = WORD_SELF;
    let mut parameter_type: u64 = IMPL_TYPE;
    let is_self_by_reference: bool =
        parameter_number == 0 && IMPL_TYPE != NONE && accept_symbol(b'&');
    if is_self_by_reference {
        accept_lifetime();
        if accept_word(WORD_MUT) {
            parameter_type = pointer_type(REF_MUT, IMPL_TYPE);
        } else {
            parameter_type = pointer_type(REF, IMPL_TYPE);
        }
        if !accept_word(WORD_SELF) {
            fail(b"self expected\0".as_ptr() as *mut u8);
        }
    } else {
        accept_word(WORD_MUT);
        parameter_name = read_name();
        let is_plain_parameter: bool =
            parameter_number > 0 || IMPL_TYPE == NONE || parameter_name != WORD_SELF;
        if is_plain_parameter {
            expect_symbol(b':');
            parameter_type = read_type();
        }
    }
    if parameter_number == 8 {
        fail(b"too many parameters\0".as_ptr() as *mut u8);
    }
    if step == READ_FUNCTIONS {
        add_parameter(parameter_type);
    } else {
        emit_save_parameter(parameter_number);
        add_symbol(parameter_name, SYMBOL_LOCAL, parameter_type, FRAME_OFFSET);
    }
    return parameter_name == WORD_SELF;
}

// Compiles the body of a function. Its start and its parameters are already done
unsafe fn compile_function_body(symbol: u64) {
    emit_copy_large_parameters();
    LOOP_START_LABEL = 0;
    STACK_DEPTH = 0;
    let body_type: u64 = compile_block(FUNCTION_RESULT_TYPE);
    let is_result_missing: bool = body_type == UNIT && FUNCTION_RESULT_TYPE != UNIT;
    if is_result_missing {
        fail(b"return missing in the function before this line\0".as_ptr() as *mut u8);
    }
    if body_type != NEVER {
        convert_value(FUNCTION_RESULT_TYPE, body_type);
    }
    emit_return();
    write_in_table(SYMBOL_FRAME_SIZE, symbol, FRAME_SIZE);
}

// Writes the start of a function: keeps the return address and the frame of the caller, then
// makes the new frame
unsafe fn emit_function_start(symbol: u64) {
    write_in_table(SYMBOL_VALUE, symbol, CODE_SIZE);
    emit_2_bytes(0x1141); // c.addi sp,-16
    emit_2_bytes(0xE406); // c.sdsp ra,8(sp)
    emit_2_bytes(0xE022); // c.sdsp s0,0(sp)
    emit_2_bytes(0x840A); // c.mv s0,sp
    emit_with_frame_offset(0x40113, 0x28113, 0 - frame_size_of(symbol));
    // addi sp
}

// Reads (name: type, name: type). Returns true if the first one is self
unsafe fn read_parameters(step: u64) -> bool {
    let mut starts_with_self: bool = false;
    let mut parameter_number: u64 = 0;
    expect_symbol(b'(');
    while !is_symbol(b')') {
        if read_parameter(step, parameter_number) {
            starts_with_self = true;
        }
        parameter_number = parameter_number + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    expect_symbol(b')');
    return starts_with_self;
}

// Adds a function to the symbols. Its parameters are the last ones of PARAMETER_TYPE
unsafe fn add_function(name: u64, first_parameter: u64, starts_with_self: bool) {
    let mut symbol: u64 = 0;
    if IMPL_TYPE == NONE {
        symbol = add_global(name, SYMBOL_FUNCTION, FUNCTION_RESULT_TYPE, 0);
    } else {
        symbol = add_method_symbol(name, FUNCTION_RESULT_TYPE);
    }
    write_in_table(SYMBOL_HAS_SELF, symbol, starts_with_self as u64);
    write_in_table(SYMBOL_FIRST_PARAMETER, symbol, first_parameter);
    write_in_table(
        SYMBOL_PARAMETERS_COUNT,
        symbol,
        PARAMETERS_COUNT - first_parameter,
    );
}

// Reads a function, after "fn". Before READ_FUNCTIONS, only goes over it
unsafe fn read_function(step: u64) {
    let name: u64 = read_name();
    let first_parameter: u64 = PARAMETERS_COUNT;
    let mut symbol: u64 = global_with_name(name);
    if IMPL_TYPE != NONE {
        symbol = find_method(IMPL_TYPE, name);
    }
    if step < READ_FUNCTIONS {
        skip_to(b'{');
        skip_block();
        return;
    }
    FRAME_OFFSET = 0;
    FRAME_SIZE = 0;
    if step == WRITE_CODE {
        emit_function_start(symbol);
    }
    accept_lifetimes();
    let starts_with_self: bool = read_parameters(step);
    FUNCTION_RESULT_TYPE = UNIT;
    let has_result: bool = is_symbol_of_two(b'-', b'>');
    if has_result {
        read_next_token();
        FUNCTION_RESULT_TYPE = read_type();
    }
    if step == WRITE_CODE {
        compile_function_body(symbol);
        return;
    }
    add_function(name, first_parameter, starts_with_self);
    skip_block();
}

// Reads impl Type { functions }, after "impl"
unsafe fn read_impl(step: u64) {
    accept_lifetimes();
    if step < READ_FUNCTIONS {
        skip_to(b'{');
        skip_block();
        return;
    }
    let impl_type: u64 = read_type();
    let cannot_have_methods: bool = !is_struct(impl_type) && !is_enum(impl_type);
    if cannot_have_methods {
        fail(b"struct expected\0".as_ptr() as *mut u8);
    }
    IMPL_TYPE = impl_type;
    expect_symbol(b'{');
    while !accept_symbol(b'}') {
        SYMBOLS_COUNT = GLOBALS_COUNT;
        accept_word(WORD_PUB);
        accept_word(WORD_UNSAFE);
        if !accept_word(WORD_FN) {
            fail(b"fn expected\0".as_ptr() as *mut u8);
        }
        read_function(step);
    }
    IMPL_TYPE = 0;
}

// Reads a struct, after "struct"
unsafe fn read_struct(step: u64) {
    let name: u64 = read_name();
    accept_lifetimes();
    if step == READ_NAMES {
        let struct_type: u64 = new_type();
        // Not 0: the type is a struct
        write_in_table(TYPE_FIRST_FIELD, struct_type, 1);
        add_global(name, SYMBOL_STRUCT_OR_ENUM, struct_type, 0);
    }
    if step != READ_FIELDS {
        skip_block();
        return;
    }
    read_fields(type_of_symbol(global_with_name(name)));
}

unsafe fn add_field(first_field: u64, name: u64) {
    let has_too_many_fields: bool = FIELDS_COUNT >= TABLE_MAX || FIELDS_COUNT - first_field == 64;
    if has_too_many_fields {
        fail(b"too many fields\0".as_ptr() as *mut u8);
    }
    write_in_table(FIELD_NAME, FIELDS_COUNT, name);
    write_in_table(FIELD_TYPE, FIELDS_COUNT, read_type());
    FIELDS_COUNT = FIELDS_COUNT + 1;
}

// Reads the types (type, type) of a variant
unsafe fn read_tuple(fields_type: u64) {
    let first_field: u64 = FIELDS_COUNT;
    expect_symbol(b'(');
    while !is_symbol(b')') {
        add_field(first_field, 0);
        if !accept_symbol(b',') {
            break;
        }
    }
    expect_symbol(b')');
    if FIELDS_COUNT == first_field {
        fail(b"type expected\0".as_ptr() as *mut u8);
    }
    write_in_table(TYPE_FIRST_FIELD, fields_type, first_field);
    write_in_table(TYPE_PARTS_COUNT, fields_type, FIELDS_COUNT - first_field);
}

// Reads a variant: Name, Name = 3, Name(type) or Name { field: type }. Returns its number, which
// is next_number if the source does not give one
unsafe fn read_variant(enum_type: u64, next_number: u64) -> u64 {
    let mut variant_number: u64 = next_number;
    let variant: u64 = VARIANTS_COUNT;
    if variant >= TABLE_MAX {
        fail(b"too many variants\0".as_ptr() as *mut u8);
    }
    let variant_name: u64 = read_name();
    if find_variant(enum_type, variant_name) != NONE {
        fail(b"name used twice\0".as_ptr() as *mut u8);
    }
    write_in_table(VARIANT_NAME, variant, variant_name);
    let has_fields: bool = is_symbol(b'(') || is_symbol(b'{');
    if has_fields {
        let fields_type: u64 = new_type();
        write_in_table(VARIANT_FIELDS_TYPE, variant, fields_type);
        write_in_table(TYPE_IS_VARIANT, fields_type, 1);
        write_in_table(TYPE_HAS_DATA, enum_type, 1);
        if is_symbol(b'(') {
            read_tuple(fields_type);
        } else {
            read_fields(fields_type);
        }
    }
    if accept_symbol(b'=') {
        let is_negative: bool = accept_symbol(b'-');
        if TOKEN_KIND != TOKEN_NUMBER {
            fail(b"number expected\0".as_ptr() as *mut u8);
        }
        variant_number = TOKEN_VALUE;
        if is_negative {
            variant_number = 0 - variant_number;
        }
        read_next_token();
    }
    write_in_table(VARIANT_NUMBER, variant, variant_number);
    VARIANTS_COUNT = VARIANTS_COUNT + 1;
    write_in_table(
        TYPE_PARTS_COUNT,
        enum_type,
        VARIANTS_COUNT - first_variant_of(enum_type),
    );
    return variant_number;
}

// Reads an enum, after "enum". A variant without a number has the one before it, plus 1
unsafe fn read_enum(step: u64) {
    let name: u64 = read_name();
    accept_lifetimes();
    if step == READ_NAMES {
        let enum_type: u64 = new_type();
        // Not 0: the type is an enum
        write_in_table(TYPE_FIRST_VARIANT, enum_type, 1);
        add_global(name, SYMBOL_STRUCT_OR_ENUM, enum_type, 0);
    }
    if step != READ_FIELDS {
        skip_block();
        return;
    }
    let enum_type: u64 = type_of_symbol(global_with_name(name));
    let mut next_number: u64 = 0;
    write_in_table(TYPE_FIRST_VARIANT, enum_type, VARIANTS_COUNT);
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        next_number = read_variant(enum_type, next_number) + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    expect_symbol(b'}');
}

// Reads { name: type, name: type }
unsafe fn read_fields(struct_type: u64) {
    let first_field: u64 = FIELDS_COUNT;
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        accept_word(WORD_PUB);
        let field_name: u64 = read_name();
        let mut other_field: u64 = first_field;
        while other_field < FIELDS_COUNT {
            if name_of_field(other_field) == field_name {
                fail(b"field used twice\0".as_ptr() as *mut u8);
            }
            other_field = other_field + 1;
        }
        expect_symbol(b':');
        add_field(first_field, field_name);
        if !accept_symbol(b',') {
            break;
        }
    }
    expect_symbol(b'}');
    write_in_table(TYPE_FIRST_FIELD, struct_type, first_field);
    write_in_table(TYPE_PARTS_COUNT, struct_type, FIELDS_COUNT - first_field);
}

// The value of a static is made of numbers only

// Writes a number in the bytes of the statics, the low byte first
unsafe fn write_static_bytes(number: u64, size: u64, static_offset: u64) {
    let mut remaining_bytes: u64 = number;
    let mut i: u64 = 0;
    let is_out_of_place: bool = remaining_bytes != 0 && static_offset + size > STATICS_SIZE_IN_FILE;
    if is_out_of_place {
        STATICS_SIZE_IN_FILE = static_offset + size;
    }
    while i < size {
        write_byte(STATIC_BYTES, static_offset + i, remaining_bytes as u8);
        remaining_bytes = remaining_bytes >> 8;
        i = i + 1;
    }
}

// Reads a number, a character or a bool, for a static
unsafe fn read_static_number(static_type: u64, static_offset: u64) {
    let is_negative: bool = accept_symbol(b'-');
    let mut number: u64 = TOKEN_VALUE;
    let mut number_type: u64 = UNTYPED_NUMBER;
    if TOKEN_KIND == TOKEN_CHARACTER {
        number_type = U8;
    } else if is_keyword(WORD_TRUE) || is_keyword(WORD_FALSE) {
        number_type = BOOL;
        number = 0;
        if is_keyword(WORD_TRUE) {
            number = 1;
        }
    } else if TOKEN_KIND != TOKEN_NUMBER {
        fail(b"number expected\0".as_ptr() as *mut u8);
    } else if TOKEN_NUMBER_TYPE != UNTYPED_NUMBER {
        number_type = TOKEN_NUMBER_TYPE;
    }
    read_next_token();
    if accept_word(WORD_AS) {
        number_type = read_type();
    }
    same_type(static_type, number_type);
    if is_negative {
        if !is_signed(static_type) {
            fail(b"wrong type for -\0".as_ptr() as *mut u8);
        }
        if number > 0 {
            check_number(number - 1, static_type);
        }
        number = 0 - number;
    } else if is_integer(static_type) {
        check_number(number, static_type);
    }
    write_static_bytes(number, size_of(static_type), static_offset);
}

// Reads [1, 2, 3] or [0; 3], after "[", for a static. For the second form, the value is read
// again for each item
unsafe fn read_static_array(array_type: u64, static_offset: u64) {
    let item_type_id: u64 = item_type(array_type);
    let items_count: u64 = parts_count_of(array_type);
    let item_size: u64 = size_of(item_type_id);
    let source_start: u64 = TOKEN_START;
    let mut done_count: u64 = 0;
    while !is_symbol(b']') {
        let has_too_many: bool = done_count == items_count && !is_symbol(b';');
        if has_too_many {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        read_static_value(
            item_type_id,
            static_offset + multiply(done_count, item_size),
        );
        done_count = done_count + 1;
        let is_repeated: bool = done_count == 1 && accept_symbol(b';');
        if is_repeated {
            if read_array_length() != items_count {
                fail(b"wrong type\0".as_ptr() as *mut u8);
            }
            let source_end: u64 = TOKEN_START;
            // The statics are 0 at the start
            while done_count < items_count && STATICS_SIZE_IN_FILE > static_offset {
                read_token_at(source_start);
                read_static_value(
                    item_type_id,
                    static_offset + multiply(done_count, item_size),
                );
                done_count = done_count + 1;
            }
            read_token_at(source_end);
            done_count = items_count;
            break;
        }
        if !accept_symbol(b',') {
            break;
        }
    }
    if done_count != items_count {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect_symbol(b']');
}

// Reads Type { fields } for a static
unsafe fn read_static_struct(struct_type: u64, static_offset: u64) {
    if read_type() != struct_type {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    read_static_fields(struct_type, static_offset);
}

// Reads Type::Variant for a static. The number of the variant is in the first 8 bytes, and its
// fields are at their own places
unsafe fn read_static_enum(enum_type: u64, static_offset: u64) {
    if read_type() != enum_type {
        fail(b"wrong type\0".as_ptr() as *mut u8);
    }
    if !is_path_separator() {
        fail(b"variant expected\0".as_ptr() as *mut u8);
    }
    read_next_token();
    let variant: u64 = find_variant(enum_type, read_name());
    if variant == NONE {
        fail(b"unknown variant\0".as_ptr() as *mut u8);
    }
    write_static_bytes(number_of_variant(variant), 8, static_offset);
    let fields_type: u64 = fields_type_of_variant(variant);
    if fields_type == NONE {
        return;
    }
    if !has_fields_without_names(fields_type) {
        read_static_fields(fields_type, static_offset);
        return;
    }
    let mut field: u64 = first_field_of(fields_type);
    let end_of_fields: u64 = field + parts_count_of(fields_type);
    expect_symbol(b'(');
    while !is_symbol(b')') {
        if field == end_of_fields {
            fail(b"too many values\0".as_ptr() as *mut u8);
        }
        read_static_value(type_of_field(field), static_offset + offset_of_field(field));
        field = field + 1;
        if !accept_symbol(b',') {
            break;
        }
    }
    if field != end_of_fields {
        fail(b"missing value\0".as_ptr() as *mut u8);
    }
    expect_symbol(b')');
}

// Reads { name: value, name: value } for a static
unsafe fn read_static_fields(struct_type: u64, static_offset: u64) {
    let first_field: u64 = first_field_of(struct_type);
    let mut seen_fields: u64 = 0;
    let mut read_count: u64 = 0;
    expect_symbol(b'{');
    while !is_symbol(b'}') {
        let field: u64 = find_field(struct_type, read_name());
        if seen_fields >> (field - first_field) & 1 == 1 {
            fail(b"field used twice\0".as_ptr() as *mut u8);
        }
        seen_fields = seen_fields | 1 << (field - first_field);
        read_count = read_count + 1;
        expect_symbol(b':');
        read_static_value(type_of_field(field), static_offset + offset_of_field(field));
        if !accept_symbol(b',') {
            break;
        }
    }
    if read_count != parts_count_of(struct_type) {
        fail(b"missing field\0".as_ptr() as *mut u8);
    }
    expect_symbol(b'}');
}

// Reads the value of a static. It is made of numbers only, no code runs for it
unsafe fn read_static_value(static_type: u64, static_offset: u64) {
    if is_struct(static_type) {
        read_static_struct(static_type, static_offset);
    } else if is_enum(static_type) {
        read_static_enum(static_type, static_offset);
    } else if !is_array(static_type) {
        read_static_number(static_type, static_offset);
    } else {
        expect_symbol(b'[');
        read_static_array(static_type, static_offset);
    }
}

// Reads static mut NAME: type = value; after "static"
unsafe fn read_static(step: u64) {
    if step != READ_FUNCTIONS {
        skip_to(b';');
        read_next_token();
        return;
    }
    if !accept_word(WORD_MUT) {
        fail(b"mut expected\0".as_ptr() as *mut u8);
    }
    let name: u64 = read_name();
    expect_symbol(b':');
    let static_type: u64 = read_type();
    expect_symbol(b'=');
    let static_offset: u64 = STATICS_SIZE;
    STATICS_SIZE = (STATICS_SIZE + size_of(static_type) + 7) >> 3 << 3;
    if STATICS_SIZE > STATICS_SIZE_MAX {
        fail(b"statics too big\0".as_ptr() as *mut u8);
    }
    read_static_value(static_type, static_offset);
    expect_symbol(b';');
    add_global(name, SYMBOL_STATIC, static_type, static_offset);
}

// Reads const NAME: type = value; after "const". Only the position of the value is kept
unsafe fn read_constant(step: u64) {
    let name: u64 = read_name();
    if step == READ_NAMES {
        skip_to(b'=');
        read_next_token();
        add_global(name, SYMBOL_CONSTANT, UNIT, TOKEN_START);
    }
    if step < READ_FUNCTIONS {
        skip_to(b';');
        read_next_token();
        return;
    }
    expect_symbol(b':');
    let constant_type: u64 = read_type();
    write_in_table(SYMBOL_TYPE, global_with_name(name), constant_type);
    expect_symbol(b'=');
    if step == READ_FUNCTIONS {
        skip_to(b';');
    } else {
        // Only to find errors
        let code_size_before: u64 = CODE_SIZE;
        same_type(constant_type, compile_expression(ANY_LEVEL, constant_type));
        CODE_SIZE = code_size_before;
    }
    expect_symbol(b';');
}

// Reads the whole source one time, for one step
unsafe fn read_items(step: u64) {
    read_token_at(0);
    while TOKEN_KIND != TOKEN_END {
        SYMBOLS_COUNT = GLOBALS_COUNT;
        FRAME_OFFSET = 0;
        accept_word(WORD_PUB);
        if accept_symbol(b'#') {
            // #[derive(Clone, Copy)] changes nothing here
            expect_symbol(b'[');
            skip_to(b']');
            read_next_token();
        } else if accept_word(WORD_STATIC) {
            read_static(step);
        } else if accept_word(WORD_CONST) {
            read_constant(step);
        } else if accept_word(WORD_STRUCT) {
            read_struct(step);
        } else if accept_word(WORD_ENUM) {
            read_enum(step);
        } else if accept_word(WORD_IMPL) {
            read_impl(step);
        } else {
            accept_word(WORD_UNSAFE);
            if !accept_word(WORD_FN) {
                fail(b"fn, static, const, struct, enum or impl expected\0".as_ptr() as *mut u8);
            }
            read_function(step);
        }
    }
}

unsafe fn measure_types() {
    let mut type_id: u64 = 0;
    while type_id < TYPES_COUNT {
        size_of(type_id);
        type_id = type_id + 1;
    }
}

// The program can call syscall(number, 6 values) without declaring it. emit_start has its code
unsafe fn add_syscall() {
    let mut i: u64 = 0;
    let symbol: u64 = add_global(WORD_SYSCALL, SYMBOL_FUNCTION, I64, 0);
    write_in_table(SYMBOL_PARAMETERS_COUNT, symbol, 7);
    while i < 7 {
        add_parameter(U64);
        i = i + 1;
    }
}

// Writes the first instructions of the program: call entry(argument count, arguments), then exit
// with its result. The function syscall follows them
unsafe fn emit_start() {
    let entry_symbol: u64 = global_with_name(WORD_ENTRY);
    if entry_symbol == NONE {
        fail(b"no function entry\0".as_ptr() as *mut u8);
    }
    emit_2_bytes(0x6502); // c.ldsp a0,0(sp)
    emit_2_bytes(0x2C); // c.addi4spn a1,sp,8
    emit_call(value_of_symbol(entry_symbol));
    emit_4_bytes(0x5D00893); // addi a7,x0,93
    emit_4_bytes(0x73); // ecall
    write_in_table(SYMBOL_VALUE, global_with_name(WORD_SYSCALL), CODE_SIZE);
    emit_2_bytes(0x88AA); // c.mv a7,a0
    emit_2_bytes(0x852E); // c.mv a0,a1
    emit_2_bytes(0x85B2); // c.mv a1,a2
    emit_2_bytes(0x8636); // c.mv a2,a3
    emit_2_bytes(0x86BA); // c.mv a3,a4
    emit_2_bytes(0x873E); // c.mv a4,a5
    emit_2_bytes(0x87C2); // c.mv a5,a6
    emit_4_bytes(0x73); // ecall
    emit_2_bytes(0x8082); // c.jr ra
}

// A segment is a part of the file that Linux loads in memory: from file_offset, to address. If
// the size in memory is larger, the rest is filled with 0
unsafe fn emit_segment(
    flags: u64,
    file_offset: u64,
    address: u64,
    size_in_file: u64,
    size_in_memory: u64,
) {
    emit_4_bytes(1); // PT_LOAD
    emit_4_bytes(flags);
    emit_8_bytes(file_offset); // p_offset
    emit_8_bytes(address); // p_vaddr
    emit_8_bytes(address); // p_paddr
    emit_8_bytes(size_in_file); // p_filesz
    emit_8_bytes(size_in_memory); // p_memsz
    emit_8_bytes(PAGE_SIZE); // p_align
}

// Writes the start of an ELF file, which Linux needs to start a program. There are two segments:
// the code, then the statics
unsafe fn emit_header() {
    let statics_file_offset: u64 = STATICS_START;
    emit_4_bytes(0x464C457F); // magic
    emit_4_bytes(0x3010102); // 64-bit, little-endian, version 1, Linux
    emit_8_bytes(0);
    emit_4_bytes(0xF30002); // executable, RISC-V
    emit_4_bytes(1);
    emit_8_bytes(CODE_ADDRESS + HEADERS_SIZE); // e_entry
    emit_8_bytes(64); // e_phoff
    emit_8_bytes(0); // e_shoff
    emit_4_bytes(1); // e_flags: EF_RISCV_RVC
    emit_4_bytes(0x380040); // e_ehsize, e_phentsize
    emit_8_bytes(2); // e_phnum
    emit_segment(5, 0, CODE_ADDRESS, statics_file_offset, statics_file_offset); // read, execute
    let statics_address: u64 = CODE_ADDRESS + PAGE_SIZE + statics_file_offset;
    emit_segment(
        6,
        statics_file_offset,
        statics_address,
        STATICS_SIZE_IN_FILE,
        STATICS_SIZE,
    ); // read, write
}

// Writes the code of the whole program, one time. It uses the positions of the labels that were
// found the time before
unsafe fn compile_program() {
    let old_positions: *mut u64 = LABEL_POSITION_LAST_TIME;
    LABEL_POSITION_LAST_TIME = LABEL_POSITION_THIS_TIME;
    LABEL_POSITION_THIS_TIME = old_positions;
    CODE_SIZE = 0;
    LABELS_COUNT = 0;
    UNKNOWN_LET = 0;
    HAS_NEW_LET_TYPE = 0;
    emit_header();
    emit_start();
    read_items(WRITE_CODE);
    while CODE_SIZE & 7 != 0 {
        emit_byte(0);
    }
}

unsafe fn open_file(path: *mut u8, flags: u64) -> u64 {
    // openat, from the current directory, with the mode 0700
    let file_number: i64 = syscall(LINUX_OPEN, (0 - 100) as u64, path as u64, flags, 448, 0, 0);
    if file_number < 0 {
        fail(b"cannot open a file\0".as_ptr() as *mut u8);
    }
    return file_number as u64;
}

unsafe fn read_source(path: *mut u8) {
    let file_number: u64 = open_file(path, 0);
    let mut size: u64 = 0;
    let mut read_now: i64 = 1;
    SOURCE = alloc(SOURCE_SIZE);
    while read_now > 0 {
        read_now = syscall(
            LINUX_READ,
            file_number,
            address_of_byte(SOURCE, size) as u64,
            SOURCE_MAX - size,
            0,
            0,
            0,
        );
        if read_now < 0 {
            fail(b"cannot read the input\0".as_ptr() as *mut u8);
        }
        size = size + read_now as u64;
    }
    if size >= SOURCE_MAX {
        fail(b"input too big\0".as_ptr() as *mut u8);
    }
}

unsafe fn write_output(path: *mut u8) {
    let file_number: u64 = open_file(path, 577); // O_WRONLY|O_CREAT|O_TRUNC
    let mut written_size: u64 = 0;
    while written_size < CODE_SIZE {
        let written_now: i64 = syscall(
            LINUX_WRITE,
            file_number,
            address_of_byte(CODE, written_size) as u64,
            CODE_SIZE - written_size,
            0,
            0,
            0,
        );
        if written_now <= 0 {
            fail(b"cannot write the output\0".as_ptr() as *mut u8);
        }
        written_size = written_size + written_now as u64;
    }
}

// A let whose type nothing gives is an i32
unsafe fn set_unknown_types() {
    let mut let_number: u64 = 1;
    while let_number < TABLE_SIZE {
        if type_of_let(let_number) == UNTYPED_NUMBER {
            write_in_table(LET_TYPE, let_number, I32);
        }
        let_number = let_number + 1;
    }
}

unsafe fn emit_statics() {
    let mut i: u64 = 0;
    while i < STATICS_SIZE_IN_FILE {
        emit_byte(byte_at(STATIC_BYTES, i));
        i = i + 1;
    }
}

// The source is compiled several times, because the code depends on things that come later:
// - until no let gets a new type
// - one time to find the size of each frame
// - one time to find the positions of the labels, now that the sizes of the frames are right
// - one last time, to write the right code
unsafe fn entry(arguments_count: u64, arguments: *mut *mut u8) -> u64 {
    // Read and write, private, without a file, not counted in advance
    FREE_MEMORY = syscall(LINUX_MMAP, 0, MEMORY_SIZE, 3, 0x4022, (0 - 1) as u64, 0) as *mut u8;
    if arguments_count != 3 {
        print(b"usage: rust1 input output\n\0".as_ptr() as *mut u8);
        return 2;
    }
    let input_path: *mut u8 = *arguments.add(1);
    let output_path: *mut u8 = *arguments.add(2);
    read_source(input_path);
    init_names();
    init_tables();
    LABEL_POSITION_LAST_TIME = alloc_table(LABELS_MAX);
    LABEL_POSITION_THIS_TIME = alloc_table(LABELS_MAX);
    CODE = alloc(CODE_SIZE_MAX);
    add_syscall();
    read_items(READ_NAMES);
    read_items(READ_FIELDS);
    measure_types();
    read_items(READ_FUNCTIONS);
    compile_program();
    while HAS_NEW_LET_TYPE != 0 {
        compile_program();
    }
    set_unknown_types();
    // The sizes of the frames, then the places of the labels
    compile_program();
    compile_program();
    STATICS_START = CODE_SIZE;
    IS_LAST_TIME = 1;
    compile_program();
    if CODE_SIZE != STATICS_START {
        fail(b"internal error: the size changed\0".as_ptr() as *mut u8);
    }
    emit_statics();
    write_output(output_path);
    return 0;
}
