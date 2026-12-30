// Copyright (C) 2026 Eugenio BAYE

// Procedural macros: functions that read tokens and give other tokens. rust2 cannot run the
// code of the crate that it reads, so a crate of such macros is built first, as a program.
// The line "macros name=program" of the description gives this program to rust2, which
// starts it once and asks it for each call. runtime/macros.rs is the other side and
// explains the messages

const LINUX_DUP3: u64 = 24;
const LINUX_SOCKETPAIR: u64 = 199;
const LINUX_EXECVE: u64 = 221;

// A link between two processes on the same computer, for bytes
const SOCKET_LOCAL: u64 = 1;
// Bytes in order, and the next programs do not have it
const SOCKET_BYTES: u64 = 1 | 0x80000;
// clone tells the parent when the child ends, like fork
const SIGNAL_CHILD: u64 = 17;
// The program uses its file 0 for the link
const LINK_OF_PROGRAM: u64 = 0;
const FAILED_START: u64 = 127;

// The two ends of the link
struct Link {
    here: i32,
    there: i32,
}

// What a macro program sends
const RESULT: u32 = 0;
const ASK_TOKENS: u32 = 1;
const ASK_PLACE: u32 = 2;

// Kinds of tokens in the messages
const SENT_NAME: u32 = 0;
const SENT_RAW_NAME: u32 = 1;
const SENT_LIFETIME: u32 = 2;
const SENT_LITERAL: u32 = 3;
const SENT_SYMBOL: u32 = 4;
const SENT_JOINED_SYMBOL: u32 = 5;
const SENT_OPEN: u32 = 6;
const SENT_CLOSE: u32 = 7;

// Instead of the number of a token: the call, and a name that only the macro sees
const PLACE_CALL: u32 = 0xFFFFFFFF;
const PLACE_INSIDE: u32 = 0xFFFFFFFE;

// Kinds of macros in the first message
const FUNCTION_MACRO: u32 = 0;
const DERIVE_MACRO: u32 = 1;
const ATTRIBUTE_MACRO: u32 = 2;

// The variables of rust2 when it started, for the programs
static mut ENVIRONMENT: *mut *mut u8 = 0 as *mut *mut u8;

// The message that is written, and the one that is read
static mut MESSAGE: *mut u8 = 0 as *mut u8;
static mut MESSAGE_SIZE: usize = 0;
static mut ANSWER: *mut u8 = 0 as *mut u8;
static mut ANSWER_SIZE: usize = 0;
static mut ANSWER_AT: usize = 0;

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

// The text in file 0 that each call gave, for the errors
struct MadeText {
    start: usize,
    end: usize,
    call: u32,
}

static mut MADE_TEXTS: *mut MadeText = 0 as *mut MadeText;
static mut MADE_TEXTS_COUNT: usize = 0;

// Functions of this crate that are macros, for list_macros
static mut MACRO_FUNCTIONS: *mut u32 = 0 as *mut u32;
static mut MACRO_FUNCTIONS_COUNT: usize = 0;

unsafe fn init_outside() {
    MESSAGE = reserve_memory();
    ANSWER = reserve_memory();
    ATTRIBUTE_MACROS = reserve_memory() as *mut u32;
    HELPERS = reserve_memory() as *mut Helper;
    MADE_TEXTS = reserve_memory() as *mut MadeText;
    MACRO_FUNCTIONS = reserve_memory() as *mut u32;
}

// Start a program

unsafe fn linux(number: u64, first: u64, second: u64, third: u64, fourth: u64) -> i64 {
    return syscall(number, first, second, third, fourth, 0, 0);
}

// The result is the file number of the link
unsafe fn start_program(path: *mut u8) -> u64 {
    let mut link = Link { here: 0, there: 0 };
    let ends = &mut link as *mut Link as u64;
    if linux(LINUX_SOCKETPAIR, SOCKET_LOCAL, SOCKET_BYTES, 0, ends) < 0 {
        stop_with_message(b"cannot make a link for a macro program");
    }
    let child = linux(LINUX_CLONE, SIGNAL_CHILD, 0, 0, 0);
    if child < 0 {
        stop_with_message(b"cannot start a process for a macro program");
    }
    if child == 0 {
        become_program(path, link.there as u64);
    }
    close_file(link.there as i64);
    return link.here as u64;
}

