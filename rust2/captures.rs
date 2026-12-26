// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Variables of the function around that each closure uses
//
// A closure is a function written inside another one, like |x| x + a. The closure keeps
// what it needs from outside, here a, in a value that is like a struct. This file finds
// the list of these captures, and how each one is kept: a reference if the closure only
// reads it, a mut reference if it changes it, or the value itself if it takes it. If the
// closure only uses a.b, only this field is captured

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
// Steps of the place that is read now, from the outside: the last one is the nearest to
// the variable. The place starts at OUTER_START
const STEPS_MAX: usize = 256;
static mut OUTER_STEPS: [u32; STEPS_MAX] = [0; STEPS_MAX];
static mut OUTER_START: usize = 0;
static mut OUTER_COUNT: usize = 0;
// Steps of a pattern after them, in the other order
static mut INNER_STEPS: [u32; STEPS_MAX] = [0; STEPS_MAX];
static mut INNER_START: usize = 0;
static mut INNER_COUNT: usize = 0;

static mut CAPTURES: *mut Capture = 0 as *mut Capture;
static mut CAPTURES_COUNT: u32 = 0;
// By tree of the closure, in the order of the source
static mut CAPTURE_FIRST: *mut u32 = 0 as *mut u32;
// 1 if the closure gives away one of its variables: it can be called only once
static mut IS_ONCE: *mut u8 = 0 as *mut u8;
// The closures that are read now, from the outside
static mut OPEN_CLOSURES: [u32; 64] = [0; 64];
static mut OPEN_CLOSURES_COUNT: usize = 0;

unsafe fn init_captures() {
    CAPTURES = reserve() as *mut Capture;
    CAPTURE_FIRST = reserve() as *mut u32;
    IS_ONCE = reserve();
    STEPS_TO = reserve() as *mut u32;
}

unsafe fn is_copy(t: u32) -> bool {
    let k = known_all(normal(known_all(t)));
    return k == NEVER || is_true(use_of(COPY_TRAIT, k, 0));
}

unsafe fn add_capture(closure: u32, variable: u32, mode: u32, steps: u32, count: u32) {
    let list = CAPTURE_FIRST.add(closure as usize);
    let mut own_mode = mode;
    let mut own_count = count;
    let mut last: u32 = 0;
    let mut place: u32 = 0;
    let mut number = *list;
    while number != 0 {
        let capture = &mut *CAPTURES.add(number as usize);
        let after = capture.next;
        let mut same: u32 = 0;
        if capture.variable == variable {
            while same < capture.steps_count
                && same < own_count
                && *STEPS_TO.add((capture.steps + same) as usize)
                    == *STEPS_TO.add((steps + same) as usize)
            {
                same += 1;
            }
        }
        let is_inside_other =
            capture.variable == variable && (same == capture.steps_count || same == own_count);
        if is_inside_other {
            // One place is inside the other one: only the larger one stays
            if capture.mode > own_mode {
                own_mode = capture.mode;
            }
            own_count = same;
            if place == 0 {
                place = number;
            } else {
                (*CAPTURES.add(last as usize)).next = after;
                number = after;
                continue;
            }
        }
        last = number;
        number = after;
    }
    if place == 0 {
        CAPTURES_COUNT += 1;
        place = CAPTURES_COUNT;
        (*CAPTURES.add(place as usize)).next = 0;
        if last == 0 {
            *list = place;
        } else {
            (*CAPTURES.add(last as usize)).next = place;
        }
    }
    let capture = &mut *CAPTURES.add(place as usize);
    capture.variable = variable;
    capture.mode = own_mode;
    capture.steps = steps;
    capture.steps_count = own_count;
}

unsafe fn edition_of(t: u32) -> u32 {
    return (*FILES.add(token(tree(t).token as usize).file as usize)).edition;
}

