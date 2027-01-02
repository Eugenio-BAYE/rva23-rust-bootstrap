// Copyright (C) 2026 Eugenio BAYE

// How each value in a closure uses the variables of the function around. The search goes from the
// value to the variable: for the value s.a.b, use_place notes the steps .b and .a, then finds s. The
// mode says what is done with the place: read it (BY_REFERENCE), change it (BY_MUT) or take it
// (BY_COPY)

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

unsafe fn name_mode(pattern: u32) -> u32 {
    if borrow_type_of(pattern) != 0 {
        return borrow_mode(pattern);
    }
    return mode_of_use(pattern);
}

// The mode of a value or of a name that takes a reference
unsafe fn borrow_mode(tree_id: u32) -> u32 {
    let reference = resolve_variable(borrow_type_of(tree_id));
    let is_mut = type_(reference).subject != 0;
    if is_mut {
        return BY_MUT;
    }
    return BY_REFERENCE;
}

// To follow a pointer or a function, a value is not taken
fn mode_to_read(mode: u32) -> u32 {
    if mode == BY_COPY {
        return BY_REFERENCE;
    }
    return mode;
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
            let inside_mode = pattern_mode(current);
            if inside_mode > mode {
                mode = inside_mode;
            }
        }
        current = tree(current).next;
    }
    return mode;
}

// The next place is another one: a value is between them
unsafe fn use_other(value_tree: u32, derefs: u32, mode: u32) {
    let outer_start = OUTER_START;
    let outer_count = OUTER_COUNT;
    let inner_start = INNER_START;
    let inner_count = INNER_COUNT;
    OUTER_START = OUTER_COUNT;
    INNER_START = INNER_COUNT;
    use_derefs(value_tree, derefs, mode);
    OUTER_START = outer_start;
    OUTER_COUNT = outer_count;
    INNER_START = inner_start;
    INNER_COUNT = inner_count;
}

unsafe fn push_step(step: u32) {
    if OUTER_COUNT == STEPS_MAX {
        stop_with_message(b"too many fields inside each other");
    }
    OUTER_STEPS[OUTER_COUNT] = step;
    OUTER_COUNT += 1;
}

