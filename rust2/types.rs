// Copyright (C) 2026 Eugenio BAYE

// Types. The same type always has the same number, so == compares two types.
// Lifetimes are not kept: rust2 only reads programs that rustc accepts
//
// A type is a kind, two numbers (subject and detail), and a list of parts that are also types. The
// comments of Is give their meaning for each kind. Example: &mut [u8] is a Reference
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
    // Type that is not known yet, see traits.rs. subject is its number, detail its kind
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

// Number of a part in its type, for type_part(t, n)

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

const TYPE_LISTS: usize = 0x1000000;

static mut KNOWN_TYPES: *mut Type = 0 as *mut Type;
static mut TYPES_COUNT: u32 = 0;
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
    number: u32,
    second: u32,
    parts: *mut u32,
    count: u32,
) -> *mut u32 {
    let mut hash =
        (type_kind as u32 as u64 * 31 + number as u64) * 0x9E3779B97F4A7C15 ^ second as u64;
    // Without this, all the first parameters of the items would be in one list, with any name
    hash = (hash ^ hash >> 29) * 0xBF58476D1CE4E5B9;
    let mut i: usize = 0;
    while i < count as usize {
        hash = (hash ^ hash >> 29 ^ *parts.add(i) as u64) * 0xBF58476D1CE4E5B9;
        i += 1;
    }
    return TYPE_FIRST.add((hash >> 32) as usize % TYPE_LISTS);
}

