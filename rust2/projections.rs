// Copyright (C) 2026 Eugenio BAYE

// What is <T as Trait>::Name: the type that the impl of the trait gives to the name. This type is
// called a projection until its value is known

// Names that are searched now. One of them inside its own search stays as it is
static mut ACTIVE: [u32; 64] = [0; 64];
static mut ACTIVE_COUNT: usize = 0;

// Answers of normal, for the types without variables
struct Answer {
    turn: u32,
    value: u32,
}

static mut ANSWERS: *mut Answer = 0 as *mut Answer;

// Replace the names of traits by their types, where they are known
unsafe fn without_projections(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return type_id;
    }
    let can_keep = type_(type_id).has & HAS_VARIABLE == 0;
    let old = &mut *ANSWERS.add(type_id as usize);
    let is_still_right = can_keep && old.turn == FACTS_TURN;
    if is_still_right {
        return old.value;
    }
    let simpler = normal_parts(type_id);
    let answer = if type_(simpler).kind == TypeKind::Projection {
        search_projection(simpler)
    } else {
        simpler
    };
    let is_always_the_same = can_keep && ACTIVE_COUNT == 0 && DEPTH == 0;
    if is_always_the_same {
        old.turn = FACTS_TURN;
        old.value = answer;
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
    if ACTIVE_COUNT == 64 {
        return projection;
    }
    ACTIVE[ACTIVE_COUNT] = projection;
    ACTIVE_COUNT += 1;
    let found = projection_value(projection);
    let is_not_known = found == 0 || found == projection;
    let answer = if is_not_known {
        projection
    } else {
        without_projections(found)
    };
    ACTIVE_COUNT -= 1;
    return answer;
}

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
    return new_type(
        type_(type_id).kind,
        type_(type_id).subject,
        type_(type_id).detail,
        start,
    );
}

// The type that <T as Trait>::Name means, from the facts or from the impl for T
unsafe fn projection_value(type_id: u32) -> u32 {
    let projection = resolve_all_variables(type_id);
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        let is_given = fact.right != 0 && fact.left == projection;
        if is_given {
            return fact.right;
        }
        i += 1;
    }
    let name = type_(projection).subject;
    let trait_use_id = projection_use(projection);
    let before = TRAIL_COUNT;
    let answer = solve(trait_use_id);
    let found = FOUND_IMPL;
    let arguments = FOUND_ARGUMENTS;
    let has_impl = answer != NO && found != 0;
    if has_impl {
        let alias = impl_member(found, Node::TypeAlias, definition(name).name);
        let start = STACK_COUNT;
        if alias != 0 {
            push_parts(arguments);
            push_after(projection, type_(trait_use_id).count);
            let all = new_type(TypeKind::Tuple, 0, 0, start);
            return resolve_all_variables(replace_parameters(aliased_type(alias), all));
        }
        // A special impl can leave the name to the impl that it completes
        let other = impl_with_name(trait_use_id, definition(name).name);
        if other != 0 {
            let impl_info = impl_with_number(other);
            try_impl(other, trait_use_id);
            let written = impl_member(impl_info.tree, Node::TypeAlias, definition(name).name);
            push_parts(FOUND_ARGUMENTS);
            push_after(projection, type_(trait_use_id).count);
            let all = new_type(TypeKind::Tuple, 0, 0, start);
            return resolve_all_variables(replace_parameters(aliased_type(written), all));
        }
        // type Name = default type, in the trait
        let written = child(definition(name).tree, ALIAS_TYPE);
        if tree(written).kind != Node::Nothing {
            let default_type = type_from(written, definition(name).tree);
            return replace_parameters(default_type, projection);
        }
        return 0;
    }
    if answer == NO {
        go_back(before);
        return 0;
    }
    // A bound can give the arguments of the trait
    let now = resolve_all_variables(projection);
    let special = value_without_impl(now, resolve_all_variables(trait_use_id));
    return if special == 0 { now } else { special };
}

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

// Names of the traits that the compiler gives, and of dyn Trait
unsafe fn value_without_impl(number: u32, trait_use_id: u32) -> u32 {
    let type_id = resolve_variable(type_part(number, USE_SELF));
    let type_info = type_(type_id);
    let name = type_(number).subject;
    if type_info.kind == TypeKind::Dyn {
        let found = value_of_dyn(type_id, name);
        if found != 0 {
            return found;
        }
        let found_above = value_above_dyn(type_id, number);
        if found_above != 0 {
            return found_above;
        }
    }
    let is_only_known_by_bounds =
        type_info.kind == TypeKind::Projection || type_info.kind == TypeKind::Opaque;
    if is_only_known_by_bounds {
        let found = value_by_bounds(type_id, number);
        if found != 0 {
            return found;
        }
    }
    let is_other_trait = !is_core_trait(type_(trait_use_id).subject);
    if is_other_trait {
        return 0;
    }
    let trait_word = definition(type_(trait_use_id).subject).name;
    if trait_word == K_FNONCE {
        let signature = function_signature(type_id);
        return if signature == 0 {
            0
        } else {
            type_part(signature, SIGNATURE_RESULT)
        };
    }
    if trait_word == K_POINTEE {
        return metadata_type(type_id);
    }
    if trait_word == K_DISCRIMINANTKIND {
        return discriminant_type(type_id);
    }
    return 0;
}

// The type with all that is known now, and the names of traits like T::Item replaced
unsafe fn simplest_type(type_id: u32) -> u32 {
    return resolve_all_variables(without_projections(resolve_all_variables(type_id)));
}
