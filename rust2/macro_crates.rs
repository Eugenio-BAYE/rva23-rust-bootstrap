// Copyright (C) 2026 Eugenio BAYE

// The crates of procedural macros: the names of their macros, and the list that rust2 writes when
// it builds such a crate

// Kinds of macros in the first message
const FUNCTION_MACRO: u32 = 0;
const DERIVE_MACRO: u32 = 1;
const ATTRIBUTE_MACRO: u32 = 2;
// Functions of this crate that are macros, for list_macros
static mut MACRO_FUNCTIONS: *mut u32 = 0 as *mut u32;
static mut MACRO_FUNCTIONS_COUNT: usize = 0;

// The attributes that a derive reads
unsafe fn read_helpers(derive: u32) {
    let mut helpers_left = answer_number();
    while helpers_left > 0 {
        *HELPERS.add(HELPERS_COUNT) = Helper {
            derive,
            name: answer_name(),
        };
        HELPERS_COUNT += 1;
        helpers_left -= 1;
    }
}

// Start a macro program, and read the names of its macros. They are the only names of its crate
unsafe fn load_macros(crate_number: u32) {
    let crate_info = crate_(crate_number);
    crate_info.trees = TREES_COUNT;
    let root = define(Def::Module, crate_info.name, 0, 0);
    definition(root).owner = crate_number;
    crate_info.root = root;
    crate_info.link = start_program(crate_info.path);
    if !read_message(crate_info.link) {
        write(2, text_of_path(crate_info.path));
        stop_with_message(b": this macro program does not answer");
    }
    let count = answer_number();
    let mut i: u32 = 0;
    while i < count {
        let kind = answer_number();
        let name = answer_name();
        add_outside_macro(root, i, kind, name);
        read_helpers(name);
        i += 1;
    }
}

unsafe fn add_outside_macro(root: u32, number: u32, kind: u32, name: u32) {
    let builtin = match kind {
        FUNCTION_MACRO => K_PROC_MACRO,
        DERIVE_MACRO => K_PROC_MACRO_DERIVE,
        _ => K_PROC_MACRO_ATTRIBUTE,
    };
    let meaning = define(Def::Macro, name, root, 0);
    let macro_number = new_macro(0, builtin, root);
    macro_with_number(macro_number).number = number;
    definition(meaning).macro_number = macro_number;
    bind_item(root, MACROS, name, meaning, 0);
    if kind == ATTRIBUTE_MACRO {
        *ATTRIBUTE_MACROS.add(ATTRIBUTE_MACROS_COUNT) = name;
        ATTRIBUTE_MACROS_COUNT += 1;
    }
}

fn has_macro_kind(name: u32) -> bool {
    return name == K_PROC_MACRO || name == K_PROC_MACRO_DERIVE || name == K_PROC_MACRO_ATTRIBUTE;
}

// Note this function if it is a macro
unsafe fn note_macro_function(item: u32) {
    let mut attribute = attributes_of(item);
    while attribute != 0 {
        if has_macro_kind(meta_name(attribute)) {
            *MACRO_FUNCTIONS.add(MACRO_FUNCTIONS_COUNT) = item;
            MACRO_FUNCTIONS_COUNT += 1;
            return;
        }
        attribute = tree(attribute).next;
    }
}

// In a crate that defines macros, write the list that runtime/macros.rs reads: the kind, the
// name, the attributes that a derive reads, and the function of each one
unsafe fn list_macros(root: u32) {
    if MACRO_FUNCTIONS_COUNT == 0 {
        return;
    }
    let first = TOKENS_COUNT;
    emit(b"pub static PROC_MACROS: &[(u8, &str, &[&str], ::proc_macro::bridge::client::Client)] = &[");
    let mut i: usize = 0;
    while i < MACRO_FUNCTIONS_COUNT {
        emit_macro(*MACRO_FUNCTIONS.add(i));
        i += 1;
    }
    emit(b"];");
    MACRO_FUNCTIONS_COUNT = 0;
    read_items(first, root);
}

// (1, "Name", &["helper"], ::proc_macro::bridge::client::Client::expand1(function)),
unsafe fn emit_macro(item: u32) {
    let derive = find_attribute(item, K_PROC_MACRO_DERIVE);
    let is_attribute = find_attribute(item, K_PROC_MACRO_ATTRIBUTE) != 0;
    let mut name = tree(item).value;
    let mut kind = FUNCTION_MACRO;
    if derive != 0 {
        // #[proc_macro_derive(Name, ...)]
        name = token(derive + 1).value;
        kind = DERIVE_MACRO;
    } else if is_attribute {
        kind = ATTRIBUTE_MACRO;
    }
    emit(b"(");
    add_number_token(kind as u64);
    emit(b",");
    add_text_token(TokenKind::Text, name_text(name));
    emit(b", &[");
    if derive != 0 {
        emit_helpers(derive);
    }
    emit(b"], ::proc_macro::bridge::client::Client::");
    if is_attribute {
        // An attribute reads two lists of tokens: its own ones, and the item
        emit(b"expand2(");
    } else {
        emit(b"expand1(");
    }
    copy_name(item);
    emit(b")),");
}

// a, b in (Name, attributes(a, b))
unsafe fn emit_helpers(open: usize) {
    let end = token(open).value as usize;
    let mut token_id = open + 2;
    while token_id < end && !is_open(token_id, b'(') {
        token_id += 1;
    }
    while token_id < end {
        if token(token_id).kind == TokenKind::Name {
            add_text_token(TokenKind::Text, name_text(token(token_id).value));
            emit(b",");
        }
        token_id += 1;
    }
}
