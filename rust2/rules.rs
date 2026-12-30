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
    return if operator >= THREE_CHARACTERS {
        3
    } else if operator >= TWO_CHARACTERS {
        2
    } else {
        1
    };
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

// Change the left side of a rule to a list of locations: a token, a part, the start or the
// end of a repetition. match_rule moves through this list
unsafe fn compile_pattern(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        let opens_repetition = is_symbol(token_id, b'$') && is_open(token_id + 1, b'(');
        if opens_repetition {
            let close = token(token_id + 1).value as usize;
            let mut operator = close + 1;
            let start = add_location(Place::Repeat, 0, 0, 0);
            if !is_repeat_operator(operator) {
                location(start).token = operator as u32;
                operator += token_size(operator);
            }
            compile_pattern(token_id + 2, close);
            let end = add_location(Place::Again, location(start).token, 0, start);
            location(start).other = end + 1;
            location(start).operator = token(operator).symbol;
            token_id = operator + 1;
        } else if is_named_part(token_id) {
            add_location(
                Place::Part,
                0,
                token(token_id + 1).value,
                token(token_id + 3).value,
            );
            token_id += 4;
        } else {
            let is_part = token(token_id).symbol == 0
                && (token(token_id).kind == TokenKind::Open
                    || token(token_id).kind == TokenKind::Close);
            let is_compared = !is_part && token(token_id).kind != TokenKind::Doc;
            if is_compared {
                add_location(Place::Token, token_id as u32, 0, 0);
            }
            token_id += token_size(token_id);
        }
    }
}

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
        // =>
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

// What a thread found, from the last to the first
struct Event {
    before: u32,
    location: u32,
    // Tokens of a part. For a Repeat, start is 1 if there is at least one, 0 if not
    start: u32,
    end: u32,
}

struct Thread {
    location: u32,
    event: u32,
}

const THREADS_MAX: usize = 4096;

static mut EVENTS: *mut Event = 0 as *mut Event;
static mut EVENTS_COUNT: u32 = 0;
static mut THREADS: *mut Thread = 0 as *mut Thread;
static mut THREADS_COUNT: usize = 0;
static mut THREADS_NEXT: *mut Thread = 0 as *mut Thread;
static mut THREADS_NEXT_COUNT: usize = 0;

unsafe fn event_with_number<'a>(number: u32) -> &'a mut Event {
    return &mut *EVENTS.add(number as usize);
}

unsafe fn add_event(before: u32, location_number: u32, start: u32, end: u32) -> u32 {
    EVENTS_COUNT += 1;
    *event_with_number(EVENTS_COUNT) = Event {
        before,
        location: location_number,
        start,
        end,
    };
    return EVENTS_COUNT;
}

unsafe fn add_thread(location_number: u32, event: u32) {
    if THREADS_COUNT == THREADS_MAX {
        stop_with_message(b"macro too complex");
    }
    *THREADS.add(THREADS_COUNT) = Thread {
        location: location_number,
        event,
    };
    THREADS_COUNT += 1;
}

unsafe fn add_thread_next(location_number: u32, event: u32) {
    if THREADS_NEXT_COUNT == THREADS_MAX {
        stop_with_message(b"macro too complex");
    }
    *THREADS_NEXT.add(THREADS_NEXT_COUNT) = Thread {
        location: location_number,
        event,
    };
    THREADS_NEXT_COUNT += 1;
}

unsafe fn same_token(left: usize, second: usize) -> bool {
    let token_info = token(left);
    let second_info = token(second);
    let is_other_kind =
        token_info.kind != second_info.kind || token_info.symbol != second_info.symbol;
    if is_other_kind {
        return false;
    }
    return match token_info.kind {
        TokenKind::Symbol => operator_of(TOKENS.add(left)) == operator_of(TOKENS.add(second)),
        TokenKind::Name | TokenKind::RawName | TokenKind::Lifetime => {
            token_info.value == second_info.value
        }
        TokenKind::Open | TokenKind::Close | TokenKind::End => true,
        _ => same_text(token_text(token_info), token_text(second_info)),
    };
}

