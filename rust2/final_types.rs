// Copyright (C) 2026 Eugenio BAYE

// Types without anything left to find, for one instance: no type parameter, no `T::Name` and no
// `impl Trait`. For a function that returns `impl Iterator`, this is the type that its code really
// gives.
//
// A type can also need a constant: `[u8; double(4)]` has a length that rust2 must compute.

// By item, 1 if its types are known
static mut IS_INFERRED: *mut u8 = 0 as *mut u8;

unsafe fn has_known_types(item: u32) -> bool {
    return *IS_INFERRED.add(item as usize) != 0;
}

unsafe fn set_has_known_types(item: u32, is_true: bool) {
    *IS_INFERRED.add(item as usize) = is_true as u8;
}

unsafe fn need_types(item: u32) {
    if has_known_types(item) {
        return;
    }
    set_has_known_types(item, true);
    infer_item(item);
    end_facts();
}

// Without parameters, only the impls are true
unsafe fn end_facts() {
    READING_CRATE = 0;
    FACTS_COUNT = 0;
    UNSIZED_COUNT = 0;
    FACTS_TURN = CONCRETE_TURN;
}

// The type that a function gives for impl Trait
unsafe fn real_type_of(opaque: u32) -> u32 {
    let place = type_(opaque).subject;
    let item = opaque_item(place);
    let in_impl = result_in_impl(opaque, item);
    if in_impl != 0 {
        return in_impl;
    }
    need_types(definer_of(item));
    if *HIDDEN.add(place as usize) == 0 {
        fail_type(b"unknown type for ", opaque);
    }
    return replace_parameters(resolve_all_variables(*HIDDEN.add(place as usize)), opaque);
}

// For a function of a trait: what its impl gives there. 0 if the code is in the trait
unsafe fn result_in_impl(opaque: u32, item: u32) -> u32 {
    let owner = outside_item(item);
    let is_in_trait = owner != 0 && tree(owner).kind == Node::Trait;
    if !is_in_trait {
        return 0;
    }
    let resolved = RESOLVED;
    let resolved_item = RESOLVED_ITEM;
    let resolved_arguments = RESOLVED_ARGUMENTS;
    let start = STACK_COUNT;
    push_parts(opaque);
    choose_function(new_type(TypeKind::FunctionItem, item, 0, start));
    let mut found: u32 = 0;
    if RESOLVED_ITEM != item {
        let given = concrete(written_result(RESOLVED_ITEM), RESOLVED_ARGUMENTS);
        found = type_at_opaque(written_result(item), given, type_(opaque).subject);
    }
    RESOLVED = resolved;
    RESOLVED_ITEM = resolved_item;
    RESOLVED_ARGUMENTS = resolved_arguments;
    return found;
}

// In Option<impl Trait> and Option<u8>, this is u8. 0 if impl Trait is not in the first type
unsafe fn type_at_opaque(written: u32, given: u32, place: u32) -> u32 {
    let is_here = type_(written).kind == TypeKind::Opaque && type_(written).subject == place;
    if is_here {
        return given;
    }
    let mut i: u32 = 0;
    while i < type_(written).count && i < type_(given).count {
        let found = type_at_opaque(type_part(written, i), type_part(given, i), place);
        if found != 0 {
            return found;
        }
        i += 1;
    }
    return 0;
}

// By type
static mut FINISHED: *mut u32 = 0 as *mut u32;

// Replace what is left: names of traits, impl Trait, and constants that are not computed
unsafe fn finish_type(type_id: u32) -> u32 {
    if type_(type_id).has & (HAS_PROJECTION | HAS_HIDDEN) == 0 {
        return type_id;
    }
    let old = *FINISHED.add(type_id as usize);
    if old != 0 {
        return old;
    }
    let type_info = type_(type_id);
    let mut answer: u32 = 0;
    if type_info.kind == TypeKind::Computation {
        answer = compute_constant(type_id);
    } else {
        let start = STACK_COUNT;
        let mut i: u32 = 0;
        while i < type_info.count {
            push_type(finish_type(type_part(type_id, i)));
            i += 1;
        }
        let rebuilt = new_type(type_info.kind, type_info.subject, type_info.detail, start);
        if type_info.kind == TypeKind::Projection {
            let simpler = resolve_all_variables(without_projections(rebuilt));
            if simpler == rebuilt {
                fail_type(b"no type for ", rebuilt);
            }
            answer = finish_type(simpler);
        } else if type_info.kind == TypeKind::Opaque {
            answer = finish_type(real_type_of(rebuilt));
        } else {
            answer = rebuilt;
        }
    }
    *FINISHED.add(type_id as usize) = answer;
    return answer;
}

// By instance: address of the value, 0 if it is not computed
static mut VALUES_AT: *mut u64 = 0 as *mut u64;

// If an item has a type and a value: a constant, a static, or a field with a default value
unsafe fn is_constant_item(item: u32) -> bool {
    let kind = tree(item).kind;
    return kind == Node::Constant || kind == Node::Static || kind == Node::Field;
}

unsafe fn value_type_of(number: u32) -> u32 {
    let instance_info = instance_with_number(number);
    if is_constant_item(instance_info.item) {
        let value_type = type_from(written_type(instance_info.item), instance_info.item);
        return concrete(value_type, instance_info.arguments);
    }
    let needs_its_length =
        item_of_value(instance_info.item) != 0 && !is_promoted_value(instance_info.item);
    if needs_its_length {
        need_length(instance_info.item);
    }
    let closure_type = resolve_all_variables(type_of_tree(instance_info.item));
    return concrete(closure_type, instance_info.arguments);
}

unsafe fn value_address(number: u32) -> u64 {
    let at = VALUES_AT.add(number as usize);
    if *at == 0 {
        let own_layout = layout_of(value_type_of(number));
        let size = own_layout.size;
        let memory = new_memory(size, own_layout.align);
        *at = memory as u64;
        IN_CONSTANT += 1;
        run(number, memory, size);
        IN_CONSTANT -= 1;
    }
    return *at;
}

// A constant in a type that is not a simple number
unsafe fn compute_constant(type_id: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(type_id);
    let length_instance = instance(VALUE, type_(type_id).subject, tuple_type(start));
    let memory = value_address(length_instance) as *mut u8;
    let length_type = value_type_of(length_instance);
    let size = layout_of(length_type).size;
    let high = if size == 16 {
        read_number(memory.add(8), 8)
    } else {
        0
    };
    return wide_number(read_number(memory, size), high);
}

// A constant in a type
unsafe fn need_length(value_tree: u32) {
    if has_known_types(value_tree) {
        return;
    }
    set_has_known_types(value_tree, true);
    infer_length(value_tree, item_of_value(value_tree));
    end_facts();
}
