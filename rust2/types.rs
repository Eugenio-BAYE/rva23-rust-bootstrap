// Copyright (C) 2026 Eugenio BAYE

// Types. The same type always has the same number, so == compares two types.
// Lifetimes are not kept: rust2 only reads programs that rustc accepts
//
// A type is a kind, two numbers (subject and detail), and a list of parts that are also types. The
// comments of TypeKind give their meaning for each kind. Example: &mut [u8] is a Reference
// with subject = 1 (mut). Its only part is a Slice, and the only part of the Slice is the
// Primitive whose subject is the name u8.
//
// To make a type: push its parts on STACK, then call new_type with the place where they
// start. If the same type exists, new_type gives its number again

#[derive(Clone, Copy, PartialEq)]
enum TypeKind {
    Unknown,
    // subject is the name
    Primitive,
    Never,
    // Struct, union, enum or type of another language. subject is its definition, and
    // the parts are the arguments
    Named,
    // One part. subject is 1 for mut
    Reference,
    Pointer,
    Slice,
    // Type and length
    Array,
    Tuple,
    // Types of the parameters, and of the result at the end. subject is 1 for unsafe, detail
    // is the name of the ABI
    FunctionPointer,
    // The type of a function. subject is its tree, or the definition of a Constructor if
    // detail is 1. The parts are the arguments
    FunctionItem,
    // subject is its tree. The parts are the tuple of its parameters, its result, and the
    // parameters of the function around
    Closure,
    // TraitUse first if it is not only Send and Sync, Equal..., TraitUse...
    Dyn,
    // Type or constant that is a parameter. subject is its place, detail its name
    Parameter,
    // <T as Trait>::Name. subject is the definition of the name, and the parts are T, the
    // arguments of the trait, and the ones of the name
    Projection,
    // Result of a function that is only known by its traits. subject is the TypeImpl
    Opaque,
    // u32 is 1..=9. One part, subject is the tree
    Pattern,
    // Trait with its arguments. The first one is Self, but not in Dyn. subject is the trait
    TraitUse,
    // Name = type, in Dyn. subject is the definition of the name
    Equal,
    // Constants. subject and detail are the two halves of the value
    Number,
    // Constant that is not computed yet. subject is its tree
    Computation,
    // Type that is not known yet, see variables.rs. subject is its number, detail its kind
    Variable,
}

struct Type {
    kind: TypeKind,
    subject: u32,
    detail: u32,
    // Place of the parts in PARTS
    first: u32,
    count: u32,
    // Next type in the same list
    next: u32,
    // HAS_...
    has: u32,
}

// Number of a part in its type, for type_part(type_id, number)

// Of Reference, Pointer, Slice, Array and Pattern
const INSIDE_TYPE: u32 = 0;
// Of Array
const ARRAY_COUNT: u32 = 1;
// Of Equal
const EQUAL_TYPE: u32 = 0;
// Of TraitUse and Projection: T in T: Trait<A>, then A
const USE_SELF: u32 = 0;
const USE_ARGUMENT: u32 = 1;
// Of a signature and of Closure: tuple of the parameters, then the result
const SIGNATURE_PARAMETERS: u32 = 0;
const SIGNATURE_RESULT: u32 = 1;
// Of a list of arguments, like in Range<T>
const FIRST_ARGUMENT: u32 = 0;

// What a type is or has inside
const HAS_PARAMETER: u32 = 1;
const HAS_VARIABLE: u32 = 2;
const HAS_PROJECTION: u32 = 4;
// impl Trait, or a constant that is not computed
const HAS_HIDDEN: u32 = 8;

const UNKNOWN: u32 = 1;
const NEVER: u32 = 2;
const UNIT: u32 = 3;

// To find a type again, each type is in one of these lists
const TYPE_LISTS: usize = 0x1000000;
// Odd numbers without a pattern in their bits, so that a multiplication mixes the bits
const FIRST_MIX: u64 = 0x9E3779B97F4A7C15;
const SECOND_MIX: u64 = 0xBF58476D1CE4E5B9;

static mut KNOWN_TYPES: *mut Type = 0 as *mut Type;
static mut TYPES_COUNT: u32 = 0;
// First type of each list
static mut TYPE_FIRST: *mut u32 = 0 as *mut u32;
static mut PARTS: *mut u32 = 0 as *mut u32;
static mut PARTS_COUNT: u32 = 0;
// Parts of the types that are not finished
static mut STACK: *mut u32 = 0 as *mut u32;
static mut STACK_COUNT: usize = 0;