// In the new process: this only returns to stop
unsafe fn become_program(path: *mut u8, link: u64) {
    linux(LINUX_DUP3, link, LINK_OF_PROGRAM, 0, 0);
    let mut arguments: [*mut u8; 2] = [path, 0 as *mut u8];
    let list = &mut arguments as *mut [*mut u8; 2] as u64;
    linux(LINUX_EXECVE, path as u64, list, ENVIRONMENT as u64, 0);
    write(2, text_of_path(path));
    write(2, b": cannot start this macro program\n");
    exit(FAILED_START);
}

// Messages

unsafe fn send_number(number: u32) {
    *(MESSAGE.add(MESSAGE_SIZE) as *mut [u8; 4]) = [
        number as u8,
        (number >> 8) as u8,
        (number >> 16) as u8,
        (number >> 24) as u8,
    ];
    MESSAGE_SIZE += 4;
}

unsafe fn send_text(text: &[u8]) {
    send_number(text.len() as u32);
    if MESSAGE_SIZE + text.len() + 64 > SMALL_TABLE_SIZE as usize {
        stop_with_message(b"too many tokens for a macro program");
    }
    copy_memory(
        MESSAGE.add(MESSAGE_SIZE),
        text.as_ptr() as *mut u8,
        text.len(),
    );
    MESSAGE_SIZE += text.len();
}

// The size is the first number of a message
unsafe fn start_message() {
    MESSAGE_SIZE = 0;
    send_number(0);
}

unsafe fn write_number_at(place: usize, number: u32) {
    let end = MESSAGE_SIZE;
    MESSAGE_SIZE = place;
    send_number(number);
    MESSAGE_SIZE = end;
}

unsafe fn finish_message(link: u64) {
    write_number_at(0, MESSAGE_SIZE as u32 - 4);
    let mut done: usize = 0;
    while done < MESSAGE_SIZE {
        let mut size = MESSAGE_SIZE - done;
        if size > LONGEST_TEXT {
            size = LONGEST_TEXT;
        }
        write(link, bytes(MESSAGE.add(done), size));
        done += size;
    }
}

// False if the program has stopped
unsafe fn read_bytes(link: u64, size: usize) -> bool {
    if size > SMALL_TABLE_SIZE as usize {
        stop_with_message(b"wrong message from a macro program");
    }
    let mut done: usize = 0;
    while done < size {
        let to = ANSWER.add(done) as u64;
        let count = linux(LINUX_READ, link, to, (size - done) as u64, 0);
        if count <= 0 {
            return false;
        }
        done += count as usize;
    }
    ANSWER_SIZE = size;
    ANSWER_AT = 0;
    return true;
}

unsafe fn read_message(link: u64) -> bool {
    if !read_bytes(link, 4) {
        return false;
    }
    return read_bytes(link, answer_number() as usize);
}

unsafe fn answer_number() -> u32 {
    if ANSWER_AT + 4 > ANSWER_SIZE {
        stop_with_message(b"message of a macro program too short");
    }
    let at = ANSWER.add(ANSWER_AT);
    ANSWER_AT += 4;
    return *at as u32
        | (*at.add(1) as u32) << 8
        | (*at.add(2) as u32) << 16
        | (*at.add(3) as u32) << 24;
}

unsafe fn answer_text<'a>() -> &'a [u8] {
    let size = answer_number() as usize;
    if ANSWER_AT + size > ANSWER_SIZE {
        stop_with_message(b"message of a macro program too short");
    }
    let text = bytes(ANSWER.add(ANSWER_AT), size);
    ANSWER_AT += size;
    return text;
}

// A name keeps its text, and the next message is written over this one
unsafe fn answer_name() -> u32 {
    let start = TEXTS_SIZE;
    add_all_text(answer_text());
    return name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
}

// Send tokens

// A symbol that touches the next one, like the first one of ->
unsafe fn is_joined_symbol(token_id: usize) -> bool {
    return token(token_id).kind == TokenKind::Symbol
        && is_joined(token(token_id), token(token_id + 1));
}

unsafe fn sent_kind(token_id: usize) -> u32 {
    if is_joined_symbol(token_id) {
        return SENT_JOINED_SYMBOL;
    }
    return match token(token_id).kind {
        TokenKind::Name => SENT_NAME,
        TokenKind::RawName => SENT_RAW_NAME,
        TokenKind::Lifetime => SENT_LIFETIME,
        TokenKind::Symbol => SENT_SYMBOL,
        TokenKind::Open => SENT_OPEN,
        TokenKind::Close => SENT_CLOSE,
        _ => SENT_LITERAL,
    };
}