// The parts are on STACK from start, and they are removed
unsafe fn new_type(type_kind: TypeKind, number: u32, second: u32, start: usize) -> u32 {
    let count = (STACK_COUNT - start) as u32;
    let list = type_list(type_kind, number, second, STACK.add(start), count);
    STACK_COUNT = start;
    let mut type_id = *list;
    while type_id != 0 {
        let type_info = type_(type_id);
        let is_same = type_info.kind == type_kind
            && type_info.subject == number
            && type_info.detail == second
            && type_info.count == count
            && same_parts(type_info.first, start, count);
        if is_same {
            return type_id;
        }
        type_id = type_info.next;
    }
    let mut has: u32 = match type_kind {
        TypeKind::Parameter => HAS_PARAMETER,
        TypeKind::Variable => HAS_VARIABLE,
        TypeKind::Projection => HAS_PROJECTION,
        TypeKind::Opaque | TypeKind::Computation => HAS_HIDDEN,
        _ => 0,
    };
    type_id = free_type(count);
    let first = type_(type_id).first;
    let mut i: usize = 0;
    while i < count as usize {
        let part_type = *STACK.add(start + i);
        *PARTS.add(first as usize + i) = part_type;
        has |= type_(part_type).has;
        i += 1;
    }
    *type_(type_id) = Type {
        kind: type_kind,
        subject: number,
        detail: second,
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

unsafe fn simple_type(type_kind: TypeKind, left: u32, second: u32) -> u32 {
    return new_type(type_kind, left, second, STACK_COUNT);
}

// A type with one part
unsafe fn type_of(type_kind: TypeKind, left: u32, inside: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(inside);
    return new_type(type_kind, left, 0, start);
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

// Replace the parameters: the one of place n is the part n of arguments
unsafe fn replace_parameters(type_id: u32, arguments: u32) -> u32 {
    if type_(type_id).has & HAS_PARAMETER == 0 {
        return type_id;
    }
    let type_kind = type_(type_id).kind;
    let old = type_(type_id).subject;
    if type_kind == TypeKind::Parameter {
        return if old < type_(arguments).count {
            type_part(arguments, old)
        } else {
            type_id
        };
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(replace_parameters(type_part(type_id, i), arguments));
        i += 1;
    }
    return new_type(type_kind, old, type_(type_id).detail, start);
}

// If a type has the parameter with this number, that replace would change
unsafe fn uses_parameter(type_id: u32, number: u32) -> bool {
    if type_(type_id).has & HAS_PARAMETER == 0 {
        return false;
    }
    if type_(type_id).kind == TypeKind::Parameter {
        return type_(type_id).subject == number;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if uses_parameter(type_part(type_id, i), number) {
            return true;
        }
        i += 1;
    }
    return false;
}

// Parameters of the items. An item is known by its tree. In its Generics, other is
// the impl or trait around, value is the place of the first parameter and rest is
// the count of parameters with the ones around

unsafe fn has_generics(kind: Node) -> bool {
    return match kind {
        Node::Function
        | Node::Constant
        | Node::TypeAlias
        | Node::Struct
        | Node::Union
        | Node::Enum
        | Node::Trait
        | Node::TraitAlias
        | Node::Impl => true,
        _ => false,
    };
}

// Generics of an item, or 0
unsafe fn item_generics(item: u32) -> u32 {
    let is_field = item != 0 && tree(item).kind == Node::Field;
    if is_field {
        return item_generics(tree(item).rest);
    }
    let can_have_generics = item != 0 && has_generics(tree(item).kind);
    return if can_have_generics {
        child(item, ITEM_GENERICS)
    } else {
        0
    };
}

unsafe fn outside_item(item: u32) -> u32 {
    let generics = item_generics(item);
    return if generics == 0 {
        0
    } else {
        tree(generics).other
    };
}

unsafe fn parameters_count(item: u32) -> u32 {
    let generics = item_generics(item);
    return if generics == 0 {
        0
    } else {
        tree(generics).rest
    };
}

// Value of a constant or of a static, default value of a field, or 0
unsafe fn constant_value(tree_id: u32) -> u32 {
    let place = match tree(tree_id).kind {
        Node::Constant => CONSTANT_VALUE,
        Node::Static => STATIC_VALUE,
        Node::Field => FIELD_DEFAULT,
        _ => return 0,
    };
    let value_tree = child(tree_id, place);
    return if tree(value_tree).kind == Node::Nothing {
        0
    } else {
        value_tree
    };
}

// Write in each field of a type which type has it
unsafe fn link_fields(tree_id: u32, item: u32) {
    let mut current = tree(tree_id).first;
    while current != 0 {
        let kind = tree(current).kind;
        if kind == Node::Field {
            tree(current).rest = item;
        }
        let has_fields = kind == Node::Fields || kind == Node::Variant;
        if has_fields {
            link_fields(current, item);
        }
        current = tree(current).next;
    }
}

// owner is the impl or the trait of the item t, or 0. impl_around is the closest one,
// also when t is inside a function
unsafe fn number_items(tree_id: u32, owner: u32, impl_around: u32) {
    let kind = tree(tree_id).kind;
    let mut inside: u32 = 0;
    let mut closest = impl_around;
    if has_generics(kind) {
        number_parameters(tree_id, owner);
        let has_own_items = kind == Node::Impl || kind == Node::Trait;
        if has_own_items {
            inside = tree_id;
            closest = tree_id;
        }
        if kind == Node::Trait {
            add_members(tree_id, tree_id);
        }
        let is_type = kind == Node::Struct || kind == Node::Union || kind == Node::Enum;
        if is_type {
            link_fields(tree_id, tree_id);
        }
        if kind == Node::Impl {
            *IMPL_TREES.add(IMPL_TREES_COUNT as usize) = tree_id;
            IMPL_TREES_COUNT += 1;
        }
        let has_body =
            kind == Node::Function && tree(child(tree_id, FUNCTION_BODY)).kind == Node::Block;
        if has_body {
            *FUNCTIONS.add(FUNCTIONS_COUNT as usize) = tree_id;
            FUNCTIONS_COUNT += 1;
        }
    }
    if constant_value(tree_id) != 0 {
        *CONSTANTS.add(CONSTANTS_COUNT as usize) = tree_id;
        CONSTANTS_COUNT += 1;
    }
    if kind == Node::Items {
        inside = owner;
    }
    let block_module = if kind == Node::Block {
        tree(tree_id).other
    } else {
        0
    };
    if block_module != 0 {
        definition(block_module).impl_around = impl_around;
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        number_items(current, inside, closest);
        current = tree(current).next;
    }
}

unsafe fn number_parameters(item: u32, owner: u32) {
    let generics = child(item, ITEM_GENERICS);
    let mut number = parameters_count(owner);
    // Self
    let has_self = tree(item).kind == Node::Trait || tree(item).kind == Node::TraitAlias;
    if has_self {
        number += 1;
    }
    tree(generics).other = owner;
    tree(generics).value = number;
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            tree(parameter).other = number;
            number += 1;
        }
        parameter = tree(parameter).next;
    }
    if tree(item).kind == Node::Function {
        number = number_impl(child(item, FUNCTION_PARAMETERS), number);
    }
    tree(generics).rest = number;
}

// impl Trait in the parameters of a function is one more parameter. The value of
// the TypeImpl is its place + 1
unsafe fn number_impl(tree_id: u32, first: u32) -> u32 {
    let mut number = first;
    if tree(tree_id).kind == Node::TypeImpl {
        number += 1;
        tree(tree_id).value = number;
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        number = number_impl(current, number);
        current = tree(current).next;
    }
    return number;
}

// The parameters themselves, as arguments
unsafe fn push_own_parameters(item: u32) {
    let generics = item_generics(item);
    if generics == 0 {
        return;
    }
    push_own_parameters(tree(generics).other);
    let kind = tree(item).kind;
    let has_self = kind == Node::Trait || kind == Node::TraitAlias;
    if has_self {
        push_type(simple_type(TypeKind::Parameter, 0, K_SELF_TYPE));
    }
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            push_type(parameter_as_type(parameter));
        }
        parameter = tree(parameter).next;
    }
    if kind == Node::Function {
        push_impl_parameters(child(item, FUNCTION_PARAMETERS));
    }
}

unsafe fn push_impl_parameters(tree_id: u32) {
    if tree(tree_id).kind == Node::TypeImpl {
        let hidden_parameter = simple_type(TypeKind::Parameter, tree(tree_id).value - 1, K_IMPL);
        push_type(hidden_parameter);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        push_impl_parameters(current);
        current = tree(current).next;
    }
}

// A Tuple with the parameters of an item
unsafe fn own_parameters(item: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(item);
    return new_type(TypeKind::Tuple, 0, 0, start);
}

// Type of a struct, union or enum in its own code
unsafe fn own_type(meaning: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(definition(meaning).tree);
    return new_type(TypeKind::Named, meaning, 0, start);
}

// From trees to types. item is the item where the tree is