// Impl of the program, and functions with a Block
static mut IMPL_TREES: *mut u32 = 0 as *mut u32;
static mut IMPL_TREES_COUNT: u32 = 0;
static mut FUNCTIONS: *mut u32 = 0 as *mut u32;
static mut FUNCTIONS_COUNT: u32 = 0;
// Constants and statics with a value
static mut CONSTANTS: *mut u32 = 0 as *mut u32;
static mut CONSTANTS_COUNT: u32 = 0;

// Item around, by tree of a closure or of a constant in a type
static mut VALUE_ITEMS: *mut u32 = 0 as *mut u32;
// Type that the constant must have, by tree of a constant in a type. 0 if nothing says it
static mut VALUE_WANTS: *mut u32 = 0 as *mut u32;

unsafe fn item_of_value(value_tree: u32) -> u32 {
    return *VALUE_ITEMS.add(value_tree as usize);
}

unsafe fn set_item_of_value(value_tree: u32, value: u32) {
    *VALUE_ITEMS.add(value_tree as usize) = value;
}

unsafe fn init_types() {
    KNOWN_TYPES = reserve_large() as *mut Type;
    TYPE_FIRST = reserve_memory() as *mut u32;
    PARTS = reserve_memory() as *mut u32;
    IMPL_TYPES = reserve_memory() as *mut u32;
    STACK = reserve_memory() as *mut u32;
    DRAFTS = reserve_memory() as *mut u32;
    IMPL_TREES = reserve_memory() as *mut u32;
    FUNCTIONS = reserve_memory() as *mut u32;
    CONSTANTS = reserve_memory() as *mut u32;
    VALUE_ITEMS = reserve_memory() as *mut u32;
    VALUE_WANTS = reserve_memory() as *mut u32;
    new_type(TypeKind::Unknown, 0, 0, 0);
    new_type(TypeKind::Never, 0, 0, 0);
    new_type(TypeKind::Tuple, 0, 0, 0);
}

unsafe fn type_<'a>(type_id: u32) -> &'a mut Type {
    return &mut *KNOWN_TYPES.add(type_id as usize);
}

unsafe fn type_part(type_id: u32, number: u32) -> u32 {
    return *PARTS.add((type_(type_id).first + number) as usize);
}

unsafe fn push_type(type_id: u32) {
    *STACK.add(STACK_COUNT) = type_id;
    STACK_COUNT += 1;
}

// The list where a type is, from what it is and its parts
unsafe fn type_list(
    type_kind: TypeKind,
    subject: u32,
    detail: u32,
    parts: *mut u32,
    count: u32,
) -> *mut u32 {
    let kind_and_subject = (type_kind as u32 as u64 * 31) + subject as u64;
    let mut hash = (kind_and_subject * FIRST_MIX) ^ detail as u64;
    // Without this, all the first parameters of the items would be in one list, with any name
    hash = (hash ^ (hash >> 29)) * SECOND_MIX;
    let mut i: usize = 0;
    while i < count as usize {
        let part = *parts.add(i) as u64;
        hash = (hash ^ (hash >> 29) ^ part) * SECOND_MIX;
        i += 1;
    }
    let list_number = (hash >> 32) as usize % TYPE_LISTS;
    return TYPE_FIRST.add(list_number);
}

/// Gives the number of a type, with a new number if the type does not exist yet.
///
/// For `(u8, u16)`: push the types `u8` and `u16` on STACK, then call this function with
/// `TypeKind::Tuple` and the place of `u8` on STACK. The parts are removed from STACK.
unsafe fn new_type(type_kind: TypeKind, subject: u32, detail: u32, start: usize) -> u32 {
    let count = (STACK_COUNT - start) as u32;
    let list = type_list(type_kind, subject, detail, STACK.add(start), count);
    STACK_COUNT = start;
    let mut known_type = *list;
    while known_type != 0 {
        let type_info = type_(known_type);
        let is_same = type_info.kind == type_kind
            && type_info.subject == subject
            && type_info.detail == detail
            && type_info.count == count
            && same_parts(type_info.first, start, count);
        if is_same {
            return known_type;
        }
        known_type = type_info.next;
    }
    let type_id = free_type(count);
    let first = type_(type_id).first;
    let mut has = own_has(type_kind);
    let mut i: usize = 0;
    while i < count as usize {
        let part_type = *STACK.add(start + i);
        *PARTS.add(first as usize + i) = part_type;
        has |= type_(part_type).has;
        i += 1;
    }
    *type_(type_id) = Type {
        kind: type_kind,
        subject,
        detail,
        first,
        count,
        next: *list,
        has,
    };
    *list = type_id;
    if has & HAS_VARIABLE != 0 {
        *DRAFTS.add(DRAFTS_COUNT) = type_id;
        DRAFTS_COUNT += 1;
    }
    return type_id;
}