// Can a part of this kind start here?
unsafe fn can_start(token_id: usize, to: usize, part: u32, edition: u32) -> bool {
    if token_id >= to {
        return false;
    }
    let token_info = token(token_id);
    if token_info.kind == TokenKind::Close {
        return false;
    }
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    return match part {
        K_TT | K_ITEM | K_STMT => true,
        // It can be empty, but only before these
        K_VIS => {
            is_group
                || token_info.kind == TokenKind::Name
                || token_info.kind == TokenKind::RawName
                || token_info.symbol == b','
                || can_start(token_id, to, K_TY, edition)
        }
        K_IDENT => {
            token_info.kind == TokenKind::RawName
                || token_info.kind == TokenKind::Name && token_info.value != K__
        }
        K_LIFETIME => token_info.kind == TokenKind::Lifetime,
        K_LITERAL => {
            if is_group {
                token_info.start == K_LITERAL
            } else {
                parser.is_literal() || is_symbol(token_id, b'-')
            }
        }
        K_BLOCK => {
            if is_group {
                token_info.start == K_BLOCK
            } else {
                token_info.symbol == b'{'
            }
        }
        K_PATH | K_META => can_start_path(token_id, edition),
        K_TY => can_start_type(token_id, edition),
        K_PAT | K_PAT_PARAM => can_start_pattern(token_id, part, edition),
        K_EXPR | K_EXPR_2021 => can_start_value(token_id, part, edition),
        _ => {
            parser.fail(b"unknown kind of part in a macro");
            false
        }
    };
}

unsafe fn can_start_path(token_id: usize, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start == K_PATH || token_info.start == K_TY || token_info.start == K_META
    } else {
        token_info.kind == TokenKind::Name
            || token_info.kind == TokenKind::RawName
            || parser.next_operator() == operator_made_of(b':', b':', 0)
    }
}

unsafe fn can_start_type(token_id: usize, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start == K_TY || token_info.start == K_PATH
    } else {
        match token_info.kind {
            TokenKind::Name => {
                parser.starts_path()
                    || token_info.value == K__
                    || token_info.value == K_FOR
                    || token_info.value == K_IMPL
                    || token_info.value == K_FN
                    || token_info.value == K_UNSAFE
                    || token_info.value == K_EXTERN
                    || token_info.value == K_DYN
            }
            TokenKind::RawName | TokenKind::Lifetime => true,
            TokenKind::Open => token_info.symbol == b'(' || token_info.symbol == b'[',
            TokenKind::Symbol => {
                parser.starts_path()
                    || token_info.symbol == b'!'
                    || token_info.symbol == b'*'
                    || token_info.symbol == b'&'
                    || token_info.symbol == b'?'
            }
            _ => false,
        }
    }
}

unsafe fn can_start_pattern(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start != K_ITEM
            && token_info.start != K_STMT
            && token_info.start != K_META
            && token_info.start != K_VIS
    } else {
        match token_info.kind {
            TokenKind::Name => {
                !parser.is_reserved(token_info.value)
                    || parser.starts_path()
                    || parser.is_literal()
                    || token_info.value == K__
                    || token_info.value == K_REF
                    || token_info.value == K_MUT
                    || token_info.value == K_BOX
                    || token_info.value == K_CONST
            }
            TokenKind::RawName => true,
            TokenKind::Open => token_info.symbol != b'{',
            TokenKind::Symbol => {
                parser.starts_path()
                    || parser.is_range()
                    || token_info.symbol == b'&'
                    || token_info.symbol == b'-'
                    || token_info.symbol == b'!'
                    || token_info.symbol == b'|' && part == K_PAT
            }
            TokenKind::Lifetime => false,
            _ => true,
        }
    }
}

