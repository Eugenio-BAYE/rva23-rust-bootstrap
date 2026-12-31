// Copyright (C) 2026 Eugenio BAYE

// The list of the impls of each trait, and their conditions

struct Impl {
    tree: u32,
    owner: u32,
    // TraitUse
    of: u32,
    conditions: List,
    // Places of its parameters that must have a size, in SIZED_PLACES
    sized: u32,
    sized_count: u32,
    // Next impl of the same trait
    next: u32,
}

static mut TRAIT_IMPLS: *mut Impl = 0 as *mut Impl;
static mut TRAIT_IMPLS_COUNT: u32 = 0;
// First impl of each trait, by definition
static mut IMPL_FIRST: *mut u32 = 0 as *mut u32;
static mut IMPL_TREES_DONE: u32 = 0;
static mut SIZED_PLACES: *mut u32 = 0 as *mut u32;
static mut SIZED_PLACES_COUNT: u32 = 0;

unsafe fn first_impl_of(trait_id: u32) -> u32 {
    return *IMPL_FIRST.add(trait_id as usize);
}

unsafe fn set_first_impl_of(trait_id: u32, value: u32) {
    *IMPL_FIRST.add(trait_id as usize) = value;
}

unsafe fn impl_with_number<'a>(number: u32) -> &'a mut Impl {
    return &mut *TRAIT_IMPLS.add(number as usize);
}

// With impl X<{ length }>, a length that is not known here would be equal to all the others
unsafe fn check_lengths(type_id: u32) {
    let is_not_known = type_(type_id).kind == TypeKind::Computation && type_(type_id).count == 0;
    if is_not_known {
        let length = tree(type_(type_id).subject);
        let place = token(length.token as usize);
        fail_at(
            place.file,
            place.start as usize,
            b"rust2 cannot compute a length here",
        );
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        check_lengths(type_part(type_id, i));
        i += 1;
    }
}

// Put the new impls in the lists: by trait, or by the names of their members
unsafe fn collect_impls() {
    while IMPL_TREES_DONE < IMPL_TREES_COUNT {
        let tree_id = *IMPL_TREES.add(IMPL_TREES_DONE as usize);
        IMPL_TREES_DONE += 1;
        let trait_use_id = impl_trait(tree_id);
        if trait_use_id == 0 {
            check_lengths(impl_type(tree_id));
            add_members(tree_id, tree_id);
        }
        // impl !Trait for T
        let gives_trait = trait_use_id != 0 && tree(tree_id).flags & FLAG_NOT == 0;
        if gives_trait {
            let meaning = type_(trait_use_id).subject;
            TRAIT_IMPLS_COUNT += 1;
            *impl_with_number(TRAIT_IMPLS_COUNT) = Impl {
                tree: tree_id,
                owner: crate_with_tree(tree_id),
                of: trait_use_id,
                conditions: List {
                    first: 0,
                    count: 0,
                    is_ready: false,
                },
                sized: 0,
                sized_count: 0,
                next: first_impl_of(meaning),
            };
            set_first_impl_of(meaning, TRAIT_IMPLS_COUNT);
        }
    }
}

// Parameters of an impl that can lack a size
unsafe fn add_unsized(tree_id: u32) {
    let first = CONDITIONS_COUNT;
    IS_ENTERING = true;
    add_conditions(tree_id);
    IS_ENTERING = false;
    CONDITIONS_COUNT = first;
}

unsafe fn find_sized(own_impl: &mut Impl) {
    let start = UNSIZED_START;
    let count = UNSIZED_COUNT;
    let facts = FACTS_START;
    // The current item can use the same parameters
    FACTS_START = FACTS_COUNT;
    UNSIZED_START = count;
    add_unsized(own_impl.tree);
    own_impl.sized = SIZED_PLACES_COUNT;
    let mut parameter = tree(item_generics(own_impl.tree)).first;
    while parameter != 0 {
        let is_sized_parameter =
            tree(parameter).kind == Node::TypeParameter && is_sized(parameter_as_type(parameter));
        if is_sized_parameter {
            *SIZED_PLACES.add(SIZED_PLACES_COUNT as usize) = tree(parameter).other;
            SIZED_PLACES_COUNT += 1;
        }
        parameter = tree(parameter).next;
    }
    own_impl.sized_count = SIZED_PLACES_COUNT - own_impl.sized;
    FACTS_START = facts;
    UNSIZED_START = start;
    UNSIZED_COUNT = count;
}

unsafe fn load_conditions(own_impl: &mut Impl) {
    if own_impl.conditions.is_ready {
        return;
    }
    own_impl.conditions.is_ready = true;
    own_impl.conditions.first = CONDITIONS_COUNT;
    add_conditions(own_impl.tree);
    own_impl.conditions.count = CONDITIONS_COUNT - own_impl.conditions.first;
    find_sized(own_impl);
}

// If a pattern with parameters can be a type, only from what is outside. It is fast
unsafe fn may_match(pattern: u32, type_id: u32) -> bool {
    let known_type = resolve_variable(type_id);
    let pattern_info = type_(pattern);
    let type_info = type_(known_type);
    let can_be_anything = pattern_info.kind == TypeKind::Parameter
        || pattern_info.kind == TypeKind::Projection
        || pattern_info.kind == TypeKind::Unknown
        || pattern_info.kind == TypeKind::Computation;
    if can_be_anything {
        return true;
    }
    if type_info.kind == TypeKind::Variable {
        return type_info.detail == ANY || can_set(known_type, pattern);
    }
    let can_be_other = type_info.kind == TypeKind::Projection
        || type_info.kind == TypeKind::Unknown
        || type_info.kind == TypeKind::Computation;
    if can_be_other {
        return true;
    }
    let is_different = pattern_info.kind != type_info.kind
        || pattern_info.subject != type_info.subject
        || pattern_info.detail != type_info.detail
        || pattern_info.count != type_info.count;
    if is_different {
        return false;
    }
    let mut i: u32 = 0;
    while i < pattern_info.count {
        if !may_match(type_part(pattern, i), type_part(known_type, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// Item of an impl or a trait, 0 if it is not there
unsafe fn impl_member(tree_id: u32, kind: Node, name: u32) -> u32 {
    let mut member = tree(tree_id).first;
    while member != 0 {
        let is_found = tree(member).kind == kind && tree(member).value == name;
        if is_found {
            return member;
        }
        if tree(member).kind == Node::Items {
            let found = impl_member(member, kind, name);
            if found != 0 {
                return found;
            }
        }
        member = tree(member).next;
    }
    return 0;
}
