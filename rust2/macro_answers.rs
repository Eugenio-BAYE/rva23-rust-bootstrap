// Copyright (C) 2026 Eugenio BAYE

// Read what a macro program answers: questions, then the tokens of the result

// What a macro program sends
const RESULT: u32 = 0;
const ASK_TOKENS: u32 = 1;
const ASK_PLACE: u32 = 2;
// Instead of the number of a token: the call, and a name that only the macro sees
const PLACE_CALL: u32 = 0xFFFFFFFF;
const PLACE_INSIDE: u32 = 0xFFFFFFFE;

// The text in file 0 that each call gave, for the errors
struct MadeText {
    start: usize,
    end: usize,
    call: u32,
}

static mut MADE_TEXTS: *mut MadeText = 0 as *mut MadeText;
static mut MADE_TEXTS_COUNT: usize = 0;

// A macro often gives back a token of its call without a change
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
    if is_name {
        return same_text(name_text(token_info.value), text);
    }
    return same_text(token_text(token_info), text);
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
        let mut bracket = TokenKind::Open;
        if kind == SENT_CLOSE {
            bracket = TokenKind::Close;
        }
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
    read_source(start as u32);
    if kind != SENT_JOINED_SYMBOL {
        write_source(b" ");
    }
}

// The names that a macro makes for itself have their own context, like in rules.rs
unsafe fn new_context(macro_number: u32, call: u32) -> u32 {
    CONTEXTS_COUNT += 1;
    *context_with_number(CONTEXTS_COUNT) = Context {
        macro_number,
        parent: token(call as usize).context,
        call,
    };
    return CONTEXTS_COUNT;
}

// Cut a text that a macro has made
unsafe fn answer_tokens(link: u64) {
    let text = answer_text();
    let first = TOKENS_COUNT;
    let start = write_source(text);
    read_source(start);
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
    let mut token_id = place;
    if has_no_place {
        token_id = call;
    }
    let token_info = first_call(token_id);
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

// The message of a call starts with the new variables, the number of the macro and the count
// of its lists
unsafe fn start_call(meaning: u32, lists: u32, module: u32) {
    let macro_info = macro_with_number(definition(meaning).macro_number);
    start_message();
    send_variables(crate_(macro_info.owner), definition(module).owner);
    send_number(macro_info.number);
    send_number(lists);
}

// The lines env NAME=text of the crate that calls, if the last call was from another one: a
// macro reads them like the variables of its process
unsafe fn send_variables(program: &mut Crate, caller: u32) {
    let count_place = MESSAGE_SIZE;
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
    write_number_at(count_place, count);
}

/// Sends the call that is written, and adds the tokens of the answer. The result is the first one.
///
/// Before its answer, the macro program can ask questions. For example ASK_TOKENS comes with the
/// text `a + 1`, and rust2 sends back the three tokens `a`, `+` and `1`.
unsafe fn finish_call(meaning: u32, call: u32) -> usize {
    let macro_number = definition(meaning).macro_number;
    let link = crate_(macro_with_number(macro_number).owner).link;
    finish_message(link);
    loop {
        if !read_message(link) {
            write(2, name_text(definition(meaning).name));
            write(2, b": ");
            call_fail(call, b"this macro has stopped");
        }
        let question = answer_number();
        match question {
            RESULT => break,
            ASK_TOKENS => answer_tokens(link),
            ASK_PLACE => answer_place(link, call),
            _ => stop_with_message(b"unknown message from a macro program"),
        }
    }
    return add_answer(macro_number, call);
}

// Add the tokens of the result. The result is the first one
unsafe fn add_answer(macro_number: u32, call: u32) -> usize {
    let context_inside = new_context(macro_number, call);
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