// HAS_... for the type itself, without its parts
fn own_has(type_kind: TypeKind) -> u32 {
    return match type_kind {
        TypeKind::Parameter => HAS_PARAMETER,
        TypeKind::Variable => HAS_VARIABLE,
        TypeKind::Projection => HAS_PROJECTION,
        TypeKind::Opaque | TypeKind::Computation => HAS_HIDDEN,
        _ => 0,
    };
}

// The types with variables are only for the inference of one item. Then other types can take
// their numbers: without this, rustc needs 2 GB more
static mut DRAFTS: *mut u32 = 0 as *mut u32;
static mut DRAFTS_COUNT: usize = 0;
// By count of parts: a type whose number and place in PARTS are free, then its next
const FREE_LISTS: u32 = 16;
static mut FREE_TYPES: [u32; 16] = [0; 16];

// A number for a new type, with a place for its parts
unsafe fn free_type(count: u32) -> u32 {
    let has_free = count < FREE_LISTS && FREE_TYPES[count as usize] != 0;
    if has_free {
        let type_id = FREE_TYPES[count as usize];
        FREE_TYPES[count as usize] = type_(type_id).next;
        return type_id;
    }
    TYPES_COUNT += 1;
    type_(TYPES_COUNT).first = PARTS_COUNT;
    PARTS_COUNT += count;
    return TYPES_COUNT;
}

// At the end of the inference of an item
unsafe fn free_drafts() {
    while DRAFTS_COUNT > 0 {
        DRAFTS_COUNT -= 1;
        let type_id = *DRAFTS.add(DRAFTS_COUNT);
        let type_info = type_(type_id);
        if type_info.count < FREE_LISTS {
            remove_from_list(type_id);
            type_info.next = FREE_TYPES[type_info.count as usize];
            FREE_TYPES[type_info.count as usize] = type_id;
        }
    }
}

unsafe fn remove_from_list(type_id: u32) {
    let type_info = type_(type_id);
    let parts = PARTS.add(type_info.first as usize);
    let mut place = type_list(
        type_info.kind,
        type_info.subject,
        type_info.detail,
        parts,
        type_info.count,
    );
    while *place != type_id {
        place = &raw mut type_(*place).next;
    }
    *place = type_info.next;
}

// If the parts from first in PARTS are the ones from start on STACK
unsafe fn same_parts(first: u32, start: usize, count: u32) -> bool {
    let mut i: usize = 0;
    while i < count as usize {
        if *PARTS.add(first as usize + i) != *STACK.add(start + i) {
            return false;
        }
        i += 1;
    }
    return true;
}

// If it is a struct, an enum... with a name of this kind
unsafe fn is_named(type_info: &Type, kind: Def) -> bool {
    return type_info.kind == TypeKind::Named && definition(type_info.subject).kind == kind;
}

// detail of the function that makes a struct or a variant, like Some in Some(3)
const CONSTRUCTOR: u32 = 1;

unsafe fn is_constructor(type_info: &Type) -> bool {
    return type_info.kind == TypeKind::FunctionItem && type_info.detail == CONSTRUCTOR;
}

fn is_address(type_info: &Type) -> bool {
    return type_info.kind == TypeKind::Reference || type_info.kind == TypeKind::Pointer;
}

unsafe fn is_box(type_info: &Type) -> bool {
    return type_info.kind == TypeKind::Named && is_box_type(type_info.subject);
}

// A type without parts
unsafe fn simple_type(type_kind: TypeKind, subject: u32, detail: u32) -> u32 {
    return new_type(type_kind, subject, detail, STACK_COUNT);
}

// A type with one part
unsafe fn type_of(type_kind: TypeKind, subject: u32, inside: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(inside);
    return new_type(type_kind, subject, 0, start);
}

unsafe fn primitive_type(name: u32) -> u32 {
    return simple_type(TypeKind::Primitive, name, 0);
}

unsafe fn push_parts(type_id: u32) {
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(type_part(type_id, i));
        i += 1;
    }
}
