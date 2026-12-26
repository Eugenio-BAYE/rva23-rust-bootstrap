// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Write a random program for rust1. Usage: generate number > program.rs
// The same number always gives the same program. The program mixes its results
// in one number of 64 bits, and writes it.

static mut RANDOM: u64 = 0;
static mut OUTPUT: *mut u8 = 0 as *mut u8;
static mut SIZE: usize = 0;

unsafe fn random(n: u64) -> u64 {
    RANDOM = RANDOM ^ RANDOM << 13;
    RANDOM = RANDOM ^ RANDOM >> 7;
    RANDOM = RANDOM ^ RANDOM << 17;
    return (RANDOM >> 20) % n;
}

unsafe fn put(text: *mut u8) {
    let mut i: usize = 0;
    while *text.add(i) != 0 {
        *OUTPUT.add(SIZE) = *text.add(i);
        SIZE = SIZE + 1;
        i = i + 1;
    }
}

unsafe fn put_number(n: u64) {
    if n > 9 {
        put_number(n / 10);
    }
    *OUTPUT.add(SIZE) = b'0' + (n % 10) as u8;
    SIZE = SIZE + 1;
}

// One of the words of the text, that are all of the same size
unsafe fn put_one(text: *mut u8, size: usize, n: u64) {
    let mut i: usize = 0;
    while i < size {
        let c: u8 = *text.add(n as usize * size + i);
        if c != b' ' {
            *OUTPUT.add(SIZE) = c;
            SIZE = SIZE + 1;
        }
        i = i + 1;
    }
}

// Types: 0 u64, 1 i64, 2 u8, 3 usize, 4 bool, 5 u16, 6 u32, 7 i8, 8 i16, 9 i32,
// 10 isize, from 11 structs, enums and arrays

static mut LARGE_TYPES: u64 = 6;
static mut LAST_TYPE: u64 = 11;

// For an array, all the fields have the same type
#[derive(Clone, Copy)]
struct Type {
    count: u64,
    is_array: bool,
    // Each field is then in its own variant: V0, V1(field) or V2 { x: field }, and
    // so on. V0 and V3 have no field
    is_enum: bool,
    // Count of all the numbers inside
    leaves: u64,
    fields: [u64; 6],
}

static mut TYPES: [Type; 20] = [Type {
    count: 0,
    is_array: false,
    is_enum: false,
    leaves: 1,
    fields: [0; 6],
}; 20];

unsafe fn random_type() -> u64 {
    if random(4) == 0 && LAST_TYPE > 11 {
        return 11 + random(LAST_TYPE - 11);
    }
    return random(11);
}

unsafe fn is_large(t: u64) -> bool {
    return t > 10;
}

unsafe fn add_type() {
    let t = LAST_TYPE as usize;
    let mut i: u64 = 0;
    let mut leaves: u64 = 0;
    TYPES[t].is_array = random(2) == 0;
    // The first one is not an enum, put_part needs one
    TYPES[t].is_enum = !TYPES[t].is_array && t > 11 && random(2) == 0;
    TYPES[t].count = 1 + random(5);
    while i < TYPES[t].count {
        let mut field = random_type();
        if TYPES[t].is_array && i > 0 {
            field = TYPES[t].fields[0];
        }
        if leaves + TYPES[field as usize].leaves > 30 {
            field = random(11);
        }
        if TYPES[t].is_array && i > 0 && field != TYPES[t].fields[0] {
            TYPES[t].count = i;
            break;
        }
        TYPES[t].fields[i as usize] = field;
        leaves += TYPES[field as usize].leaves;
        i += 1;
    }
    TYPES[t].leaves = leaves;
    LAST_TYPE += 1;
}

unsafe fn put_type(t: u64) {
    if is_large(t) && TYPES[t as usize].is_array {
        put(b"[\0".as_ptr() as *mut u8);
        put_type(TYPES[t as usize].fields[0]);
        put(b"; \0".as_ptr() as *mut u8);
        put_number(TYPES[t as usize].count);
        put(b"]\0".as_ptr() as *mut u8);
        return;
    }
    if is_large(t) {
        put(b"T\0".as_ptr() as *mut u8);
        put_number(t);
        return;
    }
    put_one(
        b"u64  i64  u8   usizebool u16  u32  i8   i16  i32  isize".as_ptr() as *mut u8,
        5,
        t,
    );
}

unsafe fn is_signed(t: u64) -> bool {
    return t == 1 || t > 6;
}

unsafe fn bits(t: u64) -> u64 {
    if t == 2 || t == 7 {
        return 8;
    }
    if t == 5 || t == 8 {
        return 16;
    }
    if t == 6 || t == 9 {
        return 32;
    }
    return 64;
}

// Variables that can be used here. Names from 100 are parameters

static mut VARIABLES: usize = 0;
static mut VARIABLE_NAME: *mut u64 = 0 as *mut u64;
static mut VARIABLE_TYPE: *mut u64 = 0 as *mut u64;

unsafe fn put_variable(name: u64) {
    if name >= 100 {
        put(b"a\0".as_ptr() as *mut u8);
        put_number(name - 100);
    } else {
        put(b"v\0".as_ptr() as *mut u8);
        put_number(name);
    }
}

unsafe fn add_variable(name: u64, t: u64) {
    *VARIABLE_NAME.add(VARIABLES) = name;
    *VARIABLE_TYPE.add(VARIABLES) = t;
    VARIABLES = VARIABLES + 1;
}

// A variable of this type, or of any type for 99. The result is its place + 1,
// 0 if there is none
unsafe fn find_variable(t: u64) -> usize {
    let mut tries: u64 = 0;
    while tries < 8 && VARIABLES > 0 {
        let i: usize = random(VARIABLES as u64) as usize;
        let mut last: usize = VARIABLES - 1;
        while *VARIABLE_NAME.add(last) != *VARIABLE_NAME.add(i) {
            last = last - 1;
        }
        if last == i && (t == 99 || *VARIABLE_TYPE.add(i) == t) {
            return i + 1;
        }
        tries = tries + 1;
    }
    return 0;
}

unsafe fn put_variant(t: u64, i: u64) {
    put_type(t);
    put(b"::V\0".as_ptr() as *mut u8);
    put_number(i);
}

// The pattern of a variant, with a variable for its field
unsafe fn put_variant_pattern(t: u64, i: u64, name: u64, mutable: bool) {
    put_variant(t, i);
    if i % 3 == 0 {
        return;
    }
    if i % 3 == 1 {
        put(b"(\0".as_ptr() as *mut u8);
    } else {
        put(b" { x: \0".as_ptr() as *mut u8);
    }
    if mutable {
        put(b"mut \0".as_ptr() as *mut u8);
    }
    put_variable(name);
    if i % 3 == 1 {
        put(b")\0".as_ptr() as *mut u8);
    } else {
        put(b" }\0".as_ptr() as *mut u8);
    }
}