unsafe fn send_token(token_id: usize, place: u32) {
    let token_info = token(token_id);
    send_number(sent_kind(token_id));
    send_number(place);
    let is_name = token_info.kind == TokenKind::Name || token_info.kind == TokenKind::RawName;
    // The brackets around what $a:expr found have no text
    let is_without_text = is_hidden_bracket(token_id, TokenKind::Open)
        || is_hidden_bracket(token_id, TokenKind::Close);
    if is_name {
        send_text(name_text(token_info.value));
    } else if is_without_text {
        send_text(b"");
    } else {
        send_text(token_text(token_info));
    }
}

// What $a:vis found is between brackets without text
unsafe fn is_hidden_bracket(token_id: usize, kind: TokenKind) -> bool {
    return token(token_id).kind == kind && token(token_id).symbol == 0;
}

// An item can start or end inside hidden brackets, then only one of the two is in its tokens
unsafe fn is_hidden_bracket_without_other(token_id: usize, from: usize, to: usize) -> bool {
    let is_hidden = is_hidden_bracket(token_id, TokenKind::Open)
        || is_hidden_bracket(token_id, TokenKind::Close);
    if !is_hidden {
        return false;
    }
    let other = token(token_id).value as usize;
    return other < from || other >= to;
}

// The result is the count of tokens
unsafe fn send_part(from: usize, to: usize) -> u32 {
    let mut count: u32 = 0;
    let mut token_id = from;
    while token_id < to {
        if is_hidden_bracket_without_other(token_id, from, to) {
            token_id += 1;
            continue;
        }
        if token(token_id).kind == TokenKind::Doc {
            count += send_doc(token_id);
        } else {
            send_token(token_id, token_id as u32);
            count += 1;
        }
        token_id += 1;
    }
    return count;
}

// /// text is #[doc = "text"] for a macro
unsafe fn send_doc(comment: usize) -> u32 {
    let first = TOKENS_COUNT;
    emit_doc(token_text(token(comment)));
    let end = TOKENS_COUNT;
    let mut token_id = first;
    while token_id < end {
        send_token(token_id, comment as u32);
        token_id += 1;
    }
    TOKENS_COUNT = first;
    return (end - first) as u32;
}

// //! text is about the file or the module, not about the next item
unsafe fn is_doc_of_next(token_id: usize) -> bool {
    if token(token_id).kind != TokenKind::Doc {
        return false;
    }
    return token_text(token(token_id))[2] != b'!';
}

// The comments just before an attribute, an item or a field
unsafe fn send_docs_before(place: usize) -> u32 {
    let mut first = place;
    while is_doc_of_next(first - 1) {
        first -= 1;
    }
    return send_part(first, place);
}

unsafe fn send_symbol(symbol: &[u8], place: usize) -> u32 {
    send_number(SENT_SYMBOL);
    send_number(place as u32);
    send_text(symbol);
    return 1;
}

unsafe fn send_bracket(kind: u32, symbol: &[u8], place: usize) -> u32 {
    send_number(kind);
    send_number(place as u32);
    send_text(symbol);
    return 1;
}

// A list of tokens: their count, then the tokens
unsafe fn send_list(from: usize, to: usize) {
    let start = MESSAGE_SIZE;
    send_number(0);
    let count = send_part(from, to);
    write_number_at(start, count);
}

// The attributes of an item, a field or a variant, without the ones that rust2 has used
unsafe fn send_attributes(tree_id: u32) -> u32 {
    let mut count: u32 = 0;
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        let name = meta_name(attribute);
        let is_used = name == K_CFG
            || name == K_CFG_ATTR
            || derive_name(attribute) == K_DERIVE
            || derive_name(attribute) == K_DERIVE_CONST;
        if !is_used {
            count += send_attribute(attribute);
        }
        attribute = tree(attribute).next;
    }
    return count;
}

unsafe fn send_attribute(attribute: u32) -> u32 {
    let first = tree(attribute).other as usize;
    let before = token(first - 1);
    let is_whole = before.kind == TokenKind::Open && before.symbol == b'[';
    // What $a:meta found is between brackets without text
    let is_found_by_rule = before.kind == TokenKind::Open && before.symbol == 0;
    let has_brackets = is_whole || is_found_by_rule;
    // The one of a cfg_attr ends before a comma
    let end = if has_brackets {
        before.value as usize
    } else {
        tree(attribute).token_end as usize
    };
    // It starts with # and [
    let comments = if is_whole {
        send_docs_before(first - 2)
    } else {
        0
    };
    // Macros of rustc read the column of #
    let hash = if is_whole { first - 2 } else { first };
    return comments
        + send_symbol(b"#", hash)
        + send_bracket(SENT_OPEN, b"[", first)
        + send_part(first, end)
        + send_bracket(SENT_CLOSE, b"]", first);
}

