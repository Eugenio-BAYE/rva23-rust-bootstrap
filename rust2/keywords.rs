// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Words that the compiler knows are the first names. After LAST_RESERVED, they
// can be used as names. After LAST_WEAK, they are not special for the parser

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
const LAST_WEAK: u32 = 61;

// Parts of a macro, like $a:expr
const K_BLOCK: u32 = 62;
const K_EXPR: u32 = 63;
const K_EXPR_2021: u32 = 64;
const K_IDENT: u32 = 65;
const K_ITEM: u32 = 66;
const K_LIFETIME: u32 = 67;
const K_LITERAL: u32 = 68;
const K_META: u32 = 69;
const K_PAT: u32 = 70;
const K_PAT_PARAM: u32 = 71;
const K_PATH: u32 = 72;
const K_STMT: u32 = 73;
const K_TT: u32 = 74;
const K_TY: u32 = 75;
const K_VIS: u32 = 76;

// Macros, attributes and types
const K_DOLLAR_CRATE: u32 = 77;
const K_COUNT: u32 = 78;
const K_IGNORE: u32 = 79;
const K_INDEX: u32 = 80;
const K_LEN: u32 = 81;
const K_CONCAT: u32 = 82;
const K_STRINGIFY: u32 = 83;
const K_LINE: u32 = 84;
const K_COLUMN: u32 = 85;
const K_FILE: u32 = 86;
const K_MODULE_PATH: u32 = 87;
const K_INCLUDE: u32 = 88;
const K_INCLUDE_STR: u32 = 89;
const K_INCLUDE_BYTES: u32 = 90;
const K_CONCAT_BYTES: u32 = 91;
const K_ENV: u32 = 92;
const K_OPTION_ENV: u32 = 93;
const K_CFG: u32 = 94;
const K_CFG_SELECT: u32 = 95;
const K_COMPILE_ERROR: u32 = 96;
const K_ASSERT: u32 = 97;
const K_FORMAT_ARGS: u32 = 98;
const K_CONST_FORMAT_ARGS: u32 = 99;
const K_ASM: u32 = 100;
const K_GLOBAL_ASM: u32 = 101;
const K_NAKED_ASM: u32 = 102;
const K_OFFSET_OF: u32 = 103;
const K_PATTERN_TYPE: u32 = 104;
const K_PANIC: u32 = 105;
const K_UNREACHABLE: u32 = 106;
const K_DERIVE: u32 = 107;
const K_DERIVE_CONST: u32 = 108;
const K_CFG_ATTR: u32 = 109;
const K_CFG_EVAL: u32 = 110;
const K_TEST: u32 = 111;
const K_BENCH: u32 = 112;
const K_TEST_CASE: u32 = 113;
const K_GLOBAL_ALLOCATOR: u32 = 114;
const K_ALL: u32 = 115;
const K_ANY: u32 = 116;
const K_NOT: u32 = 117;
const K_TARGET: u32 = 118;
const K_VERSION: u32 = 119;
const K_MACRO_EXPORT: u32 = 120;
const K_MACRO_USE: u32 = 121;
const K_NO_IMPLICIT_PRELUDE: u32 = 122;
const K_RUSTC_BUILTIN_MACRO: u32 = 123;
const K_AUTOMATICALLY_DERIVED: u32 = 124;
const K_ALLOW: u32 = 125;
const K_CORE: u32 = 126;
const K_STD: u32 = 127;
const K_ALLOC: u32 = 128;
const K_PROC_MACRO: u32 = 129;
const K_PRELUDE: u32 = 130;
const K_DERIVE_CLONE: u32 = 131;
const K_DERIVE_COPY: u32 = 132;
const K_DERIVE_DEBUG: u32 = 133;
const K_DERIVE_DEFAULT: u32 = 134;
const K_DERIVE_EQ: u32 = 135;
const K_DERIVE_PARTIAL_EQ: u32 = 136;
const K_DERIVE_ORD: u32 = 137;
const K_DERIVE_PARTIAL_ORD: u32 = 138;
const K_DERIVE_HASH: u32 = 139;
const K_BOOL: u32 = 140;
const K_CHAR: u32 = 141;
const K_STR: u32 = 142;
const K_U8: u32 = 143;
const K_U16: u32 = 144;
const K_U32: u32 = 145;
const K_U64: u32 = 146;
const K_U128: u32 = 147;
const K_USIZE: u32 = 148;
const K_I8: u32 = 149;
const K_I16: u32 = 150;
const K_I32: u32 = 151;
const K_I64: u32 = 152;
const K_I128: u32 = 153;
const K_ISIZE: u32 = 154;
const K_F16: u32 = 155;
const K_F32: u32 = 156;
const K_F64: u32 = 157;
const K_F128: u32 = 158;
const K_RUST_2015: u32 = 159;
const K_RUST_2018: u32 = 160;
const K_RUST_2021: u32 = 161;
const K_RUST_2024: u32 = 162;
const K_V1: u32 = 163;
const K_MAIN: u32 = 164;
const K_MACROS: u32 = 165;
const K_NO_STD: u32 = 166;
const K_NO_CORE: u32 = 167;
const K_LOG_SYNTAX: u32 = 168;
const K_TRACE_MACROS: u32 = 169;
const K_CORE_PANIC: u32 = 170;
const K_STD_PANIC: u32 = 171;
const K_PRELUDE_IMPORT: u32 = 172;
const K_IS: u32 = 173;
const K_METASIZED: u32 = 174;
const K_POINTEESIZED: u32 = 175;
const K_SIZED: u32 = 176;
const K_DESTRUCT: u32 = 177;
const K_POINTEE: u32 = 178;
const K_DISCRIMINANTKIND: u32 = 179;
const K_TUPLE: u32 = 180;
const K_FNONCE: u32 = 181;
const K_FNMUT: u32 = 182;
const K_FN_TRAIT: u32 = 183;
const K_OUTPUT: u32 = 184;
const K_OUT: u32 = 185;
const K_LATEOUT: u32 = 186;
const K_INOUT: u32 = 187;
const K_INLATEOUT: u32 = 188;
const K_SYM: u32 = 189;
const K_LABEL: u32 = 190;
const K_OPTIONS: u32 = 191;
const K_CLOBBER_ABI: u32 = 192;
const K_FIELD_OF: u32 = 193;
const K_FORMAT_ARGS_NL: u32 = 194;
const K_CONSTPARAMTY: u32 = 195;
const K_REPR: u32 = 196;
const K_PACKED: u32 = 197;
const K_LOCAL_INNER_MACROS: u32 = 198;
const K_UNSAFE_BINDER: u32 = 199;
const K_BUILTIN: u32 = 200;
const K_TYPE_ASCRIBE: u32 = 201;
const K_UNSTABLE: u32 = 202;
const K_FEATURE: u32 = 203;
const K_ALIGN: u32 = 204;
const K_RUSTC_INTRINSIC: u32 = 205;
const K_NO_MANGLE: u32 = 206;
const K_EXPORT_NAME: u32 = 207;
const K_RUSTC_STD_INTERNAL_SYMBOL: u32 = 208;
const K_PANIC_HANDLER: u32 = 209;
const K_LINK_NAME: u32 = 210;
const K_TRACK_CALLER: u32 = 211;
const K_LINKAGE: u32 = 212;
const K_FNPTR: u32 = 213;
const K_PROC_MACRO_DERIVE: u32 = 214;
const K_PROC_MACRO_ATTRIBUTE: u32 = 215;
const K_DOC: u32 = 216;
const K_DEFINE_OPAQUE: u32 = 217;

