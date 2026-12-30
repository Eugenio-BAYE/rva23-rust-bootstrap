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

unsafe fn capture_step(step_number: u32) -> u32 {
    return *STEPS_TO.add(step_number as usize);
}

unsafe fn set_capture_step(step_number: u32, value: u32) {
    *STEPS_TO.add(step_number as usize) = value;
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
    let answer = is_true(use_of(COPY_TRAIT, known_type, 0));
    // The next question uses the variables of this one again. A long function asks this so
    // often that their types would need 1 GB
    let is_only_a_question = type_(known_type).has & HAS_VARIABLE == 0;
    if is_only_a_question {
        go_back(trail_before);
        VARIABLES_COUNT = variables_before;
    }
    return answer;
}

// Add a place that a closure uses. steps are the fields from the variable, like .a.b. If
// two places are one inside the other, only the larger one stays, with the stronger of the
// two modes
unsafe fn add_capture(closure: u32, variable: u32, mode: u32, steps: u32, count: u32) {
    let list = CAPTURE_FIRST.add(closure as usize);
    let mut own_mode = mode;
    let mut own_count = count;
    let mut last: u32 = 0;
    let mut place: u32 = 0;
    let mut number = *list;
    while number != 0 {
        let capture = capture_with_number(number);
        let after = capture.next;
        let mut same: u32 = 0;
        if capture.variable == variable {
            while same < capture.steps_count
                && same < own_count
                && capture_step(capture.steps + same) == capture_step(steps + same)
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
                capture_with_number(last).next = after;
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
        capture_with_number(place).next = 0;
        if last == 0 {
            *list = place;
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

unsafe fn edition_of(tree_id: u32) -> u32 {
    return tree_edition(tree_id);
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
        set_capture_step(STEPS_TO_COUNT, OUTER_STEPS[steps_left]);
        STEPS_TO_COUNT += 1;
    }
    steps_left = INNER_START;
    while steps_left < INNER_COUNT {
        set_capture_step(STEPS_TO_COUNT, INNER_STEPS[steps_left]);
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
            set_runs_only_once(closure, true);
        }
        if tree(closure).flags & FLAG_MOVE != 0 {
            own = BY_COPY;
        }
        if edition_of(closure) < 2021 {
            count = 0;
        }
        let mut step: u32 = 0;
        while step < count {
            let one = capture_step(steps + step);
            let stops_here = one == STEP_END || one == STEP_DEREF && own == BY_COPY;
            if stops_here {
                count = step;
            }
            step += 1;
        }
        count = without_shared_parts(variable, steps, count);
        add_capture(closure, variable, own, steps, count);
        // The copy that the closure inside takes only reads the variable
        let only_reads =
            own == BY_COPY && is_copy(place_type(type_of_variable(variable), steps, count));
        if only_reads {
            own = BY_REFERENCE;
        }
    }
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
            return if is_shared { i + 1 } else { count };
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
    return if is_only_one {
        child(variant, VARIANT_FIELDS)
    } else {
        0
    };
}

// If a closure can take the fields of this type alone
unsafe fn has_only_fields(type_id: u32) -> bool {
    return only_fields(type_id) != 0 && repr_of(type_tree(type_id)).packed == 0;
}

unsafe fn place_type(variable: u32, steps: u32, count: u32) -> u32 {
    let mut type_id = simplest_type(variable);
    let mut i: u32 = 0;
    while i < count {
        let one = capture_step(steps + i);
        if one == STEP_DEREF {
            type_id = type_part(type_id, INSIDE_TYPE);
        } else if type_(type_id).kind == TypeKind::Tuple {
            type_id = type_part(type_id, one);
        } else {
            let mut field = tree(only_fields(type_id)).first;
            let mut index = one;
            while index > 0 {
                field = tree(field).next;
                index -= 1;
            }
            type_id = type_of_field(field, type_id);
        }
        type_id = simplest_type(type_id);
        i += 1;
    }
    return type_id;
}

// The places in the source do not say it, because of the macros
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

unsafe fn name_mode(pattern: u32) -> u32 {
    let borrow = borrow_type_of(pattern);
    if borrow == 0 {
        let type_id = type_of_tree(pattern);
        return if is_copy(type_id) {
            BY_REFERENCE
        } else {
            BY_COPY
        };
    }
    let is_borrowed_mut = type_(resolve_variable(borrow)).subject != 0;
    return if is_borrowed_mut {
        BY_MUT
    } else {
        BY_REFERENCE
    };
}

// If a pattern takes a value, or a mutable reference: BY_REFERENCE, BY_MUT or BY_COPY
unsafe fn pattern_mode(pattern: u32) -> u32 {
    let mut mode = BY_REFERENCE;
    if tree(pattern).kind == Node::PatternName {
        mode = name_mode(pattern);
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        if is_pattern(tree(current).kind) {
            let one = pattern_mode(current);
            if one > mode {
                mode = one;
            }
        }
        current = tree(current).next;
    }
    return mode;
}

// The next place is another one: a value is between them
unsafe fn use_other(value_tree: u32, count: u32, mode: u32) {
    let outer = OUTER_START;
    let outer_count = OUTER_COUNT;
    let inner = INNER_START;
    let inner_count = INNER_COUNT;
    OUTER_START = OUTER_COUNT;
    INNER_START = INNER_COUNT;
    use_derefs(value_tree, count, mode);
    OUTER_START = outer;
    OUTER_COUNT = outer_count;
    INNER_START = inner;
    INNER_COUNT = inner_count;
}

unsafe fn push_step(step: u32) {
    if OUTER_COUNT == STEPS_MAX {
        stop_with_message(b"too many fields inside each other");
    }
    OUTER_STEPS[OUTER_COUNT] = step;
    OUTER_COUNT += 1;
}

// Type of the value after count of its derefs
unsafe fn type_after(value_tree: u32, count: u32) -> u32 {
    let mut type_id = simplest_type(type_of_tree(value_tree));
    let mut steps_left = count;
    while steps_left > 0 {
        type_id = simplest_type(type_after_deref(type_id));
        steps_left -= 1;
    }
    return type_id;
}

// Number of a field in the source, or STEP_END if the closure cannot take it alone
unsafe fn field_step(type_id: u32, value_tree: u32) -> u32 {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Tuple {
        return tuple_field_number(value_tree);
    }
    let cannot_be_split =
        !is_named(type_info, Def::Struct) || repr_of(type_tree(type_id)).packed != 0;
    if cannot_be_split {
        return STEP_END;
    }
    if tree(value_tree).kind == Node::TupleField {
        return tuple_field_number(value_tree);
    }
    return field_number(type_id, tree(value_tree).value);
}

// The value is not in a variable, like f(|| s.a) in *f(|| s.a): the steps after it are not for the
// variables that it uses
unsafe fn use_temporary(value_tree: u32) {
    let outer = OUTER_START;
    let inner = INNER_START;
    OUTER_START = OUTER_COUNT;
    INNER_START = INNER_COUNT;
    use_plain_value(value_tree);
    OUTER_START = outer;
    INNER_START = inner;
}

// mode is what is done with the place
unsafe fn use_place(value_tree: u32, mode: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::Paren => use_adjusted(node.first, mode),
        Node::FieldValue | Node::TupleField => {
            let derefs = derefs_count_of(node.first) as u32;
            let struct_type = type_after(node.first, derefs);
            push_step(field_step(struct_type, value_tree));
            use_adjusted(node.first, mode);
            OUTER_COUNT -= 1;
        }
        Node::Index => {
            use_new(
                node.first,
                if mode == BY_COPY { BY_REFERENCE } else { mode },
            );
            use_value(child(value_tree, INDEX_NUMBER));
        }
        Node::Unary => {
            if node.value as u8 == b'*' {
                use_deref(
                    node.first,
                    type_after(node.first, derefs_count_of(node.first) as u32),
                    derefs_count_of(node.first) as u32,
                    mode,
                );
            } else {
                use_temporary(value_tree);
            }
        }
        Node::ValuePath => {
            let path = tree(node.first);
            if is_variable_path(path) {
                use_variable(path.other, mode);
            }
        }
        _ => use_temporary(value_tree),
    }
}

// A place that is not a part of the one around
unsafe fn use_new(value_tree: u32, mode: u32) {
    if borrow_type_of(value_tree) != 0 {
        let borrow = borrow_type_of(value_tree);
        let is_borrowed_mut = type_(resolve_variable(borrow)).subject != 0;
        let borrow_mode = if is_borrowed_mut {
            BY_MUT
        } else {
            BY_REFERENCE
        };
        use_other(value_tree, derefs_count_of(value_tree) as u32, borrow_mode);
    } else {
        use_other(value_tree, derefs_count_of(value_tree) as u32, mode);
    }
}

// mode is what is done with *value, after count derefs that give type_id
unsafe fn use_deref(value_tree: u32, type_id: u32, count: u32, mode: u32) {
    let type_info = type_(type_id);
    let is_pointer = type_info.kind == TypeKind::Reference || type_info.kind == TypeKind::Pointer;
    let is_function_call = !is_pointer && !(is_box(type_info));
    if is_function_call {
        // A function gives the reference
        use_other(
            value_tree,
            count,
            if mode == BY_COPY { BY_REFERENCE } else { mode },
        );
        return;
    }
    let mut own = mode;
    let only_reads_reference = is_pointer
        && (type_info.subject == 0 || mode == BY_COPY || type_info.kind == TypeKind::Pointer);
    if only_reads_reference {
        own = BY_REFERENCE;
    }
    push_step(if type_info.kind == TypeKind::Pointer {
        STEP_END
    } else {
        STEP_DEREF
    });
    if borrow_type_of(value_tree) != 0 {
        use_new(value_tree, own);
    } else {
        use_derefs(value_tree, count, own);
    }
    OUTER_COUNT -= 1;
}

unsafe fn use_derefs(value_tree: u32, count: u32, mode: u32) {
    if count == 0 {
        use_place(value_tree, mode);
        return;
    }
    use_deref_of(value_tree, count - 1, mode);
}

unsafe fn use_deref_of(value_tree: u32, count: u32, mode: u32) {
    let borrow = borrow_type_of(value_tree);
    set_borrow_type_of(value_tree, 0);
    use_deref(value_tree, type_after(value_tree, count), count, mode);
    set_borrow_type_of(value_tree, borrow);
}

unsafe fn use_adjusted(value_tree: u32, mode: u32) {
    if borrow_type_of(value_tree) != 0 {
        use_new(value_tree, mode);
    } else {
        use_derefs(value_tree, derefs_count_of(value_tree) as u32, mode);
    }
}

// The field of the value with this number is given to a pattern
unsafe fn use_field(value_tree: u32, number: u32, pattern: u32) {
    if INNER_COUNT == STEPS_MAX {
        stop_with_message(b"too many fields inside each other");
    }
    INNER_STEPS[INNER_COUNT] = number;
    INNER_COUNT += 1;
    use_part(value_tree, pattern);
    INNER_COUNT -= 1;
}

// The value is given to a pattern
unsafe fn use_pattern(pattern_tree: u32, pattern: u32) {
    let node = tree(pattern);
    let type_id = known_type_of(pattern);
    let can_split = derefs_count_of(pattern) == 0
        && borrow_type_of(pattern_tree) == 0
        && changed_type_of(pattern_tree) == 0
        && is_place(pattern_tree);
    let is_struct = has_only_fields(type_id);
    let is_ignored = can_split && node.kind == Node::PatternAny;
    if is_ignored {
        return;
    }
    let is_only_parentheses = can_split && node.kind == Node::PatternParen;
    if is_only_parentheses {
        use_pattern(pattern_tree, node.first);
        return;
    }
    let is_list =
        node.kind == Node::PatternTuple || is_struct && node.kind == Node::PatternTupleStruct;
    let is_used_whole = !can_split || !is_list && !(is_struct && node.kind == Node::PatternStruct);
    if is_used_whole {
        use_new(pattern_tree, pattern_mode(pattern));
        return;
    }
    let first = if node.kind == Node::PatternTuple {
        node.first
    } else {
        tree(node.first).next
    };
    let count = patterns_count(first);
    let total = if node.kind == Node::PatternTuple {
        type_(type_id).count
    } else {
        children_count(only_fields(type_id))
    };
    let mut index: u32 = 0;
    let mut current = first;
    while current != 0 {
        let skips_fields = is_list && tree(current).kind == Node::PatternRest;
        let is_field = is_list || tree(current).kind == Node::PatternField;
        if skips_fields {
            index = total - (count - index);
        } else if is_field {
            if is_list {
                use_field(pattern_tree, index, current);
            } else {
                let field = field_place_number(only_fields(type_id), tree(current).value);
                use_field(pattern_tree, field, tree(current).first);
            }
            index += 1;
        }
        current = tree(current).next;
    }
}

unsafe fn use_part(pattern_tree: u32, part: u32) {
    let node = tree(part);
    let has_parts = derefs_count_of(part) == 0
        && (node.kind == Node::PatternAny
            || node.kind == Node::PatternParen
            || node.kind == Node::PatternTuple
            || node.kind == Node::PatternTupleStruct
            || node.kind == Node::PatternStruct);
    if has_parts {
        use_pattern_in(pattern_tree, part);
        return;
    }
    use_derefs(
        pattern_tree,
        derefs_count_of(pattern_tree) as u32,
        pattern_mode(part),
    );
}

unsafe fn use_pattern_in(pattern_tree: u32, pattern: u32) {
    let type_id = known_type_of(pattern);
    let kind = tree(pattern).kind;
    let is_used_whole = (kind == Node::PatternTupleStruct || kind == Node::PatternStruct)
        && !has_only_fields(type_id);
    if is_used_whole {
        use_derefs(
            pattern_tree,
            derefs_count_of(pattern_tree) as u32,
            pattern_mode(pattern),
        );
        return;
    }
    use_pattern(pattern_tree, pattern);
}

unsafe fn children_count(tree_id: u32) -> u32 {
    let mut index: u32 = 0;
    let mut current = tree(tree_id).first;
    while current != 0 {
        index += 1;
        current = tree(current).next;
    }
    return index;
}

// If a value is a place in a variable
unsafe fn is_place(value_tree: u32) -> bool {
    let node = tree(value_tree);
    return match node.kind {
        Node::Paren | Node::FieldValue | Node::TupleField => is_place(node.first),
        Node::Unary => node.value as u8 == b'*' && is_place(node.first),
        Node::ValuePath => {
            tree(node.first).kind == Node::Path && tree(node.first).value == MEANS_VARIABLE
        }
        _ => false,
    };
}

unsafe fn use_value(value_tree: u32) {
    let node = tree(value_tree);
    let kind = node.kind;
    let has_no_value = is_item(kind) || is_type(kind) || kind == Node::Nothing;
    if has_no_value {
        return;
    }
    let is_used_by_reference = borrow_type_of(value_tree) != 0 || derefs_count_of(value_tree) != 0;
    if is_used_by_reference {
        let can_be_read = borrow_type_of(value_tree) == 0
            && is_copy(type_after(value_tree, derefs_count_of(value_tree) as u32));
        use_new(value_tree, if can_be_read { BY_REFERENCE } else { BY_COPY });
        return;
    }
    use_plain_value(value_tree);
}

// To read a value that can be copied, a reference is enough
unsafe fn mode_of_use(value_tree: u32) -> u32 {
    let is_copied = is_copy(type_of_tree(value_tree));
    return if is_copied { BY_REFERENCE } else { BY_COPY };
}

// The value in a place. A closure that uses a reference r takes *r: it can then live longer
// than the variable r
unsafe fn use_value_of_place(value_tree: u32) {
    let type_info = type_(type_after(value_tree, 0));
    if type_info.kind != TypeKind::Reference {
        use_other(value_tree, 0, mode_of_use(value_tree));
        return;
    }
    let is_mut = type_info.subject != 0;
    let mode = if is_mut { BY_MUT } else { BY_REFERENCE };
    use_other(value_tree, 1, mode);
}

// Without the changes of type
unsafe fn use_plain_value(value_tree: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::ValuePath | Node::FieldValue | Node::TupleField | Node::Index => {
            use_value_of_place(value_tree);
            return;
        }
        Node::Unary => {
            if node.value as u8 == b'*' {
                use_value_of_place(value_tree);
                return;
            }
        }
        Node::Reference => {
            let is_mut = node.flags & FLAG_MUT != 0;
            use_new(node.first, if is_mut { BY_MUT } else { BY_REFERENCE });
            return;
        }
        Node::Assign | Node::AssignOperator => {
            use_assigned(node.first);
            use_value(child(value_tree, RIGHT_VALUE));
            return;
        }
        Node::Binary => {
            // a == b takes references
            if operator_trait(node.value) >= C_PARTIAL_EQ {
                use_new(node.first, BY_REFERENCE);
                use_new(child(value_tree, RIGHT_VALUE), BY_REFERENCE);
                return;
            }
        }
        Node::Match => {
            use_match(value_tree);
            return;
        }
        Node::LetCondition => {
            use_pattern(child(value_tree, LET_CONDITION_VALUE), node.first);
            return;
        }
        Node::Let => {
            let value = child(value_tree, LET_VALUE);
            if tree(value).kind != Node::Nothing {
                use_pattern(value, node.first);
            }
            use_value(child(value_tree, LET_ELSE));
            return;
        }
        Node::Call => {
            use_call(value_tree);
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
            use_closure(value_tree);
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

unsafe fn use_match(value_tree: u32) {
    let node = tree(value_tree);
    let mut arm = tree(node.first).next;
    if !is_place(node.first) {
        use_value(node.first);
    }
    while arm != 0 {
        if is_place(node.first) {
            use_pattern(node.first, tree(arm).first);
        }
        use_value(child(arm, ARM_CONDITION));
        use_value(child(arm, ARM_VALUE));
        arm = tree(arm).next;
    }
}

unsafe fn use_call(value_tree: u32) {
    let node = tree(value_tree);
    // The trait of the call is not known here: a closure can change its variables
    let type_id = known_type_of(node.first);
    let type_kind = type_(type_id).kind;
    let is_plain_function =
        type_kind == TypeKind::FunctionItem || type_kind == TypeKind::FunctionPointer;
    if is_plain_function {
        use_value(node.first);
    } else {
        let mode = call_mode(type_id, tree(node.first).next);
        set_gives_function_away(value_tree, mode == BY_COPY);
        use_new(node.first, mode);
    }
    let mut argument = tree(node.first).next;
    while argument != 0 {
        use_value(argument);
        argument = tree(argument).next;
    }
}

unsafe fn use_closure(value_tree: u32) {
    if OPEN_CLOSURES_COUNT == 64 {
        stop_with_message(b"too many closures inside each other");
    }
    OPEN_CLOSURES[OPEN_CLOSURES_COUNT] = value_tree;
    OPEN_CLOSURES_COUNT += 1;
    use_value(child(value_tree, CLOSURE_BODY));
    OPEN_CLOSURES_COUNT -= 1;
}

// A tuple with one unknown type for each argument of a call
unsafe fn unknown_arguments(first_argument: u32) -> u32 {
    let start = STACK_COUNT;
    let mut argument = first_argument;
    while argument != 0 {
        push_type(new_variable(ANY));
        argument = tree(argument).next;
    }
    return new_type(TypeKind::Tuple, 0, 0, start);
}

// How f is used in f(x)
unsafe fn call_mode(type_id: u32, first_argument: u32) -> u32 {
    let mut known_type = resolve_variable(type_id);
    if type_(known_type).kind == TypeKind::Reference {
        return if type_(known_type).subject != 0 {
            BY_MUT
        } else {
            BY_REFERENCE
        };
    }
    if type_(known_type).kind == TypeKind::Closure {
        if runs_only_once(type_(known_type).subject) {
            return BY_COPY;
        }
        // Like what it does with its own variables
        let mut mode = BY_REFERENCE;
        let mut capture_number = first_capture_of(type_(known_type).subject);
        while capture_number != 0 {
            let capture = capture_with_number(capture_number);
            if capture.mode == BY_MUT {
                mode = BY_MUT;
            }
            capture_number = capture.next;
        }
        return mode;
    }
    known_type = simplest_type(known_type);
    // The impls for Box ask for a tuple, so one unknown type for all the arguments is not enough
    let arguments = unknown_arguments(first_argument);
    let can_call_shared = is_true(use_of(FN_TRAIT, known_type, arguments));
    if can_call_shared {
        return BY_REFERENCE;
    }
    let is_mut = is_true(use_of(FN_MUT_TRAIT, known_type, arguments));
    return if is_mut { BY_MUT } else { BY_COPY };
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

// Left side of =
unsafe fn use_assigned(value_tree: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::Tuple | Node::Array | Node::Call | Node::StructValue | Node::StructField => {
            let has_parts_inside = node.kind == Node::Call || node.kind == Node::StructValue;
            let mut current = if has_parts_inside {
                tree(node.first).next
            } else {
                node.first
            };
            while current != 0 {
                use_assigned(current);
                current = tree(current).next;
            }
        }
        Node::AnyPlace | Node::Range | Node::Nothing => {}
        _ => use_new(value_tree, BY_MUT),
    }
}
