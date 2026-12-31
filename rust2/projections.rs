// Copyright (C) 2026 Eugenio BAYE

// What is <T as Trait>::Name: the type that the impl of the trait gives to the name. This type is
// called a projection until its value is known

// Names that are searched now. One of them inside its own search stays as it is
static mut ACTIVE: [u32; 64] = [0; 64];
static mut ACTIVE_COUNT: usize = 0;
const MOST_ACTIVE: usize = 64;

// Answers of without_projections, for the types without variables. They are right while the facts
// are the ones of this turn
struct Answer {
    turn: u32,
    value: u32,
}

static mut ANSWERS: *mut Answer = 0 as *mut Answer;

// Replace the names of traits by their types, where they are known: Vec<<u8 as Trait>::Name>
// becomes Vec<u16>
unsafe fn without_projections(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return type_id;
    }
    let has_no_variable = type_(type_id).has & HAS_VARIABLE == 0;
    let known = &mut *ANSWERS.add(type_id as usize);
    let is_already_known = has_no_variable && known.turn == FACTS_TURN;
    if is_already_known {
        return known.value;
    }
    let mut answer = normal_parts(type_id);
    if type_(answer).kind == TypeKind::Projection {
        answer = search_projection(answer);
    }
    // Inside another search, the answer can depend on it
    let is_always_the_same = has_no_variable && ACTIVE_COUNT == 0 && DEPTH == 0;
    if is_always_the_same {
        known.turn = FACTS_TURN;
        known.value = answer;
    }
    return answer;
}

unsafe fn search_projection(projection: u32) -> u32 {
    let mut i: usize = 0;
    while i < ACTIVE_COUNT {
        if ACTIVE[i] == projection {
            return projection;
        }
        i += 1;
    }
    if ACTIVE_COUNT == MOST_ACTIVE {
        return projection;
    }
    ACTIVE[ACTIVE_COUNT] = projection;
    ACTIVE_COUNT += 1;
    let mut answer = projection;
    let found = projection_value(projection);
    let is_known = found != 0 && found != projection;
    if is_known {
        answer = without_projections(found);
    }
    ACTIVE_COUNT -= 1;
    return answer;
}

// Replace the names of traits only in the parts of a type
unsafe fn normal_parts(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return type_id;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(without_projections(type_part(type_id, i)));
        i += 1;
    }
    let type_info = type_(type_id);
    return new_type(type_info.kind, type_info.subject, type_info.detail, start);
}

/// Finds the type that a projection means, from the facts or from the impl.
///
/// With `impl Iterator for Bytes { type Item = u8; }`, `<Bytes as Iterator>::Item` is `u8`. The
/// result is 0 if it is not known.
unsafe fn projection_value(type_id: u32) -> u32 {
    let projection = resolve_all_variables(type_id);
    let given_type = value_in_facts(projection);
    if given_type != 0 {
        return given_type;
    }
    let trait_use_id = projection_use(projection);
    let before = TRAIL_COUNT;
    let answer = solve(trait_use_id);
    if answer == NO {
        go_back(before);
        return 0;
    }
    if FOUND_IMPL != 0 {
        return value_in_impl(projection, trait_use_id);
    }
    // A bound can give the arguments of the trait
    let known_projection = resolve_all_variables(projection);
    let known_use = resolve_all_variables(trait_use_id);
    let value = value_without_impl(known_projection, known_use);
    if value == 0 {
        return known_projection;
    }
    return value;
}

// where T: Trait<Name = u8>
unsafe fn value_in_facts(projection: u32) -> u32 {
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        let is_given = fact.right != 0 && fact.left == projection;
        if is_given {
            return fact.right;
        }
        i += 1;
    }
    return 0;
}

