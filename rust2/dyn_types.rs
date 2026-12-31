// Copyright (C) 2026 Eugenio BAYE

// The type dyn Trait. Its parts are the traits, and the types that it gives to their names

// Order of the parts of Dyn
unsafe fn is_after(left: u32, second: u32) -> bool {
    let type_info = type_(left);
    let other_info = type_(second);
    let is_in_order = type_info.kind != TypeKind::TraitUse
        || other_info.kind != TypeKind::TraitUse
        || type_info.subject <= other_info.subject;
    if is_in_order {
        return false;
    }
    return tree(definition(type_info.subject).tree).flags
        & tree(definition(other_info.subject).tree).flags
        & FLAG_AUTO
        != 0;
}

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
    // The traits like Send are at the end, sorted
    push_dyn_bounds(bounds, item, false);
    push_dyn_bounds(bounds, item, true);
    // Send + Sync and Sync + Send are the same type
    let mut i = start + 1;
    while i < STACK_COUNT {
        let mut place = i;
        while place > start && is_after(*STACK.add(place - 1), *STACK.add(place)) {
            let other = *STACK.add(place);
            *STACK.add(place) = *STACK.add(place - 1);
            *STACK.add(place - 1) = other;
            place -= 1;
        }
        i += 1;
    }
    return new_type(TypeKind::Dyn, 0, 0, start);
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