// The type that is written in a tree
unsafe fn type_from(tree_id: u32, item: u32) -> u32 {
    let node = tree(tree_id);
    let start = STACK_COUNT;
    match node.kind {
        Node::TypePath => return path_type(node.first, item),
        Node::TypeReference => {
            return type_of(
                TypeKind::Reference,
                node.flags & FLAG_MUT,
                type_from(child(tree_id, REFERENCE_TARGET), item),
            )
        }
        Node::TypePointer => {
            return type_of(
                TypeKind::Pointer,
                node.flags & FLAG_MUT,
                type_from(node.first, item),
            )
        }
        Node::TypeSlice => return type_of(TypeKind::Slice, 0, type_from(node.first, item)),
        Node::TypeArray => {
            push_type(type_from(node.first, item));
            let length = child(tree_id, ARRAY_LENGTH);
            let length_type = constant_from(length, item, primitive_type(K_USIZE));
            push_type(length_type);
            return new_type(TypeKind::Array, 0, 0, start);
        }
        Node::TypeTuple => {
            push_types(node.first, item);
            return new_type(TypeKind::Tuple, 0, 0, start);
        }
        Node::TypeParen => return type_from(node.first, item),
        Node::TypeBinder => return type_from(child(tree_id, BINDER_TYPE), item),
        Node::TypeFunction => {
            let parameters = child(tree_id, POINTER_PARAMETERS);
            let mut parameter = tree(parameters).first;
            while parameter != 0 {
                let parameter_type = type_from(child(parameter, PARAMETER_TYPE), item);
                push_type(parameter_type);
                parameter = tree(parameter).next;
            }
            push_type(result_from(tree(parameters).next, item));
            return new_type(
                TypeKind::FunctionPointer,
                node.flags & FLAG_UNSAFE,
                abi_name(tree_id),
                start,
            );
        }
        Node::TypeNever => return NEVER,
        Node::TypeImpl => {
            if node.value != 0 {
                return simple_type(TypeKind::Parameter, node.value - 1, K_IMPL);
            }
            node.other = item;
            push_own_parameters(item);
            return new_type(TypeKind::Opaque, tree_id, 0, start);
        }
        Node::TypeDyn => return dyn_type(node.first, item),
        Node::TypePattern => {
            return type_of(TypeKind::Pattern, tree_id, type_from(node.first, item))
        }
        _ => return UNKNOWN,
    }
}

unsafe fn push_types(first: u32, item: u32) {
    let mut current = first;
    while current != 0 {
        push_type(type_from(current, item));
        current = tree(current).next;
    }
}

unsafe fn result_from(tree_id: u32, item: u32) -> u32 {
    return if tree(tree_id).kind == Node::Nothing {
        UNIT
    } else {
        type_from(tree_id, item)
    };
}

// Name of the text after extern, 0 for Rust
unsafe fn abi_name(tree_id: u32) -> u32 {
    let node = tree(tree_id);
    if node.flags & FLAG_EXTERN == 0 {
        return 0;
    }
    if node.other == 0 {
        return name_number(b"C");
    }
    let text = token_text(token(node.other as usize));
    let name = name_number(&text[1..text.len() - 1]);
    return if name == name_number(b"Rust") {
        0
    } else {
        name
    };
}

unsafe fn is_trait(meaning: u32) -> bool {
    return definition(meaning).kind == Def::Trait || definition(meaning).kind == Def::TraitAlias;
}

// The Path of a bound, or 0 for a lifetime. A path can have the kind QualifiedPath,
// but not in a bound
unsafe fn bound_path(bound: u32) -> u32 {
    let is_not_required =
        tree(bound).kind != Node::TraitBound || tree(bound).flags & (FLAG_MAYBE | FLAG_NOT) != 0;
    if is_not_required {
        return 0;
    }
    return child(bound, BOUND_PATH);
}

// Order of the parts of Dyn
unsafe fn is_after(left: u32, second: u32) -> bool {
    let type_info = type_(left);
    let other_info = type_(second);
    let is_in_order = type_info.kind != TypeKind::TraitUse
        || other_info.kind != TypeKind::TraitUse
        || type_info.subject <= other_info.subject;
    if is_in_order {
        return false;
    }
    return tree(definition(type_info.subject).tree).flags
        & tree(definition(other_info.subject).tree).flags
        & FLAG_AUTO
        != 0;
}

// The trait, with the first ones of these arguments
unsafe fn use_of_trait(trait_tree: u32, arguments: u32) -> u32 {
    let start = STACK_COUNT;
    let count = parameters_count(trait_tree);
    let mut i: u32 = 0;
    while i < count {
        push_type(type_part(arguments, i));
        i += 1;
    }
    return new_type(TypeKind::TraitUse, tree(trait_tree).other, 0, start);
}

// Like Send, a trait that the compiler gives to a type when all its parts have it
unsafe fn is_auto_trait(meaning: u32) -> bool {
    let trait_tree = definition(meaning).tree;
    return tree(trait_tree).flags & FLAG_AUTO != 0;
}

unsafe fn push_dyn_bounds(bounds: u32, item: u32, are_auto: bool) {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        let is_wanted = path != 0 && is_auto_trait(tree(path).other) == are_auto;
        if is_wanted {
            push_type(trait_use(path, 0, item));
            push_equal(path, item);
        }
        bound = tree(bound).next;
    }
}

unsafe fn dyn_type(bounds: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    // The traits like Send are at the end, sorted
    push_dyn_bounds(bounds, item, false);
    push_dyn_bounds(bounds, item, true);
    // Send + Sync and Sync + Send are the same type
    let mut i = start + 1;
    while i < STACK_COUNT {
        let mut place = i;
        while place > start && is_after(*STACK.add(place - 1), *STACK.add(place)) {
            let other = *STACK.add(place);
            *STACK.add(place) = *STACK.add(place - 1);
            *STACK.add(place - 1) = other;
            place -= 1;
        }
        i += 1;
    }
    return new_type(TypeKind::Dyn, 0, 0, start);
}

