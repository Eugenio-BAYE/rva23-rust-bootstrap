// Copyright (C) 2026 Eugenio BAYE

// The type dyn Trait. Its parts are the traits, and the types that it gives to their names

// If two parts of Dyn are not in order. Only the auto traits are sorted
unsafe fn is_after(left: u32, right: u32) -> bool {
    let left_info = type_(left);
    let right_info = type_(right);
    let are_traits = left_info.kind == TypeKind::TraitUse && right_info.kind == TypeKind::TraitUse;
    return are_traits
        && left_info.subject > right_info.subject
        && is_auto_trait(left_info.subject)
        && is_auto_trait(right_info.subject);
}

// Only the auto traits, like Send, or only the other ones
unsafe fn push_dyn_bounds(bounds: u32, item: u32, are_auto: bool) {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        let is_wanted = path != 0 && is_auto_trait(tree(path).other) == are_auto;
        if is_wanted {
            push_type(trait_use(path, 0, item));
            push_equal(path, item);
        }
        bound = tree(bound).next;
    }
}

unsafe fn dyn_type(bounds: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    push_dyn_bounds(bounds, item, false);
    push_dyn_bounds(bounds, item, true);
    // Send + Sync and Sync + Send are the same type
    let mut i = start + 1;
    while i < STACK_COUNT {
        move_dyn_part_back(start, i);
        i += 1;
    }
    return new_type(TypeKind::Dyn, 0, 0, start);
}

// The parts from start to place are in order. Move the one at place to its own place
unsafe fn move_dyn_part_back(start: usize, place: usize) {
    let mut i = place;
    while i > start && is_after(*STACK.add(i - 1), *STACK.add(i)) {
        let moved_part = *STACK.add(i);
        *STACK.add(i) = *STACK.add(i - 1);
        *STACK.add(i - 1) = moved_part;
        i -= 1;
    }
}

// Name = type in the arguments of the path of a trait
unsafe fn push_equal(path: u32, item: u32) {
    let arguments = tree(tree(path).last).first;
    let meaning = tree(path).other;
    if tree(arguments).kind == Node::ParenArguments {
        let output = trait_name(meaning, K_OUTPUT);
        let result = result_from(child(arguments, PARENTHESES_RESULT), item);
        push_type(type_of(TypeKind::Equal, output, result));
        return;
    }
    let mut argument = tree(arguments).first;
    while argument != 0 {
        // Not Name: Bound
        let is_exact = tree(argument).kind == Node::Constraint
            && tree(child(argument, CONSTRAINT_VALUE)).kind != Node::Bounds;
        if is_exact {
            let given = argument_from(child(argument, CONSTRAINT_VALUE), item, 0);
            let name = trait_name(meaning, tree(argument).value);
            push_type(type_of(TypeKind::Equal, name, given));
        }
        argument = tree(argument).next;
    }
}