// A place in a variable is used. The closures that are inside the
// scope of the variable take it
unsafe fn use_variable(variable: u32, mode: u32) {
    if OPEN_CLOSURES_COUNT == 0 {
        return;
    }
    let steps = STEPS_TO_COUNT;
    let mut steps_left = OUTER_COUNT;
    while steps_left > OUTER_START {
        steps_left -= 1;
        *STEPS_TO.add(STEPS_TO_COUNT as usize) = OUTER_STEPS[steps_left];
        STEPS_TO_COUNT += 1;
    }
    steps_left = INNER_START;
    while steps_left < INNER_COUNT {
        *STEPS_TO.add(STEPS_TO_COUNT as usize) = INNER_STEPS[steps_left];
        STEPS_TO_COUNT += 1;
        steps_left += 1;
    }
    let mut own = mode;
    let mut count = STEPS_TO_COUNT - steps;
    let mut i = OPEN_CLOSURES_COUNT;
    while i > 0 {
        i -= 1;
        let closure = OPEN_CLOSURES[i];
        if is_tree_inside(variable, closure) {
            return;
        }
        if own == BY_COPY {
            *IS_ONCE.add(closure as usize) = 1;
        }
        if tree(closure).flags & FLAG_MOVE != 0 {
            own = BY_COPY;
        }
        if edition_of(closure) < 2021 {
            count = 0;
        }
        let mut step: u32 = 0;
        while step < count {
            let one = *STEPS_TO.add((steps + step) as usize);
            let stops_here = one == STEP_END || one == STEP_DEREF && own == BY_COPY;
            if stops_here {
                count = step;
            }
            step += 1;
        }
        add_capture(closure, variable, own, steps, count);
        // The copy that the closure inside takes only reads the variable
        let only_reads = own == BY_COPY
            && is_copy(place_type(
                *VARIABLE_TYPES.add(variable as usize),
                steps,
                count,
            ));
        if only_reads {
            own = BY_REFERENCE;
        }
    }
}

unsafe fn place_type(variable: u32, steps: u32, count: u32) -> u32 {
    let mut t = known_all(normal(known_all(variable)));
    let mut i: u32 = 0;
    while i < count {
        let one = *STEPS_TO.add((steps + i) as usize);
        if one == STEP_DEREF {
            t = part(t, 0);
        } else if type_(t).is == Is::Tuple {
            t = part(t, one);
        } else {
            let mut f = tree(child(type_tree(t), STRUCT_FIELDS)).first;
            let mut n = one;
            while n > 0 {
                f = tree(f).next;
                n -= 1;
            }
            t = replace(type_from(child(f, FIELD_TYPE), type_tree(t)), t);
        }
        t = known_all(normal(known_all(t)));
        i += 1;
    }
    return t;
}

// The places in the source do not say it, because of the macros
unsafe fn is_tree_inside(t: u32, outside: u32) -> bool {
    let mut c = *VARIABLE_CLOSURE.add(t as usize);
    while c != 0 && c != outside {
        c = *CLOSURE_OUTSIDE.add(c as usize);
    }
    return c == outside;
}

// Closure where a variable is made, and closure around a closure
static mut VARIABLE_CLOSURE: *mut u32 = 0 as *mut u32;
static mut CLOSURE_OUTSIDE: *mut u32 = 0 as *mut u32;

unsafe fn note_variables(t: u32, closure: u32) {
    let kind = tree(t).kind;
    if is_item(kind) {
        return;
    }
    let mut inside = closure;
    if kind == Node::Closure {
        *CLOSURE_OUTSIDE.add(t as usize) = closure;
        inside = t;
    }
    if kind == Node::PatternName {
        *VARIABLE_CLOSURE.add(t as usize) = inside;
    }
    let mut c = tree(t).first;
    while c != 0 {
        note_variables(c, inside);
        c = tree(c).next;
    }
}

