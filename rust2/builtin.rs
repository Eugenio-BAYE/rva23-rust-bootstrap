// Copyright (C) 2026 Eugenio BAYE

// The macros that are not made of rules: panic!(), concat!(), cfg!(), env!()...

// If stringify!() writes a space between two tokens. Like rustc: a . b is a.b
fn needs_space(left: &Token, right: &Token) -> bool {
    let is_field = left.symbol == b'.' && right.kind != TokenKind::Symbol;
    let is_end_sign = right.symbol == b',' || right.symbol == b';' || right.symbol == b'.';
    let is_sign_after_name = is_end_sign && left.kind != TokenKind::Symbol;
    let is_after_open = left.symbol == b'(' || left.symbol == b'[';
    let is_before_close = right.symbol == b')' || right.symbol == b']';
    return !is_field && !is_sign_after_name && !is_after_open && !is_before_close;
}

// Tokens of a part of the source, as a text
unsafe fn tokens_text<'a>(from: usize, to: usize) -> &'a [u8] {
    let start = TEXTS_SIZE;
    let mut before: usize = 0;
    let mut token_id = from;
    while token_id < to {
        if is_hidden_bracket(token_id) {
            token_id += 1;
            continue;
        }
        let token_info = token(token_id);
        let has_space = before != 0
            && !are_touching(token(before), token_info)
            && needs_space(token(before), token_info);
        if has_space {
            add_text(b' ');
        }
        if token_info.kind == TokenKind::Name {
            add_all_text(name_text(token_info.value));
        } else {
            add_all_text(token_text(token_info));
        }
        before = token_id;
        token_id += 1;
    }
    return text_since(start);
}

// If nothing is between two tokens in the source
fn are_touching(left: &Token, right: &Token) -> bool {
    return left.file == right.file && left.end == right.start;
}

// Token of the source where the first of the calls is
unsafe fn first_call<'a>(call: u32) -> &'a Token {
    let mut token_info = token(call as usize);
    while token_info.context != 0 {
        token_info = token(context_with_number(token_info.context).call as usize);
    }
    return token_info;
}

unsafe fn call_fail(call: u32, message: &[u8]) {
    let token_info = first_call(call);
    fail_at(token_info.file, token_info.start as usize, message);
}

// A path in the folder of a file. The result ends with 0
unsafe fn path_near(file: u16, name: &[u8]) -> *mut u8 {
    let path = file_with_number(file).path;
    let start = TEXTS_SIZE;
    let is_relative = name.len() == 0 || name[0] != b'/';
    if is_relative {
        add_all_text(bytes(path, folder_size(path)));
    }
    add_all_text(name);
    add_text(0);
    return TEXTS.add(start);
}

// 0x10 as 16
unsafe fn add_integer_text(text: &[u8], call: u32) {
    let number_info = integer_value(text);
    if number_info.high != 0 {
        call_fail(call, b"number too large for concat!()");
    }
    add_number_token(number_info.low);
    TOKENS_COUNT -= 1;
    let last_text = token_text(token(TOKENS_COUNT));
    add_all_text(last_text);
}

// Without its type
unsafe fn add_float_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() && text[i] != b'f' {
        if text[i] != b'_' {
            add_text(text[i]);
        }
        i += 1;
    }
}

// The value of a literal, as concat!() writes it
unsafe fn add_literal_text(value_tree: u32, call: u32) {
    let kind = tree(value_tree).kind;
    if kind == Node::Paren {
        add_literal_text(tree(value_tree).first, call);
        return;
    }
    let is_negative = kind == Node::Unary && tree(value_tree).value == b'-' as u32;
    if is_negative {
        add_text(b'-');
        add_literal_text(tree(value_tree).first, call);
        return;
    }
    if kind != Node::Literal {
        call_fail(call, b"concat!() needs literals");
    }
    let token_info = token(tree(value_tree).value as usize);
    let text = token_text(token_info);
    match token_info.kind {
        TokenKind::Text => {
            text_value(TokenKind::Text, text);
        }
        TokenKind::Character => add_character(character_value(text, 1).value),
        TokenKind::Integer => add_integer_text(text, call),
        TokenKind::Name => add_all_text(name_text(token_info.value)),
        TokenKind::Float => add_float_text(text),
        _ => call_fail(call, b"concat!() needs literals"),
    }
}

// The first argument of a macro, that can be another macro like concat!()
unsafe fn text_argument<'a>(open: usize, module: u32, call: u32) -> &'a [u8] {
    let mut parser = new_parser(open + 1, call_edition(call));
    let value_tree = parser.read_value();
    expand_tree(value_tree, module);
    let start = TEXTS_SIZE;
    add_literal_text(value_tree, call);
    return text_since(start);
}

