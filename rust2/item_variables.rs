// Copyright (C) 2026 Eugenio BAYE

// The variables of one item: their numbers, and their types at the end

// The variables of one item. The next item uses the same numbers again: with new numbers for
// each item, rustc needs hundreds of millions of types like &_ and (_, _)
static mut FIRST_VARIABLE: u32 = 1;
static mut FIRST_TRAIL: usize = 0;
static mut COUNT_BEFORE: u32 = 0;
// Addresses of the types that are read after the inference
static mut KEPT_TYPES: *mut u64 = 0 as *mut u64;
static mut KEPT_TYPES_COUNT: usize = 0;
// The code generation also makes variables. They have the numbers before this one, so that all
// the items have the same numbers
const FIRST_OF_ITEM: u32 = 0x1000000;
// Kind of a variable without a type because the code is never run
const LOST: u8 = 3;

// The value for this type never exists, like the result of || loop {}. If nothing else gives
// the type, end_variables_of_kind does
unsafe fn mark_lost(wanted_type: u32) {
    let type_id = resolve_variable(wanted_type);
    if is_unknown(type_id) {
        set_kind_of_variable(type_(type_id).subject, LOST);
    }
}

unsafe fn start_variables() {
    COUNT_BEFORE = VARIABLES_COUNT;
    VARIABLES_COUNT = FIRST_OF_ITEM - 1;
    FIRST_VARIABLE = FIRST_OF_ITEM;
    FIRST_TRAIL = TRAIL_COUNT;
    WAITS_START = WAITS_COUNT;
    KEPT_TYPES_COUNT = 0;
    // The ones before are from the code generation, which can still use them
    DRAFTS_COUNT = 0;
}

// Write a type that is read after the inference
unsafe fn keep_type(place: *mut u32, type_id: u32) {
    *place = type_id;
    *KEPT_TYPES.add(KEPT_TYPES_COUNT) = place as u64;
    KEPT_TYPES_COUNT += 1;
}

// Replace the variables in all the types that are kept, then their numbers are free
unsafe fn forget_variables() {
    let mut i: usize = 0;
    while i < KEPT_TYPES_COUNT {
        let place = *KEPT_TYPES.add(i) as *mut u32;
        *place = without_variables(resolve_all_variables(*place));
        i += 1;
    }
    VARIABLES_COUNT = COUNT_BEFORE;
    TRAIL_COUNT = FIRST_TRAIL;
    WAITS_COUNT = WAITS_START;
    free_drafts();
}

// A variable that still has no value is an unknown type
unsafe fn without_variables(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return type_id;
    }
    if type_(type_id).kind == TypeKind::Variable {
        return UNKNOWN;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(without_variables(type_part(type_id, i)));
        i += 1;
    }
    let type_info = type_(type_id);
    return new_type(type_info.kind, type_info.subject, type_info.detail, start);
}

// A lost variable can be the same as another one, which then has the same end
unsafe fn end_lost_variable(variable: u32, edition: u32) {
    let type_id = resolve_variable(simple_type(TypeKind::Variable, variable, ANY));
    if is_unknown(type_id) {
        // The rule of Rust changed with the edition 2024
        let lost_type = if edition < 2024 { UNIT } else { NEVER };
        set_variable(type_id, lost_type);
    }
}

// Give a type to the variables that nothing decided. Numbers without a type are i32 or f64
unsafe fn end_variables(edition: u32) {
    answer_waiting_questions();
    end_variables_of_kind(INTEGER, K_I32, edition);
    end_variables_of_kind(FLOAT, K_F64, edition);
    resolve_casts();
    answer_waiting_questions();
    finish_type_changes();
}

unsafe fn end_variables_of_kind(kind: u32, name: u32, edition: u32) {
    let mut variable = FIRST_VARIABLE;
    while variable <= VARIABLES_COUNT {
        let own_kind = kind_of_variable(variable);
        if own_kind == LOST {
            end_lost_variable(variable, edition);
        }
        let has_no_type = type_in_variable(variable) == 0 && own_kind as u32 == kind;
        if has_no_type {
            let type_id = simple_type(TypeKind::Variable, variable, kind);
            set_variable(type_id, primitive_type(name));
        }
        variable += 1;
    }
}
