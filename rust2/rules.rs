// SPDX-License-Identifier: GPL-3.0-or-later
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
}

struct Rule {
    first: u32,
    // Token that opens the body
    body: u32,
    next: u32,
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

unsafe fn location<'a>(l: u32) -> &'a mut Location {
    return &mut *LOCATIONS.add(l as usize);
}

unsafe fn add_location(place: Place, t: u32, name: u32, other: u32) -> u32 {
    LOCATIONS_COUNT += 1;
    *location(LOCATIONS_COUNT) = Location {
        place,
        token: t,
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
unsafe fn token_size(t: usize) -> usize {
    let o = operator_of(TOKENS.add(t));
    return if o >= THREE_CHARACTERS {
        3
    } else if o >= TWO_CHARACTERS {
        2
    } else {
        1
    };
}

unsafe fn is_symbol(t: usize, c: u8) -> bool {
    return token(t).kind == Kind::Symbol && token(t).symbol == c;
}

unsafe fn is_repeat_operator(t: usize) -> bool {
    return is_symbol(t, b'*') || is_symbol(t, b'+') || is_symbol(t, b'?');
}

unsafe fn is_open(t: usize, c: u8) -> bool {
    return token(t).kind == Kind::Open && token(t).symbol == c;
}

// $name:kind
unsafe fn is_named_part(t: usize) -> bool {
    return is_symbol(t, b'$')
        && token(t + 1).kind == Kind::Name
        && is_symbol(t + 2, b':')
        && token(t + 3).kind == Kind::Name;
}

unsafe fn compile_pattern(from: usize, to: usize) {
    let mut t = from;
    while t < to {
        let opens_repetition = is_symbol(t, b'$') && is_open(t + 1, b'(');
        if opens_repetition {
            let close = token(t + 1).value as usize;
            let mut operator = close + 1;
            let start = add_location(Place::Repeat, 0, 0, 0);
            if !is_repeat_operator(operator) {
                location(start).token = operator as u32;
                operator += token_size(operator);
            }
            compile_pattern(t + 2, close);
            let end = add_location(Place::Again, location(start).token, 0, start);
            location(start).other = end + 1;
            location(start).operator = token(operator).symbol;
            t = operator + 1;
        } else if is_named_part(t) {
            add_location(Place::Part, 0, token(t + 1).value, token(t + 3).value);
            t += 4;
        } else {
            let is_part = token(t).symbol == 0
                && (token(t).kind == Kind::Open || token(t).kind == Kind::Close);
            if !is_part {
                add_location(Place::Token, t as u32, 0, 0);
            }
            t += token_size(t);
        }
    }
}

unsafe fn add_rule(m: u32, last: u32, from: usize, to: usize, body: usize) -> u32 {
    RULES_COUNT += 1;
    let r = RULES_COUNT;
    *RULES.add(r as usize) = Rule {
        first: LOCATIONS_COUNT + 1,
        body: body as u32,
        next: 0,
    };
    compile_pattern(from, to);
    add_location(Place::Finish, 0, 0, 0);
    if last == 0 {
        (*MACROS_.add(m as usize)).first_rule = r;
    } else {
        (*RULES.add(last as usize)).next = r;
    }
    return r;
}

// Read the rules, the first time that a macro is used
unsafe fn compile_macro(m: u32) {
    let t = tree((*MACROS_.add(m as usize)).tree);
    let mut at = t.other as usize;
    let has_only_one_rule = t.kind == Node::Macro && is_open(at, b'(');
    if has_only_one_rule {
        // macro name(pattern) { body }
        let close = token(at).value as usize;
        add_rule(m, 0, at + 1, close, close + 1);
        return;
    }
    let end = token(at).value as usize;
    at += 1;
    let mut last: u32 = 0;
    while at < end {
        // attr() and derive() rules are for attributes
        let is_call = token(at).kind == Kind::Open;
        while token(at).kind != Kind::Open {
            at += 1;
        }
        let mut open = at;
        if !is_call {
            open = token(at).value as usize + 1;
        }
        let close = token(open).value as usize;
        // =>
        let body = close + 3;
        if is_call {
            last = add_rule(m, last, open + 1, close, body);
        }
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

unsafe fn add_event(before: u32, l: u32, start: u32, end: u32) -> u32 {
    EVENTS_COUNT += 1;
    *EVENTS.add(EVENTS_COUNT as usize) = Event {
        before,
        location: l,
        start,
        end,
    };
    return EVENTS_COUNT;
}

unsafe fn add_thread(l: u32, event: u32) {
    if THREADS_COUNT == THREADS_MAX {
        stop(b"macro too complex");
    }
    *THREADS.add(THREADS_COUNT) = Thread { location: l, event };
    THREADS_COUNT += 1;
}

unsafe fn add_thread_next(l: u32, event: u32) {
    if THREADS_NEXT_COUNT == THREADS_MAX {
        stop(b"macro too complex");
    }
    *THREADS_NEXT.add(THREADS_NEXT_COUNT) = Thread { location: l, event };
    THREADS_NEXT_COUNT += 1;
}

unsafe fn same_token(a: usize, b: usize) -> bool {
    let x = token(a);
    let y = token(b);
    let is_other_kind = x.kind != y.kind || x.symbol != y.symbol;
    if is_other_kind {
        return false;
    }
    return match x.kind {
        Kind::Symbol => operator_of(TOKENS.add(a)) == operator_of(TOKENS.add(b)),
        Kind::Name | Kind::RawName | Kind::Lifetime => x.value == y.value,
        Kind::Open | Kind::Close | Kind::End => true,
        _ => same_text(token_text(x), token_text(y)),
    };
}

// Can a part of this kind start here?
unsafe fn can_start(t: usize, to: usize, part: u32, edition: u32) -> bool {
    if t >= to {
        return false;
    }
    let token_info = token(t);
    if token_info.kind == Kind::Close {
        return false;
    }
    let is_group = token_info.kind == Kind::Open && token_info.symbol == 0;
    let parser = new_parser(t, edition);
    return match part {
        K_TT | K_ITEM | K_STMT | K_META => true,
        // It can be empty, but only before these
        K_VIS => {
            is_group
                || token_info.kind == Kind::Name
                || token_info.kind == Kind::RawName
                || token_info.symbol == b','
                || can_start(t, to, K_TY, edition)
        }
        K_IDENT => {
            token_info.kind == Kind::RawName
                || token_info.kind == Kind::Name && token_info.value != K__
        }
        K_LIFETIME => token_info.kind == Kind::Lifetime,
        K_LITERAL => {
            if is_group {
                token_info.start == K_LITERAL
            } else {
                parser.is_literal() || is_symbol(t, b'-')
            }
        }
        K_BLOCK => {
            if is_group {
                token_info.start == K_BLOCK
            } else {
                token_info.symbol == b'{'
            }
        }
        K_PATH => can_start_path(t, edition),
        K_TY => can_start_type(t, edition),
        K_PAT | K_PAT_PARAM => can_start_pattern(t, part, edition),
        K_EXPR | K_EXPR_2021 => can_start_value(t, part, edition),
        _ => {
            parser.fail(b"unknown kind of part in a macro");
            false
        }
    };
}

unsafe fn can_start_path(t: usize, edition: u32) -> bool {
    let x = token(t);
    let is_group = x.kind == Kind::Open && x.symbol == 0;
    let p = new_parser(t, edition);
    if is_group {
        x.start == K_PATH || x.start == K_TY
    } else {
        x.kind == Kind::Name
            || x.kind == Kind::RawName
            || p.operator() == op(b':', b':', 0)
            || x.symbol == b'<'
    }
}

unsafe fn can_start_type(t: usize, edition: u32) -> bool {
    let x = token(t);
    let is_group = x.kind == Kind::Open && x.symbol == 0;
    let p = new_parser(t, edition);
    if is_group {
        x.start == K_TY || x.start == K_PATH
    } else {
        match x.kind {
            Kind::Name => {
                p.starts_path()
                    || x.value == K__
                    || x.value == K_FOR
                    || x.value == K_IMPL
                    || x.value == K_FN
                    || x.value == K_UNSAFE
                    || x.value == K_EXTERN
                    || x.value == K_DYN
            }
            Kind::RawName | Kind::Lifetime => true,
            Kind::Open => x.symbol == b'(' || x.symbol == b'[',
            Kind::Symbol => {
                p.starts_path()
                    || x.symbol == b'!'
                    || x.symbol == b'*'
                    || x.symbol == b'&'
                    || x.symbol == b'?'
            }
            _ => false,
        }
    }
}

unsafe fn can_start_pattern(t: usize, part: u32, edition: u32) -> bool {
    let x = token(t);
    let is_group = x.kind == Kind::Open && x.symbol == 0;
    let p = new_parser(t, edition);
    if is_group {
        x.start != K_ITEM && x.start != K_STMT && x.start != K_META && x.start != K_VIS
    } else {
        match x.kind {
            Kind::Name => {
                !p.is_reserved(x.value)
                    || p.starts_path()
                    || p.is_literal()
                    || x.value == K__
                    || x.value == K_REF
                    || x.value == K_MUT
                    || x.value == K_BOX
                    || x.value == K_CONST
            }
            Kind::RawName => true,
            Kind::Open => x.symbol != b'{',
            Kind::Symbol => {
                p.starts_path()
                    || p.is_range()
                    || x.symbol == b'&'
                    || x.symbol == b'-'
                    || x.symbol == b'!'
                    || x.symbol == b'|' && part == K_PAT
            }
            Kind::Lifetime => false,
            _ => true,
        }
    }
}

unsafe fn can_start_value(t: usize, part: u32, edition: u32) -> bool {
    let x = token(t);
    let is_group = x.kind == Kind::Open && x.symbol == 0;
    let p = new_parser(t, edition);
    if is_group {
        x.start != K_ITEM
            && x.start != K_STMT
            && x.start != K_META
            && x.start != K_VIS
            && x.start != K_PAT
    } else {
        let is_let = x.kind == Kind::Name && x.value == K_LET;
        if is_let {
            return false;
        }
        let is_new =
            x.kind == Kind::Name && (x.value == K__ || x.value == K_CONST && is_open(t + 1, b'{'));
        let is_refused_value = is_new && (part == K_EXPR_2021 || edition < 2024);
        if is_refused_value {
            return false;
        }
        p.starts_value()
    }
}

// Token after a part that starts here
unsafe fn part_end(t: usize, part: u32, edition: u32) -> usize {
    let token_info = token(t);
    // A value can go on after a part that is a value: $a + 1
    let can_go_on =
        part == K_EXPR || part == K_EXPR_2021 || part == K_TY || part == K_PAT || part == K_STMT;
    let is_one_token = part == K_TT
        || token_info.kind == Kind::Open
            && token_info.symbol == 0
            && part == token_info.start
            && !can_go_on;
    if is_one_token {
        return if token_info.kind == Kind::Open {
            token_info.value as usize + 1
        } else {
            t + token_size(t)
        };
    }
    let is_always_one_token = part == K_IDENT || part == K_LIFETIME;
    if is_always_one_token {
        return t + 1;
    }
    let mut parser = new_parser(t, edition);
    match part {
        K_EXPR | K_EXPR_2021 => parser.value(),
        K_TY => parser.type_(),
        K_PAT => parser.pattern(),
        K_PAT_PARAM => parser.pattern_without_or(),
        K_PATH => parser.path(Style::Type),
        K_BLOCK => parser.block(),
        K_LITERAL => {
            if parser.is(b'-') {
                parser.unary()
            } else {
                parser.literal()
            }
        }
        K_VIS => parser.visibility(),
        K_META => parser.meta(),
        K_ITEM => {
            let attributes = parser.attributes(false);
            parser.item(attributes, false)
        }
        _ => parser.statement_part(),
    };
    let mut end = parser.used;
    while token(end).kind == Kind::Close && token(end).symbol == 0 && token(end).value as usize >= t
    {
        end += 1;
    }
    return end;
}

// Try one rule on the tokens of a call. The result is its last event, or 0
unsafe fn match_rule(rule: u32, from: usize, to: usize, edition: u32) -> u32 {
    EVENTS_COUNT = 0;
    // The first event is not used, so that 0 is a failure
    let first = add_event(0, 0, 0, 0);
    THREADS_COUNT = 0;
    add_thread((*RULES.add(rule as usize)).first, first);
    let mut t = from;
    loop {
        THREADS_NEXT_COUNT = 0;
        let mut waiting: usize = 0;
        let mut part: u32 = 0;
        let mut part_event: u32 = 0;
        let mut finished: u32 = 0;
        // The list grows during the loop
        let mut i: usize = 0;
        while i < THREADS_COUNT {
            let location_number = (*THREADS.add(i)).location;
            let event = (*THREADS.add(i)).event;
            i += 1;
            let location_info = location(location_number);
            match location_info.place {
                Place::Token => {
                    let is_same_as_call = t < to && same_token(location_info.token as usize, t);
                    if is_same_as_call {
                        add_thread_next(location_number + 1, event);
                    }
                }
                Place::Part => {
                    if can_start(t, to, location_info.other, edition) {
                        waiting += 1;
                        part = location_number;
                        part_event = event;
                    }
                }
                Place::Repeat => {
                    if location_info.operator != b'+' {
                        add_thread(location_info.other, add_event(event, location_number, 0, 0));
                    }
                    add_thread(location_number + 1, add_event(event, location_number, 1, 0));
                }
                Place::Again => {
                    let start = location(location_info.other);
                    add_thread(start.other, add_event(event, location_number, 0, 0));
                    let has_separator = location_info.token != 0;
                    let is_separator_found =
                        has_separator && t < to && same_token(location_info.token as usize, t);
                    if has_separator {
                        if is_separator_found {
                            add_thread_next(location_info.other + 1, event);
                        }
                    } else if start.operator != b'?' {
                        add_thread(location_info.other + 1, event);
                    }
                }
                Place::Finish => {
                    if t == to {
                        finished = event;
                    }
                }
            }
        }
        if t == to {
            return finished;
        }
        let has_no_match = waiting == 0 && THREADS_NEXT_COUNT == 0;
        if has_no_match {
            return 0;
        }
        let is_only_one = waiting == 1 && THREADS_NEXT_COUNT == 0;
        if is_only_one {
            let end = part_end(t, location(part).other, edition);
            THREADS_COUNT = 0;
            add_thread(part + 1, add_event(part_event, part, t as u32, end as u32));
            t = end;
        } else if waiting == 0 {
            t += token_size(t);
            let threads = THREADS;
            THREADS = THREADS_NEXT;
            THREADS_NEXT = threads;
            THREADS_COUNT = THREADS_NEXT_COUNT;
        } else {
            fail_at(
                token(t).file,
                token(t).start as usize,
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

unsafe fn found<'a>(f: u32) -> &'a mut Found {
    return &mut *FOUNDS.add(f as usize);
}

unsafe fn add_found(l: u32, is_list: bool, start: u32, end: u32) -> u32 {
    let x = location(l);
    FOUNDS_COUNT += 1;
    let f = FOUNDS_COUNT;
    *found(f) = Found {
        is_list,
        start,
        end,
        first: 0,
        last: 0,
        next: 0,
        parent: x.current,
    };
    if x.current == 0 {
        x.found = f;
    } else {
        let list = found(x.current);
        if list.first == 0 {
            list.first = f;
        } else {
            found(list.last).next = f;
        }
        list.last = f;
    }
    return f;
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
    let first = (*RULES.add(rule as usize)).first;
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
        let event_info = &mut *EVENTS.add(event as usize);
        let before = event_info.before;
        event_info.before = after;
        after = event;
        event = before;
    }
    event = after;
    while event != 0 {
        let event_info = &*EVENTS.add(event as usize);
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
        let mut c = CONTEXTS_COUNT;
        while c >= self.first_context {
            if (*CONTEXTS.add(c as usize)).parent == parent {
                return c;
            }
            c -= 1;
        }
        CONTEXTS_COUNT += 1;
        *CONTEXTS.add(CONTEXTS_COUNT as usize) = Context {
            code: self.code,
            parent,
            call: self.call,
        };
        return CONTEXTS_COUNT;
    }

    // What $name is in the current repetition, 0 if it is not a part of the rule
    unsafe fn find(&self, name: u32) -> u32 {
        let mut l = (*RULES.add(self.rule as usize)).first;
        while location(l).place != Place::Finish {
            let is_found = location(l).place == Place::Part && location(l).name == name;
            if is_found {
                return l;
            }
            l += 1;
        }
        return 0;
    }

    unsafe fn current(&self, l: u32) -> u32 {
        let mut f = location(l).found;
        let mut level: usize = 0;
        while found(f).is_list && level < self.level {
            let mut n = self.turns[level];
            f = found(f).first;
            while n > 0 && f != 0 {
                f = found(f).next;
                n -= 1;
            }
            if f == 0 {
                fail_at(
                    token(self.call as usize).file,
                    token(self.call as usize).start as usize,
                    b"repetitions of a macro with different sizes",
                );
            }
            level += 1;
        }
        return f;
    }

    unsafe fn count(&self, f: u32) -> u32 {
        let mut n: u32 = 0;
        let mut x = found(f).first;
        while x != 0 {
            n += 1;
            x = found(x).next;
        }
        return n;
    }

    // Count of repetitions of $( ), from the lists that are used inside. !0 if
    // there is none
    unsafe fn turns_count(&self, from: usize, to: usize) -> u32 {
        let mut t = from;
        while t < to {
            // $name, or a name in ${ }
            let is_part_name = token(t).kind == Kind::Name
                && (is_symbol(t - 1, b'$')
                    || is_open(t - 1, b'(') && is_open(t - 3, b'{') && is_symbol(t - 4, b'$'));
            if is_part_name {
                let l = self.find(token(t).value);
                if l != 0 {
                    let f = self.current(l);
                    if found(f).is_list {
                        return self.count(f);
                    }
                }
            }
            t += 1;
        }
        return !0;
    }

    unsafe fn copy_found(&self, l: u32) {
        let x = found(self.current(l));
        if x.is_list {
            fail_at(
                token(self.call as usize).file,
                token(self.call as usize).start as usize,
                b"a part of a macro needs $( )*",
            );
        }
        let mut part = location(l).other;
        if part == K_EXPR_2021 {
            part = K_EXPR;
        }
        if part == K_PAT_PARAM {
            part = K_PAT;
        }
        let size = x.end - x.start;
        let first = token(x.start as usize);
        let is_group = first.kind == Kind::Open && first.symbol == 0 && first.value + 1 == x.end;
        let with_brackets =
            size > 0 && !is_group && part != K_TT && part != K_IDENT && part != K_LIFETIME;
        let is_seen = size > 1 && (part == K_EXPR || part == K_TY || part == K_LITERAL);
        if with_brackets {
            add_part_bracket(Kind::Open, part, is_seen);
        }
        let mut t = x.start;
        while t < x.end {
            add_token_copy(t as usize);
            t += 1;
        }
        if with_brackets {
            add_part_bracket(Kind::Close, part, is_seen);
        }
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
                level -= integer_value(token_text(token(first))).low as usize;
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
            let t = if is_symbol(first, b'$') {
                first + 1
            } else {
                first
            };
            add_number_token(
                self.count(self.current(self.find(token(t).value))) as u64,
                self.call,
            );
            return;
        }
        if word != K_CONCAT {
            fail_at(
                token(open).file,
                token(open).start as usize,
                b"unknown function in a macro",
            );
        }
        let start = TEXTS_SIZE;
        let mut context: u32 = token(open).context;
        let mut t = first;
        while t < end {
            if is_symbol(t, b'$') {
                t += 1;
                let token_info =
                    token(found(self.current(self.find(token(t).value))).start as usize);
                add_all_text(if token_info.kind == Kind::Name {
                    name_text(token_info.value)
                } else {
                    token_text(token_info)
                });
                context = token_info.context;
            } else if token(t).kind == Kind::Name {
                add_all_text(name_text(token(t).value));
            } else if token(t).kind == Kind::Text {
                text_value(Kind::Text, token_text(token(t)));
            }
            t += 1;
        }
        let name = name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
        let token_info = token(open);
        add_token(Token {
            kind: Kind::Name,
            symbol: 0,
            file: token_info.file,
            context: self.context(context),
            start: token_info.start,
            end: token_info.end,
            value: name,
        });
    }

    unsafe fn copy(&mut self, from: usize, to: usize) {
        let mut t = from;
        while t < to {
            if !is_symbol(t, b'$') {
                add_token_copy(t);
                let last = token(TOKENS_COUNT - 1);
                last.context = self.context(last.context);
                t += 1;
                continue;
            }
            let next = token(t + 1);
            if is_open(t + 1, b'(') {
                t = self.copy_repeat(t + 1);
            } else if is_open(t + 1, b'{') {
                self.copy_function(t + 1);
                t = next.value as usize + 1;
            } else if is_symbol(t + 1, b'$') {
                // $$ is $ for a macro inside
                add_token_copy(t);
                t += 2;
            } else if next.kind == Kind::Name && next.value == K_CRATE {
                // Its place is not in a file: it is the number of the crate
                add_token(Token {
                    kind: Kind::Name,
                    symbol: 0,
                    file: next.file,
                    context: self.context(0),
                    start: next.start,
                    end: (*MACROS_.add(self.code as usize)).owner,
                    value: K_DOLLAR_CRATE,
                });
                t += 2;
            } else {
                let location_number = if next.kind == Kind::Name {
                    self.find(next.value)
                } else {
                    0
                };
                if location_number != 0 {
                    self.copy_found(location_number);
                    t += 2;
                } else {
                    add_token_copy(t);
                    t += 1;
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
            stop(b"too many levels in a macro");
        }
        let mut n: u32 = 0;
        while n < count {
            let needs_separator = n > 0 && with_separator;
            if needs_separator {
                self.copy(separator, operator);
            }
            self.turns[level] = n;
            self.level = level + 1;
            self.copy(open + 1, close);
            self.level = level;
            n += 1;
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

unsafe fn copy_token(t: usize) -> Token {
    let x = token(t);
    return Token {
        kind: x.kind,
        symbol: x.symbol,
        file: x.file,
        context: x.context,
        start: x.start,
        end: x.end,
        value: x.value,
    };
}

unsafe fn add_token_copy(t: usize) {
    add_token(copy_token(t));
}

unsafe fn add_part_bracket(kind: Kind, part: u32, is_seen: bool) {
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
    let mut t = first;
    while t < TOKENS_COUNT {
        let x = token(t);
        if x.kind == Kind::Open {
            x.value = open as u32;
            open = t + 1;
        } else if x.kind == Kind::Close {
            if open == 0 {
                stop(b"wrong brackets in a macro");
            }
            let other = open - 1;
            open = token(other).value as usize;
            token(other).value = t as u32;
            x.value = other as u32;
        }
        t += 1;
    }
    let x = token(TOKENS_COUNT - 1);
    let file = if TOKENS_COUNT > first { x.file } else { 0 };
    let place = if TOKENS_COUNT > first && x.symbol != 0 {
        x.end
    } else {
        0
    };
    add_token(Token {
        kind: Kind::End,
        symbol: 0,
        file,
        context: 0,
        start: place,
        end: place,
        value: 0,
    });
}

// open is the bracket of the call. The result is the first new token
unsafe fn expand_rules(code: u32, open: usize, call: u32) -> usize {
    let m = &mut *MACROS_.add(code as usize);
    if m.first_rule == 0 {
        compile_macro(code);
    }
    let from = open + 1;
    let to = token(open).value as usize;
    let edition = crate_(m.owner).edition;
    let mut r = m.first_rule;
    while r != 0 {
        let last = match_rule(r, from, to, edition);
        if last != 0 {
            read_events(r, last);
            let first = TOKENS_COUNT;
            let body = (*RULES.add(r as usize)).body as usize;
            let mut c = Copier {
                code,
                rule: r,
                call,
                first_context: CONTEXTS_COUNT + 1,
                turns: [0; 32],
                level: 0,
            };
            c.copy(body + 1, token(body).value as usize);
            finish_tokens(first);
            return first;
        }
        r = (*RULES.add(r as usize)).next;
    }
    fail_at(
        token(call as usize).file,
        token(call as usize).start as usize,
        b"no rule of the macro for this call",
    );
    return 0;
}