unsafe fn can_start_value(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start != K_ITEM
            && token_info.start != K_STMT
            && token_info.start != K_META
            && token_info.start != K_VIS
            && token_info.start != K_PAT
    } else {
        let is_let = token_info.kind == TokenKind::Name && token_info.value == K_LET;
        if is_let {
            return false;
        }
        let is_new = token_info.kind == TokenKind::Name
            && (token_info.value == K__
                || token_info.value == K_CONST && is_open(token_id + 1, b'{'));
        let is_refused_value = is_new && (part == K_EXPR_2021 || edition < 2024);
        if is_refused_value {
            return false;
        }
        parser.starts_value()
    }
}

// Token after a part that starts here
unsafe fn part_end(token_id: usize, part: u32, edition: u32) -> usize {
    let token_info = token(token_id);
    // A value can go on after a part that is a value: $a + 1
    let can_go_on =
        part == K_EXPR || part == K_EXPR_2021 || part == K_TY || part == K_PAT || part == K_STMT;
    let is_one_token = part == K_TT
        || token_info.kind == TokenKind::Open
            && token_info.symbol == 0
            && part == token_info.start
            && !can_go_on;
    if is_one_token {
        return if token_info.kind == TokenKind::Open {
            token_info.value as usize + 1
        } else {
            token_id + token_size(token_id)
        };
    }
    let is_always_one_token = part == K_IDENT || part == K_LIFETIME;
    if is_always_one_token {
        return token_id + 1;
    }
    let mut parser = new_parser(token_id, edition);
    match part {
        K_EXPR | K_EXPR_2021 => parser.read_value(),
        K_TY => parser.read_type(),
        K_PAT => parser.read_pattern(),
        K_PAT_PARAM => parser.read_pattern_without_or(),
        K_PATH => parser.read_path(Style::Type),
        K_BLOCK => parser.read_block(),
        K_LITERAL => {
            if parser.next_is(b'-') {
                parser.read_unary()
            } else {
                parser.read_literal()
            }
        }
        K_VIS => parser.read_visibility(),
        K_META => parser.read_meta(),
        K_ITEM => {
            let attributes = parser.read_attributes(false);
            parser.read_item(attributes, false)
        }
        _ => parser.read_statement_part(),
    };
    let mut end = parser.used;
    while token(end).kind == TokenKind::Close
        && token(end).symbol == 0
        && token(end).value as usize >= token_id
    {
        end += 1;
    }
    return end;
}

// At the end of a repetition: stop it, and also start it again
unsafe fn repeat_again(location_number: u32, event: u32, is_separator_here: bool) {
    let end = location(location_number);
    let start = location(end.other);
    add_thread(start.other, add_event(event, location_number, 0, 0));
    let has_separator = end.token != 0;
    if has_separator {
        if is_separator_here {
            add_thread_next(end.other + 1, event);
        }
        return;
    }
    let can_repeat = start.operator != b'?';
    if can_repeat {
        add_thread(end.other + 1, event);
    }
}

// What the threads found at one token of the call
struct Turn {
    // Number of the parts, like $a:expr, that can start here, and the last one of them
    waiting: usize,
    part: u32,
    part_event: u32,
    // Last event of a rule that is complete, 0 if there is none
    finished: u32,
}

impl Turn {
    // Move one thread
    unsafe fn follow(
        &mut self,
        location_number: u32,
        event: u32,
        token_id: usize,
        to: usize,
        edition: u32,
    ) {
        let location_info = location(location_number);
        match location_info.place {
            Place::Token => {
                let is_same_as_call =
                    token_id < to && same_token(location_info.token as usize, token_id);
                if is_same_as_call {
                    add_thread_next(location_number + 1, event);
                }
            }
            Place::Part => {
                if can_start(token_id, to, location_info.other, edition) {
                    self.waiting += 1;
                    self.part = location_number;
                    self.part_event = event;
                }
            }
            Place::Repeat => {
                if location_info.operator != b'+' {
                    add_thread(location_info.other, add_event(event, location_number, 0, 0));
                }
                add_thread(location_number + 1, add_event(event, location_number, 1, 0));
            }
            Place::Again => {
                let is_separator_here =
                    token_id < to && same_token(location_info.token as usize, token_id);
                repeat_again(location_number, event, is_separator_here);
            }
            Place::Finish => {
                if token_id == to {
                    self.finished = event;
                }
            }
        }
    }
}

