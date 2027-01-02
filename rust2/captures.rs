// Copyright (C) 2026 Eugenio BAYE

// Variables of the function around that each closure uses
//
// A closure is a function written inside another one, like |x| x + a. The closure keeps
// what it needs from outside, here a, in a value that is like a struct. This file finds
// the list of these captures, and how each one is kept: a reference if the closure only
// reads it, a mut reference if it changes it, or the value itself if it takes it. If the
// closure only uses a.b, only this field is captured

// After BY_VALUE, BY_REFERENCE and BY_MUT: the larger number is the stronger mode
const BY_COPY: u32 = 3;

struct Capture {
    // PatternName or SelfParameter
    variable: u32,
    // BY_REFERENCE, BY_MUT, or BY_COPY if the closure takes the value
    mode: u32,
    // The part of the variable: a list in STEPS_TO, each one inside the one before
    steps: u32,
    steps_count: u32,
    next: u32,
}

// Steps: the number of a field, or
const STEP_DEREF: u32 = 0xffffffff;
// The closure must take what is before
const STEP_END: u32 = 0xfffffffe;

static mut STEPS_TO: *mut u32 = 0 as *mut u32;
static mut STEPS_TO_COUNT: u32 = 0;

unsafe fn capture_step(step_number: u32) -> u32 {
    return *STEPS_TO.add(step_number as usize);
}

unsafe fn add_capture_step(step: u32) {
    *STEPS_TO.add(STEPS_TO_COUNT as usize) = step;
    STEPS_TO_COUNT += 1;
}

static mut CAPTURES: *mut Capture = 0 as *mut Capture;
static mut CAPTURES_COUNT: u32 = 0;
// By tree of the closure, in the order of the source
static mut CAPTURE_FIRST: *mut u32 = 0 as *mut u32;
// 1 if the closure gives away one of its variables: it can be called only once
static mut IS_ONCE: *mut u8 = 0 as *mut u8;
// By call, 1 if f(x) gives f away because its type has only FnOnce
static mut GIVES_FUNCTION: *mut u8 = 0 as *mut u8;
// The closures that are read now, from the outside
static mut OPEN_CLOSURES: [u32; 64] = [0; 64];
const OPEN_CLOSURES_MAX: usize = 64;
static mut OPEN_CLOSURES_COUNT: usize = 0;

unsafe fn gives_function_away(call_tree: u32) -> bool {
    return *GIVES_FUNCTION.add(call_tree as usize) != 0;
}

unsafe fn set_gives_function_away(call_tree: u32, is_true: bool) {
    *GIVES_FUNCTION.add(call_tree as usize) = is_true as u8;
}

unsafe fn runs_only_once(closure: u32) -> bool {
    return *IS_ONCE.add(closure as usize) != 0;
}

unsafe fn set_runs_only_once(closure: u32, is_true: bool) {
    *IS_ONCE.add(closure as usize) = is_true as u8;
}

unsafe fn first_capture_of(closure: u32) -> u32 {
    return *CAPTURE_FIRST.add(closure as usize);
}

unsafe fn capture_with_number<'a>(number: u32) -> &'a mut Capture {
    return &mut *CAPTURES.add(number as usize);
}

unsafe fn init_captures() {
    CAPTURES = reserve_memory() as *mut Capture;
    CAPTURE_FIRST = reserve_memory() as *mut u32;
    IS_ONCE = reserve_memory();
    GIVES_FUNCTION = reserve_memory();
    STEPS_TO = reserve_memory() as *mut u32;
}

unsafe fn is_copy(type_id: u32) -> bool {
    let known_type = simplest_type(type_id);
    if known_type == NEVER {
        return true;
    }
    let variables_before = VARIABLES_COUNT;
    let trail_before = TRAIL_COUNT;
    let answer = is_true(trait_use_of(COPY_TRAIT, known_type, 0));
    // The next question uses the variables of this one again. A long function asks this so
    // often that their types would need 1 GB
    let is_only_a_question = type_(known_type).has & HAS_VARIABLE == 0;
    if is_only_a_question {
        go_back(trail_before);
        VARIABLES_COUNT = variables_before;
    }
    return answer;
}