unsafe fn call_edition(call: u32) -> u32 {
    return file_with_number(first_call(call).file).edition;
}

unsafe fn add_module_path(module: u32) {
    let meaning = definition(real_module(module));
    if meaning.parent == 0 {
        let crate_name = crate_(meaning.owner).name;
        add_all_text(name_text(crate_name));
        return;
    }
    add_module_path(meaning.parent);
    add_all_text(b"::");
    add_all_text(name_text(meaning.name));
}

// panic!() depends on the edition of the call
unsafe fn emit_panic(owner: u32, is_panic: bool, call: u32) {
    emit_crate(owner);
    emit(b"::panic::");
    let is_new = call_edition(call) >= 2021;
    if is_panic {
        if is_new {
            emit(b"panic_2021!");
        } else {
            emit(b"panic_2015!");
        }
    } else {
        if is_new {
            emit(b"unreachable_2021!");
        } else {
            emit(b"unreachable_2015!");
        }
    }
}

// assert!(a, "text") becomes if !a { panic!("text") }
unsafe fn emit_assert(owner: u32, open: usize, call: u32) {
    let close = token(open).value as usize;
    let condition_end = part_end(open + 1, K_EXPR, call_edition(call));
    let mut message = condition_end;
    if is_symbol(message, b',') {
        message += 1;
    }
    emit(b"if !");
    add_part_bracket(TokenKind::Open, K_EXPR, true);
    copy_tokens(open + 1, condition_end);
    add_part_bracket(TokenKind::Close, K_EXPR, true);
    emit(b"{");
    if message < close {
        emit_panic(owner, true, call);
        emit(b"(");
        copy_tokens(message, close);
        emit(b")");
    } else {
        emit_crate(owner);
        emit(b"::panicking::panic(");
        let start = TEXTS_SIZE;
        add_all_text(b"assertion failed: ");
        tokens_text(open + 1, condition_end);
        add_text_token(TokenKind::Text, text_since(start));
        emit(b")");
    }
    emit(b"}");
}

// cfg_select! { unix => { } _ => { } }
unsafe fn emit_select(open: usize, owner: u32, call: u32) {
    let mut parser = new_parser(open + 1, call_edition(call));
    while parser.token_ahead(0).kind != TokenKind::Close {
        // _ is always true
        let is_true = parser.accept_word(K__) || parser.read_cfg_condition(owner);
        parser.expect_operator(THICK_ARROW);
        let start = parser.at;
        if parser.next_is(b'{') {
            parser.skip_group();
            if is_true {
                copy_tokens(start + 1, token(start).value as usize);
                return;
            }
        } else {
            let end = part_end(start, K_EXPR, parser.edition);
            if is_true {
                copy_tokens(start, end);
                return;
            }
            parser.go_to_token(end);
        }
        parser.accept(b',');
    }
}

// Write the tokens that a macro gives. False if the call has a tree of its own, like asm!()
unsafe fn expand_builtin(macro_number: u32, open: usize, call: u32, module: u32) -> bool {
    let macro_info = macro_with_number(macro_number);
    let close = token(open).value as usize;
    let place = first_call(call);
    match macro_info.builtin {
        K_PANIC | K_CORE_PANIC | K_STD_PANIC | K_UNREACHABLE => {
            emit_panic(macro_info.owner, macro_info.builtin != K_UNREACHABLE, call);
            copy_tokens(open, close + 1);
        }
        K_ASSERT => emit_assert(macro_info.owner, open, call),
        K_CFG => {
            let mut parser = new_parser(open + 1, 2021);
            let is_condition_true = parser.read_cfg_condition(definition(module).owner);
            if is_condition_true {
                emit(b"true");
            } else {
                emit(b"false");
            }
        }
        K_CFG_SELECT => emit_select(open, definition(module).owner, call),
        K_STRINGIFY => add_text_token(TokenKind::Text, tokens_text(open + 1, close)),
        K_CONCAT => expand_concat(open, call, module),
        K_LINE | K_COLUMN => expand_position(macro_number, call),
        K_FILE => {
            let path = file_with_number(place.file).path;
            add_text_token(TokenKind::Text, text_of_path(path));
        }
        K_MODULE_PATH => {
            let start = TEXTS_SIZE;
            add_module_path(module);
            add_text_token(TokenKind::Text, text_since(start));
        }
        K_INCLUDE_STR | K_INCLUDE_BYTES => expand_included_text(macro_number, open, call, module),
        K_ENV | K_OPTION_ENV => expand_env(macro_number, open, call, module),
        K_COMPILE_ERROR => call_fail(call, text_argument(open, module, call)),
        K_LOG_SYNTAX | K_TRACE_MACROS => {}
        K_FORMAT_ARGS | K_FORMAT_ARGS_NL | K_CONST_FORMAT_ARGS | K_ASM | K_GLOBAL_ASM
        | K_NAKED_ASM | K_PATTERN_TYPE => return false,
        _ => {
            write(2, name_text(macro_info.builtin));
            call_fail(call, b"this macro is not possible for now");
        }
    }
    return true;
}