// If a pattern takes a value, or a mutable reference: BY_REFERENCE, BY_MUT or BY_COPY
unsafe fn pattern_mode(p: u32) -> u32 {
    let mut mode = BY_REFERENCE;
    if tree(p).kind == Node::PatternName {
        let own = *BORROW.add(p as usize);
        if own != 0 {
            if type_(known(own)).a != 0 {
                mode = BY_MUT;
            }
        } else if !is_copy(*TREE_TYPES.add(p as usize)) {
            mode = BY_COPY;
        }
    }
    let mut c = tree(p).first;
    while c != 0 {
        if is_pattern(tree(c).kind) {
            let one = pattern_mode(c);
            if one > mode {
                mode = one;
            }
        }
        c = tree(c).next;
    }
    return mode;
}

// The next place is another one: a value is between them
unsafe fn use_other(v: u32, count: u32, mode: u32) {
    let outer = OUTER_START;
    let outer_count = OUTER_COUNT;
    let inner = INNER_START;
    let inner_count = INNER_COUNT;
    OUTER_START = OUTER_COUNT;
    INNER_START = INNER_COUNT;
    use_derefs(v, count, mode);
    OUTER_START = outer;
    OUTER_COUNT = outer_count;
    INNER_START = inner;
    INNER_COUNT = inner_count;
}

unsafe fn push_step(step: u32) {
    if OUTER_COUNT == STEPS_MAX {
        stop(b"too many fields inside each other");
    }
    OUTER_STEPS[OUTER_COUNT] = step;
    OUTER_COUNT += 1;
}

// Type of v after count of its derefs
unsafe fn type_after(v: u32, count: u32) -> u32 {
    let mut t = known_all(normal(known_all(*TREE_TYPES.add(v as usize))));
    let mut n = count;
    while n > 0 {
        t = known_all(normal(known_all(deref(t))));
        n -= 1;
    }
    return t;
}

// Number of a field in the source, or STEP_END if the closure cannot take it alone
unsafe fn field_step(t: u32, v: u32) -> u32 {
    let x = type_(t);
    if x.is == Is::Tuple {
        return tuple_field_number(v);
    }
    let cannot_be_split = !is_named(x, Def::Struct) || repr_of(type_tree(t)).packed != 0;
    if cannot_be_split {
        return STEP_END;
    }
    if tree(v).kind == Node::TupleField {
        return tuple_field_number(v);
    }
    return field_number(t, tree(v).value);
}

// mode is what is done with the place v
unsafe fn use_place(v: u32, mode: u32) {
    let x = tree(v);
    match x.kind {
        Node::Paren => use_adjusted(x.first, mode),
        Node::FieldValue | Node::TupleField => {
            push_step(field_step(
                type_after(x.first, *DEREFS.add(x.first as usize) as u32),
                v,
            ));
            use_adjusted(x.first, mode);
            OUTER_COUNT -= 1;
        }
        Node::Index => {
            use_new(x.first, if mode == BY_COPY { BY_REFERENCE } else { mode });
            use_value(child(v, INDEX_NUMBER));
        }
        Node::Unary => {
            if x.value as u8 == b'*' {
                use_deref(
                    x.first,
                    type_after(x.first, *DEREFS.add(x.first as usize) as u32),
                    *DEREFS.add(x.first as usize) as u32,
                    mode,
                );
            } else {
                use_plain_value(v);
            }
        }
        Node::ValuePath => {
            let p = tree(x.first);
            if is_variable_path(p) {
                use_variable(p.other, mode);
            }
        }
        _ => use_plain_value(v),
    }
}

// A place that is not a part of the one around
unsafe fn use_new(v: u32, mode: u32) {
    if *BORROW.add(v as usize) != 0 {
        use_other(
            v,
            *DEREFS.add(v as usize) as u32,
            if type_(known(*BORROW.add(v as usize))).a != 0 {
                BY_MUT
            } else {
                BY_REFERENCE
            },
        );
    } else {
        use_other(v, *DEREFS.add(v as usize) as u32, mode);
    }
}

