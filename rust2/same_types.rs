// Copyright (C) 2026 Eugenio BAYE

// Make two types equal: Vec<_> and Vec<u8> are equal if the variable _ becomes u8

// In "impl<S: Server> Encode<Store<S>> for Box<S::Name>", S::Name has no value before S is
// found in Store<S>. The pairs with such a type wait here
static mut POSTPONED: *mut Condition = 0 as *mut Condition;
static mut POSTPONED_COUNT: usize = 0;
static mut IS_POSTPONING: bool = false;

// If two types are the same without their parts: Vec<u8> and Vec<u16>
unsafe fn is_same_outside(left: &Type, right: &Type) -> bool {
    return left.kind == right.kind
        && left.subject == right.subject
        && left.detail == right.detail
        && left.count == right.count;
}

/// Makes two types equal, with values for their variables.
///
/// `Vec<_>` and `Vec<u8>` become equal: the variable `_` gets the value `u8`. `Vec<_>` and `u8` can
/// never be equal: the result is false. Then some variables can already have a value, so the caller
/// must call `go_back`.
unsafe fn make_types_equal(first: u32, second: u32) -> bool {
    let left = resolve_variable(first);
    let right = resolve_variable(second);
    let is_same_or_any = left == right || left == UNKNOWN || right == UNKNOWN;
    if is_same_or_any {
        return true;
    }
    let left_info = type_(left);
    let right_info = type_(right);
    if left_info.kind == TypeKind::Variable {
        // With two variables, the kind that says more is kept
        if is_unknown(right) {
            return give_value(right, left);
        }
        return give_value(left, right);
    }
    if right_info.kind == TypeKind::Variable {
        return give_value(right, left);
    }
    let has_projection =
        left_info.kind == TypeKind::Projection || right_info.kind == TypeKind::Projection;
    if has_projection {
        let was_postponing = IS_POSTPONING;
        IS_POSTPONING = false;
        let left_value = without_projections(left);
        let right_value = without_projections(right);
        IS_POSTPONING = was_postponing;
        let has_changed = left_value != left || right_value != right;
        if has_changed {
            return make_types_equal(left_value, right_value);
        }
        if IS_POSTPONING {
            *POSTPONED.add(POSTPONED_COUNT) = Condition { left, right };
            POSTPONED_COUNT += 1;
            return true;
        }
    }
    if is_defining(left) {
        return make_types_equal(hidden_type(left), right);
    }
    if is_defining(right) {
        return make_types_equal(hidden_type(right), left);
    }
    let has_computation =
        left_info.kind == TypeKind::Computation || right_info.kind == TypeKind::Computation;
    if has_computation {
        // A length that is not computed yet can be any number
        return true;
    }
    if !is_same_outside(left_info, right_info) {
        return false;
    }
    let mut i: u32 = 0;
    while i < left_info.count {
        if !make_types_equal(type_part(left, i), type_part(right, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// YES if two types are equal now, MAYBE if one is a name whose type is not known yet
unsafe fn solve_equality(left: u32, right: u32) -> u32 {
    let is_not_known = can_be_any_type(left) || can_be_any_type(right);
    if is_not_known {
        return MAYBE;
    }
    if make_types_equal(left, right) {
        return YES;
    }
    return NO;
}

// Like make_types_equal, but the types that need a variable of another part are compared at the end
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
    let mut answer = NO;
    if make_types_equal(wanted, own) {
        answer = YES;
    }
    IS_POSTPONING = false;
    let mut i = first;
    while i < POSTPONED_COUNT && answer != NO {
        let pair = &*POSTPONED.add(i);
        let left = without_projections(resolve_all_variables(pair.left));
        let right = without_projections(resolve_all_variables(pair.right));
        let pair_answer = solve_equality(left, right);
        if pair_answer != YES {
            answer = pair_answer;
        }
        i += 1;
    }
    POSTPONED_COUNT = first;
    IS_POSTPONING = was_postponing;
    return answer;
}

// If two types are the same, when all the variables of one kind are the same
unsafe fn is_same_shape(left: u32, right: u32) -> bool {
    if left == right {
        return true;
    }
    let left_info = type_(left);
    let right_info = type_(right);
    let is_different = left_info.kind != right_info.kind
        || left_info.detail != right_info.detail
        || left_info.count != right_info.count;
    if is_different {
        return false;
    }
    if left_info.kind == TypeKind::Variable {
        return true;
    }
    if left_info.subject != right_info.subject {
        return false;
    }
    let mut i: u32 = 0;
    while i < left_info.count {
        if !is_same_shape(type_part(left, i), type_part(right, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}