// Write a value of a large type, only with numbers for a static
unsafe fn put_large(t: u64, depth: u64, is_static: bool) {
    let array = TYPES[t as usize].is_array;
    let mut i: u64 = 0;
    if TYPES[t as usize].is_enum {
        i = random(TYPES[t as usize].count);
        let field = TYPES[t as usize].fields[i as usize];
        put_variant(t, i);
        if i % 3 == 0 {
            return;
        }
        if i % 3 == 1 {
            put(b"(\0".as_ptr() as *mut u8);
        } else {
            put(b" { x: \0".as_ptr() as *mut u8);
        }
        if !is_static {
            expression(field, depth, 0);
        } else if is_large(field) {
            put_large(field, 0, true);
        } else {
            put_literal(field);
        }
        if i % 3 == 1 {
            put(b")\0".as_ptr() as *mut u8);
        } else {
            put(b" }\0".as_ptr() as *mut u8);
        }
        return;
    }
    if !array && !is_static && random(2) == 0 {
        put_type(t);
        put(b"::new(\0".as_ptr() as *mut u8);
        while i < TYPES[t as usize].count {
            expression(TYPES[t as usize].fields[i as usize], depth, 0);
            put(b", \0".as_ptr() as *mut u8);
            i += 1;
        }
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if array {
        put(b"[\0".as_ptr() as *mut u8);
    } else {
        put_type(t);
        put(b" { \0".as_ptr() as *mut u8);
    }
    while i < TYPES[t as usize].count {
        let field = TYPES[t as usize].fields[i as usize];
        if !array {
            put(b"f\0".as_ptr() as *mut u8);
            put_number(i);
            put(b": \0".as_ptr() as *mut u8);
        }
        if !is_static {
            expression(field, depth, 0);
        } else if is_large(field) {
            put_large(field, 0, true);
        } else {
            if is_signed(field) && random(2) == 0 {
                put(b"-\0".as_ptr() as *mut u8);
            }
            put_literal(field);
        }
        if array && i == 0 && random(3) == 0 {
            put(b"; \0".as_ptr() as *mut u8);
            put_number(TYPES[t as usize].count);
            break;
        }
        if i + 1 < TYPES[t as usize].count || random(4) == 0 {
            put(b", \0".as_ptr() as *mut u8);
        }
        i += 1;
    }
    if array {
        put(b"]\0".as_ptr() as *mut u8);
    } else {
        put(b" }\0".as_ptr() as *mut u8);
    }
}

// Write the place of a number in a large variable or static, and return its
// type. If it is only read, the result of a method is possible too
unsafe fn put_part(most: u64, read: bool) -> u64 {
    let mut depth = most;
    let mut t = 11 + random(LAST_TYPE - 11);
    if !read && TYPES[t as usize].is_enum {
        t = 11;
    }
    let v = find_variable(t);
    let form = random(8);
    if form == 0 {
        put(b"(*(&raw mut \0".as_ptr() as *mut u8);
    }
    if form == 1 && TYPES[t as usize].is_array {
        put(b"part\0".as_ptr() as *mut u8);
        put_number(t);
        put(b"(&mut \0".as_ptr() as *mut u8);
        depth = 0;
    } else if form == 1 || form == 2 {
        put(b"point\0".as_ptr() as *mut u8);
        put_number(t);
        put(b"(&mut \0".as_ptr() as *mut u8);
        // A variable cannot be used again during this time
        depth = 0;
    }
    if form == 3 {
        put(b"r\0".as_ptr() as *mut u8);
        put_number(t);
    } else if form == 4 {
        put(b"(*r\0".as_ptr() as *mut u8);
        put_number(t);
        put(b")\0".as_ptr() as *mut u8);
    } else if v == 0 {
        put_static(t);
    } else {
        put_variable(*VARIABLE_NAME.add(v - 1));
    }
    if form == 1 && TYPES[t as usize].is_array && random(2) == 0 {
        put(b"[..]\0".as_ptr() as *mut u8);
    }
    if form == 0 {
        put(b"))\0".as_ptr() as *mut u8);
    }
    if form == 1 || form == 2 {
        put(b")\0".as_ptr() as *mut u8);
    }
    while is_large(t) && (read || !TYPES[t as usize].is_enum) {
        let i = random(TYPES[t as usize].count);
        if !TYPES[t as usize].is_array {
            let getter = read && (random(3) == 0 || TYPES[t as usize].is_enum);
            if getter {
                put(b".get\0".as_ptr() as *mut u8);
            } else {
                put(b".f\0".as_ptr() as *mut u8);
            }
            put_number(i);
            if getter {
                put(b"()\0".as_ptr() as *mut u8);
            }
        } else if depth == 0 || random(2) == 0 {
            put(b"[\0".as_ptr() as *mut u8);
            put_number(i);
            put(b"]\0".as_ptr() as *mut u8);
        } else {
            put(b"[(\0".as_ptr() as *mut u8);
            expression(3, depth - 1, 0);
            put(b") % \0".as_ptr() as *mut u8);
            put_number(TYPES[t as usize].count);
            put(b"]\0".as_ptr() as *mut u8);
        }
        t = TYPES[t as usize].fields[i as usize];
    }
    return t;
}

// Functions. Each one only calls the ones with a higher number

static mut FUNCTIONS: u64 = 4;
static mut FUNCTION: u64 = 0;
static mut FUNCTION_TYPE: *mut u64 = 0 as *mut u64;
static mut FUNCTION_COUNT: *mut u64 = 0 as *mut u64;
static mut PARAMETER_TYPE: *mut u64 = 0 as *mut u64;

unsafe fn put_call(f: u64, depth: u64) {
    let mut i: u64 = 0;
    put(b"f\0".as_ptr() as *mut u8);
    put_number(f);
    put(b"(p, q\0".as_ptr() as *mut u8);
    while i < *FUNCTION_COUNT.add(f as usize) {
        put(b", \0".as_ptr() as *mut u8);
        expression(*PARAMETER_TYPE.add((f * 8 + i) as usize), depth, 0);
        i = i + 1;
    }
    put(b")\0".as_ptr() as *mut u8);
}

// Expressions

unsafe fn put_literal(t: u64) {
    let form: u64 = random(4);
    if t == 4 {
        put_one(b"false true  ".as_ptr() as *mut u8, 6, random(2));
    } else if t == 2 && form == 0 {
        put_one(
            b"b'x' b'\\n'b'\\''b'\\\\'b'\"' b',' b'\\0'".as_ptr() as *mut u8,
            5,
            random(7),
        );
    } else {
        put_digits(t, form);
    }
}

unsafe fn put_digits(t: u64, form: u64) {
    let mut size = bits(t);
    if is_signed(t) {
        size -= 1;
    }
    let max: u64 = !0 >> 64 - size;
    if form == 0 {
        put_number(random(100));
    } else if form == 1 {
        put_number((random(0x7FFFFFFFFF) >> random(39)) & max);
    } else if form == 2 {
        put_number((1 << random(size)) - random(2));
    } else {
        put_number((random(8) * 2048 + 2046 + random(4)) & max);
    }
}

// A number without its type, sometimes with ! or -
unsafe fn put_free_literal(t: u64) {
    let form: u64 = random(6);
    if form == 0 {
        put(b"!\0".as_ptr() as *mut u8);
    }
    if form == 1 && is_signed(t) {
        put(b"-\0".as_ptr() as *mut u8);
    }
    put_literal(t);
}

unsafe fn put_memory(t: u64, depth: u64) {
    if t == 0 {
        put(b"*p.add((\0".as_ptr() as *mut u8);
    } else if random(2) == 0 {
        put(b"*q.add((\0".as_ptr() as *mut u8);
    } else {
        put(b"*(p as *mut u8).add((\0".as_ptr() as *mut u8);
    }
    expression(3, depth, 0);
    put(b") & 7)\0".as_ptr() as *mut u8);
}

unsafe fn put_static(t: u64) {
    if is_large(t) {
        put(b"L\0".as_ptr() as *mut u8);
        put_number(t);
        return;
    }
    put_one(
        b"SU64  SI64  SU8   SUSIZESBOOL SU16  SU32  SI8   SI16  SI32  SISIZE".as_ptr() as *mut u8,
        6,
        t,
    );
}

// Call a method that changes a static. Not possible if the type is not a struct
unsafe fn put_set(t: u64, depth: u64) -> bool {
    let owner = 11 + random(LAST_TYPE - 11);
    let i = random(TYPES[owner as usize].count);
    let field = TYPES[owner as usize].fields[i as usize];
    if TYPES[owner as usize].is_array || is_large(field) {
        return false;
    }
    put(b"(\0".as_ptr() as *mut u8);
    if random(2) == 0 {
        put_static(owner);
    } else {
        put(b"r\0".as_ptr() as *mut u8);
        put_number(owner);
    }
    put(b".set\0".as_ptr() as *mut u8);
    put_number(i);
    put(b"(\0".as_ptr() as *mut u8);
    expression(field, depth, 0);
    put(b")\0".as_ptr() as *mut u8);
    if field == 4 {
        put(b" as u8\0".as_ptr() as *mut u8);
    }
    put(b" as \0".as_ptr() as *mut u8);
    put_type(t);
    put(b")\0".as_ptr() as *mut u8);
    return true;
}

// A range inside a length, with a part of it at least. The result is its length
unsafe fn put_range(length: u64) -> u64 {
    let start = random(length);
    let end = start + 1 + random(length - start);
    put(b"[\0".as_ptr() as *mut u8);
    if start > 0 || random(2) == 0 {
        put_number(start);
    }
    put(b"..\0".as_ptr() as *mut u8);
    if end < length || random(2) == 0 {
        put_number(end);
    }
    put(b"]\0".as_ptr() as *mut u8);
    return end - start;
}

// An item of an array of numbers, through a slice
unsafe fn put_item(t: u64, depth: u64) -> bool {
    let array = 11 + random(LAST_TYPE - 11);
    let item = TYPES[array as usize].fields[0];
    let form = random(4);
    let mut borrowed = false;
    if !TYPES[array as usize].is_array || is_large(item) || t == 4 {
        return false;
    }
    put(b"(item\0".as_ptr() as *mut u8);
    put_number(array);
    put(b"(&\0".as_ptr() as *mut u8);
    if form == 0 {
        expression(array, depth, 0);
    } else {
        let v = find_variable(array);
        borrowed = v != 0;
        if form == 1 {
            put(b"(&\0".as_ptr() as *mut u8);
        }
        if v == 0 {
            put_static(array);
        } else {
            put_variable(*VARIABLE_NAME.add(v - 1));
        }
        let size = put_range(TYPES[array as usize].count);
        if form == 1 {
            put(b")\0".as_ptr() as *mut u8);
            put_range(size);
        }
    }
    put(b", \0".as_ptr() as *mut u8);
    // A variable cannot be changed while the slice is used
    if borrowed {
        put_number(random(50));
    } else {
        expression(3, depth, 0);
    }
    put(b")\0".as_ptr() as *mut u8);
    if item == 4 {
        put(b" as u8\0".as_ptr() as *mut u8);
    }
    put(b" as \0".as_ptr() as *mut u8);
    put_type(t);
    put(b")\0".as_ptr() as *mut u8);
    return true;
}

static mut IN_LOOP: bool = false;

// The value of a case. In all of them but the last one, it can be a number
// without a type
unsafe fn put_case(t: u64, depth: u64, last: bool) {
    let form = random(6);
    if form == 0 && !last && t != 4 && !is_large(t) {
        put_free_literal(t);
    } else if form == 1 {
        let variables = VARIABLES;
        let name = random(12);
        let u = random_type();
        put(b"{ \0".as_ptr() as *mut u8);
        if IN_LOOP && random(2) == 0 {
            put(b"if \0".as_ptr() as *mut u8);
            expression(4, depth, 0);
            if random(2) == 0 {
                put(b" { break; } \0".as_ptr() as *mut u8);
            } else {
                put(b" { continue } \0".as_ptr() as *mut u8);
            }
        }
        put(b"let mut \0".as_ptr() as *mut u8);
        put_variable(name);
        put(b" = \0".as_ptr() as *mut u8);
        expression(u, depth, 0);
        put(b"; \0".as_ptr() as *mut u8);
        add_variable(name, u);
        expression(t, depth, 0);
        put(b" }\0".as_ptr() as *mut u8);
        VARIABLES = variables;
    } else {
        expression(t, depth, 0);
    }
}

unsafe fn put_if_value(t: u64, depth: u64) {
    let variables = VARIABLES;
    let u = 11 + random(LAST_TYPE - 11);
    put(b"(if \0".as_ptr() as *mut u8);
    if TYPES[u as usize].is_enum {
        let i = random(TYPES[u as usize].count);
        let name = random(12);
        put(b"let \0".as_ptr() as *mut u8);
        put_variant_pattern(u, i, name, true);
        put(b" = (\0".as_ptr() as *mut u8);
        expression(u, depth, 0);
        put(b")\0".as_ptr() as *mut u8);
        if i % 3 > 0 {
            add_variable(name, TYPES[u as usize].fields[i as usize]);
        }
    } else {
        expression(4, depth, 0);
    }
    put(b" { \0".as_ptr() as *mut u8);
    put_case(t, depth, false);
    VARIABLES = variables;
    put(b" } else { \0".as_ptr() as *mut u8);
    put_case(t, depth, true);
    put(b" })\0".as_ptr() as *mut u8);
}

unsafe fn put_match(t: u64, depth: u64) {
    let mut u = random_type();
    let variables = VARIABLES;
    let mut i: u64 = 0;
    if is_large(u) && !TYPES[u as usize].is_enum || u == 4 {
        u = 1;
    }
    put(b"(match (\0".as_ptr() as *mut u8);
    expression(u, depth, 0);
    put(b") { \0".as_ptr() as *mut u8);
    while i < 4 {
        let form = random(5);
        let name = random(12);
        if is_large(u) {
            if i < TYPES[u as usize].count {
                put_variant_pattern(u, i, name, true);
                if i % 3 > 0 {
                    add_variable(name, TYPES[u as usize].fields[i as usize]);
                }
            } else {
                break;
            }
        } else if form == 0 {
            let n = random(60);
            put_number(n);
            put(b"..=\0".as_ptr() as *mut u8);
            put_number(n + random(60));
        } else if form == 1 {
            put_digits(u, 1);
            put(b" | \0".as_ptr() as *mut u8);
            put_digits(u, 0);
        } else if form == 2 {
            put(b"mut \0".as_ptr() as *mut u8);
            put_variable(name);
            add_variable(name, u);
        } else {
            put_digits(u, 0);
        }
        if form == 2 || form == 3 {
            put(b" if \0".as_ptr() as *mut u8);
            expression(4, depth, 0);
        }
        put(b" => \0".as_ptr() as *mut u8);
        put_case(t, depth, false);
        VARIABLES = variables;
        put(b", \0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b"_ => \0".as_ptr() as *mut u8);
    put_case(t, depth, true);
    put(b" })\0".as_ptr() as *mut u8);
}

unsafe fn put_simple(t: u64, depth: u64) {
    let form: u64 = random(10);
    if form < 4 {
        let v: usize = find_variable(t);
        if v != 0 {
            put_variable(*VARIABLE_NAME.add(v - 1));
            return;
        }
    }
    if form < 6 && depth > 0 && FUNCTION + 1 < FUNCTIONS {
        let f: u64 = FUNCTION + 1 + random(FUNCTIONS - FUNCTION - 1);
        if *FUNCTION_TYPE.add(f as usize) == t {
            put_call(f, depth - 1);
            return;
        }
    }
    if form < 7 {
        put_static(t);
        return;
    }
    if form == 7 && depth > 0 && (t == 0 || t == 2) {
        put_memory(t, depth - 1);
        return;
    }
    if form == 8 && t == 2 {
        put(b"*(b\"a\\0b\\\\\\\"c/;\\n#\".as_ptr() as *mut u8).add(\0".as_ptr() as *mut u8);
        put_number(random(8));
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if form == 9 && random(2) == 0 {
        put(b"C\0".as_ptr() as *mut u8);
        put_static(t);
        return;
    }
    if depth > 0 && random(8) == 0 {
        put_if_value(t, depth - 1);
        return;
    }
    if depth > 0 && random(8) == 0 {
        put_match(t, depth - 1);
        return;
    }
    if depth > 0 && random(6) == 0 {
        put(b"copy\0".as_ptr() as *mut u8);
        put_number(t);
        put(b"(&(\0".as_ptr() as *mut u8);
        expression(t, depth - 1, 0);
        put(b"))\0".as_ptr() as *mut u8);
        return;
    }
    if depth > 0 && !is_large(t) && random(5) == 0 && put_item(t, depth - 1) {
        return;
    }
    if depth > 0 && t != 4 && !is_large(t) && random(8) == 0 && put_set(t, depth - 1) {
        return;
    }
    if is_large(t) {
        put(b"(\0".as_ptr() as *mut u8);
        if depth > 1 {
            put_large(t, 1, false);
        } else {
            put_large(t, 0, false);
        }
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if random(3) == 0 {
        put(b"(\0".as_ptr() as *mut u8);
        put_part(depth, true);
        if t == 4 {
            put(b" as u64 & 1 == 1)\0".as_ptr() as *mut u8);
            return;
        }
        put(b" as \0".as_ptr() as *mut u8);
        put_type(t);
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if t == 4 {
        put_literal(t);
        return;
    }
    if form == 8 {
        // Numbers only, computed as i32
        put(b"((\0".as_ptr() as *mut u8);
        put_free_literal(9);
        put_one(b" +  -  *  &  |  ^ ".as_ptr() as *mut u8, 3, random(6));
        put(b" \0".as_ptr() as *mut u8);
        put_free_literal(9);
        put(b" >> \0".as_ptr() as *mut u8);
        put_number(random(32));
        put(b") as \0".as_ptr() as *mut u8);
        put_type(t);
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if random(2) == 0 {
        put_digits(t, random(4));
        put_type(t);
        return;
    }
    put(b"(\0".as_ptr() as *mut u8);
    put_literal(t);
    put(b" as \0".as_ptr() as *mut u8);
    put_type(t);
    put(b")\0".as_ptr() as *mut u8);
}

unsafe fn operands(t: u64, depth: u64, left: u64, right: u64, operator: *mut u8) {
    if t != 4 && random(8) == 0 {
        put_free_literal(t);
        put(operator);
        put_simple(t, depth);
        return;
    }
    expression(t, depth, left);
    put(operator);
    if t != 4 && random(4) == 0 {
        put_free_literal(t);
    } else {
        expression(t, depth, right);
    }
}

unsafe fn put_operation(t: u64, depth: u64, p: u64) {
    if p == 1 {
        operands(4, depth, 0, 1, b" || \0".as_ptr() as *mut u8);
    }
    if p == 2 {
        operands(4, depth, 1, 2, b" && \0".as_ptr() as *mut u8);
    }
    if p == 3 {
        let form: u64 = random(6);
        let mut operator: *mut u8 = b" == \0".as_ptr() as *mut u8;
        if form == 1 {
            operator = b" != \0".as_ptr() as *mut u8;
        }
        if form == 2 {
            operator = b" < \0".as_ptr() as *mut u8;
        }
        if form == 3 {
            operator = b" > \0".as_ptr() as *mut u8;
        }
        if form == 4 {
            operator = b" <= \0".as_ptr() as *mut u8;
        }
        if form == 5 {
            operator = b" >= \0".as_ptr() as *mut u8;
        }
        operands(random(11), depth, 3, 3, operator);
    }
    if p == 4 {
        operands(t, depth, 3, 4, b" | \0".as_ptr() as *mut u8);
    }
    if p == 5 {
        operands(t, depth, 4, 5, b" ^ \0".as_ptr() as *mut u8);
    }
    if p == 6 {
        operands(t, depth, 5, 6, b" & \0".as_ptr() as *mut u8);
    }
    if p == 7 {
        expression(t, depth, 6);
        if random(2) == 0 {
            put(b" << \0".as_ptr() as *mut u8);
        } else {
            put(b" >> \0".as_ptr() as *mut u8);
        }
        put_number(random(bits(t)));
    }
    if p == 8 {
        if random(2) == 0 {
            operands(t, depth, 7, 8, b" + \0".as_ptr() as *mut u8);
        } else {
            operands(t, depth, 7, 8, b" - \0".as_ptr() as *mut u8);
        }
    }
    if p == 9 {
        let form: u64 = random(3);
        if form == 0 {
            operands(t, depth, 8, 9, b" * \0".as_ptr() as *mut u8);
            return;
        }
        // Never divide by 0 or by -1
        expression(t, depth, 8);
        if form == 1 {
            put(b" / ((\0".as_ptr() as *mut u8);
        } else {
            put(b" % ((\0".as_ptr() as *mut u8);
        }
        expression(t, depth, 0);
        put(b") & 63 | 1)\0".as_ptr() as *mut u8);
    }
}

// Write a value of type t. Parentheses are needed if its operator has a
// precedence of min or less, and there are sometimes useless ones
unsafe fn expression(t: u64, depth: u64, min: u64) {
    let form: u64 = random(10);
    if depth == 0 || form < 2 || is_large(t) {
        put_simple(t, depth);
        return;
    }
    if form == 2 {
        put(b"!\0".as_ptr() as *mut u8);
        expression(t, depth - 1, 9);
        return;
    }
    if form == 3 && t != 4 {
        put(b"(\0".as_ptr() as *mut u8);
        expression(random(11), depth - 1, 9);
        put(b" as \0".as_ptr() as *mut u8);
        put_type(t);
        put(b")\0".as_ptr() as *mut u8);
        return;
    }
    if form == 4 && is_signed(t) {
        put(b"-\0".as_ptr() as *mut u8);
        expression(t, depth - 1, 9);
        return;
    }
    let mut p: u64 = 4 + random(6);
    if t == 4 {
        p = 1 + random(6);
    }
    let parentheses: bool = p <= min || random(10) == 0;
    if parentheses {
        put(b"(\0".as_ptr() as *mut u8);
    }
    put_operation(t, depth - 1, p);
    if parentheses {
        put(b")\0".as_ptr() as *mut u8);
    }
}

// Statements

static mut COUNTERS: u64 = 0;

unsafe fn put_line(depth: u64) {
    let mut i: u64 = 0;
    put(b"\n\0".as_ptr() as *mut u8);
    while i < 5 - depth {
        put(b"    \0".as_ptr() as *mut u8);
        i = i + 1;
    }
}

unsafe fn put_let() {
    let t = random_type();
    let name: u64 = random(12);
    put(b"let mut \0".as_ptr() as *mut u8);
    put_variable(name);
    let typed = random(3) > 0;
    if typed {
        put(b": \0".as_ptr() as *mut u8);
        put_type(t);
    }
    put(b" = \0".as_ptr() as *mut u8);
    if random(6) > 0 || is_large(t) {
        expression(t, 3, 0);
    } else if typed || t == 4 {
        put_free_literal(t);
    } else {
        // The type comes from the next line, or is i32 without it
        put_number(random(100));
        if t != 9 {
            put(b"; \0".as_ptr() as *mut u8);
            put_static(t);
            put(b" = \0".as_ptr() as *mut u8);
            put_variable(name);
        }
    }
    put(b";\0".as_ptr() as *mut u8);
    add_variable(name, t);
}

unsafe fn put_block(depth: u64, in_loop: bool) {
    let old = IN_LOOP;
    IN_LOOP = in_loop;
    let variables: usize = VARIABLES;
    let mut n: u64 = 1 + random(4);
    put(b" {\0".as_ptr() as *mut u8);
    while n > 0 {
        put_line(depth);
        put_statement(depth, in_loop);
        n = n - 1;
    }
    put_line(depth + 1);
    put(b"}\0".as_ptr() as *mut u8);
    VARIABLES = variables;
    IN_LOOP = old;
}

unsafe fn put_if(depth: u64, in_loop: bool) {
    put(b"if \0".as_ptr() as *mut u8);
    expression(4, 3, 0);
    put_block(depth - 1, in_loop);
    if random(3) == 0 {
        put(b" else \0".as_ptr() as *mut u8);
        put_if(depth, in_loop);
    } else if random(2) == 0 {
        put(b" else\0".as_ptr() as *mut u8);
        put_block(depth - 1, in_loop);
    }
}

unsafe fn put_while(depth: u64) {
    let counter: u64 = COUNTERS;
    COUNTERS = COUNTERS + 1;
    put(b"let mut n\0".as_ptr() as *mut u8);
    put_number(counter);
    if random(2) == 0 {
        put(b": u64\0".as_ptr() as *mut u8);
    }
    put(b" = 0;\0".as_ptr() as *mut u8);
    put_line(depth);
    if random(3) == 0 {
        put(b"loop {\0".as_ptr() as *mut u8);
        put_line(depth - 1);
        put(b"n\0".as_ptr() as *mut u8);
        put_number(counter);
        put(b" += 1;\0".as_ptr() as *mut u8);
        put_line(depth - 1);
        put(b"if n\0".as_ptr() as *mut u8);
        put_number(counter);
        put(b" > \0".as_ptr() as *mut u8);
        put_number(1 + random(4));
        put(b" { break; }\0".as_ptr() as *mut u8);
        put_line(depth - 1);
        put(b"if true\0".as_ptr() as *mut u8);
        put_block(depth - 2, true);
        put_line(depth);
        put(b"}\0".as_ptr() as *mut u8);
        return;
    }
    put(b"while n\0".as_ptr() as *mut u8);
    put_number(counter);
    put(b" < \0".as_ptr() as *mut u8);
    put_number(1 + random(4));
    if random(3) == 0 {
        put(b" && \0".as_ptr() as *mut u8);
        // break is not possible in a condition
        let old = IN_LOOP;
        IN_LOOP = false;
        expression(4, 2, 2);
        IN_LOOP = old;
    }
    put(b" {\0".as_ptr() as *mut u8);
    put_line(depth - 1);
    put(b"n\0".as_ptr() as *mut u8);
    put_number(counter);
    put(b" = n\0".as_ptr() as *mut u8);
    put_number(counter);
    put(b" + 1;\0".as_ptr() as *mut u8);
    put_line(depth - 1);
    put(b"if true\0".as_ptr() as *mut u8);
    put_block(depth - 2, true);
    put_line(depth);
    put(b"}\0".as_ptr() as *mut u8);
}

// The end of an assignment
unsafe fn put_assignment(t: u64) {
    let mut form = random(16);
    if is_large(t) {
        form = 15;
    }
    if t == 4 && form < 9 {
        put_one(b" &=  |=  ^= ".as_ptr() as *mut u8, 4, form / 3);
        put(b" \0".as_ptr() as *mut u8);
    } else if form < 6 {
        put_one(b" += -= *= &= |= ^=".as_ptr() as *mut u8, 3, form);
        put(b" \0".as_ptr() as *mut u8);
        if form == 5 {
            put_free_literal(t);
            put(b";\0".as_ptr() as *mut u8);
            return;
        }
    } else if form == 6 {
        put(b" /= ((\0".as_ptr() as *mut u8);
        expression(t, 2, 0);
        put(b") & 63 | 1);\0".as_ptr() as *mut u8);
        return;
    } else if form == 7 {
        put(b" %= ((\0".as_ptr() as *mut u8);
        expression(t, 2, 0);
        put(b") & 63 | 1);\0".as_ptr() as *mut u8);
        return;
    } else if form < 10 && t != 4 {
        if form == 8 {
            put(b" <<= \0".as_ptr() as *mut u8);
        } else {
            put(b" >>= \0".as_ptr() as *mut u8);
        }
        put_number(random(bits(t)));
        put(b";\0".as_ptr() as *mut u8);
        return;
    } else {
        put(b" = \0".as_ptr() as *mut u8);
    }
    expression(t, 3, 0);
    put(b";\0".as_ptr() as *mut u8);
}

unsafe fn put_statement(depth: u64, in_loop: bool) {
    let form: u64 = random(14);
    if form < 3 {
        let v: usize = find_variable(99);
        if v != 0 {
            put_variable(*VARIABLE_NAME.add(v - 1));
            put_assignment(*VARIABLE_TYPE.add(v - 1));
            return;
        }
    }
    if form < 5 {
        put_let();
    } else if form < 8 && depth > 0 {
        put_if(depth, in_loop);
    } else if form < 10 && depth > 1 {
        put_while(depth);
    } else if form == 10 && in_loop {
        put(b"if \0".as_ptr() as *mut u8);
        expression(4, 2, 0);
        if random(2) == 0 {
            put(b" { break; }\0".as_ptr() as *mut u8);
        } else {
            put(b" { continue; }\0".as_ptr() as *mut u8);
        }
    } else if form == 11 && FUNCTION < FUNCTIONS {
        put(b"if \0".as_ptr() as *mut u8);
        expression(4, 2, 0);
        put(b" { return \0".as_ptr() as *mut u8);
        expression(*FUNCTION_TYPE.add(FUNCTION as usize), 2, 0);
        put(b"; }\0".as_ptr() as *mut u8);
    } else if form == 12 && FUNCTION + 1 < FUNCTIONS {
        put_call(FUNCTION + 1 + random(FUNCTIONS - FUNCTION - 1), 2);
        put(b";\0".as_ptr() as *mut u8);
    } else if random(2) == 0 {
        put_assignment(put_part(2, false));
    } else {
        let t = random_type();
        if (t == 0 || t == 2) && random(2) == 0 {
            put_memory(t, 2);
        } else {
            put_static(t);
        }
        put_assignment(t);
    }
}

unsafe fn put_body() {
    let mut t: u64 = 11;
    while t < LAST_TYPE {
        put_line(4);
        put(b"let r\0".as_ptr() as *mut u8);
        put_number(t);
        if random(2) == 0 {
            put(b": &mut \0".as_ptr() as *mut u8);
            put_type(t);
        }
        put(b" = &mut L\0".as_ptr() as *mut u8);
        put_number(t);
        put(b";\0".as_ptr() as *mut u8);
        t += 1;
    }
    let mut n: u64 = 2 + random(6);
    while n > 0 {
        put_line(4);
        put_let();
        n = n - 1;
    }
    n = 1 + random(5);
    while n > 0 {
        put_line(4);
        put_statement(4, false);
        n = n - 1;
    }
}

unsafe fn put_function() {
    let mut i: u64 = 0;
    VARIABLES = 0;
    put(b"unsafe fn f\0".as_ptr() as *mut u8);
    put_number(FUNCTION);
    put(b"(p: *mut u64, q: *mut u8\0".as_ptr() as *mut u8);
    while i < *FUNCTION_COUNT.add(FUNCTION as usize) {
        let t: u64 = *PARAMETER_TYPE.add((FUNCTION * 8 + i) as usize);
        put(b", mut \0".as_ptr() as *mut u8);
        put_variable(100 + i);
        put(b": \0".as_ptr() as *mut u8);
        put_type(t);
        add_variable(100 + i, t);
        i = i + 1;
    }
    put(b") -> \0".as_ptr() as *mut u8);
    put_type(*FUNCTION_TYPE.add(FUNCTION as usize));
    put(b" {\0".as_ptr() as *mut u8);
    put_body();
    if random(2) == 0 {
        put(b"\n    \0".as_ptr() as *mut u8);
        expression(*FUNCTION_TYPE.add(FUNCTION as usize), 4, 0);
        put(b"\n}\n\n\0".as_ptr() as *mut u8);
        return;
    }
    put(b"\n    return \0".as_ptr() as *mut u8);
    expression(*FUNCTION_TYPE.add(FUNCTION as usize), 4, 0);
    put(b";\n}\n\n\0".as_ptr() as *mut u8);
}

// Functions that use slices, for each array type
unsafe fn put_slice_helpers(t: u64) {
    let item = TYPES[t as usize].fields[0];
    put(b"unsafe fn item\0".as_ptr() as *mut u8);
    put_number(t);
    put(b"(s: &[\0".as_ptr() as *mut u8);
    put_type(item);
    put(b"], i: usize) -> \0".as_ptr() as *mut u8);
    put_type(item);
    put(b" { SUSIZE += s.len(); return s[i % s.len()]; }\nunsafe fn part\0".as_ptr() as *mut u8);
    put_number(t);
    put(b"<'a>(s: &'a mut [\0".as_ptr() as *mut u8);
    put_type(item);
    put(b"]) -> &'a mut [\0".as_ptr() as *mut u8);
    put_type(item);
    put(b"] { return s; }\n\0".as_ptr() as *mut u8);
}

// Functions that use references, for each type
unsafe fn put_helpers(t: u64) {
    put(b"unsafe fn copy\0".as_ptr() as *mut u8);
    put_number(t);
    put(b"(r: &\0".as_ptr() as *mut u8);
    put_type(t);
    put(b") -> \0".as_ptr() as *mut u8);
    put_type(t);
    put(b" { return *r; }\n\0".as_ptr() as *mut u8);
    if !is_large(t) {
        return;
    }
    put(b"unsafe fn point\0".as_ptr() as *mut u8);
    put_number(t);
    put(b"<'a>(r: &'a mut \0".as_ptr() as *mut u8);
    put_type(t);
    put(b") -> &'a mut \0".as_ptr() as *mut u8);
    put_type(t);
    put(b" { return r; }\n\0".as_ptr() as *mut u8);
}

// The same methods for an enum. With another variant, they give the value 0
// or the one that they got
unsafe fn put_enum_methods(t: u64) {
    let mut i: u64 = 0;
    put(b"impl T\0".as_ptr() as *mut u8);
    put_number(t);
    put(b" {\n    fn tag(&self) -> u64 { match *self { \0".as_ptr() as *mut u8);
    while i < TYPES[t as usize].count {
        put_variant(t, i);
        if i % 3 == 1 {
            put(b"(..)\0".as_ptr() as *mut u8);
        }
        if i % 3 == 2 {
            put(b" { .. }\0".as_ptr() as *mut u8);
        }
        put(b" => \0".as_ptr() as *mut u8);
        put_number(i * 3 + 1);
        put(b", \0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b"} }\n\0".as_ptr() as *mut u8);
    i = 0;
    while i < TYPES[t as usize].count {
        let field = TYPES[t as usize].fields[i as usize];
        put(b"    fn get\0".as_ptr() as *mut u8);
        put_number(i);
        put(b"(&self) -> \0".as_ptr() as *mut u8);
        put_type(field);
        put(b" { match self { \0".as_ptr() as *mut u8);
        put_variant_pattern(t, i, 1, false);
        if i % 3 == 0 {
            put(b" => \0".as_ptr() as *mut u8);
            put_large_or_number(field);
        } else {
            put(b" => *v1\0".as_ptr() as *mut u8);
        }
        put(b", _ => \0".as_ptr() as *mut u8);
        put_large_or_number(field);
        put(b" } }\n    fn set\0".as_ptr() as *mut u8);
        put_number(i);
        put(b"(&mut self, value: \0".as_ptr() as *mut u8);
        put_type(field);
        put(b") -> \0".as_ptr() as *mut u8);
        put_type(field);
        put(b" { \0".as_ptr() as *mut u8);
        if i % 3 > 0 {
            put(b"if let \0".as_ptr() as *mut u8);
            put_variant_pattern(t, i, 1, false);
            put(b" = self { let old = *v1; *v1 = value; return old; } \0".as_ptr() as *mut u8);
        }
        put(b"value }\n\0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b"}\n\0".as_ptr() as *mut u8);
}

unsafe fn put_large_or_number(t: u64) {
    if is_large(t) {
        put_large(t, 0, true);
    } else {
        put_literal(t);
    }
}

unsafe fn put_methods(t: u64) {
    let mut i: u64 = 0;
    put(b"impl T\0".as_ptr() as *mut u8);
    put_number(t);
    put(b" {\n    fn new(\0".as_ptr() as *mut u8);
    while i < TYPES[t as usize].count {
        put(b"f\0".as_ptr() as *mut u8);
        put_number(i);
        put(b": \0".as_ptr() as *mut u8);
        put_type(TYPES[t as usize].fields[i as usize]);
        put(b", \0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b") -> Self { return Self { \0".as_ptr() as *mut u8);
    i = 0;
    while i < TYPES[t as usize].count {
        put(b"f\0".as_ptr() as *mut u8);
        put_number(i);
        put(b", \0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b"}; }\n\0".as_ptr() as *mut u8);
    i = 0;
    while i < TYPES[t as usize].count {
        put(b"    fn get\0".as_ptr() as *mut u8);
        put_number(i);
        if random(2) == 0 {
            put(b"(&self) -> \0".as_ptr() as *mut u8);
        } else {
            put(b"(self) -> \0".as_ptr() as *mut u8);
        }
        put_type(TYPES[t as usize].fields[i as usize]);
        put(b" { return self.f\0".as_ptr() as *mut u8);
        put_number(i);
        put(b"; }\n    fn set\0".as_ptr() as *mut u8);
        put_number(i);
        put(b"(&mut self, value: \0".as_ptr() as *mut u8);
        put_type(TYPES[t as usize].fields[i as usize]);
        put(b") -> \0".as_ptr() as *mut u8);
        put_type(TYPES[t as usize].fields[i as usize]);
        put(b" { let old = self.f\0".as_ptr() as *mut u8);
        put_number(i);
        put(b"; self.f\0".as_ptr() as *mut u8);
        put_number(i);
        put(b" = value; return old; }\n\0".as_ptr() as *mut u8);
        i += 1;
    }
    put(b"}\n\0".as_ptr() as *mut u8);
}

unsafe fn put_types() {
    let mut t: u64 = 0;
    while t < 11 {
        put_helpers(t);
        t += 1;
    }
    while t < LAST_TYPE {
        let mut i: u64 = 0;
        put_helpers(t);
        if TYPES[t as usize].is_enum {
            put(b"#[derive(Clone, Copy)]\nenum T\0".as_ptr() as *mut u8);
            put_number(t);
            put(b" { \0".as_ptr() as *mut u8);
            while i < TYPES[t as usize].count {
                put(b"V\0".as_ptr() as *mut u8);
                put_number(i);
                if i % 3 == 1 {
                    put(b"(\0".as_ptr() as *mut u8);
                }
                if i % 3 == 2 {
                    put(b" { x: \0".as_ptr() as *mut u8);
                }
                if i % 3 > 0 {
                    put_type(TYPES[t as usize].fields[i as usize]);
                }
                if i % 3 == 1 {
                    put(b")\0".as_ptr() as *mut u8);
                }
                if i % 3 == 2 {
                    put(b" }\0".as_ptr() as *mut u8);
                }
                put(b", \0".as_ptr() as *mut u8);
                i += 1;
            }
            put(b"}\n\0".as_ptr() as *mut u8);
            put_enum_methods(t);
        } else if !TYPES[t as usize].is_array {
            put(b"#[derive(Clone, Copy)]\nstruct T\0".as_ptr() as *mut u8);
            put_number(t);
            put(b" { \0".as_ptr() as *mut u8);
            while i < TYPES[t as usize].count {
                put(b"f\0".as_ptr() as *mut u8);
                put_number(i);
                put(b": \0".as_ptr() as *mut u8);
                put_type(TYPES[t as usize].fields[i as usize]);
                put(b", \0".as_ptr() as *mut u8);
                i += 1;
            }
            put(b"}\n\0".as_ptr() as *mut u8);
            put_methods(t);
        } else {
            put_slice_helpers(t);
        }
        put(b"static mut L\0".as_ptr() as *mut u8);
        put_number(t);
        put(b": \0".as_ptr() as *mut u8);
        put_type(t);
        put(b" = \0".as_ptr() as *mut u8);
        put_large(t, 0, true);
        put(b";\nconst CL\0".as_ptr() as *mut u8);
        put_number(t);
        put(b": \0".as_ptr() as *mut u8);
        put_type(t);
        put(b" = \0".as_ptr() as *mut u8);
        put_large(t, 0, true);
        put(b";\n\n\0".as_ptr() as *mut u8);
        t += 1;
    }
}

// Mix each number of a value in the result. PATH is its place

static mut PATH: [u8; 200] = [0; 200];
static mut PATH_SIZE: usize = 0;

// Add the last characters of the output to the path, and remove them
unsafe fn move_to_path(start: usize) {
    let mut i = start;
    while i < SIZE {
        PATH[PATH_SIZE] = *OUTPUT.add(i);
        PATH_SIZE += 1;
        i += 1;
    }
    PATH[PATH_SIZE] = 0;
    SIZE = start;
}

unsafe fn put_mix(t: u64) {
    let size = PATH_SIZE;
    let mut i: u64 = 0;
    if !is_large(t) {
        put(b"\n    h = (h ^ h << 7 ^ h >> 9) + \0".as_ptr() as *mut u8);
        put(&raw mut PATH as *mut u8);
        put(b" as u64;\0".as_ptr() as *mut u8);
        return;
    }
    if TYPES[t as usize].is_enum {
        put(b"\n    h = (h ^ h << 7 ^ h >> 9) + \0".as_ptr() as *mut u8);
        put(&raw mut PATH as *mut u8);
        put(b".tag();\0".as_ptr() as *mut u8);
    }
    while i < TYPES[t as usize].count {
        let start = SIZE;
        if TYPES[t as usize].is_array {
            put(b"[\0".as_ptr() as *mut u8);
            put_number(i);
            put(b"]\0".as_ptr() as *mut u8);
        } else if TYPES[t as usize].is_enum {
            put(b".get\0".as_ptr() as *mut u8);
            put_number(i);
            put(b"()\0".as_ptr() as *mut u8);
        } else {
            put(b".f\0".as_ptr() as *mut u8);
            put_number(i);
        }
        move_to_path(start);
        put_mix(TYPES[t as usize].fields[i as usize]);
        PATH_SIZE = size;
        PATH[size] = 0;
        i += 1;
    }
}

unsafe fn put_entry() {
    let mut i: usize = 0;
    VARIABLES = 0;
    FUNCTION = 0;
    put(b"unsafe fn entry() -> u64 {\n    let p: *mut u64 = syscall(222, 0, 4096, 3, 0x4022, -1 as i64 as u64, 0) as *mut u64;\n    let q: *mut u8 = p as *mut u8;\0".as_ptr() as *mut u8);
    // No call and no return here, function 0 is called below
    FUNCTIONS = 0;
    put_body();
    FUNCTIONS = 4;
    put(b"\n    let mut k: usize = 0;\n    let mut h: u64 = \0".as_ptr() as *mut u8);
    put_call(0, 2);
    put(b" as u64 ^ SU64 ^ SI64 as u64 ^ SUSIZE as u64;\n    h = h ^ SU16 as u64 ^ (SU32 as u64) << 3 ^ (SI8 as u64) << 6 ^ (SI16 as u64) << 8 ^ (SI32 as u64) << 5 ^ (SISIZE as u64) << 10;\n    h = h ^ (SU8 as u64) << 9 ^ (SBOOL as u64) << 20;\0".as_ptr() as *mut u8);
    while i < VARIABLES {
        let mut last: usize = VARIABLES - 1;
        while *VARIABLE_NAME.add(last) != *VARIABLE_NAME.add(i) {
            last = last - 1;
        }
        let start = SIZE;
        put_variable(*VARIABLE_NAME.add(last));
        move_to_path(start);
        put_mix(*VARIABLE_TYPE.add(last));
        PATH_SIZE = 0;
        i = i + 1;
    }
    let mut t: u64 = 11;
    while t < LAST_TYPE {
        let start = SIZE;
        put_static(t);
        move_to_path(start);
        put_mix(t);
        PATH_SIZE = 0;
        t += 1;
    }
    put(b"\n    while k < 8 {\n        h = (h ^ h << 5 ^ h >> 11) + *p.add(k);\n        k = k + 1;\n    }\n    *p = h;\n    syscall(64, 1, p as u64, 8, 0, 0, 0);\n    return 0;\n}\n\0".as_ptr() as *mut u8);
}

unsafe fn alloc(size: u64) -> *mut u8 {
    // mmap, private and without a file
    return syscall(222, 0, size, 3, 0x4022, -1 as i64 as u64, 0) as *mut u8;
}

unsafe fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    if argc != 2 {
        return 2;
    }
    let text: *mut u8 = *argv.add(1);
    let mut i: usize = 0;
    let mut seed: u64 = 0;
    while *text.add(i) != 0 {
        seed = seed * 10 + (*text.add(i) - b'0') as u64;
        i = i + 1;
    }
    RANDOM = (seed + 1) * 0x9E3779B97F4A7C15;
    OUTPUT = alloc(0x4000000);
    VARIABLE_NAME = alloc(0x10000) as *mut u64;
    VARIABLE_TYPE = alloc(0x10000) as *mut u64;
    FUNCTION_TYPE = alloc(4096) as *mut u64;
    FUNCTION_COUNT = FUNCTION_TYPE.add(16);
    PARAMETER_TYPE = FUNCTION_TYPE.add(32);
    while LAST_TYPE < 11 + LARGE_TYPES {
        add_type();
    }
    i = 0;
    while i < 32 {
        *PARAMETER_TYPE.add(i) = random_type();
        i = i + 1;
    }
    i = 0;
    while i < 4 {
        *FUNCTION_TYPE.add(i) = random_type();
        // The first one gives a number
        if i == 0 {
            *FUNCTION_TYPE = random(11);
        }
        *FUNCTION_COUNT.add(i) = random(7);
        i = i + 1;
    }
    put(b"static mut SU64: u64 = 0xFEDCBA9876543210;\nstatic mut SI64: i64 = 7;\nstatic mut SU8: u8 = 200;\nstatic mut SUSIZE: usize = 3;\nstatic mut SBOOL: bool = true;\nstatic mut SU16: u16 = 0xFFFF;\nstatic mut SU32: u32 = 0x8000_0001;\nstatic mut SI8: i8 = -128;\nstatic mut SI16: i16 = -2;\nstatic mut SI32: i32 = -2147483648;\nstatic mut SISIZE: isize = -1;\n/* constants /* use others */ */\nconst CSU64: u64 = CSU32 as u64 * 0x1_0000_0001;\nconst CSI64: i64 = -(CSU16 as i64) << 20;\nconst CSU8: u8 = 129;\nconst CSUSIZE: usize = CSU8 as usize + 1;\nconst CSBOOL: bool = CSU8 > 3;\nconst CSU16: u16 = !5;\nconst CSU32: u32 = !0 >> 1;\nconst CSI8: i8 = -128;\nconst CSI16: i16 = -300;\nconst CSI32: i32 = 1 << 30 | 7;\nconst CSISIZE: isize = CSI8 as isize - 1;\n\n\0".as_ptr() as *mut u8);
    put_types();
    while FUNCTION < FUNCTIONS {
        put_function();
        FUNCTION = FUNCTION + 1;
    }
    put_entry();
    if syscall(64, 1, OUTPUT as u64, SIZE as u64, 0, 0, 0) != SIZE as i64 {
        return 1;
    }
    return 0;
}