// mode is what is done with *v, after count derefs that give the type t
unsafe fn use_deref(v: u32, t: u32, count: u32, mode: u32) {
    let x = type_(t);
    let is_pointer = x.is == Is::Reference || x.is == Is::Pointer;
    let is_function_call = !is_pointer && !(is_box(x));
    if is_function_call {
        // A function gives the reference
        use_other(v, count, if mode == BY_COPY { BY_REFERENCE } else { mode });
        return;
    }
    let mut own = mode;
    let only_reads_reference = is_pointer && (x.a == 0 || mode == BY_COPY || x.is == Is::Pointer);
    if only_reads_reference {
        own = BY_REFERENCE;
    }
    push_step(if x.is == Is::Pointer {
        STEP_END
    } else {
        STEP_DEREF
    });
    if *BORROW.add(v as usize) != 0 {
        use_new(v, own);
    } else {
        use_derefs(v, count, own);
    }
    OUTER_COUNT -= 1;
}

unsafe fn use_derefs(v: u32, count: u32, mode: u32) {
    if count == 0 {
        use_place(v, mode);
        return;
    }
    use_deref_of(v, count - 1, mode);
}

unsafe fn use_deref_of(v: u32, count: u32, mode: u32) {
    let borrow = *BORROW.add(v as usize);
    *BORROW.add(v as usize) = 0;
    use_deref(v, type_after(v, count), count, mode);
    *BORROW.add(v as usize) = borrow;
}

unsafe fn use_adjusted(v: u32, mode: u32) {
    if *BORROW.add(v as usize) != 0 {
        use_new(v, mode);
    } else {
        use_derefs(v, *DEREFS.add(v as usize) as u32, mode);
    }
}

// The value v is given to a pattern
unsafe fn use_pattern(v: u32, pattern: u32) {
    let node = tree(pattern);
    let t = known(*TREE_TYPES.add(pattern as usize));
    let can_split = *DEREFS.add(pattern as usize) == 0
        && *BORROW.add(v as usize) == 0
        && *CHANGE.add(v as usize) == 0
        && is_place(v);
    let is_struct = is_named(type_(t), Def::Struct) && repr_of(type_tree(t)).packed == 0;
    if can_split && node.kind == Node::PatternAny {
        return;
    }
    if can_split && node.kind == Node::PatternParen {
        use_pattern(v, node.first);
        return;
    }
    let is_list =
        node.kind == Node::PatternTuple || is_struct && node.kind == Node::PatternTupleStruct;
    let is_used_whole = !can_split || !is_list && !(is_struct && node.kind == Node::PatternStruct);
    if is_used_whole {
        use_new(v, pattern_mode(pattern));
        return;
    }
    let first = if node.kind == Node::PatternTuple {
        node.first
    } else {
        tree(node.first).next
    };
    let count = patterns_count(first);
    let total = if node.kind == Node::PatternTuple {
        type_(t).count
    } else {
        children_count(child(type_tree(t), STRUCT_FIELDS))
    };
    let mut index: u32 = 0;
    let mut current = first;
    while current != 0 {
        let skips_fields = is_list && tree(current).kind == Node::PatternRest;
        if skips_fields {
            index = total - (count - index);
        } else if is_list || tree(current).kind == Node::PatternField {
            if INNER_COUNT == STEPS_MAX {
                stop(b"too many fields inside each other");
            }
            INNER_STEPS[INNER_COUNT] = if is_list {
                index
            } else {
                field_number(t, tree(current).value)
            };
            INNER_COUNT += 1;
            use_part(
                v,
                if is_list {
                    current
                } else {
                    tree(current).first
                },
            );
            INNER_COUNT -= 1;
            index += 1;
        }
        current = tree(current).next;
    }
}

unsafe fn use_part(v: u32, p: u32) {
    let x = tree(p);
    let has_parts = *DEREFS.add(p as usize) == 0
        && (x.kind == Node::PatternAny
            || x.kind == Node::PatternParen
            || x.kind == Node::PatternTuple
            || x.kind == Node::PatternTupleStruct
            || x.kind == Node::PatternStruct);
    if has_parts {
        use_pattern_in(v, p);
        return;
    }
    use_derefs(v, *DEREFS.add(v as usize) as u32, pattern_mode(p));
}

