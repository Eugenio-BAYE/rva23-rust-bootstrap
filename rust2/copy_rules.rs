// Copyright (C) 2026 Eugenio BAYE

// Copy the right side of a rule, with what the parts of the left side found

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

// Each call of a macro makes new names: a variable x of the macro is not the
// variable x of the call. A context says which macro wrote a name
struct Context {
    macro_number: u32,
    // Context of the name in the body, when a macro writes a macro
    parent: u32,
    // First token of the call
    call: u32,
}

static mut CONTEXTS: *mut Context = 0 as *mut Context;
static mut CONTEXTS_COUNT: u32 = 0;

// $name, or name in ${count(name)}
unsafe fn is_name_of_part(token_id: usize) -> bool {
    let is_after_dollar = is_symbol(token_id - 1, b'$');
    let is_in_function =
        is_open(token_id - 1, b'(') && is_open(token_id - 3, b'{') && is_symbol(token_id - 4, b'$');
    return token(token_id).kind == TokenKind::Name && (is_after_dollar || is_in_function);
}

struct Copier {
    macro_number: u32,
    rule: u32,
    call: u32,
    // The contexts from here are for this call
    first_context: u32,
    // Number of the current repetition, for each level
    turns: [u32; 32],
    level: usize,
}

const LEVELS_MAX: usize = 32;
// Nothing in $( ) says how many times it is repeated
const NO_REPETITION: u32 = !0;

impl Copier {
    // The context of this call for a name that had the context parent in the body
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
            macro_number: self.macro_number,
            parent,
            call: self.call,
        };
        return CONTEXTS_COUNT;
    }

    // The crate of $crate. If another macro wrote this macro, it is the crate of the first one
    unsafe fn own_crate(&self, crate_name: &Token) -> u32 {
        let mut macro_number = self.macro_number;
        let mut context = crate_name.context;
        while context != 0 {
            let context_info = context_with_number(context);
            macro_number = context_info.macro_number;
            context = context_info.parent;
        }
        return macro_with_number(macro_number).owner;
    }

    // The part of the rule that has this name, 0 if there is none
    unsafe fn find_part(&self, name: u32) -> u32 {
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

    // What a part found in the current repetition
    unsafe fn found_now(&self, location_number: u32) -> u32 {
        let mut found_number = location(location_number).found;
        let mut level: usize = 0;
        while found(found_number).is_list && level < self.level {
            let mut turns_left = self.turns[level];
            found_number = found(found_number).first;
            while turns_left > 0 && found_number != 0 {
                found_number = found(found_number).next;
                turns_left -= 1;
            }
            if found_number == 0 {
                fail_at_token(
                    self.call as usize,
                    b"repetitions of a macro with different sizes",
                );
            }
            level += 1;
        }
        return found_number;
    }

    // How many times a list was repeated
    unsafe fn count(&self, list: u32) -> u32 {
        let mut count: u32 = 0;
        let mut one = found(list).first;
        while one != 0 {
            count += 1;
            one = found(one).next;
        }
        return count;
    }

    // Count of repetitions of $( ), from the lists that are used inside.
    // NO_REPETITION if there is none
    unsafe fn turns_count(&self, from: usize, to: usize) -> u32 {
        let mut token_id = from;
        while token_id < to {
            let mut part: u32 = 0;
            if is_name_of_part(token_id) {
                part = self.find_part(token(token_id).value);
            }
            if part != 0 {
                let found_number = self.found_now(part);
                if found(found_number).is_list {
                    return self.count(found_number);
                }
            }
            token_id += 1;
        }
        return NO_REPETITION;
    }

    // Write what a part like $a:expr found. Brackets that cannot be seen go around it, so
    // that $a * 2 with 1 + 1 is (1 + 1) * 2
    unsafe fn copy_found(&self, location_number: u32) {
        let found_info = found(self.found_now(location_number));
        if found_info.is_list {
            fail_at_token(self.call as usize, b"a part of a macro needs $( )*");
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
                let part = self.find_part(token(token_id).value);
                let found_token = token(found(self.found_now(part)).start as usize);
                let is_name = found_token.kind == TokenKind::Name;
                if is_name {
                    add_all_text(name_text(found_token.value));
                } else {
                    add_all_text(token_text(found_token));
                }
                context = found_token.context;
            } else if token(token_id).kind == TokenKind::Name {
                add_all_text(name_text(token(token_id).value));
            } else if token(token_id).kind == TokenKind::Text {
                text_in_token(token_id);
            }
            token_id += 1;
        }
        let name = name_number(text_since(start));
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
                add_number_token(self.turns[level] as u64);
                return;
            }
            fail_at_token(open, b"${len()} is not possible for now");
        }
        if word == K_COUNT {
            let has_dollar = is_symbol(first, b'$');
            let name_place = if has_dollar { first + 1 } else { first };
            let part = self.find_part(token(name_place).value);
            add_number_token(self.count(self.found_now(part)) as u64);
            return;
        }
        if word != K_CONCAT {
            fail_at_token(open, b"unknown function in a macro");
        }
        self.join_names(open, first, end);
    }

    // $crate
    unsafe fn add_crate_name(&self, crate_name: &Token) {
        // Its place is not in a file: it is the number of the crate
        add_token(Token {
            kind: TokenKind::Name,
            symbol: 0,
            file: crate_name.file,
            context: self.context(0),
            start: crate_name.start,
            end: self.own_crate(crate_name),
            value: K_DOLLAR_CRATE,
        });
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
                self.add_crate_name(next);
                token_id += 2;
            } else {
                let mut location_number: u32 = 0;
                if next.kind == TokenKind::Name {
                    location_number = self.find_part(next.value);
                }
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

    // $( ),* where open is the bracket. The result is the token after the operator
    unsafe fn copy_repeat(&mut self, open: usize) -> usize {
        let close = token(open).value as usize;
        let mut operator = close + 1;
        let separator = operator;
        let with_separator = !is_repeat_operator(operator);
        if with_separator {
            operator += token_size(operator);
        }
        let count = self.turns_count(open + 1, close);
        if count == NO_REPETITION {
            // It is for a macro that this macro writes: copy it as it is
            add_token_copy(open - 1);
            self.copy(open, open + 1);
            self.copy(open + 1, close);
            self.copy(close, operator + 1);
            return operator + 1;
        }
        let level = self.level;
        if level == LEVELS_MAX {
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

// Start or end of a repetition, for a part that is inside. has_turn is false if it is
// repeated 0 times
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

// The events are a list from the last one. After this, before is the next event. The result is the
// first event
unsafe fn reverse_events(last: u32) -> u32 {
    let mut event = last;
    let mut after: u32 = 0;
    while event != 0 {
        let event_info = event_with_number(event);
        let before = event_info.before;
        event_info.before = after;
        after = event;
        event = before;
    }
    return after;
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
    let mut event = reverse_events(last);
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
        let mut part_number = place.other;
        if is_start {
            part_number = event_info.location;
        }
        let end = location(part_number).other;
        while part_number < end {
            if location(part_number).place == Place::Part {
                read_repeat(part_number, is_start, event_info.start == 1);
            }
            part_number += 1;
        }
    }
}

unsafe fn context_with_number<'a>(number: u32) -> &'a mut Context {
    return &mut *CONTEXTS.add(number as usize);
}