// Type of the value after some *
unsafe fn type_after(value_tree: u32, derefs: u32) -> u32 {
    let mut type_id = simplest_type(type_of_tree(value_tree));
    let mut derefs_left = derefs;
    while derefs_left > 0 {
        type_id = simplest_type(type_after_deref(type_id));
        derefs_left -= 1;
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
    let outer_start = OUTER_START;
    let inner_start = INNER_START;
    OUTER_START = OUTER_COUNT;
    INNER_START = INNER_COUNT;
    use_plain_value(value_tree);
    OUTER_START = outer_start;
    INNER_START = inner_start;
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
            use_new(node.first, mode_to_read(mode));
            use_value(child(value_tree, INDEX_NUMBER));
        }
        Node::Unary => {
            if node.value as u8 == b'*' {
                let derefs = derefs_count_of(node.first) as u32;
                let pointer_type = type_after(node.first, derefs);
                use_deref(node.first, pointer_type, derefs, mode);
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
    let mut own_mode = mode;
    if borrow_type_of(value_tree) != 0 {
        own_mode = borrow_mode(value_tree);
    }
    use_other(value_tree, derefs_count_of(value_tree) as u32, own_mode);
}

// mode is what is done with *value. The value is a pointer of this type after some other *
unsafe fn use_deref(value_tree: u32, pointer_type: u32, derefs: u32, mode: u32) {
    let type_info = type_(pointer_type);
    let is_address = is_address(type_info);
    let calls_function = !is_address && !is_box(type_info);
    if calls_function {
        // The function deref gives the reference
        use_other(value_tree, derefs, mode_to_read(mode));
        return;
    }
    let is_raw = type_info.kind == TypeKind::Pointer;
    let is_shared = type_info.subject == 0;
    let only_reads_pointer = is_address && (is_shared || is_raw || mode == BY_COPY);
    let own_mode = if only_reads_pointer {
        BY_REFERENCE
    } else {
        mode
    };
    if is_raw {
        push_step(STEP_END);
    } else {
        push_step(STEP_DEREF);
    }
    if borrow_type_of(value_tree) != 0 {
        use_new(value_tree, own_mode);
    } else {
        use_derefs(value_tree, derefs, own_mode);
    }
    OUTER_COUNT -= 1;
}

// The place after some * that the source does not write
unsafe fn use_derefs(value_tree: u32, derefs: u32, mode: u32) {
    if derefs == 0 {
        use_place(value_tree, mode);
        return;
    }
    let derefs_before = derefs - 1;
    // The reference is only taken after the last *
    let borrow = borrow_type_of(value_tree);
    set_borrow_type_of(value_tree, 0);
    use_deref(
        value_tree,
        type_after(value_tree, derefs_before),
        derefs_before,
        mode,
    );
    set_borrow_type_of(value_tree, borrow);
}

// The value with the * and the & that the source does not write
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
unsafe fn use_pattern(value_tree: u32, pattern: u32) {
    let node = tree(pattern);
    let type_id = known_type_of(pattern);
    let can_split = derefs_count_of(pattern) == 0
        && borrow_type_of(value_tree) == 0
        && changed_type_of(value_tree) == 0
        && is_place(value_tree);
    let has_only_fields = has_only_fields(type_id);
    let is_tuple = node.kind == Node::PatternTuple;
    let is_tuple_struct = node.kind == Node::PatternTupleStruct && has_only_fields;
    let is_struct = node.kind == Node::PatternStruct && has_only_fields;
    if can_split {
        if node.kind == Node::PatternAny {
            return;
        }
        if node.kind == Node::PatternParen {
            use_pattern(value_tree, node.first);
            return;
        }
        if is_struct {
            use_named_fields(value_tree, tree(node.first).next, only_fields(type_id));
            return;
        }
        if is_tuple {
            use_fields_in_order(value_tree, node.first, type_(type_id).count);
            return;
        }
        if is_tuple_struct {
            let fields_count = children_count(only_fields(type_id));
            use_fields_in_order(value_tree, tree(node.first).next, fields_count);
            return;
        }
    }
    use_new(value_tree, pattern_mode(pattern));
}

// { name: pattern, .. }
unsafe fn use_named_fields(value_tree: u32, first: u32, fields: u32) {
    let mut current = first;
    while current != 0 {
        if tree(current).kind == Node::PatternField {
            let number = field_place_number(fields, tree(current).value);
            use_field(value_tree, number, tree(current).first);
        }
        current = tree(current).next;
    }
}

// (a, .., b)
unsafe fn use_fields_in_order(value_tree: u32, first: u32, total: u32) {
    let count = patterns_count(first);
    let mut index: u32 = 0;
    let mut current = first;
    while current != 0 {
        if tree(current).kind == Node::PatternRest {
            index = total - (count - index);
        } else {
            use_field(value_tree, index, current);
            index += 1;
        }
        current = tree(current).next;
    }
}

// A part of a value is given to a pattern
unsafe fn use_part(value_tree: u32, pattern: u32) {
    let kind = tree(pattern).kind;
    let is_struct = kind == Node::PatternTupleStruct || kind == Node::PatternStruct;
    let has_parts = kind == Node::PatternAny
        || kind == Node::PatternParen
        || kind == Node::PatternTuple
        || is_struct && has_only_fields(known_type_of(pattern));
    let can_split = derefs_count_of(pattern) == 0 && has_parts;
    if can_split {
        use_pattern(value_tree, pattern);
        return;
    }
    use_derefs(
        value_tree,
        derefs_count_of(value_tree) as u32,
        pattern_mode(pattern),
    );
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
    let kind = tree(value_tree).kind;
    let has_no_value = is_item(kind) || is_type(kind) || kind == Node::Nothing;
    if has_no_value {
        return;
    }
    let derefs = derefs_count_of(value_tree) as u32;
    let is_borrowed = borrow_type_of(value_tree) != 0;
    let is_unchanged = !is_borrowed && derefs == 0;
    if is_unchanged {
        use_plain_value(value_tree);
        return;
    }
    let can_be_read = !is_borrowed && is_copy(type_after(value_tree, derefs));
    use_new(value_tree, if can_be_read { BY_REFERENCE } else { BY_COPY });
}

// To read a value that can be copied, a reference is enough
unsafe fn mode_of_use(value_tree: u32) -> u32 {
    let is_copied = is_copy(type_of_tree(value_tree));
    if is_copied {
        return BY_REFERENCE;
    }
    return BY_COPY;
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
            if is_written(value) {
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
                use_new(value_without_name(current), BY_REFERENCE);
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
    let matched = tree(value_tree).first;
    let is_place = is_place(matched);
    if !is_place {
        use_value(matched);
    }
    let mut arm = tree(matched).next;
    while arm != 0 {
        if is_place {
            use_pattern(matched, tree(arm).first);
        }
        use_value(child(arm, ARM_CONDITION));
        use_value(child(arm, ARM_VALUE));
        arm = tree(arm).next;
    }
}

unsafe fn use_call(value_tree: u32) {
    let callee = tree(value_tree).first;
    let first_argument = tree(callee).next;
    let type_id = known_type_of(callee);
    let type_kind = type_(type_id).kind;
    let is_plain_function =
        type_kind == TypeKind::FunctionItem || type_kind == TypeKind::FunctionPointer;
    if is_plain_function {
        use_value(callee);
    } else {
        // A closure can change its variables, or give them away
        let mode = call_mode(type_id, first_argument);
        set_gives_function_away(value_tree, mode == BY_COPY);
        use_new(callee, mode);
    }
    let mut argument = first_argument;
    while argument != 0 {
        use_value(argument);
        argument = tree(argument).next;
    }
}

unsafe fn use_closure(value_tree: u32) {
    if OPEN_CLOSURES_COUNT == OPEN_CLOSURES_MAX {
        stop_with_message(b"too many closures inside each other");
    }
    OPEN_CLOSURES[OPEN_CLOSURES_COUNT] = value_tree;
    OPEN_CLOSURES_COUNT += 1;
    use_value(child(value_tree, CLOSURE_BODY));
    OPEN_CLOSURES_COUNT -= 1;
}

// How f is used in f(x)
unsafe fn call_mode(type_id: u32, first_argument: u32) -> u32 {
    let known_type = resolve_variable(type_id);
    let type_info = type_(known_type);
    if type_info.kind == TypeKind::Reference {
        let is_mut = type_info.subject != 0;
        if is_mut {
            return BY_MUT;
        }
        return BY_REFERENCE;
    }
    if type_info.kind == TypeKind::Closure {
        return closure_mode(type_info.subject);
    }
    let function_type = simplest_type(known_type);
    // The impls for Box ask for a tuple, so one unknown type for all the arguments is not enough
    let arguments = unknown_arguments(first_argument);
    if is_true(trait_use_of(FN_TRAIT, function_type, arguments)) {
        return BY_REFERENCE;
    }
    if is_true(trait_use_of(FN_MUT_TRAIT, function_type, arguments)) {
        return BY_MUT;
    }
    return BY_COPY;
}

// A closure is used like it uses its own variables
unsafe fn closure_mode(closure: u32) -> u32 {
    if runs_only_once(closure) {
        return BY_COPY;
    }
    let mut number = first_capture_of(closure);
    while number != 0 {
        let capture = capture_with_number(number);
        if capture.mode == BY_MUT {
            return BY_MUT;
        }
        number = capture.next;
    }
    return BY_REFERENCE;
}

// Left side of =
unsafe fn use_assigned(value_tree: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::Tuple | Node::Array | Node::Call | Node::StructValue | Node::StructField => {
            // The first tree of a call or of a struct is its name
            let has_name = node.kind == Node::Call || node.kind == Node::StructValue;
            let mut current = node.first;
            if has_name {
                current = tree(node.first).next;
            }
            while current != 0 {
                use_assigned(current);
                current = tree(current).next;
            }
        }
        Node::AnyPlace | Node::Range | Node::Nothing => {}
        _ => use_new(value_tree, BY_MUT),
    }
}