// Try one rule on the tokens of a call. The result is its last event, or 0
unsafe fn match_rule(rule: u32, from: usize, to: usize, edition: u32) -> u32 {
    EVENTS_COUNT = 0;
    // The first event is not used, so that 0 is a failure
    let first = add_event(0, 0, 0, 0);
    THREADS_COUNT = 0;
    add_thread(rule_with_number(rule).first, first);
    let mut token_id = from;
    loop {
        THREADS_NEXT_COUNT = 0;
        let mut turn = Turn {
            waiting: 0,
            part: 0,
            part_event: 0,
            finished: 0,
        };
        // The list grows during the loop
        let mut i: usize = 0;
        while i < THREADS_COUNT {
            let location_number = (*THREADS.add(i)).location;
            let event = (*THREADS.add(i)).event;
            i += 1;
            turn.follow(location_number, event, token_id, to, edition);
        }
        if token_id == to {
            return turn.finished;
        }
        let has_no_match = turn.waiting == 0 && THREADS_NEXT_COUNT == 0;
        if has_no_match {
            return 0;
        }
        let is_only_one = turn.waiting == 1 && THREADS_NEXT_COUNT == 0;
        if is_only_one {
            let end = part_end(token_id, location(turn.part).other, edition);
            THREADS_COUNT = 0;
            let event = add_event(turn.part_event, turn.part, token_id as u32, end as u32);
            add_thread(turn.part + 1, event);
            token_id = end;
        } else if turn.waiting == 0 {
            token_id += token_size(token_id);
            let threads = THREADS;
            THREADS = THREADS_NEXT;
            THREADS_NEXT = threads;
            THREADS_COUNT = THREADS_NEXT_COUNT;
        } else {
            fail_at(
                token(token_id).file,
                token(token_id).start as usize,
                b"the rule of this macro is not clear",
            );
        }
    }
}

// What was found for $name: tokens, or a list for $( )*
struct Found {
    is_list: bool,
    start: u32,
    end: u32,
    first: u32,
    last: u32,
    next: u32,
    parent: u32,
}

static mut FOUNDS: *mut Found = 0 as *mut Found;
static mut FOUNDS_COUNT: u32 = 0;

unsafe fn found<'a>(number: u32) -> &'a mut Found {
    return &mut *FOUNDS.add(number as usize);
}

unsafe fn add_found(location_number: u32, is_list: bool, start: u32, end: u32) -> u32 {
    let location_info = location(location_number);
    FOUNDS_COUNT += 1;
    let new_found = FOUNDS_COUNT;
    *found(new_found) = Found {
        is_list,
        start,
        end,
        first: 0,
        last: 0,
        next: 0,
        parent: location_info.current,
    };
    if location_info.current == 0 {
        location_info.found = new_found;
    } else {
        let list = found(location_info.current);
        if list.first == 0 {
            list.first = new_found;
        } else {
            found(list.last).next = new_found;
        }
        list.last = new_found;
    }
    return new_found;
}

// Start or end of a repetition, for a part that is inside
unsafe fn read_repeat(part_number: u32, is_start: bool, has_turn: bool) {
    let part = location(part_number);
    if !is_start {
        part.current = found(part.current).parent;
        return;
    }
    let list = add_found(part_number, true, 0, 0);
    if has_turn {
        part.current = list;
    }
}

