// Copyright (C) 2026 Eugenio BAYE

// Procedural macros: functions that read tokens and give other tokens. rust2 cannot run the
// code of the crate that it reads, so a crate of such macros is built first, as a program.
// The line "macros name=program" of the description gives this program to rust2, which
// starts it once and asks it for each call. runtime/macros.rs is the other side and
// explains the messages

// Names of all the attribute macros
static mut ATTRIBUTE_MACROS: *mut u32 = 0 as *mut u32;
static mut ATTRIBUTE_MACROS_COUNT: usize = 0;

// #[proc_macro_derive(derive, attributes(name))]: this derive reads #[name], that is not a
// macro after it
struct Helper {
    derive: u32,
    name: u32,
}

static mut HELPERS: *mut Helper = 0 as *mut Helper;
static mut HELPERS_COUNT: usize = 0;

unsafe fn init_outside() {
    MESSAGE = reserve_memory();
    ANSWER = reserve_memory();
    ATTRIBUTE_MACROS = reserve_memory() as *mut u32;
    HELPERS = reserve_memory() as *mut Helper;
    MADE_TEXTS = reserve_memory() as *mut MadeText;
    MACRO_FUNCTIONS = reserve_memory() as *mut u32;
}

unsafe fn is_outside_macro(meaning: u32, kind: u32) -> bool {
    let is_macro = meaning != 0 && definition(meaning).kind == Def::Macro;
    return is_macro && macro_with_number(definition(meaning).macro_number).builtin == kind;
}

// name!( )
unsafe fn expand_outside(meaning: u32, open: usize, call: u32, module: u32) -> usize {
    start_call(meaning, 1, module);
    send_list(open + 1, token(open).value as usize);
    return finish_call(meaning, call);
}

// The tokens of a type between two brackets, for a macro_rules with a derive() rule. They are
// without its attributes. The result is the place of the first bracket
unsafe fn copy_item(item: u32) -> usize {
    let first = TOKENS_COUNT;
    emit(b"(");
    let from = tree(item).token as usize;
    let to = tree(item).token_end as usize;
    let mut token_id = from;
    while token_id < to {
        if !is_hidden_bracket_without_other(token_id, from, to) {
            add_token_copy(token_id);
        }
        token_id += 1;
    }
    emit(b")");
    finish_tokens(first);
    return first;
}

// #[derive(name)]: the result is added after the type. False if the name has no meaning yet
unsafe fn expand_outside_derive(item: u32, path: u32, module: u32) -> bool {
    let meaning = find_macro(path, module);
    if meaning == 0 {
        return false;
    }
    let call = tree(path).token;
    let edition = call_edition(call);
    let macro_number = definition(meaning).macro_number;
    if macro_with_number(macro_number).builtin == 0 {
        let first = expand_rules(macro_number, copy_item(item), call, K_DERIVE);
        read_items_of(first, module, edition, meaning);
        return true;
    }
    if !is_outside_macro(meaning, K_PROC_MACRO_DERIVE) {
        call_fail(call, b"this macro is not for derive");
    }
    start_call(meaning, 1, module);
    let count_place = MESSAGE_SIZE;
    send_number(0);
    let mut count = send_attributes(item);
    count += send_docs_before(first_token(item));
    count += send_type(item);
    write_number_at(count_place, count);
    let first = finish_call(meaning, call);
    read_items_of(first, module, edition, meaning);
    return true;
}

unsafe fn is_attribute_macro(name: u32) -> bool {
    let mut i: usize = 0;
    while i < ATTRIBUTE_MACROS_COUNT {
        if *ATTRIBUTE_MACROS.add(i) == name {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_helper(derive: u32, name: u32) -> bool {
    let mut i: usize = 0;
    while i < HELPERS_COUNT {
        let helper = &*HELPERS.add(i);
        let is_found = helper.derive == derive && helper.name == name;
        if is_found {
            return true;
        }
        i += 1;
    }
    return false;
}

// If one of the names in #[derive(A, B)] reads the attribute with this name
unsafe fn has_derive_with_helper(attribute: u32, name: u32) -> bool {
    let open = derive_place(attribute) + 1;
    let close = token(open).value as usize;
    let mut token_id = open;
    while token_id < close {
        if is_helper(token(token_id).value, name) {
            return true;
        }
        token_id += 1;
    }
    return false;
}

// If a derive before this attribute reads it
unsafe fn is_read_by_derive(item: u32, attribute: u32, name: u32) -> bool {
    let mut before = attributes_of(item);
    while before != attribute {
        let is_read = derive_name(before) == K_DERIVE && has_derive_with_helper(before, name);
        if is_read {
            return true;
        }
        before = tree(before).next;
    }
    return false;
}

// The first attribute that has the name of an attribute macro, 0 if there is none
unsafe fn outside_attribute(item: u32) -> u32 {
    let mut attribute = attributes_of(item);
    while attribute != 0 {
        let name = derive_name(attribute);
        let is_macro = is_attribute_macro(name) && !is_read_by_derive(item, attribute, name);
        if is_macro {
            return attribute;
        }
        attribute = tree(attribute).next;
    }
    return 0;
}

unsafe fn attribute_path(attribute: u32) -> u32 {
    let mut parser = new_parser(tree(attribute).other as usize, 2021);
    return parser.read_path(Style::Plain);
}

unsafe fn remove_attribute(item: u32, attribute: u32) {
    let next = tree(attribute).next;
    if attributes_of(item) == attribute {
        set_attributes(item, next);
        return;
    }
    let mut before = attributes_of(item);
    while tree(before).next != attribute {
        before = tree(before).next;
    }
    tree(before).next = next;
}

// The whole item, with the attributes that are left
unsafe fn send_item(item: u32) {
    let count_place = MESSAGE_SIZE;
    send_number(0);
    let from = tree(item).token as usize;
    let to = tree(item).token_end as usize;
    let mut count = send_all_attributes(item);
    count += send_docs_before(from);
    count += send_part(from, to);
    write_number_at(count_place, count);
}

// Put the items whose tokens start at first in the place of an item
unsafe fn replace_item(item: u32, first: usize, edition: u32) {
    let mut parser = new_parser(first, edition);
    let file = parser.read_file();
    tree(item).kind = Node::Items;
    set_attributes(item, 0);
    tree(item).first = tree(file).first;
    tree(item).last = tree(file).last;
}

// #[name] or #[name(...)]: the result replaces the item. False if the name has no meaning yet
unsafe fn expand_outside_attribute(item: u32, attribute: u32, module: u32) -> bool {
    let path = attribute_path(attribute);
    let meaning = find_macro(path, module);
    if meaning == 0 {
        return false;
    }
    let call = tree(path).token;
    if !is_outside_macro(meaning, K_PROC_MACRO_ATTRIBUTE) {
        call_fail(call, b"this macro is not an attribute");
    }
    start_call(meaning, 2, module);
    let open = tree(path).token_end as usize;
    if token(open).kind == TokenKind::Open {
        send_list(open + 1, token(open).value as usize);
    } else {
        send_number(0);
    }
    remove_attribute(item, attribute);
    send_item(item);
    let first = finish_call(meaning, call);
    replace_item(item, first, call_edition(call));
    return true;
}
