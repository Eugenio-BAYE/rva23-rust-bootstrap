// Copyright (C) 2026 Eugenio BAYE

// macro_rules and macro: find the rule of a call, and copy its body
//
// A macro writes source code. With "macro_rules! add { ($a:expr) => { $a + 1 } }", the call
// add!(2) is replaced by 2 + 1. The part before => is the pattern: it is compared with the
// tokens of the call, and $a keeps what it found. The part after => is the body

struct Macro {
    // MacroRules or Macro, 0 for the macros of rust2
    tree: u32,
    // K_CONCAT..., 0 if it has rules
    builtin: u32,
    owner: u32,
    module: u32,
    first_rule: u32,
    // Its place in the list of a macro program, see outside.rs
    number: u32,
}

struct Rule {
    first: u32,
    // Token that opens the body
    body: u32,
    next: u32,
    // K_DERIVE for the rule derive() ( ), 0 for a normal one
    word: u32,
}

// The pattern of a rule is a list of places. Many threads can be at different
// places at the same time, when a rule has $( )*
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Token,
    // $name:part
    Part,
    // Start and end of $( )*. For the second one, other is the first one
    Repeat,
    Again,
    Finish,
}

struct Location {
    place: Place,
    // Token to find, or the one between two repetitions, 0 if there is none
    token: u32,
    name: u32,
    // Kind of a part, or location after a repetition, or its start
    other: u32,
    // * + ?
    operator: u8,
    // What was found for a part
    found: u32,
    current: u32,
}

static mut MACROS_: *mut Macro = 0 as *mut Macro;
static mut MACROS_COUNT: u32 = 0;
static mut RULES: *mut Rule = 0 as *mut Rule;
static mut RULES_COUNT: u32 = 0;
static mut LOCATIONS: *mut Location = 0 as *mut Location;
static mut LOCATIONS_COUNT: u32 = 0;

unsafe fn rule_with_number<'a>(number: u32) -> &'a mut Rule {
    return &mut *RULES.add(number as usize);
}

unsafe fn macro_with_number<'a>(number: u32) -> &'a mut Macro {
    return &mut *MACROS_.add(number as usize);
}

unsafe fn location<'a>(number: u32) -> &'a mut Location {
    return &mut *LOCATIONS.add(number as usize);
}

unsafe fn add_location(place: Place, token_id: u32, name: u32, other: u32) -> u32 {
    LOCATIONS_COUNT += 1;
    *location(LOCATIONS_COUNT) = Location {
        place,
        token: token_id,
        name,
        other,
        operator: 0,
        found: 0,
        current: 0,
    };
    return LOCATIONS_COUNT;
}

// An operator is the number made of its characters, the first one is the lowest byte
const TWO_CHARACTERS: u32 = 0x100;
const THREE_CHARACTERS: u32 = 0x10000;

// Count of tokens of the operator or of the token at a place
unsafe fn token_size(token_id: usize) -> usize {
    let operator = operator_of(TOKENS.add(token_id));
    if operator >= THREE_CHARACTERS {
        return 3;
    }
    if operator >= TWO_CHARACTERS {
        return 2;
    }
    return 1;
}

unsafe fn is_symbol(token_id: usize, character: u8) -> bool {
    return token(token_id).kind == TokenKind::Symbol && token(token_id).symbol == character;
}

unsafe fn is_repeat_operator(token_id: usize) -> bool {
    return is_symbol(token_id, b'*') || is_symbol(token_id, b'+') || is_symbol(token_id, b'?');
}

unsafe fn is_open(token_id: usize, character: u8) -> bool {
    return token(token_id).kind == TokenKind::Open && token(token_id).symbol == character;
}

// $name:kind
unsafe fn is_named_part(token_id: usize) -> bool {
    return is_symbol(token_id, b'$')
        && token(token_id + 1).kind == TokenKind::Name
        && is_symbol(token_id + 2, b':')
        && token(token_id + 3).kind == TokenKind::Name;
}

/// Changes the left side of a rule to a list of locations, that `match_rule` follows.
///
/// `($a:expr, $($b:ident)*)` becomes: part a, token `,`, start of a repetition, part b, end of the
/// repetition.
unsafe fn compile_pattern(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        let opens_repetition = is_symbol(token_id, b'$') && is_open(token_id + 1, b'(');
        if opens_repetition {
            token_id = compile_repetition(token_id + 1);
        } else if is_named_part(token_id) {
            let name = token(token_id + 1).value;
            let kind = token(token_id + 3).value;
            add_location(Place::Part, 0, name, kind);
            token_id += 4;
        } else {
            let is_compared =
                !is_hidden_bracket(token_id) && token(token_id).kind != TokenKind::Doc;
            if is_compared {
                add_location(Place::Token, token_id as u32, 0, 0);
            }
            token_id += token_size(token_id);
        }
    }
}