// The fields or the variants between two brackets, without the ones whose cfg is false
unsafe fn send_members(open: usize, first: u32) -> u32 {
    let close = token(open).value as usize;
    let mut count = send_part(open, open + 1);
    let mut member = first;
    while member != 0 {
        count += send_attributes(member) + send_docs_before(first_token(member));
        count += send_type(member) + send_symbol(b",", close);
        member = tree(member).next;
    }
    return count + send_part(close, close + 1);
}

// The token before from is a hidden bracket, closed at to or before
unsafe fn is_opened_before(from: usize, to: usize) -> bool {
    let bracket = from - 1;
    let is_closed_inside = token(bracket).value as usize <= to;
    return is_hidden_bracket(bracket, TokenKind::Open) && is_closed_inside;
}

// The token at to is a hidden bracket, opened at from or after
unsafe fn is_closed_after(from: usize, to: usize) -> bool {
    let is_opened_inside = token(to).value as usize >= from;
    return is_hidden_bracket(to, TokenKind::Close) && is_opened_inside;
}

// The first token of an item or a field, with the hidden brackets around its start
unsafe fn first_token(tree_id: u32) -> usize {
    let mut from = tree(tree_id).token as usize;
    let to = tree(tree_id).token_end as usize;
    while is_opened_before(from, to) {
        from -= 1;
    }
    return from;
}

// The token after an item or a field, and after the hidden brackets around its end
unsafe fn token_after(tree_id: u32) -> usize {
    let from = first_token(tree_id);
    let mut to = tree(tree_id).token_end as usize;
    while is_closed_after(from, to) {
        to += 1;
    }
    return to;
}

// A type or a variant, without its attributes
unsafe fn send_type(tree_id: u32) -> u32 {
    let from = first_token(tree_id);
    let to = token_after(tree_id);
    let mut open: usize = 0;
    let mut first: u32 = 0;
    if tree(tree_id).kind == Node::Enum {
        open = token(tree(tree_id).token_end as usize - 1).value as usize;
        first = child(tree_id, FIRST_VARIANT);
    } else if tree(tree_id).kind != Node::Field {
        let fields = variant_fields(tree_id);
        first = tree(fields).first;
        open = tree(fields).token as usize;
    }
    if first == 0 {
        return send_part(from, to);
    }
    let close = token(open).value as usize;
    return send_part(from, open) + send_members(open, first) + send_part(close + 1, to);
}

// Read tokens

unsafe fn is_same_token(place: u32, kind: u32, text: &[u8]) -> bool {
    let has_no_place = place == PLACE_CALL || place == PLACE_INSIDE;
    if has_no_place {
        return false;
    }
    let is_name = kind == SENT_NAME || kind == SENT_RAW_NAME;
    let can_be_copied = is_name || kind == SENT_LIFETIME || kind == SENT_LITERAL;
    let is_same_kind = can_be_copied && sent_kind(place as usize) == kind;
    if !is_same_kind {
        return false;
    }
    let token_info = token(place as usize);
    return if is_name {
        same_text(name_text(token_info.value), text)
    } else {
        same_text(token_text(token_info), text)
    };
}

// Add one token of an answer to TOKENS
unsafe fn add_answer_token(call: u32, context_inside: u32) {
    let kind = answer_number();
    let place = answer_number();
    let names = answer_number();
    let text = answer_text();
    let first = TOKENS_COUNT;
    let is_hidden_bracket = (kind == SENT_OPEN || kind == SENT_CLOSE) && text.len() == 0;
    if is_hidden_bracket {
        let bracket = if kind == SENT_OPEN {
            TokenKind::Open
        } else {
            TokenKind::Close
        };
        add_source_token(bracket, 0, 0);
        token(first).end = 0;
    } else if is_same_token(place, kind, text) {
        // Then an error is at its place in the source
        add_token_copy(place as usize);
    } else {
        add_new_tokens(kind, text);
    }
    let context = match names {
        PLACE_CALL => token(call as usize).context,
        PLACE_INSIDE => context_inside,
        _ => token(names as usize).context,
    };
    let mut token_id = first;
    while token_id < TOKENS_COUNT {
        token(token_id).context = context;
        token_id += 1;
    }
}