// solve found the impl of the trait
unsafe fn value_in_impl(projection: u32, trait_use_id: u32) -> u32 {
    let name = type_(projection).subject;
    let word = definition(name).name;
    let alias = impl_member(FOUND_IMPL, Node::TypeAlias, word);
    if alias != 0 {
        return value_of_alias(alias, projection, trait_use_id);
    }
    // A special impl can leave the name to the impl that it completes
    let other = impl_with_name(trait_use_id, word);
    if other != 0 {
        try_impl(other, trait_use_id);
        let other_alias = impl_member(impl_with_number(other).tree, Node::TypeAlias, word);
        return value_of_alias(other_alias, projection, trait_use_id);
    }
    // type Name = default type, in the trait
    let default_type = child(definition(name).tree, ALIAS_TYPE);
    if tree(default_type).kind == Node::Nothing {
        return 0;
    }
    return replace_parameters(type_from(default_type, definition(name).tree), projection);
}

// The type of an alias in the impl that was found. Its parameters are the ones of the impl, then
// its own ones: type Name<A> = Vec<A>
unsafe fn value_of_alias(alias: u32, projection: u32, trait_use_id: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(FOUND_ARGUMENTS);
    push_after(projection, type_(trait_use_id).count);
    let arguments = new_type(TypeKind::Tuple, 0, 0, start);
    return resolve_all_variables(replace_parameters(aliased_type(alias), arguments));
}

// Push the parts of a type from the number first
unsafe fn push_after(type_id: u32, first: u32) {
    let mut i = first;
    while i < type_(type_id).count {
        push_type(type_part(type_id, i));
        i += 1;
    }
}

// An impl that is true for a use, and that gives a type to the name
unsafe fn impl_with_name(trait_use_id: u32, name: u32) -> u32 {
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let impl_info = impl_with_number(number);
        let has_name_and_type = impl_member(impl_info.tree, Node::TypeAlias, name) != 0
            && may_match(impl_info.of, trait_use_id);
        if has_name_and_type {
            let before = TRAIL_COUNT;
            let answer = try_impl(number, trait_use_id);
            go_back(before);
            if answer == YES {
                return number;
            }
        }
        number = impl_info.next;
    }
    return 0;
}

// The trait of <T as Trait>::Name with its arguments
unsafe fn projection_use(type_id: u32) -> u32 {
    let start = STACK_COUNT;
    let meaning = definition(type_(type_id).subject).parent;
    let count = parameters_count(definition(meaning).tree);
    let mut i: u32 = 0;
    while i < count {
        push_type(type_part(type_id, i));
        i += 1;
    }
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// If the trait of each <T as Trait>::Name in a type can be true
unsafe fn can_have_meaning(type_id: u32) -> bool {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return true;
    }
    let is_without_trait =
        type_(type_id).kind == TypeKind::Projection && solve(projection_use(type_id)) == NO;
    if is_without_trait {
        return false;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if !can_have_meaning(type_part(type_id, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// The type of a projection, for dyn Trait, for a type with bounds, and for the traits that the
// compiler gives. 0 if it is not known
unsafe fn value_without_impl(projection: u32, trait_use_id: u32) -> u32 {
    let type_id = resolve_variable(type_part(projection, USE_SELF));
    let mut found: u32 = 0;
    if type_(type_id).kind == TypeKind::Dyn {
        found = value_of_dyn(type_id, type_(projection).subject);
        if found == 0 {
            found = value_above_dyn(type_id, projection);
        }
    } else if has_only_bounds(type_id) {
        found = value_by_bounds(type_id, projection);
    }
    if found != 0 {
        return found;
    }
    let used_trait = type_(trait_use_id).subject;
    if !is_core_trait(used_trait) {
        return 0;
    }
    return match definition(used_trait).name {
        K_FNONCE => result_of_call(type_id),
        K_POINTEE => metadata_type(type_id),
        K_DISCRIMINANTKIND => discriminant_type(type_id),
        _ => 0,
    };
}

// The type with all that is known now, and the names of traits like T::Item replaced
unsafe fn simplest_type(type_id: u32) -> u32 {
    return resolve_all_variables(without_projections(resolve_all_variables(type_id)));
}