// From the events to what each part found
unsafe fn read_events(rule: u32, last: u32) {
    FOUNDS_COUNT = 0;
    let first = rule_with_number(rule).first;
    let mut location_number = first;
    while location(location_number).place != Place::Finish {
        location(location_number).found = 0;
        location(location_number).current = 0;
        location_number += 1;
    }
    // Turn the list, to have the first event first
    let mut event = last;
    let mut after: u32 = 0;
    while event != 0 {
        let event_info = event_with_number(event);
        let before = event_info.before;
        event_info.before = after;
        after = event;
        event = before;
    }
    event = after;
    while event != 0 {
        let event_info = event_with_number(event);
        event = event_info.before;
        if event_info.location == 0 {
            continue;
        }
        let place = location(event_info.location);
        if place.place == Place::Part {
            add_found(event_info.location, false, event_info.start, event_info.end);
            continue;
        }
        // All the parts between the start and the end of the repetition
        let is_start = place.place == Place::Repeat;
        let mut part_number = if is_start {
            event_info.location
        } else {
            place.other
        };
        let end = location(part_number).other;
        while part_number < end {
            if location(part_number).place == Place::Part {
                read_repeat(part_number, is_start, event_info.start == 1);
            }
            part_number += 1;
        }
    }
}

// Each call of a macro makes new names: a variable x of the macro is not the
// variable x of the call. A context says which macro wrote a name
struct Context {
    code: u32,
    // Context of the name in the body, when a macro writes a macro
    parent: u32,
    // First token of the call
    call: u32,
}

static mut CONTEXTS: *mut Context = 0 as *mut Context;
static mut CONTEXTS_COUNT: u32 = 0;

unsafe fn context_with_number<'a>(number: u32) -> &'a mut Context {
    return &mut *CONTEXTS.add(number as usize);
}

struct Copier {
    code: u32,
    rule: u32,
    call: u32,
    // The contexts from here are for this call
    first_context: u32,
    // Number of the current repetition, for each level
    turns: [u32; 32],
    level: usize,
}

impl Copier {
    unsafe fn context(&self, parent: u32) -> u32 {
        let mut new_context = CONTEXTS_COUNT;
        while new_context >= self.first_context {
            let is_known = context_with_number(new_context).parent == parent;
            if is_known {
                return new_context;
            }
            new_context -= 1;
        }
        CONTEXTS_COUNT += 1;
        *context_with_number(CONTEXTS_COUNT) = Context {
            code: self.code,
            parent,
            call: self.call,
        };
        return CONTEXTS_COUNT;
    }

    // The crate of $crate. If another macro wrote this macro, it is the crate of the first one
    unsafe fn own_crate(&self, crate_name: &Token) -> u32 {
        let mut code = self.code;
        let mut context = crate_name.context;
        while context != 0 {
            let context_info = context_with_number(context);
            code = context_info.code;
            context = context_info.parent;
        }
        return macro_with_number(code).owner;
    }

    // What $name is in the current repetition, 0 if it is not a part of the rule
    unsafe fn find(&self, name: u32) -> u32 {
        let mut location_number = rule_with_number(self.rule).first;
        while location(location_number).place != Place::Finish {
            let is_found = location(location_number).place == Place::Part
                && location(location_number).name == name;
            if is_found {
                return location_number;
            }
            location_number += 1;
        }
        return 0;
    }

    unsafe fn current(&self, location_number: u32) -> u32 {
        let mut location_info = location(location_number).found;
        let mut level: usize = 0;
        while found(location_info).is_list && level < self.level {
            let mut found_number = self.turns[level];
            location_info = found(location_info).first;
            while found_number > 0 && location_info != 0 {
                location_info = found(location_info).next;
                found_number -= 1;
            }
            if location_info == 0 {
                fail_at(
                    token(self.call as usize).file,
                    token(self.call as usize).start as usize,
                    b"repetitions of a macro with different sizes",
                );
            }
            level += 1;
        }
        return location_info;
    }