/// Adds a place that a closure uses. `steps` are the fields from the variable, like `.a.b`.
///
/// If two places are one inside the other, only the larger one stays, with the stronger mode: a
/// closure that reads `s.a.b` and changes `s.a` captures only `s.a`, with BY_MUT.
unsafe fn add_capture(closure: u32, variable: u32, mode: u32, steps: u32, count: u32) {
    let first = CAPTURE_FIRST.add(closure as usize);
    let mut own_mode = mode;
    let mut own_count = count;
    let mut place: u32 = 0;
    let mut last: u32 = 0;
    let mut number = *first;
    while number != 0 {
        let capture = capture_with_number(number);
        let after = capture.next;
        let same_count = same_steps_count(capture, steps, own_count);
        let is_one_inside_other = capture.variable == variable
            && (same_count == capture.steps_count || same_count == own_count);
        if !is_one_inside_other {
            last = number;
            number = after;
            continue;
        }
        if capture.mode > own_mode {
            own_mode = capture.mode;
        }
        own_count = same_count;
        if place == 0 {
            place = number;
            last = number;
        } else {
            // The place of this capture is already in the list
            capture_with_number(last).next = after;
        }
        number = after;
    }
    if place == 0 {
        CAPTURES_COUNT += 1;
        place = CAPTURES_COUNT;
        capture_with_number(place).next = 0;
        if last == 0 {
            *first = place;
        } else {
            capture_with_number(last).next = place;
        }
    }
    let capture = capture_with_number(place);
    capture.variable = variable;
    capture.mode = own_mode;
    capture.steps = steps;
    capture.steps_count = own_count;
}

// How many steps from the variable are the same in a capture and in another place
unsafe fn same_steps_count(capture: &Capture, steps: u32, count: u32) -> u32 {
    let mut same: u32 = 0;
    while same < capture.steps_count
        && same < count
        && capture_step(capture.steps + same) == capture_step(steps + same)
    {
        same += 1;
    }
    return same;
}

// A place in a variable is used. The closures that are inside the scope of the variable take it
unsafe fn use_variable(variable: u32, mode: u32) {
    if OPEN_CLOSURES_COUNT == 0 {
        return;
    }
    let steps = STEPS_TO_COUNT;
    note_steps_of_place();
    let mut count = STEPS_TO_COUNT - steps;
    let mut own_mode = mode;
    let mut i = OPEN_CLOSURES_COUNT;
    while i > 0 {
        i -= 1;
        let closure = OPEN_CLOSURES[i];
        if is_tree_inside(variable, closure) {
            return;
        }
        if own_mode == BY_COPY {
            set_runs_only_once(closure, true);
        }
        if tree(closure).flags & FLAG_MOVE != 0 {
            own_mode = BY_COPY;
        }
        if tree_edition(closure) < 2021 {
            // The closure takes the whole variable
            count = 0;
        }
        count = count_before_stop(steps, count, own_mode);
        count = without_shared_parts(variable, steps, count);
        add_capture(closure, variable, own_mode, steps, count);
        // The copy that the closure inside takes only reads the variable
        let only_reads =
            own_mode == BY_COPY && is_copy(place_type(type_of_variable(variable), steps, count));
        if only_reads {
            own_mode = BY_REFERENCE;
        }
    }
}

// Write the steps of the place that is read now, from the variable
unsafe fn note_steps_of_place() {
    let mut i = OUTER_COUNT;
    while i > OUTER_START {
        i -= 1;
        add_capture_step(OUTER_STEPS[i]);
    }
    i = INNER_START;
    while i < INNER_COUNT {
        add_capture_step(INNER_STEPS[i]);
        i += 1;
    }
}