unsafe fn expand_concat(open: usize, call: u32, module: u32) {
    let mut parser = new_parser(open + 1, call_edition(call));
    let start = TEXTS_SIZE;
    while parser.token_ahead(0).kind != TokenKind::Close {
        let value_tree = parser.read_value();
        let end = TEXTS_SIZE;
        expand_tree(value_tree, module);
        let has_text_after = TEXTS_SIZE != end;
        if has_text_after {
            // The macros inside also use TEXTS: write the text again after theirs, then move it
            // back
            let copy = TEXTS_SIZE;
            add_all_text(bytes(TEXTS.add(start), end - start));
            add_literal_text(value_tree, call);
            let size = TEXTS_SIZE - copy;
            copy_memory(TEXTS.add(start), TEXTS.add(copy), size);
            TEXTS_SIZE = start + size;
        } else {
            add_literal_text(value_tree, call);
        }
        if !parser.accept(b',') {
            break;
        }
    }
    add_text_token(TokenKind::Text, text_since(start));
}

// The last place of a file where the lines were counted. The next one is often after it
#[derive(Clone, Copy)]
struct Counted {
    at: usize,
    // From 0
    line: u64,
    column: u64,
}

const START_OF_FILE: Counted = Counted {
    at: 0,
    line: 0,
    column: 0,
};

// By file
static mut COUNTED: *mut Counted = 0 as *mut Counted;

unsafe fn count_lines<'a>(file: u16, place: usize) -> &'a Counted {
    let counted = &mut *COUNTED.add(file as usize);
    if counted.at > place {
        *counted = START_OF_FILE;
    }
    let text = file_text(file);
    while counted.at < place {
        if is_first_byte_of_character(text[counted.at]) {
            counted.column += 1;
        }
        if text[counted.at] == b'\n' {
            counted.line += 1;
            counted.column = 0;
        }
        counted.at += 1;
    }
    return counted;
}

unsafe fn expand_position(macro_number: u32, call: u32) {
    let macro_info = macro_with_number(macro_number);
    let place = first_call(call);
    let counted = count_lines(place.file, place.start as usize);
    let is_line = macro_info.builtin == K_LINE;
    let number = if is_line {
        counted.line
    } else {
        counted.column
    };
    add_number_token(number + 1);
}

unsafe fn expand_included_text(macro_number: u32, open: usize, call: u32, module: u32) {
    let macro_info = macro_with_number(macro_number);
    let place = first_call(call);
    let path = text_argument(open, module, call);
    let text = read_file(path_near(place.file, path));
    let kind = if macro_info.builtin == K_INCLUDE_STR {
        TokenKind::Text
    } else {
        TokenKind::ByteText
    };
    add_text_token(kind, text);
}

// env!("NAME") and option_env!("NAME"). The values come from the description of the
// program
unsafe fn expand_env(macro_number: u32, open: usize, call: u32, module: u32) {
    let macro_info = macro_with_number(macro_number);
    let name = text_argument(open, module, call);
    let number = find_setting(Subject::Env, definition(module).owner, name_number(name));
    let is_known = number != 0;
    let mut value: &[u8] = b"";
    if is_known {
        value = name_text(setting_with_number(number - 1).value);
    }
    if macro_info.builtin == K_ENV {
        if !is_known {
            call_fail(call, b"unknown name in env!()");
        }
        add_text_token(TokenKind::Text, value);
        return;
    }
    emit_crate(macro_info.owner);
    if !is_known {
        emit(b"::option::Option::None::<&'static str>");
        return;
    }
    emit(b"::option::Option::Some");
    emit(b"(");
    add_text_token(TokenKind::Text, value);
    emit(b")");
}

unsafe fn copy_memory(to: *mut u8, from: *mut u8, size: usize) {
    let mut i: usize = 0;
    while i < size {
        *to.add(i) = *from.add(i);
        i += 1;
    }
}