// $( ),* where open is the bracket. The result is the token after the operator
unsafe fn compile_repetition(open: usize) -> usize {
    let close = token(open).value as usize;
    let mut operator = close + 1;
    let start = add_location(Place::Repeat, 0, 0, 0);
    let has_separator = !is_repeat_operator(operator);
    if has_separator {
        location(start).token = operator as u32;
        operator += token_size(operator);
    }
    compile_pattern(open + 1, close);
    let end = add_location(Place::Again, location(start).token, 0, start);
    location(start).other = end + 1;
    location(start).operator = token(operator).symbol;
    return operator + 1;
}

// A bracket that cannot be seen, around a part like $a:expr of another macro
unsafe fn is_hidden_bracket(token_id: usize) -> bool {
    let kind = token(token_id).kind;
    let is_bracket = kind == TokenKind::Open || kind == TokenKind::Close;
    return is_bracket && token(token_id).symbol == 0;
}

// Add a rule to a macro, after the rule last. Its left side is between from and to
unsafe fn add_rule(macro_number: u32, last: u32, from: usize, to: usize, body: usize) -> u32 {
    RULES_COUNT += 1;
    let rule = RULES_COUNT;
    *rule_with_number(rule) = Rule {
        first: LOCATIONS_COUNT + 1,
        body: body as u32,
        next: 0,
        word: 0,
    };
    compile_pattern(from, to);
    add_location(Place::Finish, 0, 0, 0);
    if last == 0 {
        macro_with_number(macro_number).first_rule = rule;
    } else {
        rule_with_number(last).next = rule;
    }
    return rule;
}

// Read the rules, the first time that a macro is used
unsafe fn compile_macro(macro_number: u32) {
    let macro_info = tree(macro_with_number(macro_number).tree);
    let mut at = macro_info.other as usize;
    let has_only_one_rule = macro_info.kind == Node::Macro && is_open(at, b'(');
    if has_only_one_rule {
        // macro name(pattern) { body }
        let close = token(at).value as usize;
        add_rule(macro_number, 0, at + 1, close, close + 1);
        return;
    }
    let end = token(at).value as usize;
    at += 1;
    let mut last: u32 = 0;
    while at < end {
        if token(at).kind == TokenKind::Doc {
            at += 1;
            continue;
        }
        // A rule for an attribute starts with attr() or derive()
        let mut word = 0;
        while token(at).kind != TokenKind::Open {
            word = token(at).value;
            at += 1;
        }
        let mut open = at;
        if word != 0 {
            open = token(at).value as usize + 1;
        }
        let close = token(open).value as usize;
        // After =>
        let body = close + 3;
        last = add_rule(macro_number, last, open + 1, close, body);
        rule_with_number(last).word = word;
        at = token(body).value as usize + 1;
        let is_separator = is_symbol(at, b';') || is_symbol(at, b',');
        if is_separator {
            at += 1;
        }
    }
}

unsafe fn add_all_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
}

// The text that was written in TEXTS after this place
unsafe fn text_since<'a>(start: usize) -> &'a [u8] {
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}

/// Replaces a call of a macro that has rules. The result is the first new token.
///
/// `open` is the bracket of the call. `word` is K_DERIVE for `#[derive(name)]`, and 0 for
/// `name!()`.
/// The first rule that fits the tokens of the call gives the body to copy.
unsafe fn expand_rules(macro_number: u32, open: usize, call: u32, word: u32) -> usize {
    let macro_info = macro_with_number(macro_number);
    if macro_info.first_rule == 0 {
        compile_macro(macro_number);
    }
    let mut from = open + 1;
    let mut to = token(open).value as usize;
    if has_docs(from, to) {
        let start = TOKENS_COUNT;
        copy_with_docs(from, to);
        from = start;
        to = TOKENS_COUNT;
        finish_tokens(from);
    }
    let edition = crate_(macro_info.owner).edition;
    let mut rule = macro_info.first_rule;
    while rule != 0 {
        let rule_info = rule_with_number(rule);
        let mut last_event: u32 = 0;
        if rule_info.word == word {
            last_event = match_rule(rule, from, to, edition);
        }
        if last_event != 0 {
            read_events(rule, last_event);
            return copy_body(macro_number, rule, call);
        }
        rule = rule_info.next;
    }
    fail_at_token(call as usize, b"no rule of the macro for this call");
    return 0;
}

// Write the right side of a rule. The result is the first new token
unsafe fn copy_body(macro_number: u32, rule: u32, call: u32) -> usize {
    let first = TOKENS_COUNT;
    let body = rule_with_number(rule).body as usize;
    let mut copier = Copier {
        macro_number,
        rule,
        call,
        first_context: CONTEXTS_COUNT + 1,
        turns: [0; 32],
        level: 0,
    };
    copier.copy(body + 1, token(body).value as usize);
    finish_tokens(first);
    return first;
}