unsafe fn add_new_tokens(kind: u32, text: &[u8]) {
    let start = (*FILES).size;
    if kind == SENT_RAW_NAME {
        write_source(b"r#");
    }
    write_source(text);
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: start,
        open: 0,
    };
    lexer.all_open();
    if kind != SENT_JOINED_SYMBOL {
        write_source(b" ");
    }
}

// The names that a macro makes for itself have their own context, like in rules.rs
unsafe fn new_context(code: u32, call: u32) -> u32 {
    CONTEXTS_COUNT += 1;
    *context_with_number(CONTEXTS_COUNT) = Context {
        code,
        parent: token(call as usize).context,
        call,
    };
    return CONTEXTS_COUNT;
}

// Calls

// Cut a text that a macro has made
unsafe fn answer_tokens(link: u64) {
    let text = answer_text();
    let first = TOKENS_COUNT;
    let start = write_source(text) as usize;
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: start,
        open: 0,
    };
    lexer.all_open();
    write_source(b" ");
    let end = TOKENS_COUNT;
    finish_tokens(first);
    start_message();
    send_number((end - first) as u32);
    let mut token_id = first;
    while token_id < end {
        send_token(token_id, PLACE_CALL);
        token_id += 1;
    }
    finish_message(link);
}

unsafe fn answer_place(link: u64, call: u32) {
    let place = answer_number();
    let has_no_place = place == PLACE_CALL || place == PLACE_INSIDE;
    let token_info = first_call(if has_no_place { call } else { place });
    let line = line_of(token_info.file, token_info.start);
    start_message();
    send_number(line);
    send_number(column_of(token_info.file, token_info.start, line) as u32);
    send_number(token_info.start);
    send_number(token_info.end);
    send_text(text_of_path(file_with_number(token_info.file).path));
    send_text(token_text(token_info));
    finish_message(link);
}

// The message of a call starts with the new variables, the number of the macro and the count
// of its lists
unsafe fn start_call(meaning: u32, lists: u32, module: u32) {
    let macro_info = macro_with_number(definition(meaning).code);
    start_message();
    send_variables(crate_(macro_info.owner), definition(module).owner);
    send_number(macro_info.number);
    send_number(lists);
}

// The lines env NAME=text of the crate that calls, if the last call was from another one: a
// macro reads them like the variables of its process
unsafe fn send_variables(program: &mut Crate, caller: u32) {
    let start = MESSAGE_SIZE;
    send_number(0);
    if program.last_caller == caller {
        return;
    }
    program.last_caller = caller;
    let mut count: u32 = 0;
    let mut i: usize = 0;
    while i < SETTINGS_COUNT {
        let setting = setting_with_number(i);
        let is_variable = setting.kind == Subject::Env && setting.owner == caller;
        if is_variable {
            send_text(name_text(setting.name));
            send_text(name_text(setting.value));
            count += 1;
        }
        i += 1;
    }
    write_number_at(start, count);
}

// Send the call that is written, answer the questions, and add the tokens of the result.
// The result is the first one
unsafe fn finish_call(meaning: u32, call: u32) -> usize {
    let code = definition(meaning).code;
    let link = crate_(macro_with_number(code).owner).link;
    finish_message(link);
    loop {
        if !read_message(link) {
            write(2, name_text(definition(meaning).name));
            write(2, b": ");
            call_fail(call, b"this macro has stopped");
        }
        let word = answer_number();
        match word {
            RESULT => break,
            ASK_TOKENS => answer_tokens(link),
            ASK_PLACE => answer_place(link, call),
            _ => stop_with_message(b"unknown message from a macro program"),
        }
    }
    let context_inside = new_context(code, call);
    let start = (*FILES).size;
    let first = TOKENS_COUNT;
    let count = answer_number();
    let mut i: u32 = 0;
    while i < count {
        add_answer_token(call, context_inside);
        i += 1;
    }
    finish_tokens(first);
    *MADE_TEXTS.add(MADE_TEXTS_COUNT) = MadeText {
        start,
        end: (*FILES).size,
        call,
    };
    MADE_TEXTS_COUNT += 1;
    return first;
}