unsafe fn use_pattern_in(v: u32, p: u32) {
    let t = known(*TREE_TYPES.add(p as usize));
    let kind = tree(p).kind;
    let is_enum = type_(t).is == Is::Named && definition(type_(t).a).kind != Def::Struct;
    let is_used_whole = (kind == Node::PatternTupleStruct || kind == Node::PatternStruct)
        && (is_enum || repr_of(type_tree(t)).packed != 0);
    if is_used_whole {
        use_derefs(v, *DEREFS.add(v as usize) as u32, pattern_mode(p));
        return;
    }
    use_pattern(v, p);
}

unsafe fn children_count(t: u32) -> u32 {
    let mut n: u32 = 0;
    let mut c = tree(t).first;
    while c != 0 {
        n += 1;
        c = tree(c).next;
    }
    return n;
}

// If a value is a place in a variable
unsafe fn is_place(v: u32) -> bool {
    let x = tree(v);
    return match x.kind {
        Node::Paren | Node::FieldValue | Node::TupleField => is_place(x.first),
        Node::Unary => x.value as u8 == b'*' && is_place(x.first),
        Node::ValuePath => {
            tree(x.first).kind == Node::Path && tree(x.first).value == MEANS_VARIABLE
        }
        _ => false,
    };
}

unsafe fn use_value(v: u32) {
    let x = tree(v);
    let kind = x.kind;
    let has_no_value = is_item(kind) || is_type(kind) || kind == Node::Nothing;
    if has_no_value {
        return;
    }
    let is_used_by_reference = *BORROW.add(v as usize) != 0 || *DEREFS.add(v as usize) != 0;
    if is_used_by_reference {
        let can_be_read =
            *BORROW.add(v as usize) == 0 && is_copy(type_after(v, *DEREFS.add(v as usize) as u32));
        use_new(v, if can_be_read { BY_REFERENCE } else { BY_COPY });
        return;
    }
    use_plain_value(v);
}

// Without the changes of type
unsafe fn use_plain_value(v: u32) {
    let node = tree(v);
    match node.kind {
        Node::ValuePath | Node::FieldValue | Node::TupleField | Node::Index => {
            use_other(
                v,
                0,
                if is_copy(*TREE_TYPES.add(v as usize)) {
                    BY_REFERENCE
                } else {
                    BY_COPY
                },
            );
            return;
        }
        Node::Unary => {
            if node.value as u8 == b'*' {
                use_other(
                    v,
                    0,
                    if is_copy(*TREE_TYPES.add(v as usize)) {
                        BY_REFERENCE
                    } else {
                        BY_COPY
                    },
                );
                return;
            }
        }
        Node::Reference => {
            use_new(
                node.first,
                if node.flags & FLAG_MUT != 0 {
                    BY_MUT
                } else {
                    BY_REFERENCE
                },
            );
            return;
        }
        Node::Assign | Node::AssignOperator => {
            use_assigned(node.first);
            use_value(child(v, RIGHT_VALUE));
            return;
        }
        Node::Binary => {
            // a == b takes references
            if operator_trait(node.value) >= C_PARTIAL_EQ {
                use_new(node.first, BY_REFERENCE);
                use_new(child(v, RIGHT_VALUE), BY_REFERENCE);
                return;
            }
        }
        Node::Match => {
            use_match(v);
            return;
        }
        Node::LetCondition => {
            use_pattern(child(v, LET_CONDITION_VALUE), node.first);
            return;
        }
        Node::Let => {
            let value = child(v, LET_VALUE);
            if tree(value).kind != Node::Nothing {
                use_pattern(value, node.first);
            }
            use_value(child(v, LET_ELSE));
            return;
        }
        Node::Call => {
            use_call(v);
            return;
        }
        Node::FormatArguments => {
            let mut current = tree(node.first).next;
            while current != 0 {
                use_new(format_value(current), BY_REFERENCE);
                current = tree(current).next;
            }
            return;
        }
        Node::Closure => {
            use_closure(v);
            return;
        }
        _ => {}
    }
    let mut current = node.first;
    while current != 0 {
        if !is_pattern(tree(current).kind) {
            use_value(current);
        }
        current = tree(current).next;
    }
}

