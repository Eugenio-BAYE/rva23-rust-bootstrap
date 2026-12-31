// Copyright (C) 2026 Eugenio BAYE

// How each value in a closure uses the variables of the function around. The search goes from the value
// to the variable: for the value s.a.b, use_place notes the steps .b and .a, then finds s. The mode says
// what is done with the place: read it (BY_REFERENCE), change it (BY_MUT) or take it (BY_COPY)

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
    let is_pointer = is_address(type_info);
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