    unsafe fn count(&self, found_number: u32) -> u32 {
        let mut index: u32 = 0;
        let mut part_found = found(found_number).first;
        while part_found != 0 {
            index += 1;
            part_found = found(part_found).next;
        }
        return index;
    }

    // Count of repetitions of $( ), from the lists that are used inside. !0 if
    // there is none
    unsafe fn turns_count(&self, from: usize, to: usize) -> u32 {
        let mut token_id = from;
        while token_id < to {
            // $name, or a name in ${ }
            let is_part_name = token(token_id).kind == TokenKind::Name
                && (is_symbol(token_id - 1, b'$')
                    || is_open(token_id - 1, b'(')
                        && is_open(token_id - 3, b'{')
                        && is_symbol(token_id - 4, b'$'));
            let location_number = if is_part_name {
                self.find(token(token_id).value)
            } else {
                0
            };
            if location_number != 0 {
                let found_number = self.current(location_number);
                if found(found_number).is_list {
                    return self.count(found_number);
                }
            }
            token_id += 1;
        }
        return !0;
    }

    // Write what a part like $a:expr found. Brackets that cannot be seen go around it, so
    // that $a * 2 with 1 + 1 is (1 + 1) * 2
    unsafe fn copy_found(&self, location_number: u32) {
        let found_info = found(self.current(location_number));
        if found_info.is_list {
            fail_at(
                token(self.call as usize).file,
                token(self.call as usize).start as usize,
                b"a part of a macro needs $( )*",
            );
        }
        let mut part = location(location_number).other;
        if part == K_EXPR_2021 {
            part = K_EXPR;
        }
        if part == K_PAT_PARAM {
            part = K_PAT;
        }
        let size = found_info.end - found_info.start;
        let first = token(found_info.start as usize);
        let is_group =
            first.kind == TokenKind::Open && first.symbol == 0 && first.value + 1 == found_info.end;
        let with_brackets =
            size > 0 && !is_group && part != K_TT && part != K_IDENT && part != K_LIFETIME;
        let is_seen = size > 1 && (part == K_EXPR || part == K_TY || part == K_LITERAL);
        if with_brackets {
            add_part_bracket(TokenKind::Open, part, is_seen);
        }
        let mut token_id = found_info.start;
        while token_id < found_info.end {
            add_token_copy(token_id as usize);
            token_id += 1;
        }
        if with_brackets {
            add_part_bracket(TokenKind::Close, part, is_seen);
        }
    }

    // ${concat(a, $b)}: one name made of the names and texts between first and end
    unsafe fn join_names(&self, open: usize, first: usize, end: usize) {
        let start = TEXTS_SIZE;
        let mut context: u32 = token(open).context;
        let mut token_id = first;
        while token_id < end {
            if is_symbol(token_id, b'$') {
                token_id += 1;
                let found_number = self.current(self.find(token(token_id).value));
                let token_info = token(found(found_number).start as usize);
                let is_name = token_info.kind == TokenKind::Name;
                let text = if is_name {
                    name_text(token_info.value)
                } else {
                    token_text(token_info)
                };
                add_all_text(text);
                context = token_info.context;
            } else if token(token_id).kind == TokenKind::Name {
                add_all_text(name_text(token(token_id).value));
            } else if token(token_id).kind == TokenKind::Text {
                text_in_token(token_id);
            }
            token_id += 1;
        }
        let name = name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
        let token_info = token(open);
        add_token(Token {
            kind: TokenKind::Name,
            symbol: 0,
            file: token_info.file,
            context: self.context(context),
            start: token_info.start,
            end: token_info.end,
            value: name,
        });
    }