// How many steps a closure can follow. To take a value, it cannot go behind a reference
unsafe fn count_before_stop(steps: u32, count: u32, mode: u32) -> u32 {
    let mut i: u32 = 0;
    while i < count {
        let step = capture_step(steps + i);
        let stops_here = step == STEP_END || step == STEP_DEREF && mode == BY_COPY;
        if stops_here {
            return i;
        }
        i += 1;
    }
    return count;
}

// If r is a reference, the closure takes r for r.a and r.b: the parts after the last
// reference that is not mut are not taken alone
unsafe fn without_shared_parts(variable: u32, steps: u32, count: u32) -> u32 {
    let mut i = count;
    while i > 0 {
        i -= 1;
        if capture_step(steps + i) == STEP_DEREF {
            let base = place_type(type_of_variable(variable), steps, i);
            let is_shared = type_(base).kind == TypeKind::Reference && type_(base).subject == 0;
            if is_shared {
                return i + 1;
            }
            return count;
        }
    }
    return count;
}

// The fields of a struct, or of the variant of an enum that has only one. 0 for the others
unsafe fn only_fields(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    if is_named(type_info, Def::Struct) {
        return child(type_tree(type_id), STRUCT_FIELDS);
    }
    if !is_named(type_info, Def::Enum) {
        return 0;
    }
    let variant = first_variant(type_tree(type_id));
    let is_only_one = variant != 0 && tree(variant).next == 0;
    if is_only_one {
        return child(variant, VARIANT_FIELDS);
    }
    return 0;
}

// If a closure can take the fields of this type alone
unsafe fn has_only_fields(type_id: u32) -> bool {
    return only_fields(type_id) != 0 && repr_of(type_tree(type_id)).packed == 0;
}

// Type of the place after these steps from a variable
unsafe fn place_type(variable_type: u32, steps: u32, count: u32) -> u32 {
    let mut type_id = simplest_type(variable_type);
    let mut i: u32 = 0;
    while i < count {
        let step = capture_step(steps + i);
        if step == STEP_DEREF {
            type_id = type_part(type_id, INSIDE_TYPE);
        } else if type_(type_id).kind == TypeKind::Tuple {
            type_id = type_part(type_id, step);
        } else {
            let field = child(only_fields(type_id), step);
            type_id = type_of_field(field, type_id);
        }
        type_id = simplest_type(type_id);
        i += 1;
    }
    return type_id;
}

// If a pattern is written in this closure. The places in the source do not say it, because of the
// macros
unsafe fn is_tree_inside(tree_id: u32, outside: u32) -> bool {
    let mut closure = *VARIABLE_CLOSURE.add(tree_id as usize);
    while closure != 0 && closure != outside {
        closure = *CLOSURE_OUTSIDE.add(closure as usize);
    }
    return closure == outside;
}

// Closure where a variable is made, and closure around a closure
static mut VARIABLE_CLOSURE: *mut u32 = 0 as *mut u32;
static mut CLOSURE_OUTSIDE: *mut u32 = 0 as *mut u32;

// Note in which closure each variable and each closure is
unsafe fn note_variables(tree_id: u32, closure: u32) {
    let kind = tree(tree_id).kind;
    if is_item(kind) {
        return;
    }
    let mut inside = closure;
    if kind == Node::Closure {
        *CLOSURE_OUTSIDE.add(tree_id as usize) = closure;
        inside = tree_id;
    }
    if kind == Node::PatternName {
        *VARIABLE_CLOSURE.add(tree_id as usize) = inside;
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        note_variables(current, inside);
        current = tree(current).next;
    }
}

static mut COPY_TRAIT: u32 = 0;
static mut FN_TRAIT: u32 = 0;
static mut FN_MUT_TRAIT: u32 = 0;

unsafe fn find_captures(body: u32) {
    if !NEEDS_CAPTURES {
        return;
    }
    note_variables(body, 0);
    use_value(body);
}

// If the item that is read has a closure, or calls a value that is not a function
static mut NEEDS_CAPTURES: bool = false;