// Name = type in the arguments of the path of a trait
unsafe fn push_equal(path: u32, item: u32) {
    let arguments = tree(tree(path).last).first;
    let meaning = tree(path).other;
    if tree(arguments).kind == Node::ParenArguments {
        let output = trait_name(meaning, K_OUTPUT);
        let result = result_from(child(arguments, PARENTHESES_RESULT), item);
        push_type(type_of(TypeKind::Equal, output, result));
        return;
    }
    let mut argument = tree(arguments).first;
    while argument != 0 {
        let is_exact = tree(argument).kind == Node::Constraint
            && tree(child(argument, CONSTRAINT_VALUE)).kind != Node::Bounds;
        if is_exact {
            let given = argument_from(child(argument, CONSTRAINT_VALUE), item, 0);
            let name = trait_name(meaning, tree(argument).value);
            push_type(type_of(TypeKind::Equal, name, given));
        }
        argument = tree(argument).next;
    }
}

// The type Name of a trait or of the traits that it needs, or 0
unsafe fn trait_name(meaning: u32, name: u32) -> u32 {
    let binding = find_binding(meaning, TYPES, name);
    if binding != 0 {
        return bound_definition(binding);
    }
    let tree_id = definition(meaning).tree;
    let found = bounds_name(child(tree_id, TRAIT_BOUNDS), name);
    if found != 0 {
        return found;
    }
    let mut predicate = tree(child(tree_id, TRAIT_WHERE)).first;
    while predicate != 0 {
        let is_about_self = is_self_path(child(predicate, PREDICATE_TYPE));
        if is_about_self {
            let found = bounds_name(child(predicate, PREDICATE_BOUNDS), name);
            if found != 0 {
                return found;
            }
        }
        predicate = tree(predicate).next;
    }
    return 0;
}

// The same for the traits in Bounds
unsafe fn bounds_name(bounds: u32, name: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        if path != 0 {
            let found = trait_name(tree(path).other, name);
            if found != 0 {
                return found;
            }
        }
        bound = tree(bound).next;
    }
    return 0;
}

unsafe fn is_self_path(tree_id: u32) -> bool {
    let is_other_type =
        tree(tree_id).kind != Node::TypePath || tree(tree(tree_id).first).kind != Node::Path;
    if is_other_type {
        return false;
    }
    let path = tree(tree(tree_id).first);
    return path.value == MEANS_SELF && path.rest == 0;
}

// The trait of a path with its arguments. self_type is 0 in dyn Trait
unsafe fn trait_use(path: u32, self_type: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    let meaning = tree(path).other;
    if self_type != 0 {
        push_type(self_type);
    }
    push_arguments(
        definition(meaning).tree,
        tree(path).last,
        start,
        self_type == 0,
        item,
    );
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// wanted_type is the type of the parameter, if it is a constant and if it is known
unsafe fn argument_from(tree_id: u32, item: u32, wanted_type: u32) -> u32 {
    return if is_type(tree(tree_id).kind) {
        type_from(tree_id, item)
    } else {
        constant_from(tree_id, item, wanted_type)
    };
}

fn is_type(kind: Node) -> bool {
    return kind as u32 >= Node::TypePath as u32 && kind as u32 <= Node::TypePattern as u32;
}

// Push the arguments of a segment for the parameters of an item, without the ones
// of the item around. The arguments that are not written have a default type, that
// can use the arguments from start. without_self is for dyn Trait: there is no Self
unsafe fn push_arguments(target: u32, segment: u32, start: usize, without_self: bool, item: u32) {
    let generics = item_generics(target);
    if generics == 0 {
        return;
    }
    let list = tree(segment).first;
    if tree(list).kind == Node::ParenArguments {
        // Fn(A, B)
        let types = STACK_COUNT;
        if tree(list).flags & FLAG_REST == 0 {
            let first_type = tree(tree(list).first).first;
            push_types(first_type, item);
        }
        push_type(new_type(TypeKind::Tuple, 0, 0, types));
        return;
    }
    let is_written = tree(list).kind == Node::GenericArguments;
    // The arguments are types, also in a value
    let in_value = IN_VALUE;
    IN_VALUE = in_value && !is_written;
    let mut argument = if is_written { tree(list).first } else { 0 };
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            while argument != 0 && tree(argument).kind == Node::Lifetime {
                argument = tree(argument).next;
            }
            let is_argument = argument != 0 && tree(argument).kind != Node::Constraint;
            if is_argument {
                let wanted_type = constant_parameter_type(parameter, target);
                push_type(argument_from(argument, item, wanted_type));
                argument = tree(argument).next;
            } else {
                push_type(default_argument(target, parameter, start, without_self));
            }
        }
        parameter = tree(parameter).next;
    }
    IN_VALUE = in_value;
}

// The type usize of const N: usize, 0 for a parameter that is a type
unsafe fn constant_parameter_type(parameter: u32, item: u32) -> u32 {
    if tree(parameter).kind != Node::ConstParameter {
        return 0;
    }
    return type_from(tree(parameter).first, item);
}

// In a value, Vec::new() does not use the default types, but Vec::<u8>::new() does
static mut IN_VALUE: bool = false;

