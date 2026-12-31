// Copyright (C) 2026 Eugenio BAYE

// The types that are not known yet. After `let a = Vec::new()`, a is a Vec of something. This
// something is a variable: a type that gets its value later, for example with `a.push(1u8)`
//
// To try an impl can give values to variables. If the try fails, go_back removes them: TRAIL is the
// list of the variables in the order in which they got a value

// Kinds of variables: any type, only an integer (the type of 5), only a float (the type of 5.0)
const ANY: u32 = 0;
const INTEGER: u32 = 1;
const FLOAT: u32 = 2;
// Value of each variable, 0 if it is not known
static mut VARIABLES: *mut u32 = 0 as *mut u32;
static mut VARIABLES_COUNT: u32 = 0;
// Kind of each variable
static mut VARIABLE_KINDS: *mut u8 = 0 as *mut u8;
// Variables that got a value, to remove it after a try
static mut TRAIL: *mut u32 = 0 as *mut u32;
static mut TRAIL_COUNT: usize = 0;

unsafe fn kind_of_variable(variable: u32) -> u8 {
    return *VARIABLE_KINDS.add(variable as usize);
}

unsafe fn set_kind_of_variable(variable: u32, value: u8) {
    *VARIABLE_KINDS.add(variable as usize) = value;
}

unsafe fn type_in_variable(variable: u32) -> u32 {
    return *VARIABLES.add(variable as usize);
}

unsafe fn set_type_in_variable(variable: u32, value: u32) {
    *VARIABLES.add(variable as usize) = value;
}

unsafe fn new_variable(kind: u32) -> u32 {
    VARIABLES_COUNT += 1;
    set_type_in_variable(VARIABLES_COUNT, 0);
    set_kind_of_variable(VARIABLES_COUNT, kind as u8);
    return simple_type(TypeKind::Variable, VARIABLES_COUNT, kind);
}

unsafe fn set_variable(variable: u32, type_id: u32) {
    set_type_in_variable(type_(variable).subject, type_id);
    *TRAIL.add(TRAIL_COUNT) = type_(variable).subject;
    TRAIL_COUNT += 1;
}

// Remove the values that were given after TRAIL_COUNT was count
unsafe fn go_back(count: usize) {
    while TRAIL_COUNT > count {
        TRAIL_COUNT -= 1;
        set_type_in_variable(*TRAIL.add(TRAIL_COUNT), 0);
    }
}

// The type, or its value if it is a variable
unsafe fn resolve_variable(type_id: u32) -> u32 {
    let mut current = type_id;
    while type_(current).kind == TypeKind::Variable {
        let next = type_in_variable(type_(current).subject);
        if next == 0 {
            return current;
        }
        current = next;
    }
    return current;
}

// If nothing is known about it, not even that it is a number
unsafe fn is_unknown(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Variable && type_(type_id).detail == ANY;
}

// With the values of all the variables inside
unsafe fn resolve_all_variables(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return type_id;
    }
    let known_type = resolve_variable(type_id);
    let is_already_simple =
        type_(known_type).kind == TypeKind::Variable || type_(known_type).has & HAS_VARIABLE == 0;
    if is_already_simple {
        return known_type;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        push_type(resolve_all_variables(type_part(known_type, i)));
        i += 1;
    }
    let type_info = type_(known_type);
    return new_type(type_info.kind, type_info.subject, type_info.detail, start);
}

// If a type is a part of another one
unsafe fn has_inside(type_id: u32, searched_type: u32) -> bool {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return false;
    }
    let known_type = resolve_variable(type_id);
    if known_type == searched_type {
        return true;
    }
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        if has_inside(type_part(known_type, i), searched_type) {
            return true;
        }
        i += 1;
    }
    return false;
}

fn is_integer_name(name: u32) -> bool {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE | K_U8 | K_U16 | K_U32 | K_U64 | K_U128
        | K_USIZE => true,
        _ => false,
    };
}

fn is_float_name(name: u32) -> bool {
    return match name {
        K_F16 | K_F32 | K_F64 | K_F128 => true,
        _ => false,
    };
}

// If a variable can have this value
unsafe fn can_set(variable: u32, type_id: u32) -> bool {
    let kind = type_(variable).detail;
    if kind == ANY {
        // A type cannot be a part of itself
        return !has_inside(type_id, variable);
    }
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Variable {
        return type_info.detail == kind || type_info.detail == ANY;
    }
    if type_info.kind != TypeKind::Primitive {
        return false;
    }
    if kind == INTEGER {
        return is_integer_name(type_info.subject);
    }
    return is_float_name(type_info.subject);
}

// Give a value to a variable, if it can have it
unsafe fn give_value(variable: u32, type_id: u32) -> bool {
    if !can_set(variable, type_id) {
        return false;
    }
    set_variable(variable, type_id);
    return true;
}

// A tuple of new variables, for the parameters of an item
unsafe fn new_arguments(count: u32) -> u32 {
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < count {
        push_type(new_variable(ANY));
        i += 1;
    }
    return new_type(TypeKind::Tuple, 0, 0, start);
}