    // ${count(name)}, ${index()}, ${ignore(name)}, ${concat(a, $b)}
    unsafe fn copy_function(&self, open: usize) {
        let word = token(open + 1).value;
        let first = open + 3;
        let end = token(open + 2).value as usize;
        if word == K_IGNORE {
            return;
        }
        let is_level = word == K_INDEX || word == K_LEN;
        if is_level {
            // The number is how many levels to go outside
            let mut level = self.level - 1;
            if first < end {
                let removed_levels = integer_value(token_text(token(first))).low;
                level -= removed_levels as usize;
            }
            if word == K_INDEX {
                add_number_token(self.turns[level] as u64, self.call);
                return;
            }
            fail_at(
                token(open).file,
                token(open).start as usize,
                b"${len()} is not possible for now",
            );
        }
        if word == K_COUNT {
            let has_dollar = is_symbol(first, b'$');
            let token_id = if has_dollar { first + 1 } else { first };
            let found_number = self.current(self.find(token(token_id).value));
            add_number_token(self.count(found_number) as u64, self.call);
            return;
        }
        if word != K_CONCAT {
            fail_at(
                token(open).file,
                token(open).start as usize,
                b"unknown function in a macro",
            );
        }
        self.join_names(open, first, end);
    }

    // Write the right side of a rule, with what the parts found
    unsafe fn copy(&mut self, from: usize, to: usize) {
        let mut token_id = from;
        while token_id < to {
            if !is_symbol(token_id, b'$') {
                add_token_copy(token_id);
                let last = token(TOKENS_COUNT - 1);
                last.context = self.context(last.context);
                token_id += 1;
                continue;
            }
            let next = token(token_id + 1);
            let is_crate = next.kind == TokenKind::Name && next.value == K_CRATE;
            if is_open(token_id + 1, b'(') {
                token_id = self.copy_repeat(token_id + 1);
            } else if is_open(token_id + 1, b'{') {
                self.copy_function(token_id + 1);
                token_id = next.value as usize + 1;
            } else if is_symbol(token_id + 1, b'$') {
                // $$ is $ for a macro inside
                add_token_copy(token_id);
                token_id += 2;
            } else if is_crate {
                // Its place is not in a file: it is the number of the crate
                add_token(Token {
                    kind: TokenKind::Name,
                    symbol: 0,
                    file: next.file,
                    context: self.context(0),
                    start: next.start,
                    end: self.own_crate(next),
                    value: K_DOLLAR_CRATE,
                });
                token_id += 2;
            } else {
                let location_number = if next.kind == TokenKind::Name {
                    self.find(next.value)
                } else {
                    0
                };
                if location_number != 0 {
                    self.copy_found(location_number);
                    token_id += 2;
                } else {
                    add_token_copy(token_id);
                    token_id += 1;
                }
            }
        }
    }

    // The result is the token after the operator
    unsafe fn copy_repeat(&mut self, open: usize) -> usize {
        let close = token(open).value as usize;
        let mut operator = close + 1;
        let separator = operator;
        let with_separator = !is_repeat_operator(operator);
        if with_separator {
            operator += token_size(operator);
        }
        let count = self.turns_count(open + 1, close);
        if count == !0 {
            // For a macro inside
            add_token_copy(open - 1);
            self.copy(open, open + 1);
            self.copy(open + 1, close);
            self.copy(close, operator + 1);
            return operator + 1;
        }
        let level = self.level;
        if level == 32 {
            stop_with_message(b"too many levels in a macro");
        }
        let mut index: u32 = 0;
        while index < count {
            let needs_separator = index > 0 && with_separator;
            if needs_separator {
                self.copy(separator, operator);
            }
            self.turns[level] = index;
            self.level = level + 1;
            self.copy(open + 1, close);
            self.level = level;
            index += 1;
        }
        return operator + 1;
    }
}

unsafe fn add_all_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
}

unsafe fn copy_token(token_id: usize) -> Token {
    let token_info = token(token_id);
    return Token {
        kind: token_info.kind,
        symbol: token_info.symbol,
        file: token_info.file,
        context: token_info.context,
        start: token_info.start,
        end: token_info.end,
        value: token_info.value,
    };
}

unsafe fn add_token_copy(token_id: usize) {
    add_token(copy_token(token_id));
}