unsafe fn default_argument(target: u32, parameter: u32, start: usize, without_self: bool) -> u32 {
    let tree_id = child(parameter, PARAMETER_DEFAULT);
    let must_be_inferred = IN_VALUE || tree(tree_id).kind == Node::Nothing;
    if must_be_inferred {
        return UNKNOWN;
    }
    let end = STACK_COUNT;
    let known = if tree(parameter).kind == Node::ConstParameter {
        constant_from(tree_id, target, constant_parameter_type(parameter, target))
    } else {
        type_from(tree_id, target)
    };
    if type_(known).has & HAS_PARAMETER == 0 {
        return known;
    }
    if without_self {
        push_type(UNKNOWN);
    }
    let mut i = start;
    while i < end {
        push_type(*STACK.add(i));
        i += 1;
    }
    let arguments = new_type(TypeKind::Tuple, 0, 0, end);
    return replace_parameters(known, arguments);
}

// <T as Trait>::Name
unsafe fn qualified_type(path_tree: u32, item: u32) -> u32 {
    let base = type_from(tree(path_tree).first, item);
    let segment = tree(path_tree).last;
    let mut after = tree(segment).first;
    let mut own_name = tree(path_tree).value;
    if own_name == 0 {
        return named_types(base, after, item);
    }
    while own_name > 1 {
        after = tree(after).next;
        own_name -= 1;
    }
    // The last segment of the trait has its arguments
    let start = STACK_COUNT;
    let name = tree(after).next;
    let parent = definition(tree(segment).other).parent;
    let tree_id = definition(parent).tree;
    push_type(base);
    push_arguments(tree_id, after, start, false, item);
    let item_tree = definition(tree(segment).other).tree;
    push_arguments(item_tree, name, start, false, item);
    let first = new_type(TypeKind::Projection, tree(segment).other, 0, start);
    return named_types(first, tree(name).next, item);
}

// The last step that belongs to the item of the path. The steps after it are names inside a type
unsafe fn last_type_step(path_tree: u32) -> u32 {
    let mut count = children_count(path_tree);
    let mut last = tree(path_tree).first;
    while count > tree(path_tree).rest + 1 {
        last = tree(last).next;
        count -= 1;
    }
    return last;
}

// The type of a path, like Vec<u8>, Self::Item or <T as Trait>::Name
unsafe fn path_type(path_tree: u32, item: u32) -> u32 {
    if tree(path_tree).kind == Node::QualifiedPath {
        return qualified_type(path_tree, item);
    }
    let node = tree(path_tree);
    let last = last_type_step(path_tree);
    let mut base = UNKNOWN;
    let mut after = tree(last).next;
    if node.value == MEANS_PARAMETER {
        let generics = tree(node.other);
        base = simple_type(TypeKind::Parameter, generics.other, generics.value);
    } else if node.value == MEANS_SELF {
        base = self_type(node.other);
        let is_self_in_trait_impl = after != 0 && tree(node.other).kind == Node::Impl;
        if is_self_in_trait_impl {
            // Self::Name in the impl of a trait
            let trait_use_id = impl_trait(node.other);
            let meaning = if trait_use_id == 0 {
                0
            } else {
                trait_name(type_(trait_use_id).subject, tree(after).value)
            };
            if meaning != 0 {
                base = projection(climb(trait_use_id, meaning), meaning, after, item);
                after = tree(after).next;
            }
        }
    } else if node.value == MEANS_DEFINITION {
        base = definition_type(node.other, last, item);
    }
    return named_types(base, after, item);
}

// By tree of an impl: its type, 0 if it is not known now
static mut IMPL_TYPES: *mut u32 = 0 as *mut u32;

unsafe fn impl_type(tree_id: u32) -> u32 {
    let known_type = &mut *IMPL_TYPES.add(tree_id as usize);
    if *known_type == 0 {
        *known_type = type_from(child(tree_id, IMPL_TYPE), tree_id);
    }
    return *known_type;
}

// The type Self inside an item
unsafe fn self_type(tree_id: u32) -> u32 {
    let kind = tree(tree_id).kind;
    if kind == Node::Impl {
        return impl_type(tree_id);
    }
    let is_in_trait = kind == Node::Trait || kind == Node::TraitAlias;
    if is_in_trait {
        return simple_type(TypeKind::Parameter, 0, K_SELF_TYPE);
    }
    return own_type(tree(tree_id).other);
}

// The trait of an impl with its arguments, or 0
unsafe fn impl_trait(tree_id: u32) -> u32 {
    let name = child(tree_id, IMPL_TRAIT);
    if tree(name).kind == Node::Nothing {
        return 0;
    }
    return trait_use(tree(name).first, impl_type(tree_id), tree_id);
}

unsafe fn definition_type(meaning: u32, segment: u32, item: u32) -> u32 {
    let info = definition(meaning);
    let start = STACK_COUNT;
    match info.kind {
        Def::Primitive => return primitive_type(info.name),
        Def::ForeignType => return simple_type(TypeKind::Named, meaning, 0),
        Def::Struct | Def::Union | Def::Enum => {
            push_arguments(info.tree, segment, start, false, item);
            return new_type(TypeKind::Named, meaning, 0, start);
        }
        Def::TypeAlias => {
            push_arguments(info.tree, segment, start, false, item);
            let arguments = new_type(TypeKind::Tuple, 0, 0, start);
            return replace_parameters(aliased_type(info.tree), arguments);
        }
        // Trait without dyn
        Def::Trait | Def::TraitAlias => return UNKNOWN,
        _ => return UNKNOWN,
    }
}

// base::A::B, where A is the type of a trait
unsafe fn named_types(base: u32, first: u32, item: u32) -> u32 {
    let mut type_id = base;
    let mut step = first;
    while step != 0 {
        let trait_use_id = find_bound(type_id, tree(step).value, item);
        if trait_use_id == 0 {
            return UNKNOWN;
        }
        let name = trait_name(type_(trait_use_id).subject, tree(step).value);
        type_id = projection(trait_use_id, name, step, item);
        step = tree(step).next;
    }
    return type_id;
}

