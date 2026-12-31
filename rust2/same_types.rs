// Copyright (C) 2026 Eugenio BAYE

// Make two types equal: Vec<_> and Vec<u8> are equal if the variable _ becomes u8

// In "impl<S: Server> Encode<Store<S>> for Box<S::Name>", S::Name has no value before S is
// found in Store<S>. The pairs with such a type wait here
static mut POSTPONED: *mut Condition = 0 as *mut Condition;
static mut POSTPONED_COUNT: usize = 0;
static mut IS_POSTPONING: bool = false;

// Make two types equal: give a value to their variables. The result is false if it is not
// possible, then the caller must go back
unsafe fn make_types_equal(first: u32, second: u32) -> bool {
    let from_type = resolve_variable(first);
    let to_type = resolve_variable(second);
    let is_same_or_any = from_type == to_type || from_type == UNKNOWN || to_type == UNKNOWN;
    if is_same_or_any {
        return true;
    }
    if type_(from_type).kind == TypeKind::Variable {
        // The kind that says more is kept
        if is_unknown(to_type) {
            set_variable(to_type, from_type);
            return true;
        }
        if !can_set(from_type, to_type) {
            return false;
        }
        set_variable(from_type, to_type);
        return true;
    }
    if type_(to_type).kind == TypeKind::Variable {
        if !can_set(to_type, from_type) {
            return false;
        }
        set_variable(to_type, from_type);
        return true;
    }
    let has_projection = type_(from_type).kind == TypeKind::Projection
        || type_(to_type).kind == TypeKind::Projection;
    if has_projection {
        let was_postponing = IS_POSTPONING;
        IS_POSTPONING = false;
        let left = without_projections(from_type);
        let right = without_projections(to_type);
        IS_POSTPONING = was_postponing;
        let has_changed = left != from_type || right != to_type;
        if has_changed {
            return make_types_equal(left, right);
        }
        if IS_POSTPONING {
            *POSTPONED.add(POSTPONED_COUNT) = Condition { left, right };
            POSTPONED_COUNT += 1;
            return true;
        }
    }
    if is_defining(from_type) {
        return make_types_equal(hidden_type(from_type), to_type);
    }
    if is_defining(to_type) {
        return make_types_equal(hidden_type(to_type), from_type);
    }
    let has_computation = type_(from_type).kind == TypeKind::Computation
        || type_(to_type).kind == TypeKind::Computation;
    if has_computation {
        return true;
    }
    let is_different = type_(from_type).kind != type_(to_type).kind
        || type_(from_type).subject != type_(to_type).subject
        || type_(from_type).detail != type_(to_type).detail
        || type_(from_type).count != type_(to_type).count;
    if is_different {
        return false;
    }
    let mut i: u32 = 0;
    while i < type_(from_type).count {
        if !make_types_equal(type_part(from_type, i), type_part(to_type, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// Like unify, but the types that need a variable of another part are compared at the end
unsafe fn unify_impl(own: u32, wanted: u32) -> bool {
    let was_postponing = IS_POSTPONING;
    let first = POSTPONED_COUNT;
    IS_POSTPONING = true;
    let mut is_same = make_types_equal(own, wanted);
    IS_POSTPONING = false;
    let mut i = first;
    while i < POSTPONED_COUNT && is_same {
        let pair = &*POSTPONED.add(i);
        is_same = make_types_equal(pair.left, pair.right);
        i += 1;
    }
    POSTPONED_COUNT = first;
    IS_POSTPONING = was_postponing;
    return is_same;
}

// If a function with its own parameters can be called with the wanted ones. MAYBE if one
// of them is not known yet
unsafe fn compare_parameters(wanted: u32, own: u32) -> u32 {
    let was_postponing = IS_POSTPONING;
    let first = POSTPONED_COUNT;
    IS_POSTPONING = true;
    let mut answer = if make_types_equal(wanted, own) {
        YES
    } else {
        NO
    };
    IS_POSTPONING = false;
    let mut i = first;
    while i < POSTPONED_COUNT && answer != NO {
        let pair = &*POSTPONED.add(i);
        let left = without_projections(resolve_all_variables(pair.left));
        let right = without_projections(resolve_all_variables(pair.right));
        let is_not_known = can_be_any_type(left) || can_be_any_type(right);
        if is_not_known {
            answer = MAYBE;
        } else if !make_types_equal(left, right) {
            answer = NO;
        }
        i += 1;
    }
    POSTPONED_COUNT = first;
    IS_POSTPONING = was_postponing;
    return answer;
}

// If two types are the same, when all the variables of one kind are the same
unsafe fn is_same_shape(left: u32, second: u32) -> bool {
    if left == second {
        return true;
    }
    let left_info = type_(left);
    let second_info = type_(second);
    let is_different = left_info.kind != second_info.kind
        || left_info.detail != second_info.detail
        || left_info.count != second_info.count;
    if is_different {
        return false;
    }
    if left_info.kind == TypeKind::Variable {
        return true;
    }
    if left_info.subject != second_info.subject {
        return false;
    }
    let mut i: u32 = 0;
    while i < left_info.count {
        if !is_same_shape(type_part(left, i), type_part(second, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}