unsafe fn is_outside_macro(meaning: u32, kind: u32) -> bool {
    let is_macro = meaning != 0 && definition(meaning).kind == Def::Macro;
    return is_macro && macro_with_number(definition(meaning).code).builtin == kind;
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
    let code = definition(meaning).code;
    if macro_with_number(code).builtin == 0 {
        let first = expand_rules(code, copy_item(item), call, K_DERIVE);
        read_items_of(first, module, edition, meaning);
        return true;
    }
    if !is_outside_macro(meaning, K_PROC_MACRO_DERIVE) {
        call_fail(call, b"this macro is not for derive");
    }
    start_call(meaning, 1, module);
    let start = MESSAGE_SIZE;
    send_number(0);
    let comments = send_attributes(item) + send_docs_before(first_token(item));
    let count = comments + send_type(item);
    write_number_at(start, count);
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

// If a derive before this attribute reads it
unsafe fn is_read_by_derive(item: u32, attribute: u32, name: u32) -> bool {
    let mut before = attributes_of(item);
    while before != attribute {
        if derive_name(before) == K_DERIVE {
            let open = derive_place(before) + 1;
            let mut token_id = open;
            while token_id < token(open).value as usize {
                if is_helper(token(token_id).value, name) {
                    return true;
                }
                token_id += 1;
            }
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
    let start = MESSAGE_SIZE;
    send_number(0);
    let from = tree(item).token as usize;
    let comments = send_all_attributes(item) + send_docs_before(from);
    let count = comments + send_part(from, tree(item).token_end as usize);
    write_number_at(start, count);
    let first = finish_call(meaning, call);
    let mut parser = new_parser(first, call_edition(call));
    let file = parser.read_file();
    tree(item).kind = Node::Items;
    set_attributes(item, 0);
    tree(item).first = tree(file).first;
    tree(item).last = tree(file).last;
    return true;
}

// Also derive, because the item is read again
unsafe fn send_all_attributes(tree_id: u32) -> u32 {
    let mut count: u32 = 0;
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        let name = meta_name(attribute);
        let is_used = name == K_CFG || name == K_CFG_ATTR;
        if !is_used {
            count += send_attribute(attribute);
        }
        attribute = tree(attribute).next;
    }
    return count;
}

// Crates

// The macros of a program are the only names of its crate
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
        let mut helpers = answer_number();
        while helpers > 0 {
            *HELPERS.add(HELPERS_COUNT) = Helper {
                derive: name,
                name: answer_name(),
            };
            HELPERS_COUNT += 1;
            helpers -= 1;
        }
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
    let code = new_macro(0, builtin, root);
    macro_with_number(code).number = number;
    definition(meaning).code = code;
    bind(root, MACROS, name, meaning, 0, 0, false);
    if kind == ATTRIBUTE_MACRO {
        *ATTRIBUTE_MACROS.add(ATTRIBUTE_MACROS_COUNT) = name;
        ATTRIBUTE_MACROS_COUNT += 1;
    }
}

// The kind of a function that is a macro, or none
fn has_macro_kind(name: u32) -> bool {
    return name == K_PROC_MACRO || name == K_PROC_MACRO_DERIVE || name == K_PROC_MACRO_ATTRIBUTE;
}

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

unsafe fn emit_macro(item: u32) {
    let derive = find_attribute(item, K_PROC_MACRO_DERIVE);
    let is_attribute = find_attribute(item, K_PROC_MACRO_ATTRIBUTE) != 0;
    // #[proc_macro_derive(Name, ...)]
    let name = if derive != 0 {
        token(derive + 1).value
    } else {
        tree(item).value
    };
    let kind = if derive != 0 {
        DERIVE_MACRO
    } else if is_attribute {
        ATTRIBUTE_MACRO
    } else {
        FUNCTION_MACRO
    };
    emit(b"(");
    add_number_token(kind as u64, 0);
    emit(b",");
    add_text_token(TokenKind::Text, name_text(name));
    emit(b", &[");
    if derive != 0 {
        emit_helpers(derive);
    }
    emit(b"], ::proc_macro::bridge::client::Client::");
    // An attribute reads two lists of tokens
    emit(if is_attribute {
        b"expand2("
    } else {
        b"expand1("
    });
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

// The call that gave this place of file 0, 0 if it is not from a macro program
unsafe fn call_of_made_text(place: usize) -> u32 {
    let mut i: usize = 0;
    while i < MADE_TEXTS_COUNT {
        let made = &*MADE_TEXTS.add(i);
        let is_inside = made.start <= place && place < made.end;
        if is_inside {
            return made.call;
        }
        i += 1;
    }
    return 0;
}
