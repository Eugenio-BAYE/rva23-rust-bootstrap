// Copyright (C) 2026 Eugenio BAYE

// What the bounds of a type say. The type of `impl Iterator<Item: Copy>` has the trait Iterator, and
// its Item has the trait Copy

// Add the bounds that are written with T::Name or with impl Trait
unsafe fn add_written_bounds(type_id: u32) {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Projection {
        let item = definition(type_info.subject).tree;
        add_bounds(
            own_projection(type_info.subject),
            child(item, ALIAS_BOUNDS),
            item,
        );
        return;
    }
    let item = opaque_item(type_info.subject);
    let start = STACK_COUNT;
    push_own_parameters(item);
    add_bounds(
        new_type(TypeKind::Opaque, type_info.subject, 0, start),
        tree(type_info.subject).first,
        item,
    );
}

// The other type whose bounds can say something about t, or 0. The bounds of the type
// impl Iterator<Item: Copy> are also about its Item
unsafe fn type_with_bounds(type_id: u32) -> u32 {
    if type_(type_id).kind != TypeKind::Projection {
        return 0;
    }
    let owner = resolve_variable(type_part(type_id, USE_SELF));
    let has_bounds =
        type_(owner).kind == TypeKind::Projection || type_(owner).kind == TypeKind::Opaque;
    return if has_bounds { owner } else { 0 };
}

// The traits that a type has from its own bounds: T::Name, impl Trait, dyn Trait
unsafe fn solve_with_bounds(trait_use_id: u32, type_id: u32) -> u32 {
    if type_(type_id).kind == TypeKind::Dyn {
        return solve_dyn(trait_use_id, type_id);
    }
    let has_bounds =
        type_(type_id).kind == TypeKind::Projection || type_(type_id).kind == TypeKind::Opaque;
    if !has_bounds {
        return NO;
    }
    let before = TRAIL_COUNT;
    let mut owner = type_id;
    while owner != 0 {
        let first = CONDITIONS_COUNT;
        add_written_bounds(owner);
        let mut i = first;
        while i < CONDITIONS_COUNT {
            let condition = condition_with_number(i);
            i += 1;
            if condition.right != 0 {
                continue;
            }
            let own = replace_parameters(condition.left, owner);
            let bounded_type = type_part(own, USE_SELF);
            let is_about_type = if owner == type_id {
                type_(bounded_type).kind == type_(type_id).kind
            } else {
                normal_parts(bounded_type) == type_id
            };
            let is_bound_true = is_about_type && leads_to(own, trait_use_id, 0);
            if is_bound_true {
                return YES;
            }
            go_back(before);
        }
        owner = type_with_bounds(owner);
    }
    return NO;
}

unsafe fn solve_dyn(trait_use_id: u32, type_id: u32) -> u32 {
    let before = TRAIL_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        let inside = type_part(type_id, i);
        let is_bound = type_(inside).kind == TypeKind::TraitUse;
        let is_bound_true = is_bound && leads_to(use_of_dyn(type_id, inside), trait_use_id, 0);
        if is_bound_true {
            return YES;
        }
        go_back(before);
        i += 1;
    }
    return NO;
}

// Type of a name from the equalities of a trait and of the ones that it needs, or 0
unsafe fn value_from_traits_above(own: u32, wanted: u32, depth: u32) -> u32 {
    if depth > 20 {
        return 0;
    }
    let list = trait_conditions(type_(own).subject);
    let first = list.first;
    let count = list.count;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        i += 1;
        let used = replace_parameters(condition.left, own);
        let is_equality = condition.right != 0;
        if is_equality {
            let is_same_projection = normal_parts(used) == wanted;
            if is_same_projection {
                return replace_parameters(condition.right, own);
            }
            continue;
        }
        let is_about_parameter =
            type_(type_part(condition.left, USE_SELF)).kind == TypeKind::Parameter;
        if is_about_parameter {
            let found = value_from_traits_above(used, wanted, depth + 1);
            if found != 0 {
                return found;
            }
        }
    }
    return 0;
}

// If the use of a trait is another one, or needs it
unsafe fn leads_to(own: u32, wanted: u32, depth: u32) -> bool {
    let is_found = type_(own).subject == type_(wanted).subject && is_same_use(own, wanted);
    if is_found {
        return true;
    }
    if depth > 20 {
        return false;
    }
    let list = trait_conditions(type_(own).subject);
    let first = list.first;
    let count = list.count;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        let is_above = condition.right == 0
            && type_(type_part(condition.left, USE_SELF)).kind == TypeKind::Parameter
            && leads_to(replace_parameters(condition.left, own), wanted, depth + 1);
        if is_above {
            return true;
        }
        i += 1;
    }
    return false;
}

// B in dyn Trait<Name = B>, 0 if the name is not there
unsafe fn value_of_dyn(type_id: u32, name: u32) -> u32 {
    let type_info = type_(type_id);
    let mut i: u32 = 0;
    while i < type_info.count {
        let inside = type_part(type_id, i);
        let is_named_value = type_(inside).kind == TypeKind::Equal && type_(inside).subject == name;
        if is_named_value {
            return type_part(inside, EQUAL_TYPE);
        }
        i += 1;
    }
    return 0;
}

// The same with "trait Trait: Above<Name = B>", 0 if the traits above do not give the name
unsafe fn value_above_dyn(type_id: u32, number: u32) -> u32 {
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        let inside = type_part(type_id, i);
        i += 1;
        if type_(inside).kind != TypeKind::TraitUse {
            continue;
        }
        let found = value_from_traits_above(use_of_dyn(type_id, inside), number, 0);
        if found != 0 {
            return found;
        }
    }
    return 0;
}

// dyn Trait<A>: Trait<A>
unsafe fn use_of_dyn(type_id: u32, inside: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(type_id);
    push_parts(inside);
    return new_type(TypeKind::TraitUse, type_(inside).subject, 0, start);
}

// The value of a name from the bounds of its type, 0 if they do not say it
unsafe fn value_by_bounds(type_id: u32, number: u32) -> u32 {
    let mut owner = type_id;
    while owner != 0 {
        let first = CONDITIONS_COUNT;
        add_written_bounds(owner);
        let mut i = first;
        while i < CONDITIONS_COUNT {
            let condition = condition_with_number(i);
            i += 1;
            let left = replace_parameters(condition.left, owner);
            if condition.right == 0 {
                let found = value_from_traits_above(left, number, 0);
                if found != 0 {
                    return found;
                }
            } else if normal_parts(left) == number {
                return replace_parameters(condition.right, owner);
            }
        }
        owner = type_with_bounds(owner);
    }
    return 0;
}