unsafe fn use_match(v: u32) {
    let x = tree(v);
    let mut arm = tree(x.first).next;
    if !is_place(x.first) {
        use_value(x.first);
    }
    while arm != 0 {
        if is_place(x.first) {
            use_pattern(x.first, tree(arm).first);
        }
        use_value(child(arm, ARM_CONDITION));
        use_value(child(arm, ARM_VALUE));
        arm = tree(arm).next;
    }
}

unsafe fn use_call(v: u32) {
    let x = tree(v);
    // The trait of the call is not known here: a closure can change its variables
    let t = known(*TREE_TYPES.add(x.first as usize));
    let is = type_(t).is;
    let is_plain_function = is == Is::FunctionItem || is == Is::FunctionPointer;
    if is_plain_function {
        use_value(x.first);
    } else {
        use_new(x.first, call_mode(t));
    }
    let mut a = tree(x.first).next;
    while a != 0 {
        use_value(a);
        a = tree(a).next;
    }
}

unsafe fn use_closure(v: u32) {
    if OPEN_CLOSURES_COUNT == 64 {
        stop(b"too many closures inside each other");
    }
    OPEN_CLOSURES[OPEN_CLOSURES_COUNT] = v;
    OPEN_CLOSURES_COUNT += 1;
    use_value(child(v, CLOSURE_BODY));
    OPEN_CLOSURES_COUNT -= 1;
}

// How f is used in f(x)
unsafe fn call_mode(t: u32) -> u32 {
    let mut k = known(t);
    if type_(k).is == Is::Reference {
        return if type_(k).a != 0 {
            BY_MUT
        } else {
            BY_REFERENCE
        };
    }
    if type_(k).is == Is::Closure {
        // Like what it does with its own variables
        let mut mode = BY_REFERENCE;
        let mut n = *CAPTURE_FIRST.add(type_(k).a as usize);
        while n != 0 {
            let c = &*CAPTURES.add(n as usize);
            if c.mode == BY_MUT {
                mode = BY_MUT;
            }
            n = c.next;
        }
        return mode;
    }
    let start = STACK_COUNT;
    push(new_variable(ANY));
    k = known_all(normal(known_all(k)));
    if is_true(use_of(FN_TRAIT, k, *STACK.add(start))) {
        STACK_COUNT = start;
        return BY_REFERENCE;
    }
    let is_mut = is_true(use_of(FN_MUT_TRAIT, k, *STACK.add(start)));
    STACK_COUNT = start;
    return if is_mut { BY_MUT } else { BY_COPY };
}

static mut COPY_TRAIT: u32 = 0;
static mut FN_TRAIT: u32 = 0;
static mut FN_MUT_TRAIT: u32 = 0;

unsafe fn find_captures(body: u32) {
    if !HAS_CLOSURE {
        return;
    }
    note_variables(body, 0);
    use_value(body);
}

// If the item that is read has a closure
static mut HAS_CLOSURE: bool = false;

// Left side of =
unsafe fn use_assigned(v: u32) {
    let x = tree(v);
    match x.kind {
        Node::Tuple | Node::Array | Node::Call | Node::StructValue | Node::StructField => {
            let mut c = if x.kind == Node::Call || x.kind == Node::StructValue {
                tree(x.first).next
            } else {
                x.first
            };
            while c != 0 {
                use_assigned(c);
                c = tree(c).next;
            }
        }
        Node::AnyPlace | Node::Range | Node::Nothing => {}
        _ => use_new(v, BY_MUT),
    }
}