// <Self as Trait>::Name from the use of the trait
unsafe fn projection(trait_use_id: u32, meaning: u32, segment: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(trait_use_id);
    push_arguments(definition(meaning).tree, segment, start, false, item);
    return new_type(TypeKind::Projection, meaning, 0, start);
}

// From the use of a trait, find the trait that defines d
unsafe fn climb(trait_use_id: u32, meaning: u32) -> u32 {
    let wanted = definition(meaning).parent;
    if type_(trait_use_id).subject == wanted {
        return trait_use_id;
    }
    let tree_id = definition(type_(trait_use_id).subject).tree;
    let mut found = climb_bounds(child(tree_id, TRAIT_BOUNDS), trait_use_id, meaning);
    let mut predicate = tree(child(tree_id, TRAIT_WHERE)).first;
    while predicate != 0 && found == 0 {
        let is_about_self = is_self_path(child(predicate, PREDICATE_TYPE));
        if is_about_self {
            found = climb_bounds(child(predicate, PREDICATE_BOUNDS), trait_use_id, meaning);
        }
        predicate = tree(predicate).next;
    }
    return found;
}

unsafe fn climb_bounds(bounds: u32, trait_use_id: u32, meaning: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        let is_bound_of_trait =
            path != 0 && trait_name(tree(path).other, definition(meaning).name) == meaning;
        if is_bound_of_trait {
            let tree_id = definition(type_(trait_use_id).subject).tree;
            let next = trait_use(
                path,
                simple_type(TypeKind::Parameter, 0, K_SELF_TYPE),
                tree_id,
            );
            return climb(replace_parameters(next, trait_use_id), meaning);
        }
        bound = tree(bound).next;
    }
    return 0;
}

// The trait that gives the type Name of t, from the bounds that are true in an item
unsafe fn find_bound(type_id: u32, name: u32, item: u32) -> u32 {
    let type_kind = type_(type_id).kind;
    let mut owner = item;
    while owner != 0 {
        let trait_use_id = item_bound(type_id, name, owner);
        if trait_use_id != 0 {
            return trait_use_id;
        }
        owner = outside_item(owner);
    }
    if type_kind == TypeKind::Projection {
        // type Name: Trait
        let info = definition(type_(type_id).subject);
        let own = own_projection(type_(type_id).subject);
        let trait_use_id = bounds_with(child(info.tree, ALIAS_BOUNDS), own, name, info.tree);
        if trait_use_id != 0 {
            return replace_parameters(trait_use_id, type_id);
        }
    }
    if type_kind == TypeKind::Opaque {
        let bounds = tree(type_(type_id).subject).first;
        return bounds_with(bounds, type_id, name, item);
    }
    return 0;
}

unsafe fn own_projection(meaning: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(definition(meaning).tree);
    return new_type(TypeKind::Projection, meaning, 0, start);
}

unsafe fn bounds_with(bounds: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        if path != 0 {
            let meaning = trait_name(tree(path).other, name);
            if meaning != 0 {
                return climb(trait_use(path, type_id, item), meaning);
            }
        }
        bound = tree(bound).next;
    }
    return 0;
}

