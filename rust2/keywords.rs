// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Keywords are the first names. After LAST_RESERVED, they are only special in
// some places, and can be used as names

const K__: u32 = 1;
const K_AS: u32 = 2;
const K_BREAK: u32 = 3;
const K_CONST: u32 = 4;
const K_CONTINUE: u32 = 5;
const K_CRATE: u32 = 6;
const K_ELSE: u32 = 7;
const K_ENUM: u32 = 8;
const K_EXTERN: u32 = 9;
const K_FALSE: u32 = 10;
const K_FN: u32 = 11;
const K_FOR: u32 = 12;
const K_IF: u32 = 13;
const K_IMPL: u32 = 14;
const K_IN: u32 = 15;
const K_LET: u32 = 16;
const K_LOOP: u32 = 17;
const K_MATCH: u32 = 18;
const K_MOD: u32 = 19;
const K_MOVE: u32 = 20;
const K_MUT: u32 = 21;
const K_PUB: u32 = 22;
const K_REF: u32 = 23;
const K_RETURN: u32 = 24;
const K_SELF: u32 = 25;
const K_SELF_TYPE: u32 = 26;
const K_STATIC: u32 = 27;
const K_STRUCT: u32 = 28;
const K_SUPER: u32 = 29;
const K_TRAIT: u32 = 30;
const K_TRUE: u32 = 31;
const K_TYPE: u32 = 32;
const K_UNSAFE: u32 = 33;
const K_USE: u32 = 34;
const K_WHERE: u32 = 35;
const K_WHILE: u32 = 36;
const K_ABSTRACT: u32 = 37;
const K_BECOME: u32 = 38;
const K_BOX: u32 = 39;
const K_DO: u32 = 40;
const K_FINAL: u32 = 41;
const K_MACRO: u32 = 42;
const K_OVERRIDE: u32 = 43;
const K_PRIV: u32 = 44;
const K_TYPEOF: u32 = 45;
const K_UNSIZED: u32 = 46;
const K_VIRTUAL: u32 = 47;
const K_YIELD: u32 = 48;
// From here to LAST_RESERVED, they depend on the edition
const K_ASYNC: u32 = 49;
const K_AWAIT: u32 = 50;
const K_DYN: u32 = 51;
const K_TRY: u32 = 52;
const K_GEN: u32 = 53;
const LAST_RESERVED: u32 = 53;
const K_AUTO: u32 = 54;
const K_DEFAULT: u32 = 55;
const K_SAFE: u32 = 56;
const K_RAW: u32 = 57;
const K_UNION: u32 = 58;
const K_MACRO_RULES: u32 = 59;
const K_YEET: u32 = 60;
const K_PIN: u32 = 61;

unsafe fn init_names() {
    let words: [&[u8]; 61] = [
        b"_", b"as", b"break", b"const", b"continue", b"crate", b"else", b"enum",
        b"extern", b"false", b"fn", b"for", b"if", b"impl", b"in", b"let", b"loop",
        b"match", b"mod", b"move", b"mut", b"pub", b"ref", b"return", b"self", b"Self",
        b"static", b"struct", b"super", b"trait", b"true", b"type", b"unsafe", b"use",
        b"where", b"while", b"abstract", b"become", b"box", b"do", b"final", b"macro",
        b"override", b"priv", b"typeof", b"unsized", b"virtual", b"yield", b"async",
        b"await", b"dyn", b"try", b"gen", b"auto", b"default", b"safe", b"raw", b"union",
        b"macro_rules", b"yeet", b"pin",
    ];
    let mut i: usize = 0;
    while i < words.len() {
        name_number(words[i]);
        i += 1;
    }
}
