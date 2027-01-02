// Copyright (C) 2026 Eugenio BAYE

// The items of core that the language uses: a + b calls Add::add, and 0..5 makes a Range

const C_ADD: usize = 0;
const C_SUB: usize = 1;
const C_MUL: usize = 2;
const C_DIV: usize = 3;
const C_REM: usize = 4;
const C_BIT_AND: usize = 5;
const C_BIT_OR: usize = 6;
const C_BIT_XOR: usize = 7;
const C_SHL: usize = 8;
const C_SHR: usize = 9;
// With = : the same order
const C_ADD_ASSIGN: usize = 10;
const C_NOT: usize = 20;
const C_NEG: usize = 21;
const C_DEREF: usize = 22;
const C_INDEX: usize = 23;
const C_RANGE: usize = 24;
const C_RANGE_FROM: usize = 25;
const C_RANGE_TO: usize = 26;
const C_RANGE_FULL: usize = 27;
const C_RANGE_INCLUSIVE: usize = 28;
const C_RANGE_TO_INCLUSIVE: usize = 29;
const C_TRY: usize = 30;
const C_FROM_RESIDUAL: usize = 31;
const C_FN_ONCE: usize = 32;
const C_PARTIAL_EQ: usize = 33;
const C_PARTIAL_ORD: usize = 34;
const C_ITERATOR: usize = 35;
const C_INTO_ITERATOR: usize = 36;
const C_ARGUMENTS: usize = 37;
const C_CSTR: usize = 38;
const C_FUTURE: usize = 39;
const C_INTO_FUTURE: usize = 40;
const C_RESIDUAL: usize = 41;
const C_DEREF_PURE: usize = 42;
const C_YEET: usize = 43;
const CORE_COUNT: usize = 44;
static mut CORE: [u32; 44] = [0; 44];

unsafe fn core_item(module: &[u8], name: &[u8]) -> u32 {
    let core_root = crate_(find_crate(K_CORE)).root;
    let module_binding = find_binding(core_root, TYPES, name_number(module));
    let binding = find_binding(bound_definition(module_binding), TYPES, name_number(name));
    return bound_definition(binding);
}

// Find the items of core that the language uses, like Add for +
unsafe fn find_core() {
    COPY_TRAIT = core_item(b"marker", b"Copy");
    FREEZE_TRAIT = core_item(b"marker", b"Freeze");
    FN_TRAIT = core_item(b"ops", b"Fn");
    FN_MUT_TRAIT = core_item(b"ops", b"FnMut");
    let names: [&[u8]; 44] = [
        b"Add",
        b"Sub",
        b"Mul",
        b"Div",
        b"Rem",
        b"BitAnd",
        b"BitOr",
        b"BitXor",
        b"Shl",
        b"Shr",
        b"AddAssign",
        b"SubAssign",
        b"MulAssign",
        b"DivAssign",
        b"RemAssign",
        b"BitAndAssign",
        b"BitOrAssign",
        b"BitXorAssign",
        b"ShlAssign",
        b"ShrAssign",
        b"Not",
        b"Neg",
        b"Deref",
        b"Index",
        b"Range",
        b"RangeFrom",
        b"RangeTo",
        b"RangeFull",
        b"RangeInclusive",
        b"RangeToInclusive",
        b"Try",
        b"FromResidual",
        b"FnOnce",
        b"PartialEq",
        b"PartialOrd",
        b"Iterator",
        b"IntoIterator",
        b"Arguments",
        b"CStr",
        b"Future",
        b"IntoFuture",
        b"Residual",
        b"DerefPure",
        b"Yeet",
    ];
    let mut i: usize = 0;
    while i < CORE_COUNT {
        CORE[i] = core_item(module_of_core_item(i), names[i]);
        i += 1;
    }
}

// The items with a number up to C_FN_ONCE are in ops, then up to C_PARTIAL_ORD in cmp...
fn module_of_core_item(number: usize) -> &'static [u8] {
    let is_in_ops = number <= C_FN_ONCE || C_RESIDUAL <= number;
    if is_in_ops {
        return b"ops";
    }
    if number <= C_PARTIAL_ORD {
        return b"cmp";
    }
    if number <= C_INTO_ITERATOR {
        return b"iter";
    }
    if number == C_ARGUMENTS {
        return b"fmt";
    }
    if number == C_CSTR {
        return b"ffi";
    }
    return b"future";
}

// A struct or an enum with one argument, or without one if it is 0
unsafe fn named_type(meaning: u32, argument: u32) -> u32 {
    let start = STACK_COUNT;
    if argument != 0 {
        push_type(argument);
    }
    return new_type(TypeKind::Named, meaning, 0, start);
}

// type_id: Trait<other>, or type_id: Trait if other is 0
unsafe fn trait_use_of(meaning: u32, type_id: u32, other: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(type_id);
    if other != 0 {
        push_type(other);
    }
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// Type of <type_id as Trait<other>>::Name
unsafe fn name_type(core: usize, name: &[u8], type_id: u32, other: u32) -> u32 {
    let trait_use_id = trait_use_of(CORE[core], type_id, other);
    let wanted_name = trait_name(CORE[core], name_number(name));
    return without_trait_names(name_of_use(trait_use_id, wanted_name));
}

// += to +, or <<= to <<. The first character of an operator is in its lowest byte
fn without_equal(operator: u32) -> u32 {
    if operator >= THREE_CHARACTERS {
        return operator & 0xffff;
    }
    return operator & 0xff;
}

// Place in CORE of the trait for an operator
fn operator_trait(operator: u32) -> usize {
    if operator == operator_made_of(b'+', 0, 0) {
        return C_ADD;
    }
    if operator == operator_made_of(b'-', 0, 0) {
        return C_SUB;
    }
    if operator == operator_made_of(b'*', 0, 0) {
        return C_MUL;
    }
    if operator == operator_made_of(b'/', 0, 0) {
        return C_DIV;
    }
    if operator == operator_made_of(b'%', 0, 0) {
        return C_REM;
    }
    if operator == operator_made_of(b'&', 0, 0) {
        return C_BIT_AND;
    }
    if operator == operator_made_of(b'|', 0, 0) {
        return C_BIT_OR;
    }
    if operator == operator_made_of(b'^', 0, 0) {
        return C_BIT_XOR;
    }
    if operator == operator_made_of(b'<', b'<', 0) {
        return C_SHL;
    }
    if operator == operator_made_of(b'>', b'>', 0) {
        return C_SHR;
    }
    let is_equality =
        operator == operator_made_of(b'=', b'=', 0) || operator == operator_made_of(b'!', b'=', 0);
    if is_equality {
        return C_PARTIAL_EQ;
    }
    return C_PARTIAL_ORD;
}