// In <T: Bounds>
unsafe fn generics_bound(generics: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        let is_bound_of_name = tree(parameter).kind == Node::TypeParameter
            && tree(parameter).other == type_(type_id).subject;
        if is_bound_of_name {
            let trait_use_id = bounds_with(tree(parameter).first, type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        parameter = tree(parameter).next;
    }
    return 0;
}

// In where T: Bounds
unsafe fn where_bound(clause: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut predicate = tree(clause).first;
    while predicate != 0 {
        let is_bound_of_type = can_be(child(predicate, PREDICATE_TYPE), type_id)
            && type_from(child(predicate, PREDICATE_TYPE), item) == type_id;
        if is_bound_of_type {
            let trait_use_id = bounds_with(child(predicate, PREDICATE_BOUNDS), type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        predicate = tree(predicate).next;
    }
    return 0;
}

// Find a trait with this name in the bounds of t: Name in T::Name comes from T: Trait
unsafe fn item_bound(type_id: u32, name: u32, item: u32) -> u32 {
    let generics = item_generics(item);
    if generics == 0 {
        return 0;
    }
    let kind = tree(item).kind;
    if type_(type_id).kind == TypeKind::Parameter {
        let is_self_in_trait = kind == Node::Trait && type_(type_id).subject == 0;
        if is_self_in_trait {
            let meaning = trait_name(tree(item).other, name);
            if meaning != 0 {
                let start = STACK_COUNT;
                push_own_parameters(item);
                return climb(
                    new_type(TypeKind::TraitUse, tree(item).other, 0, start),
                    meaning,
                );
            }
        }
        let trait_use_id = generics_bound(generics, type_id, name, item);
        if trait_use_id != 0 {
            return trait_use_id;
        }
        let is_impl_argument = kind == Node::Function && type_(type_id).detail == K_IMPL;
        if is_impl_argument {
            let trait_use_id = impl_bound(child(item, FUNCTION_PARAMETERS), type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
    }
    let mut clause = tree(item).first;
    while clause != 0 {
        if tree(clause).kind == Node::Where {
            let trait_use_id = where_bound(clause, type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        clause = tree(clause).next;
    }
    return 0;
}

unsafe fn impl_bound(tree_id: u32, wanted: u32, name: u32, item: u32) -> u32 {
    let is_wanted =
        tree(tree_id).kind == Node::TypeImpl && tree(tree_id).value == type_(wanted).subject + 1;
    if is_wanted {
        return bounds_with(tree(tree_id).first, wanted, name, item);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        let trait_use_id = impl_bound(current, wanted, name, item);
        if trait_use_id != 0 {
            return trait_use_id;
        }
        current = tree(current).next;
    }
    return 0;
}

// If the type in a Where can be t. To know T::A, the bounds of T are needed, and it
// must not start again with T::A
unsafe fn can_be(tree_type: u32, type_id: u32) -> bool {
    if tree(tree_type).kind != Node::TypePath {
        return type_(type_id).kind != TypeKind::Parameter
            && type_(type_id).kind != TypeKind::Projection
            && is_type(tree(tree_type).kind);
    }
    let path = tree(tree_type).first;
    let is_long = tree(path).kind == Node::QualifiedPath || tree(path).rest > 0;
    let meaning = tree(path).other;
    let is_named_type = !is_long
        && (is_path_to(tree(path), Def::Struct)
            || is_path_to(tree(path), Def::Enum)
            || is_path_to(tree(path), Def::Union));
    if is_named_type {
        return type_(type_id).kind == TypeKind::Named && type_(type_id).subject == meaning;
    }
    if type_(type_id).kind == TypeKind::Parameter {
        return !is_long;
    }
    let is_short = type_(type_id).kind != TypeKind::Projection || !is_long;
    if is_short {
        return !is_long;
    }
    return tree(tree(path).last).value == definition(type_(type_id).subject).name
        || tree(path).kind == Node::QualifiedPath;
}

// Constants in types: a number, a parameter or a value that is not computed yet

// Part of a wide number
const UPPER_NUMBER: u32 = 0;
const LARGEST_I8: u64 = 127;
// The sum and the product of two numbers up to this one have at most 63 bits
const SMALL_NUMBER: u64 = 0x7fffffff;

// A number has no sign here: -1_i8 is 255
unsafe fn number_type(low: u64) -> u32 {
    return simple_type(TypeKind::Number, low as u32, (low >> 32) as u32);
}

// If the upper 64 bits of a u128 or an i128 are not 0, they are a part of the type
unsafe fn wide_number(low: u64, high: u64) -> u32 {
    if high == 0 {
        return number_type(low);
    }
    let start = STACK_COUNT;
    push_type(number_type(high));
    return new_type(TypeKind::Number, low as u32, (low >> 32) as u32, start);
}

// -value in a type that has size bytes
unsafe fn negative_number(value: u64, size: u64) -> u32 {
    let low = 0 - value;
    if size < 8 {
        return number_type(low & (1 << size * 8) - 1);
    }
    let has_upper_bits = size == 16 && value != 0;
    return wide_number(low, if has_upper_bits { !0 } else { 0 });
}

// 0 if this operator is not done here, or if the result depends on the size of the numbers
unsafe fn computed_number(operator: u32, left: u64, right: u64) -> u32 {
    let is_small = left <= SMALL_NUMBER && right <= SMALL_NUMBER;
    if !is_small {
        return 0;
    }
    if operator == operator_made_of(b'+', 0, 0) {
        return number_type(left + right);
    }
    let is_positive_difference = operator == operator_made_of(b'-', 0, 0) && left >= right;
    if is_positive_difference {
        return number_type(left - right);
    }
    if operator == operator_made_of(b'*', 0, 0) {
        return number_type(left * right);
    }
    let is_division = operator == operator_made_of(b'/', 0, 0) && right != 0;
    if is_division {
        return number_type(left / right);
    }
    let is_shift_left = operator == operator_made_of(b'<', b'<', 0) && right < 32;
    if is_shift_left {
        return number_type(left << right);
    }
    return 0;
}

// The size in size_of::<u32>(), 0 if it is another call or a type with fields
unsafe fn size_of_call(call: u32, item: u32) -> u64 {
    let function = tree(tree(call).first);
    if function.kind != Node::ValuePath {
        return 0;
    }
    let path = tree(function.first);
    if !is_path_to(path, Def::Function) {
        return 0;
    }
    let is_size_of =
        is_core_trait(path.other) && same_text(definition_name(path.other), b"size_of");
    let arguments = tree(path.last).first;
    let has_type = is_size_of && tree(arguments).kind == Node::GenericArguments;
    if !has_type {
        return 0;
    }
    let type_id = type_from(tree(arguments).first, item);
    return if type_(type_id).kind == TypeKind::Primitive {
        primitive_size(type_(type_id).subject)
    } else {
        0
    };
}

// If a number that is not negative stays the same after "as" with this type
unsafe fn fits_everywhere(constant: u32, cast_type: u32, item: u32) -> bool {
    let to_type = type_from(cast_type, item);
    let has_large_type =
        type_(to_type).kind == TypeKind::Primitive && primitive_size(type_(to_type).subject) >= 8;
    return is_short_number(constant) && number_value(constant) <= LARGEST_I8 || has_large_type;
}

// The result of an operator between two constants, 0 if it is not known now
unsafe fn constant_operation(value_tree: u32, item: u32, wanted_type: u32) -> u32 {
    let node = tree(value_tree);
    let left_value = constant_from(node.first, item, wanted_type);
    let right_value = constant_from(child(value_tree, RIGHT_VALUE), item, wanted_type);
    let are_numbers = is_short_number(left_value) && is_short_number(right_value);
    if !are_numbers {
        return 0;
    }
    return computed_number(
        node.value,
        number_value(left_value),
        number_value(right_value),
    );
}

// A constant in a type. wanted_type is its type, 0 if nothing says it
unsafe fn constant_from(value_tree: u32, item: u32, wanted_type: u32) -> u32 {
    let node = tree(value_tree);
    match node.kind {
        Node::Paren => return constant_from(node.first, item, wanted_type),
        Node::Literal => {
            let token_info = token(node.value as usize);
            if token_info.kind == TokenKind::Integer {
                let value = integer_value(token_text(token_info));
                return wide_number(value.low, value.high);
            }
            if token_info.kind == TokenKind::Name {
                return number_type((token_info.value == K_TRUE) as u64);
            }
        }
        Node::BlockValue | Node::ConstBlock | Node::Block => {
            let inside = node.first;
            let is_only_value = inside != 0 && tree(inside).next == 0 && node.other == 0;
            if is_only_value {
                return constant_from(inside, item, wanted_type);
            }
        }
        Node::StatementValue => return constant_from(node.first, item, wanted_type),
        Node::Cast => {
            let inside_value = constant_from(node.first, item, 0);
            let is_number = type_(inside_value).kind == TypeKind::Number;
            let is_the_same_after =
                is_number && fits_everywhere(inside_value, child(value_tree, CAST_TYPE), item);
            if is_the_same_after {
                return inside_value;
            }
        }
        Node::Unary => {
            let inside_value = constant_from(node.first, item, wanted_type);
            let is_negative_number = node.value == operator_made_of(b'-', 0, 0)
                && is_short_number(inside_value)
                && type_(wanted_type).kind == TypeKind::Primitive;
            if is_negative_number {
                let size = primitive_size(type_(wanted_type).subject);
                return negative_number(number_value(inside_value), size);
            }
        }
        Node::Binary => {
            let result = constant_operation(value_tree, item, wanted_type);
            if result != 0 {
                return result;
            }
        }
        Node::ValuePath => {
            let path = tree(node.first);
            if is_parameter_path(path) {
                return parameter_as_type(path.other);
            }
            if is_path_to(path, Def::Constant) {
                let constant = definition(path.other).tree;
                let constant_type = type_from(written_type(constant), constant);
                return constant_from(child(constant, CONSTANT_VALUE), constant, constant_type);
            }
        }
        Node::Call => {
            let size = size_of_call(value_tree, item);
            if size != 0 {
                return number_type(size);
            }
        }
        // Two::<_> and [u8; _]
        Node::TypeInfer | Node::AnyPlace => return UNKNOWN,
        _ => {}
    }
    let start = STACK_COUNT;
    push_own_parameters(item);
    set_item_of_value(value_tree, item);
    *VALUE_WANTS.add(value_tree as usize) = wanted_type;
    return new_type(TypeKind::Computation, value_tree, 0, start);
}

unsafe fn number_value(type_id: u32) -> u64 {
    return type_(type_id).subject as u64 | (type_(type_id).detail as u64) << 32;
}

// A number whose upper 64 bits are 0
unsafe fn is_short_number(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Number && type_(type_id).count == 0;
}

unsafe fn upper_value(type_id: u32) -> u64 {
    return if type_(type_id).count == 0 {
        0
    } else {
        number_value(type_part(type_id, UPPER_NUMBER))
    };
}

// Types of the parameters and of the result of a function

unsafe fn self_parameter_type(parameter: u32, item: u32) -> u32 {
    let node = tree(parameter);
    let written = child(parameter, PARAMETER_TYPE);
    if tree(written).kind != Node::Nothing {
        return type_from(written, item);
    }
    let type_id = self_type(outside_item(item));
    return if node.flags & FLAG_REF != 0 {
        type_of(TypeKind::Reference, node.flags & FLAG_MUT, type_id)
    } else {
        type_id
    };
}

unsafe fn parameter_type(parameter: u32, item: u32) -> u32 {
    return if tree(parameter).kind == Node::SelfParameter {
        self_parameter_type(parameter, item)
    } else {
        type_from(child(parameter, PARAMETER_TYPE), item)
    };
}

// A in const NAME: A, in static NAME: A, or in the field name: A
unsafe fn written_type(item: u32) -> u32 {
    let place = match tree(item).kind {
        Node::Constant => CONSTANT_TYPE,
        Node::Static => STATIC_TYPE,
        _ => FIELD_TYPE,
    };
    return child(item, place);
}

// The type T, for the parameter T in the source
unsafe fn parameter_as_type(parameter: u32) -> u32 {
    return simple_type(
        TypeKind::Parameter,
        tree(parameter).other,
        tree(parameter).value,
    );
}

// Type of the result, as the source of the function gives it
unsafe fn written_result(function: u32) -> u32 {
    return result_from(child(function, FUNCTION_RESULT), function);
}

// Type of a field of the struct type t
unsafe fn type_of_field(field: u32, type_id: u32) -> u32 {
    let written = type_from(child(field, FIELD_TYPE), type_tree(type_id));
    return replace_parameters(written, type_id);
}

// B in type A = B
unsafe fn aliased_type(alias: u32) -> u32 {
    return type_from(child(alias, ALIAS_TYPE), alias);
}

unsafe fn first_parameter(function: u32) -> u32 {
    let parameters = child(function, FUNCTION_PARAMETERS);
    return tree(parameters).first;
}
