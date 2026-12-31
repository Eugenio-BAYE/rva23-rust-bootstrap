// Copyright (C) 2026 Eugenio BAYE

// What the use of a closure says about its parameters. In a.map(|x| x + 1), the type of x comes
// from the condition of map: F: Fn(Self::Item) -> B

// What the use of a closure says about it. parameters is a tuple, or 0
struct WantedSignature {
    parameters: u32,
    result: u32,
}

// Type of a parameter in a signature, or 0 if the signature does not say it
unsafe fn parameter_hope(signature: u32, index: u32) -> u32 {
    if signature == 0 {
        return 0;
    }
    let parameters = resolve_variable(type_part(signature, SIGNATURE_PARAMETERS));
    let is_known = type_(parameters).kind == TypeKind::Tuple && index < type_(parameters).count;
    return if is_known {
        type_part(parameters, index)
    } else {
        0
    };
}

// dyn Fn(parameters) -> result
unsafe fn dyn_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i: u32 = 0;
    while i < type_(wanted_type).count {
        let bound = type_part(wanted_type, i);
        let has_parameters = type_(bound).kind == TypeKind::TraitUse && type_(bound).count == 1;
        if has_parameters {
            found.parameters = type_part(bound, FIRST_ARGUMENT);
        }
        if type_(bound).kind == TypeKind::Equal {
            found.result = type_part(bound, EQUAL_TYPE);
        }
        i += 1;
    }
    return found;
}

// A variable that must have Fn(parameters) -> result, from the list of what waits
unsafe fn variable_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i = WAITS_START;
    while i < WAITS_COUNT {
        let wait_info = &*WAITS.add(i);
        i += 1;
        let own = resolve_variable(type_part(wait_info.left, USE_SELF));
        if own != wanted_type {
            continue;
        }
        // T: Fn(parameters), or <T as FnOnce>::Output = result
        let has_result = wait_info.right != 0;
        let used = type_(wait_info.left).subject;
        let used_trait = if has_result {
            definition(used).parent
        } else {
            used
        };
        if !is_function_trait(used_trait) {
            continue;
        }
        if has_result {
            found.result = wait_info.right;
        }
        if found.parameters == 0 {
            found.parameters = resolve_variable(type_part(wait_info.left, USE_ARGUMENT));
        }
    }
    return found;
}

// impl Fn(parameters) -> result
unsafe fn opaque_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let impl_tree = type_(wanted_type).subject;
    let first = CONDITIONS_COUNT;
    add_bounds(wanted_type, tree(impl_tree).first, opaque_item(impl_tree));
    let mut i = first;
    while i < CONDITIONS_COUNT {
        let condition = condition_with_number(i);
        i += 1;
        let used = type_(condition.left).subject;
        if condition.right == 0 {
            if is_function_trait(used) {
                found.parameters = without_trait_names(type_part(condition.left, USE_ARGUMENT));
            }
        } else if is_function_trait(definition(used).parent) {
            found.result = without_trait_names(condition.right);
        }
    }
    return found;
}

unsafe fn is_function_trait(meaning: u32) -> bool {
    let name = definition(meaning).name;
    return is_core_trait(meaning) && (name == K_FN_TRAIT || name == K_FNMUT || name == K_FNONCE);
}

// The type of a function or of a closure, that no other one has
unsafe fn is_one_function(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::FunctionItem
        || type_(type_id).kind == TypeKind::Closure;
}

unsafe fn function_pointer(type_id: u32) -> u32 {
    let signature = without_trait_names(function_signature(type_id));
    let start = STACK_COUNT;
    push_parts(type_part(signature, SIGNATURE_PARAMETERS));
    push_type(type_part(signature, SIGNATURE_RESULT));
    return new_type(TypeKind::FunctionPointer, 0, 0, start);
}