unsafe fn add_part_bracket(kind: TokenKind, part: u32, is_seen: bool) {
    add_token(Token {
        kind,
        symbol: 0,
        file: 0,
        context: 0,
        start: part,
        end: is_seen as u32,
        value: 0,
    });
}

// Link the brackets of new tokens two by two, and add End
unsafe fn finish_tokens(first: usize) {
    let mut open: usize = 0;
    let mut token_id = first;
    while token_id < TOKENS_COUNT {
        let token_info = token(token_id);
        if token_info.kind == TokenKind::Open {
            token_info.value = open as u32;
            open = token_id + 1;
        } else if token_info.kind == TokenKind::Close {
            if open == 0 {
                stop_with_message(b"wrong brackets in a macro");
            }
            let other = open - 1;
            open = token(other).value as usize;
            token(other).value = token_id as u32;
            token_info.value = other as u32;
        }
        token_id += 1;
    }
    let token_info = token(TOKENS_COUNT - 1);
    let file = if TOKENS_COUNT > first {
        token_info.file
    } else {
        0
    };
    let is_after_symbol = TOKENS_COUNT > first && token_info.symbol != 0;
    let place = if is_after_symbol { token_info.end } else { 0 };
    add_token(Token {
        kind: TokenKind::End,
        symbol: 0,
        file,
        context: 0,
        start: place,
        end: place,
        value: 0,
    });
}

unsafe fn has_docs(from: usize, to: usize) -> bool {
    let mut token_id = from;
    while token_id < to && token(token_id).kind != TokenKind::Doc {
        token_id += 1;
    }
    return token_id < to;
}

// Copy tokens, with #[doc = "text"] in place of /// text
unsafe fn copy_with_docs(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        if token(token_id).kind == TokenKind::Doc {
            emit_doc(token_text(token(token_id)));
        } else {
            add_token_copy(token_id);
        }
        token_id += 1;
    }
}

// The text is between r"" with enough # to have any character
unsafe fn emit_doc(comment: &[u8]) {
    let is_inside = comment[2] == b'!';
    let is_block = comment[1] == b'*';
    let end = if is_block {
        comment.len() - 2
    } else {
        comment.len()
    };
    let text = &comment[3..end];
    let hashes = longest_hashes(text) + 1;
    let first = write_source(if is_inside {
        b"#![doc = r"
    } else {
        b"#[doc = r"
    });
    write_hashes(hashes);
    write_source(b"\"");
    write_source(text);
    write_source(b"\"");
    write_hashes(hashes);
    write_source(b"] ");
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: first as usize,
        open: 0,
    };
    lexer.all_open();
}

unsafe fn write_hashes(count: usize) {
    let mut i: usize = 0;
    while i < count {
        write_source(b"#");
        i += 1;
    }
}

fn longest_hashes(text: &[u8]) -> usize {
    let mut longest: usize = 0;
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < text.len() {
        count = if text[i] == b'#' { count + 1 } else { 0 };
        if count > longest {
            longest = count;
        }
        i += 1;
    }
    return longest;
}

// open is the bracket of the call. The result is the first new token
// The word is K_DERIVE for #[derive(name)], and 0 for name!()
unsafe fn expand_rules(code: u32, open: usize, call: u32, word: u32) -> usize {
    let macro_info = macro_with_number(code);
    if macro_info.first_rule == 0 {
        compile_macro(code);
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
        if rule_with_number(rule).word != word {
            rule = rule_with_number(rule).next;
            continue;
        }
        let last = match_rule(rule, from, to, edition);
        if last != 0 {
            read_events(rule, last);
            let first = TOKENS_COUNT;
            let body = rule_with_number(rule).body as usize;
            let mut copier = Copier {
                code,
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
        rule = rule_with_number(rule).next;
    }
    fail_at(
        token(call as usize).file,
        token(call as usize).start as usize,
        b"no rule of the macro for this call",
    );
    return 0;
}
