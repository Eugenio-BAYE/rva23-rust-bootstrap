// Copyright (C) 2026 Eugenio BAYE

// Compare the tokens of a call with the left side of a rule. After $( )* there can be many ways to
// go on: a thread follows each one, and all the threads move together from token to token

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

// What the threads found at one token of the call
#[derive(Clone, Copy)]
struct Turn {
    // Number of the parts, like $a:expr, that can start here, and the last one of them
    waiting: usize,
    part: u32,
    part_event: u32,
    // Last event of a rule that is complete, 0 if there is none
    finished: u32,
}

const NEW_TURN: Turn = Turn {
    waiting: 0,
    part: 0,
    part_event: 0,
    finished: 0,
};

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

unsafe fn same_token(first: usize, second: usize) -> bool {
    let first_info = token(first);
    let second_info = token(second);
    let is_other_kind =
        first_info.kind != second_info.kind || first_info.symbol != second_info.symbol;
    if is_other_kind {
        return false;
    }
    return match first_info.kind {
        TokenKind::Symbol => operator_of(TOKENS.add(first)) == operator_of(TOKENS.add(second)),
        TokenKind::Name | TokenKind::RawName | TokenKind::Lifetime => {
            first_info.value == second_info.value
        }
        TokenKind::Open | TokenKind::Close | TokenKind::End => true,
        _ => same_text(token_text(first_info), token_text(second_info)),
    };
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

/// Tries one rule on the tokens of a call. The result is its last event, or 0 if it does not fit.
///
/// For `($($a:ident),*)` and the call `(x, y)`: `x` is a part, `,` can only start the repetition
/// again, `y` is a part, and at the end only the thread that stops the repetition is complete.
unsafe fn match_rule(rule: u32, from: usize, to: usize, edition: u32) -> u32 {
    EVENTS_COUNT = 0;
    // The first event is not used, so that 0 is a failure
    let first = add_event(0, 0, 0, 0);
    THREADS_COUNT = 0;
    add_thread(rule_with_number(rule).first, first);
    let mut token_id = from;
    loop {
        THREADS_NEXT_COUNT = 0;
        let mut turn = NEW_TURN;
        // The list grows during the loop
        let mut i: usize = 0;
        while i < THREADS_COUNT {
            let thread = &*THREADS.add(i);
            turn.follow(thread.location, thread.event, token_id, to, edition);
            i += 1;
        }
        if token_id == to {
            return turn.finished;
        }
        let has_no_match = turn.waiting == 0 && THREADS_NEXT_COUNT == 0;
        if has_no_match {
            return 0;
        }
        if turn.waiting == 0 {
            token_id += token_size(token_id);
            let threads = THREADS;
            THREADS = THREADS_NEXT;
            THREADS_NEXT = threads;
            THREADS_COUNT = THREADS_NEXT_COUNT;
            continue;
        }
        let is_only_one = turn.waiting == 1 && THREADS_NEXT_COUNT == 0;
        if !is_only_one {
            fail_at_token(token_id, b"the rule of this macro is not clear");
        }
        let end = part_end(token_id, location(turn.part).other, edition);
        let event = add_event(turn.part_event, turn.part, token_id as u32, end as u32);
        THREADS_COUNT = 0;
        add_thread(turn.part + 1, event);
        token_id = end;
    }
}