unsafe fn init_names() {
    let words: [&[u8]; 217] = [
        b"_",
        b"as",
        b"break",
        b"const",
        b"continue",
        b"crate",
        b"else",
        b"enum",
        b"extern",
        b"false",
        b"fn",
        b"for",
        b"if",
        b"impl",
        b"in",
        b"let",
        b"loop",
        b"match",
        b"mod",
        b"move",
        b"mut",
        b"pub",
        b"ref",
        b"return",
        b"self",
        b"Self",
        b"static",
        b"struct",
        b"super",
        b"trait",
        b"true",
        b"type",
        b"unsafe",
        b"use",
        b"where",
        b"while",
        b"abstract",
        b"become",
        b"box",
        b"do",
        b"final",
        b"macro",
        b"override",
        b"priv",
        b"typeof",
        b"unsized",
        b"virtual",
        b"yield",
        b"async",
        b"await",
        b"dyn",
        b"try",
        b"gen",
        b"auto",
        b"default",
        b"safe",
        b"raw",
        b"union",
        b"macro_rules",
        b"yeet",
        b"pin",
        b"block",
        b"expr",
        b"expr_2021",
        b"ident",
        b"item",
        b"lifetime",
        b"literal",
        b"meta",
        b"pat",
        b"pat_param",
        b"path",
        b"stmt",
        b"tt",
        b"ty",
        b"vis",
        b"$crate",
        b"count",
        b"ignore",
        b"index",
        b"len",
        b"concat",
        b"stringify",
        b"line",
        b"column",
        b"file",
        b"module_path",
        b"include",
        b"include_str",
        b"include_bytes",
        b"concat_bytes",
        b"env",
        b"option_env",
        b"cfg",
        b"cfg_select",
        b"compile_error",
        b"assert",
        b"format_args",
        b"const_format_args",
        b"asm",
        b"global_asm",
        b"naked_asm",
        b"offset_of",
        b"pattern_type",
        b"panic",
        b"unreachable",
        b"derive",
        b"derive_const",
        b"cfg_attr",
        b"cfg_eval",
        b"test",
        b"bench",
        b"test_case",
        b"global_allocator",
        b"all",
        b"any",
        b"not",
        b"target",
        b"version",
        b"macro_export",
        b"macro_use",
        b"no_implicit_prelude",
        b"rustc_builtin_macro",
        b"automatically_derived",
        b"allow",
        b"core",
        b"std",
        b"alloc",
        b"proc_macro",
        b"prelude",
        b"Clone",
        b"Copy",
        b"Debug",
        b"Default",
        b"Eq",
        b"PartialEq",
        b"Ord",
        b"PartialOrd",
        b"Hash",
        b"bool",
        b"char",
        b"str",
        b"u8",
        b"u16",
        b"u32",
        b"u64",
        b"u128",
        b"usize",
        b"i8",
        b"i16",
        b"i32",
        b"i64",
        b"i128",
        b"isize",
        b"f16",
        b"f32",
        b"f64",
        b"f128",
        b"rust_2015",
        b"rust_2018",
        b"rust_2021",
        b"rust_2024",
        b"v1",
        b"main",
        b"macros",
        b"no_std",
        b"no_core",
        b"log_syntax",
        b"trace_macros",
        b"core_panic",
        b"std_panic",
        b"prelude_import",
        b"is",
        b"MetaSized",
        b"PointeeSized",
        b"Sized",
        b"Destruct",
        b"Pointee",
        b"DiscriminantKind",
        b"Tuple",
        b"FnOnce",
        b"FnMut",
        b"Fn",
        b"Output",
        b"out",
        b"lateout",
        b"inout",
        b"inlateout",
        b"sym",
        b"label",
        b"options",
        b"clobber_abi",
        b"field_of",
        b"format_args_nl",
        b"ConstParamTy",
        b"repr",
        b"packed",
        b"local_inner_macros",
        b"unsafe_binder",
        b"builtin",
        b"type_ascribe",
        b"unstable",
        b"feature",
        b"align",
        b"rustc_intrinsic",
        b"no_mangle",
        b"export_name",
        b"rustc_std_internal_symbol",
        b"panic_handler",
        b"link_name",
        b"track_caller",
        b"linkage",
        b"FnPtr",
        b"proc_macro_derive",
        b"proc_macro_attribute",
        b"doc",
        b"define_opaque",
    ];
    let mut i: usize = 0;
    while i < words.len() {
        name_number(words[i]);
        i += 1;
    }
}
