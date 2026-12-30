// Copyright (C) 2026 Eugenio BAYE

// Intermediate code of a function, from its tree and the types of its values. Each
// instance has its own code, so all the types are known here
//
// The tree of a function has values inside values. The intermediate code is a flat list
// of small instructions (see code.rs). For "x = a + b * 2", the code is: write 2 in a new
// place, multiply b by this place, add a to the result, and copy the result to x.
//
// An instance is a function with real types. Vec<T>::push for T = u8 and for T = String
// are two instances, with two codes. An instance is made when something uses it.
//
// write_value(value_tree, target_place) writes the code that computes the value and puts it
// at this place of the frame. The frame is the part of the stack for one call of the function:
// a place is a number of bytes from its start. place(value_tree) does not read the value: it
// says where the value is, in a Slot, for example to write it or to take its address

const NO_PLACE: u32 = 0xffffffff;

// Where a value is
struct Slot {
    // The place in the frame has the address of the value, or the value itself
    is_address: bool,
    frame_place: u32,
    offset: u32,
    // Slot in the frame of the length or of the table of the methods, or NO_PLACE
    extra: u32,
    type_id: u32,
    // See drops.rs. 0 if the value is not from a variable
    path: u32,
    // Part of a variable of the function around, that is larger than what the closure has
    is_virtual: bool,
}

// Loop or block with a label, that break and continue can leave
struct Exit {
    tree: u32,
    label: u32,
    // Labels of the code
    next: u32,
    end: u32,
    // Where the value of break goes
    to: u32,
    // Count of the owned values outside
    mark: usize,
}

const LARGEST_FRAME: u64 = 0x40000000;
const ARGUMENTS_MAX: usize = 4096;

struct Builder {
    // End of the result and of the arguments in the frame
    arguments_end: u32,
    instance: u32,
    // Function, constant or static of the source: the function around for a closure
    item: u32,
    // Tuple of its arguments
    arguments: u32,
    // Tree of the closure, or 0
    closure: u32,
    // Slot in the frame of the address of the closure, or NO_PLACE
    captured: u32,
    result: u32,
    code: *mut Code,
    count: usize,
    top: u32,
    highest: u32,
    // By tree of the variable: its place in the frame + 1
    variables: *mut u32,
    // The variables that have a place
    used: *mut u32,
    used_count: usize,
    // Slot of the instruction of each label
    labels: *mut u32,
    labels_count: u32,
    exits: *mut Exit,
    exits_count: usize,
    // Label and result of the try block around, 0 if there is none
    try_label: u32,
    try_place: u32,
    try_type: u32,
    try_mark: usize,
    depths: Depths,
    // End in the frame of the values that live as long as the let around
    kept_top: u32,
    // See drops.rs
    paths: *mut Path,
    paths_count: u32,
    // By tree of the variable, or of the value for a temporary place
    roots: *mut u32,
    used_roots: *mut u32,
    used_roots_count: usize,
    owned: *mut Owned,
    owned_count: usize,
    flags_count: u32,
    has_new_flag: bool,
    is_binding: bool,
    // If the variables of the pattern already have their places
    has_variables: bool,
    // Slot that is 1 if the side of A | B that is bound now matched, NO_PLACE outside of one
    matched: u32,
    is_constant: bool,
    condition_mark: usize,
    // The value that is made, for the place of a panic
    site: u32,
    // Slot of the place that a #[track_caller] function receives, or NO_PLACE
    own_site: u32,
}

// A constant can need another function while a function is made: each level has its
// own memory
const WORKPLACES_MAX: usize = 32;
static mut WORKPLACES: [*mut u8; WORKPLACES_MAX] = [0 as *mut u8; WORKPLACES_MAX];
static mut LEVEL: usize = 0;
static mut ALL_CODE: *mut Code = 0 as *mut Code;
static mut ALL_CODE_COUNT: usize = 0;

// By value, 1 if a function uses the address of its value, that never changes
static mut IS_PROMOTED: *mut u8 = 0 as *mut u8;

unsafe fn is_promoted_value(value_tree: u32) -> bool {
    return *IS_PROMOTED.add(value_tree as usize) != 0;
}

unsafe fn set_is_promoted_value(value_tree: u32, is_true: bool) {
    *IS_PROMOTED.add(value_tree as usize) = is_true as u8;
}

unsafe fn are_fields_fixed(first: u32) -> bool {
    let mut field = first;
    while field != 0 {
        let can_change = tree(field).kind != Node::StructField || !is_fixed(tree(field).first);
        if can_change {
            return false;
        }
        field = tree(field).next;
    }
    return true;
}

// A type whose operators are not functions of the program
unsafe fn is_plain_type(type_id: u32) -> bool {
    return is_numeric(type_id) || is_primitive(type_id, K_BOOL) || is_primitive(type_id, K_CHAR);
}

// If one value can be used by all the runs of a function: nothing changes it or drops it
unsafe fn can_be_shared(type_id: u32) -> bool {
    let real_type = resolve_all_variables(type_id);
    let is_not_real = type_(real_type).has & HAS_PARAMETER != 0;
    if is_not_real {
        return true;
    }
    let finished_type = finish_type(real_type);
    return !layout_of(finished_type).has_cell && !needs_drop(finished_type);
}

// A type where only the parts of a value can change or have something to drop
unsafe fn depends_on_parts(type_id: u32) -> bool {
    if type_(type_id).kind != TypeKind::Named {
        return true;
    }
    let meaning = type_(type_id).subject;
    let is_special = is_core_type(meaning, b"UnsafeCell") || definition(meaning).kind == Def::Union;
    return !is_special && !has_drop(type_id);
}

// The same question as can_be_shared, for one value: an Option<String> has a String to drop,
// but its value None does not. This is the rule of Rust. arguments is 0 if they are not known
unsafe fn is_shared_value(value_tree: u32, arguments: u32) -> bool {
    let written_type = known_type_of(value_tree);
    let type_id = if arguments != 0 {
        concrete(resolve_all_variables(written_type), arguments)
    } else {
        resolve_all_variables(written_type)
    };
    if can_be_shared(type_id) {
        return true;
    }
    let node = tree(value_tree);
    match node.kind {
        Node::Paren | Node::Repeat => return is_shared_value(node.first, arguments),
        Node::Tuple | Node::Array => return are_shared_values(node.first, arguments),
        Node::StructValue => {
            return depends_on_parts(type_id)
                && are_shared_fields(tree(node.first).next, arguments);
        }
        Node::Call => {
            return depends_on_parts(type_id)
                && are_shared_values(tree(node.first).next, arguments);
        }
        Node::ValuePath => {
            let path = tree(node.first);
            if is_path_to(path, Def::Constructor) {
                return depends_on_parts(type_id);
            }
            if is_path_to(path, Def::Constant) {
                let constant = definition(path.other).tree;
                need_types(constant);
                return is_shared_value(child(constant, CONSTANT_VALUE), UNIT);
            }
        }
        _ => {}
    }
    return false;
}

unsafe fn are_shared_values(first: u32, arguments: u32) -> bool {
    let mut value_tree = first;
    while value_tree != 0 {
        if !is_shared_value(value_tree, arguments) {
            return false;
        }
        value_tree = tree(value_tree).next;
    }
    return true;
}

unsafe fn are_shared_fields(first: u32, arguments: u32) -> bool {
    let mut field = first;
    while field != 0 {
        let is_shared =
            tree(field).kind == Node::StructField && is_shared_value(tree(field).first, arguments);
        if !is_shared {
            return false;
        }
        field = tree(field).next;
    }
    return true;
}

unsafe fn is_literal_not_zero(value_tree: u32) -> bool {
    if tree(value_tree).kind != Node::Literal {
        return false;
    }
    let token_info = token(tree(value_tree).value as usize);
    return token_info.kind == TokenKind::Integer && integer_value(token_text(token_info)).low != 0;
}

// If the operator only computes: no function, no jump, and no division that can stop the program
unsafe fn is_operator_fixed(value_tree: u32) -> bool {
    let operator = tree(value_tree).value;
    let is_division =
        operator == operator_made_of(b'/', 0, 0) || operator == operator_made_of(b'%', 0, 0);
    let can_stop = is_division && !is_literal_not_zero(child(value_tree, RIGHT_VALUE));
    let has_jump =
        operator == operator_made_of(b'&', b'&', 0) || operator == operator_made_of(b'|', b'|', 0);
    return !can_stop && !has_jump && is_plain_type(known_type_of(tree(value_tree).first));
}

// If a value has only constants
unsafe fn is_fixed(value_tree: u32) -> bool {
    let node = tree(value_tree);
    match node.kind {
        Node::Literal => return true,
        Node::ValuePath => {
            let path = tree(node.first);
            let is_parameter = path.kind == Node::Path && path.value == MEANS_PARAMETER;
            return !is_variable_path(path) && (is_parameter || !is_path_to(path, Def::Static));
        }
        Node::Reference => {
            let is_mut = node.flags & FLAG_MUT != 0;
            return !is_mut && is_fixed(node.first) && is_shared_value(node.first, 0);
        }
        Node::ConstBlock => return true,
        Node::Paren | Node::Tuple | Node::Array | Node::StructField => {}
        Node::Unary => {
            let is_not_plain =
                node.value as u8 == b'*' || !is_plain_type(known_type_of(node.first));
            if is_not_plain {
                return false;
            }
        }
        Node::Binary => {
            if !is_operator_fixed(value_tree) {
                return false;
            }
        }
        Node::Cast | Node::Repeat => return is_fixed(node.first),
        Node::StructValue => {
            return are_fields_fixed(tree(node.first).next);
        }
        Node::Call => {
            let type_info = type_(known_type_of(node.first));
            let is_not_constructor =
                type_info.kind != TypeKind::FunctionItem || type_info.detail != 1;
            if is_not_constructor {
                return false;
            }
        }
        Node::Range => {
            let start = node.first;
            let end = child(value_tree, RIGHT_VALUE);
            let is_start_fixed = tree(start).kind == Node::Nothing || is_fixed(start);
            let is_end_fixed = tree(end).kind == Node::Nothing || is_fixed(end);
            return is_start_fixed && is_end_fixed;
        }
        _ => return false,
    }
    let mut current = node.first;
    while current != 0 {
        if !is_fixed(current) {
            return false;
        }
        current = tree(current).next;
    }
    return true;
}

// By item, 1 if its types are known
static mut IS_INFERRED: *mut u8 = 0 as *mut u8;

unsafe fn has_known_types(item: u32) -> bool {
    return *IS_INFERRED.add(item as usize) != 0;
}

unsafe fn set_has_known_types(item: u32, is_true: bool) {
    *IS_INFERRED.add(item as usize) = is_true as u8;
}

unsafe fn init_lower() {
    init_code();
    init_inline();
    init_shorten();
    init_layout();
    init_drops();
    SIDES = reserve_memory() as *mut u32;
    TABLES = reserve_memory() as *mut u64;
    ALL_CODE = reserve_large() as *mut Code;
    IS_INFERRED = reserve_memory();
    IS_PROMOTED = reserve_memory();
    FINISHED = reserve_memory() as *mut u32;
    VALUES_AT = reserve_memory() as *mut u64;
    SYMBOLS = reserve_memory() as *mut u32;
    collect_symbols(FUNCTIONS, FUNCTIONS_COUNT as usize);
    collect_symbols(CONSTANTS, CONSTANTS_COUNT as usize);
    LAST_TURN += 1;
    CONCRETE_TURN = LAST_TURN;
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

// Types without parameters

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

// Instance whose code is being made
static mut MAKING: u32 = 0;
// The last value that was looked at in its item
static mut MAKING_TREE: u32 = 0;

unsafe fn fail_type(message: &[u8], type_id: u32) {
    flush();
    put(message);
    put_type(type_id);
    if MAKING != 0 {
        put(b" in ");
        put(instance_name(MAKING));
    }
    put(b"\n");
    flush();
    let is_in_function = MAKING != 0 && instance_with_number(MAKING).kind == PLAIN;
    if is_in_function {
        let last = tree(MAKING_TREE);
        fail_at(
            token(last.token as usize).file,
            last.start as usize,
            b"this value",
        );
    }
    exit(1);
}

// Constants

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

// Which function

const FOUND: u32 = 0;
// Function that the compiler makes
const INTRINSIC: u32 = 1;
// Fn, FnMut or FnOnce of a function or a closure
const FUNCTION_TRAIT: u32 = 2;
const CLONE: u32 = 3;
const METHOD_OF_TABLE: u32 = 4;
// Function of another language, or that is written in no crate
const FOREIGN: u32 = 5;
// as_ptr or from_ptr of FnPtr: the result is the same address
const SAME_ADDRESS: u32 = 6;

// Answers of resolve
static mut RESOLVED: u32 = 0;
static mut RESOLVED_ITEM: u32 = 0;
static mut RESOLVED_ARGUMENTS: u32 = 0;

// The code of a trait function in an impl, or in a more general impl if this one does not
// write it. 0 if only the trait has it
unsafe fn member_of_impl(found: u32, trait_use_id: u32, function: u32) -> u32 {
    let kind = tree(function).kind;
    let name = tree(function).value;
    let member = impl_member(found, kind, name);
    if member != 0 {
        return member;
    }
    let other = impl_with_member(trait_use_id, kind, name);
    if other == 0 {
        return 0;
    }
    try_impl(other, trait_use_id);
    return impl_member(impl_with_number(other).tree, kind, name);
}

// Number of the places in a list, without ..
// .. in the places at the left of =
unsafe fn is_rest_place(value_tree: u32) -> bool {
    let is_range = tree(value_tree).kind == Node::Range;
    return is_range
        && tree(tree(value_tree).first).kind == Node::Nothing
        && tree(child(value_tree, RANGE_LAST)).kind == Node::Nothing;
}

unsafe fn places_count(first: u32) -> u32 {
    let mut count: u32 = 0;
    let mut current = first;
    while current != 0 {
        count += (tree(current).kind != Node::Range) as u32;
        current = tree(current).next;
    }
    return count;
}

// The function of a trait: find it in the impl for this type
unsafe fn choose_in_trait(type_id: u32, trait_tree: u32) {
    let function = type_(type_id).subject;
    let trait_use_id = use_of_trait(trait_tree, type_id);
    let answer = solve(trait_use_id);
    let found = FOUND_IMPL;
    let member = if found != 0 {
        member_of_impl(found, trait_use_id, function)
    } else {
        0
    };
    if member != 0 {
        if is_tracked(function) {
            set_is_tracked_method(member, true);
        }
        let start = STACK_COUNT;
        push_parts(FOUND_ARGUMENTS);
        push_after(type_id, parameters_count(trait_tree));
        let all = new_type(TypeKind::Tuple, 0, 0, start);
        RESOLVED_ARGUMENTS = finish_type(resolve_all_variables(all));
        RESOLVED_ITEM = member;
    }
    // The code is in the impl, or in the trait itself
    if found != 0 {
        return;
    }
    if answer == NO {
        fail_type(b"no impl for ", trait_use_id);
    }
    let is_in_dyn_table =
        type_(type_part(type_id, USE_SELF)).kind == TypeKind::Dyn && !has_own_code(function);
    if is_in_dyn_table {
        RESOLVED = METHOD_OF_TABLE;
        return;
    }
    let used_trait = tree(trait_tree).other;
    if !is_core_trait(used_trait) {
        return;
    }
    if is_function_trait(used_trait) {
        RESOLVED = FUNCTION_TRAIT;
    }
    let is_clone =
        definition(used_trait).name == K_DERIVE_CLONE && same_text(tree_name(function), b"clone");
    if is_clone {
        RESOLVED = CLONE;
    }
    let has_no_body = tree(child(function, FUNCTION_BODY)).kind != Node::Block;
    let is_same_address = definition(used_trait).name == K_FNPTR && has_no_body;
    if is_same_address {
        RESOLVED = SAME_ADDRESS;
    }
}

unsafe fn choose_function(type_id: u32) {
    let start = STACK_COUNT;
    push_parts(type_id);
    let arguments = new_type(TypeKind::Tuple, 0, 0, start);
    RESOLVED = FOUND;
    RESOLVED_ITEM = type_(type_id).subject;
    RESOLVED_ARGUMENTS = arguments;
    let owner = outside_item(RESOLVED_ITEM);
    let is_in_trait = owner != 0 && tree(owner).kind == Node::Trait;
    if is_in_trait {
        choose_in_trait(type_id, owner);
    }
    let function = RESOLVED_ITEM;
    let is_plain_function = tree(function).kind == Node::Function && RESOLVED == FOUND;
    if !is_plain_function {
        return;
    }
    let is_made_here = find_attribute(function, K_RUSTC_INTRINSIC) != 0 || is_drop_glue(function);
    let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
    if is_made_here {
        RESOLVED = INTRINSIC;
    } else if !has_body {
        RESOLVED = FOREIGN;
    }
}

// Functions and statics that the other languages see, by name
static mut SYMBOLS: *mut u32 = 0 as *mut u32;

unsafe fn tree_of_symbol(name: u32) -> u32 {
    return *SYMBOLS.add(name as usize);
}

unsafe fn set_tree_of_symbol(name: u32, value: u32) {
    *SYMBOLS.add(name as usize) = value;
}

// Text of #[name = "text"], or 0
unsafe fn attribute_text(tree_id: u32, name: u32) -> u32 {
    let place = find_attribute(tree_id, name);
    if place == 0 {
        return 0;
    }
    return name_number(text_in_token(place + 1));
}

unsafe fn collect_symbols(list: *mut u32, count: usize) {
    let mut i: usize = 0;
    while i < count {
        let tree_id = *list.add(i);
        if attributes_of(tree_id) != 0 {
            let name = attribute_text(tree_id, K_EXPORT_NAME);
            if name != 0 {
                set_tree_of_symbol(name, tree_id);
            }
            let has_symbol = find_attribute(tree_id, K_NO_MANGLE) != 0
                || find_attribute(tree_id, K_RUSTC_STD_INTERNAL_SYMBOL) != 0;
            if has_symbol {
                set_tree_of_symbol(tree(tree_id).value, tree_id);
            }
            if find_attribute(tree_id, K_PANIC_HANDLER) != 0 {
                set_tree_of_symbol(name_number(b"panic_impl"), tree_id);
            }
        }
        i += 1;
    }
}

// Tree of a function that is only declared
unsafe fn find_symbol(function: u32) -> u32 {
    let mut name = attribute_text(function, K_LINK_NAME);
    if name == 0 {
        name = tree(function).value;
    }
    if tree_of_symbol(name) != 0 {
        return tree_of_symbol(name);
    }
    let text = name_text(name);
    if !starts_with(text, b"__rust_") {
        return 0;
    }
    // The functions that std has if the program gives none
    let start = TEXTS_SIZE;
    let first = b"__rdl_";
    let mut i: usize = 0;
    while i < first.len() {
        add_text(first[i]);
        i += 1;
    }
    i = 7;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
    let found = tree_of_symbol(name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start)));
    TEXTS_SIZE = start;
    return found;
}

unsafe fn is_foreign_static(item: u32) -> bool {
    return tree(item).kind == Node::Static && tree(constant_value(item)).kind == Node::Nothing;
}

// #[linkage = "extern_weak"]: the static has the address of the function with its name, or
// 0 if no crate has this function
unsafe fn is_weak(item: u32) -> bool {
    return find_attribute(item, K_LINKAGE) != 0;
}

// The static that has the value. A static in extern { } is in another crate
unsafe fn defined_static(item: u32) -> u32 {
    let is_here = !is_foreign_static(item) || is_weak(item);
    if is_here {
        return item;
    }
    let found = find_symbol(item);
    if found == 0 {
        write(2, tree_name(item));
        stop_with_message(b": no crate has this static");
    }
    return found;
}

unsafe fn is_drop_glue(function: u32) -> bool {
    return same_text(tree_name(function), b"drop_glue") && outside_item(function) == 0;
}

// Function of a trait that dyn Trait does not have in its table: where Self: Sized
unsafe fn has_own_code(function: u32) -> bool {
    return tree(first_parameter(function)).kind != Node::SelfParameter;
}

unsafe fn impl_with_member(trait_use_id: u32, kind: Node, name: u32) -> u32 {
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let impl_info = impl_with_number(number);
        // may_match is first because it is faster
        let has_member =
            may_match(impl_info.of, trait_use_id) && impl_member(impl_info.tree, kind, name) != 0;
        if has_member {
            let before = TRAIL_COUNT;
            let answer = try_impl(number, trait_use_id);
            go_back(before);
            if answer != NO {
                return number;
            }
        }
        number = impl_info.next;
    }
    return 0;
}

// Function of core by its name
unsafe fn core_function(module: &[u8], name: &[u8]) -> u32 {
    let core_root = crate_(find_crate(K_CORE)).root;
    let module_binding = find_binding(core_root, TYPES, name_number(module));
    let binding = find_binding(bound_definition(module_binding), VALUES, name_number(name));
    return definition(bound_definition(binding)).tree;
}

// By tree of a method: 1 if its trait has #[track_caller] for it
static mut TRACKED: *mut u8 = 0 as *mut u8;

unsafe fn is_tracked_method(method_tree: u32) -> bool {
    return *TRACKED.add(method_tree as usize) != 0;
}

unsafe fn set_is_tracked_method(method_tree: u32, is_true: bool) {
    *TRACKED.add(method_tree as usize) = is_true as u8;
}

unsafe fn is_tracked(function: u32) -> bool {
    return tree(function).kind == Node::Function
        && (is_tracked_method(function) || find_attribute(function, K_TRACK_CALLER) != 0);
}

// The function when only its address is known: then nothing gives a place to it
unsafe fn found_instance(type_id: u32) -> u32 {
    let needs_shim = RESOLVED != FOUND || is_tracked(RESOLVED_ITEM);
    if needs_shim {
        return instance(SHIM, type_id, UNIT);
    }
    return instance(PLAIN, RESOLVED_ITEM, RESOLVED_ARGUMENTS);
}

// By tree: address of its core::panic::Location in the memory of the program
static mut CALL_PLACES: *mut u64 = 0 as *mut u64;
// a[i] that calls a method: its place is the one of [
static mut IS_INDEX_CALL: bool = false;

// The file, the line and the column of a call, for the message of a panic. The result is
// the address of a Location
unsafe fn call_location(tree_id: u32) -> u64 {
    let known = CALL_PLACES.add(tree_id as usize);
    if *known != 0 {
        return *known;
    }
    // For a method, its name
    let at = if tree(tree_id).kind == Node::MethodCall {
        tree(tree(tree_id).first).next
    } else {
        tree_id
    };
    let mut file = tree_file(at);
    let mut place = tree(at).start;
    let mut place_token = tree(at).token;
    let is_index = IS_INDEX_CALL && tree(tree_id).kind == Node::Index;
    if is_index {
        place_token = tree(child(tree_id, INDEX_NUMBER)).token - 1;
        // A macro can write [ with a hidden bracket after it
        while !is_open(place_token as usize, b'[') {
            place_token -= 1;
        }
        file = token(place_token as usize).file;
        place = token(place_token as usize).start;
    }
    let is_made_by_macro = token(place_token as usize).context != 0;
    if is_made_by_macro {
        let call = first_call(place_token);
        file = call.file;
        place = call.start;
    }
    let type_id = named_type(core_item(b"panic", b"Location"), 0);
    let memory = new_memory(layout_of(type_id).size, layout_of(type_id).align);
    let path = file_with_number(file).path;
    let name = FILE_NAMES.add(file as usize);
    if *name == 0 {
        *name = new_text(text_of_path(path));
    }
    let name_offset = offset_by_name(type_id, b"filename");
    let name_at = memory.add(name_offset as usize);
    write_number(name_at, *name, 8);
    write_number(name_at.add(8), length(path) as u64, 8);
    let line = line_of(file, place);
    let line_offset = offset_by_name(type_id, b"line");
    write_number(memory.add(line_offset as usize), line as u64, 4);
    let column_offset = offset_by_name(type_id, b"col");
    write_number(
        memory.add(column_offset as usize),
        column_of(file, place, line),
        4,
    );
    *known = memory as u64;
    return *known;
}

// Place of a field in a struct, from its name
unsafe fn offset_by_name(type_id: u32, name: &[u8]) -> u64 {
    let number = field_number(type_id, name_number(name));
    return field_offset(type_id, 0, number);
}

fn flag_of_name(name: u32) -> u8 {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE => WITH_SIGN,
        K_F16 | K_F32 | K_F64 | K_F128 => WITH_FLOAT,
        _ => 0,
    };
}

unsafe fn flag_of(type_id: u32) -> u8 {
    return if type_(type_id).kind == TypeKind::Primitive {
        flag_of_name(type_(type_id).subject)
    } else {
        0
    };
}

unsafe fn is_simple_number(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Primitive && type_(type_id).subject != K_STR
        || type_(type_id).kind == TypeKind::Pointer
        || type_(type_id).kind == TypeKind::FunctionPointer;
}

unsafe fn new_place(is_address: bool, frame_place: u32, type_id: u32) -> Slot {
    return Slot {
        is_address,
        frame_place: frame_place,
        offset: 0,
        extra: NO_PLACE,
        type_id: type_id,
        path: 0,
        is_virtual: false,
    };
}

// The part of another place at this offset, with its own type
unsafe fn slot_at(whole: &Slot, offset: u32, type_id: u32) -> Slot {
    let mut slot = new_place(whole.is_address, whole.frame_place, type_id);
    slot.offset = whole.offset + offset;
    return slot;
}

unsafe fn begin_arguments() -> usize {
    return ARGUMENTS_COUNT;
}

// Arguments of the calls that are in progress
static mut ARGUMENTS: [u32; ARGUMENTS_MAX] = [0; ARGUMENTS_MAX];
static mut ARGUMENTS_COUNT: usize = 0;

unsafe fn push_argument(frame_place: u32, type_id: u32) {
    if ARGUMENTS_COUNT + 2 > ARGUMENTS_MAX {
        stop_with_message(b"too many arguments");
    }
    ARGUMENTS[ARGUMENTS_COUNT] = frame_place;
    ARGUMENTS[ARGUMENTS_COUNT + 1] = type_id;
    ARGUMENTS_COUNT += 2;
}

// The arguments from start, after the result, for a call
unsafe fn pass(start: usize, target_place: u32, result: u32) -> u32 {
    let first = PASSED_COUNT;
    add_passed(target_place, result);
    let mut i = start;
    while i < ARGUMENTS_COUNT {
        add_passed(ARGUMENTS[i], ARGUMENTS[i + 1]);
        i += 2;
    }
    *passed_with_number(PASSED_COUNT as usize) = Passed {
        place: 0,
        size: 0,
        align: 0,
    };
    PASSED_COUNT += 1;
    ARGUMENTS_COUNT = start;
    return first;
}

unsafe fn add_passed(place: u32, type_id: u32) {
    let own_layout = layout_of(type_id);
    *passed_with_number(PASSED_COUNT as usize) = Passed {
        place,
        size: own_layout.size as u32,
        align: own_layout.align as u32,
    };
    PASSED_COUNT += 1;
}

unsafe fn tuple_type(start: usize) -> u32 {
    return new_type(TypeKind::Tuple, 0, 0, start);
}

impl Builder {
    unsafe fn emit_instruction(
        &mut self,
        op: Op,
        size: u64,
        flag: u8,
        left: u32,
        second: u32,
        third: u32,
    ) {
        *self.code.add(self.count) = Code {
            op,
            size: size as u8,
            flag,
            target: left,
            source: second,
            other: third,
        };
        self.count += 1;
    }

    // The frame

    unsafe fn reserve_in_frame(&mut self, size: u64, align: u64) -> u32 {
        let frame_place = round_up(self.top as u64, align);
        if frame_place + size > LARGEST_FRAME {
            stop_with_message(b"too many variables in a function");
        }
        self.top = (frame_place + size) as u32;
        if self.top > self.highest {
            self.highest = self.top;
        }
        return frame_place as u32;
    }

    unsafe fn reserve_for_type(&mut self, type_id: u32) -> u32 {
        let own_layout = layout_of(type_id);
        return self.reserve_in_frame(own_layout.size, own_layout.align);
    }

    unsafe fn new_label(&mut self) -> u32 {
        self.labels_count += 1;
        return self.labels_count;
    }

    unsafe fn place_label(&mut self, label_number: u32) {
        *self.labels.add(label_number as usize) = self.count as u32;
    }

    unsafe fn write_jump(&mut self, label: u32) {
        self.emit_instruction(Op::Jump, 0, 0, label, 0, 0);
    }

    unsafe fn jump_if_zero(&mut self, frame_place: u32, label: u32) {
        self.emit_instruction(Op::JumpIfZero, 0, 0, label, frame_place, 0);
    }

    unsafe fn write_number_at(&mut self, target_place: u32, value: u64, size: u64) {
        self.emit_instruction(
            Op::Number,
            size,
            0,
            target_place,
            value as u32,
            (value >> 32) as u32,
        );
    }

    unsafe fn new_number(&mut self, number: u64) -> u32 {
        let frame_place = self.reserve_in_frame(8, 8);
        self.write_number_at(frame_place, number, 8);
        return frame_place;
    }

    unsafe fn write_copy(&mut self, target_place: u32, source_place: u32, size: u64) {
        let is_needed = size != 0 && target_place != source_place;
        if is_needed {
            self.emit_instruction(Op::Copy, 0, 0, target_place, source_place, size as u32);
        }
    }

    unsafe fn stop_here(&mut self, message: &[u8]) {
        let text_place = message.as_ptr() as u64;
        self.emit_instruction(
            Op::Stop,
            0,
            0,
            message.len() as u32,
            text_place as u32,
            (text_place >> 32) as u32,
        );
    }

    // Types

    unsafe fn concrete_type(&self, type_id: u32) -> u32 {
        return concrete(resolve_all_variables(type_id), self.arguments);
    }

    // Type of a value before its changes
    unsafe fn type_before_changes(&self, value_tree: u32) -> u32 {
        MAKING_TREE = value_tree;
        return self.concrete_type(type_of_tree(value_tree));
    }

    // Type of a value after its changes
    unsafe fn type_after_changes(&self, value_tree: u32) -> u32 {
        if changed_type_of(value_tree) != 0 {
            return self.concrete_type(changed_type_of(value_tree));
        }
        if borrow_type_of(value_tree) != 0 {
            return self.concrete_type(borrow_type_of(value_tree));
        }
        let mut type_id = resolve_all_variables(type_of_tree(value_tree));
        let mut derefs = derefs_count_of(value_tree);
        type_id = self.concrete_type(type_id);
        while derefs > 0 {
            type_id = finish_type(type_after_deref(type_id));
            derefs -= 1;
        }
        return type_id;
    }
}

unsafe fn trait_use_of(meaning: u32, type_id: u32, other: u32) -> u32 {
    return use_of(meaning, type_id, other);
}

// The arguments of the function around are after the signature
unsafe fn closure_arguments(type_id: u32) -> u32 {
    let start = STACK_COUNT;
    push_after(type_id, 2);
    return tuple_type(start);
}

unsafe fn is_box_type(meaning: u32) -> bool {
    return same_text(definition_name(meaning), b"Box")
        && definition(meaning).kind == Def::Struct
        && crate_of(meaning).name == K_ALLOC;
}

fn operator_name(place: usize) -> &'static [u8] {
    let names: [&'static [u8]; 10] = [
        b"add", b"sub", b"mul", b"div", b"rem", b"bitand", b"bitor", b"bitxor", b"shl", b"shr",
    ];
    return names[place];
}

fn assign_name(place: usize) -> &'static [u8] {
    let names: [&'static [u8]; 10] = [
        b"add_assign",
        b"sub_assign",
        b"mul_assign",
        b"div_assign",
        b"rem_assign",
        b"bitand_assign",
        b"bitor_assign",
        b"bitxor_assign",
        b"shl_assign",
        b"shr_assign",
    ];
    return names[place];
}

unsafe fn size_type(size: u64) -> u32 {
    return primitive_type(if size == 1 {
        K_U8
    } else if size == 2 {
        K_U16
    } else if size == 4 {
        K_U32
    } else if size == 8 {
        K_U64
    } else {
        K_U128
    });
}

// Slot of a variant from the tree of its fields, 0 for a struct
unsafe fn variant_number(type_id: u32, fields: u32) -> u32 {
    if !is_named(type_(type_id), Def::Enum) {
        return 0;
    }
    let mut variant_tree = first_variant(type_tree(type_id));
    let mut index: u32 = 0;
    while variant_tree != 0 && child(variant_tree, VARIANT_FIELDS) != fields {
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    if variant_tree == 0 {
        stop_with_message(b"variant not found");
    }
    return index;
}

// The fields of the variant with this name
unsafe fn fields_of_variant(type_id: u32, name: u32) -> u32 {
    let mut variant_tree = first_variant(type_tree(type_id));
    while variant_tree != 0 && !same_text(tree_name(variant_tree), name_text(name)) {
        variant_tree = tree(variant_tree).next;
    }
    let has_fields = variant_tree != 0 && child(variant_tree, VARIANT_FIELDS) != 0;
    if !has_fields {
        stop_with_message(b"no variant with fields and this name");
    }
    return child(variant_tree, VARIANT_FIELDS);
}

unsafe fn variant_by_name(type_id: u32, name: &[u8]) -> u32 {
    let mut variant_tree = first_variant(type_tree(type_id));
    let mut index: u32 = 0;
    while variant_tree != 0 && !same_text(tree_name(variant_tree), name) {
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    return index;
}

unsafe fn has_negative(type_id: u32) -> bool {
    let mut i: u32 = 0;
    while i < layout_of(type_id).count {
        let is_negative = (shape_of(type_id, i).discriminant as i64) < 0;
        if is_negative {
            return true;
        }
        i += 1;
    }
    return false;
}

// Tag of a variant that is not the one with data
unsafe fn tag_of(type_id: u32, variant: u32) -> u64 {
    let own_layout = layout_of(type_id);
    let tag = if own_layout.data_variant == NO_VARIANT {
        shape_of(type_id, variant).discriminant
    } else {
        own_layout.first_tag + (variant - own_layout.tag_variant) as u64
    };
    return cut(tag, own_layout.tag_size);
}

unsafe fn field_place_number(fields: u32, name: u32) -> u32 {
    let wanted = named_field(fields, name, 0);
    let mut field = tree(fields).first;
    let mut index: u32 = 0;
    while field != wanted {
        index += 1;
        field = tree(field).next;
    }
    return index;
}

unsafe fn field_number(type_id: u32, name: u32) -> u32 {
    let fields = child(type_tree(type_id), STRUCT_FIELDS);
    return field_place_number(fields, name);
}

// Number in v.0, or in the parts of v.0.1
unsafe fn tuple_field_number(value_tree: u32) -> u32 {
    let node = tree(value_tree);
    let text = token_text(token(node.value as usize));
    let mut start: usize = 0;
    let mut end = text.len();
    if node.other != 0 {
        let mut dot: usize = 0;
        while text[dot] != b'.' {
            dot += 1;
        }
        if node.other == 1 {
            end = dot;
        } else {
            start = dot + 1;
        }
    }
    let mut index: u32 = 0;
    while start < end {
        index = index * 10 + (text[start] - b'0') as u32;
        start += 1;
    }
    return index;
}

// If one of the patterns of a list is ..
unsafe fn has_rest(first: u32) -> bool {
    let mut current = first;
    while current != 0 {
        if is_rest(current) {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

unsafe fn is_rest(pattern: u32) -> bool {
    return tree(pattern).kind == Node::PatternRest
        || tree(pattern).kind == Node::PatternName
            && tree(tree(pattern).first).kind == Node::PatternRest;
}

// Without ..
unsafe fn patterns_count(first: u32) -> u32 {
    let mut index: u32 = 0;
    let mut current = first;
    while current != 0 {
        if !is_rest(current) {
            index += 1;
        }
        current = tree(current).next;
    }
    return index;
}

// If a pattern takes a mutable reference
unsafe fn pattern_changes(pattern: u32) -> bool {
    let borrow = borrow_type_of(pattern);
    let is_borrowed_name = tree(pattern).kind == Node::PatternName && borrow != 0;
    let is_borrowed_mut = is_borrowed_name && type_(resolve_variable(borrow)).subject != 0;
    if is_borrowed_mut {
        return true;
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_one_inside = is_pattern(tree(current).kind) && pattern_changes(current);
        if has_one_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

impl Builder {
    unsafe fn start_again(&mut self) {
        self.has_new_flag = false;
        self.count = 0;
        self.top = 0;
        self.kept_top = 0;
        self.highest = 0;
        self.labels_count = 0;
        self.forget_variables();
    }

    unsafe fn forget_roots(&mut self) {
        while self.used_roots_count > 0 {
            self.used_roots_count -= 1;
            *self
                .roots
                .add(*self.used_roots.add(self.used_roots_count) as usize) = 0;
        }
    }

    // Copy the code, with the places of the labels, and the flags at their place
    unsafe fn finish_code(&self, to: *mut Code, flags: u32) {
        let mut i: usize = 0;
        while i < self.count {
            let instruction = &mut *self.code.add(i);
            let has_label = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
            if has_label {
                instruction.target = *self.labels.add(instruction.target as usize);
            }
            let sets_flag = instruction.op == Op::Number && instruction.target >= FLAG_START;
            if sets_flag {
                instruction.target = instruction.target - FLAG_START + flags;
            }
            let reads_flag = instruction.op == Op::JumpIfZero && instruction.source >= FLAG_START;
            if reads_flag {
                instruction.source = instruction.source - FLAG_START + flags;
            }
            *to.add(i) = Code {
                op: instruction.op,
                size: instruction.size,
                flag: instruction.flag,
                target: instruction.target,
                source: instruction.source,
                other: instruction.other,
            };
            i += 1;
        }
    }
}

// The lists of a function that is made are in one area, at these places. The code is
// the first one
const VARIABLES_PLACE: usize = 0x40000000;
const ROOTS_PLACE: usize = 0x50000000;
const USED_PLACE: usize = 0x80000000;
const USED_ROOTS_PLACE: usize = 0x90000000;
const PATHS_PLACE: usize = 0xa0000000;
const LABELS_PLACE: usize = 0xc0000000;
const EXITS_PLACE: usize = 0xe0000000;
const OWNED_PLACE: usize = 0xf0000000;

// Everything is empty at the start. work is the memory of the lists
unsafe fn new_builder(number: u32, work: *mut u8) -> Builder {
    let instance_info = instance_with_number(number);
    let is_closure = instance_info.kind == CLOSURE || instance_info.kind == CLOSURE_POINTER;
    let mut item = instance_info.item;
    let is_item = instance_info.kind == PLAIN || instance_info.kind == VALUE || is_closure;
    let has_shared_value = is_item && item_of_value(item) != 0;
    if has_shared_value {
        item = item_of_value(instance_info.item);
    }
    return Builder {
        instance: number,
        item,
        arguments: instance_info.arguments,
        closure: if is_closure { instance_info.item } else { 0 },
        captured: NO_PLACE,
        result: 0,
        code: work as *mut Code,
        count: 0,
        top: 0,
        highest: 0,
        variables: work.add(VARIABLES_PLACE) as *mut u32,
        used: work.add(USED_PLACE) as *mut u32,
        used_count: 0,
        labels: work.add(LABELS_PLACE) as *mut u32,
        labels_count: 0,
        exits: work.add(EXITS_PLACE) as *mut Exit,
        exits_count: 0,
        try_label: 0,
        try_place: 0,
        try_type: 0,
        try_mark: 0,
        depths: Depths {
            variables: 0,
            temporaries: 1,
            extended: 0,
        },
        kept_top: 0,
        paths: work.add(PATHS_PLACE) as *mut Path,
        paths_count: 0,
        roots: work.add(ROOTS_PLACE) as *mut u32,
        used_roots: work.add(USED_ROOTS_PLACE) as *mut u32,
        used_roots_count: 0,
        owned: work.add(OWNED_PLACE) as *mut Owned,
        owned_count: 0,
        flags_count: 0,
        has_new_flag: false,
        is_binding: false,
        has_variables: false,
        matched: NO_PLACE,
        is_constant: instance_info.kind == VALUE,
        arguments_end: 0,
        condition_mark: 0,
        site: 0,
        own_site: NO_PLACE,
    };
}

// Make the intermediate code of an instance, once
unsafe fn make_code(number: u32) {
    let instance_info = instance_with_number(number);
    if LEVEL == WORKPLACES_MAX {
        stop_with_message(b"too many constants inside each other");
    }
    if WORKPLACES[LEVEL] as u64 == 0 {
        WORKPLACES[LEVEL] = reserve_large();
    }
    let work = WORKPLACES[LEVEL];
    LEVEL += 1;
    let making = MAKING;
    let making_tree = MAKING_TREE;
    MAKING = number;
    MAKING_TREE = instance_with_number(number).item;
    let mut builder = new_builder(number, work);
    builder.write_instance(instance_info.kind, instance_info.item);
    if builder.has_new_flag {
        // Now the parts that are moved are known from the start
        builder.start_again();
        builder.write_instance(instance_info.kind, instance_info.item);
        if builder.has_new_flag {
            stop_with_message(b"the code of a function changes");
        }
    }
    builder.highest = round_up(builder.highest as u64, 8) as u32;
    let flags = builder.highest;
    builder.highest += builder.flags_count;
    let code = ALL_CODE.add(ALL_CODE_COUNT);
    builder.finish_code(code, flags);
    ALL_CODE_COUNT += builder.count;
    builder.forget_variables();
    builder.forget_roots();
    instance_info.code = code;
    instance_info.code_count = builder.count as u32;
    instance_info.frame = builder.highest;
    instance_info.arguments_end = builder.arguments_end;
    MAKING = making;
    MAKING_TREE = making_tree;
    LEVEL -= 1;
}

impl Builder {
    // The code depends on the kind of the instance: a function of the source, or a
    // function that the compiler makes, like the drop of a type
    unsafe fn write_instance(&mut self, kind: u32, item: u32) {
        if kind == VALUE {
            if is_constant_item(item) {
                need_types(item);
                let type_id = value_type_of(self.instance);
                self.result = self.reserve_for_type(type_id);
                if is_foreign_static(item) {
                    self.weak_value(item);
                    return;
                }
                extend_life(constant_value(item));
                self.write_value(constant_value(item), self.result);
            } else {
                self.result = self.reserve_for_type(value_type_of(self.instance));
                if tree(item).kind == Node::Block {
                    self.write_block(item, self.result, false);
                } else {
                    self.write_plain_value(item, self.result);
                }
            }
            self.end_scope(0);
        } else if kind == SHIM || kind == POINTER_SHIM {
            self.shim_code(item, kind == POINTER_SHIM);
        } else if kind == DROP {
            self.drop_code(item);
        } else {
            self.write_function(kind);
        }
        self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
    }

    unsafe fn weak_value(&mut self, item: u32) {
        let found = find_symbol(item);
        if found == 0 {
            self.write_number_at(self.result, 0, 8);
        } else {
            self.emit_instruction(
                Op::Function,
                8,
                0,
                self.result,
                instance(PLAIN, found, UNIT),
                0,
            );
        }
        self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
    }

    // The closure is called only once: it drops its own variables, the first one first
    unsafe fn own_captures(&mut self) {
        if self.captured == NO_PLACE {
            return;
        }
        let mut number = shape_of(self.closure_type(), 0).count;
        while number > 0 {
            let path = self.capture_path(number);
            let slot = self.captured_place(path, UNIT);
            let one = self.captured_place(path, slot.type_id);
            if one.path != 0 {
                self.own_path(path, &one, Role::Variable);
            }
            number -= 1;
        }
    }

    unsafe fn capture_path(&self, number: u32) -> u32 {
        let mut path = self.paths_count;
        while path > 0 && (*self.paths.add(path as usize)).capture != number {
            path -= 1;
        }
        return path;
    }

    // The start of the frame is the result, then the address of the captures for a
    // closure, then the parameters. The variables are after them
    unsafe fn write_function(&mut self, kind: u32) {
        need_types(self.item);
        let result = self.result_type();
        self.result = self.reserve_for_type(result);
        // The arguments are after the result, and their patterns are read after them all
        let mut first: u32 = 0;
        let mut body: u32 = 0;
        if self.closure == 0 {
            first = first_parameter(self.item);
            body = child(self.item, FUNCTION_BODY);
        } else {
            first = tree(child(self.closure, CLOSURE_PARAMETERS)).first;
            body = child(self.closure, CLOSURE_BODY);
            if kind == CLOSURE {
                self.captured = self.reserve_in_frame(8, 8);
            }
            self.note_captures();
        }
        let start = begin_arguments();
        let mut parameter = first;
        let mut number: u32 = 0;
        while parameter != 0 {
            let type_id = if self.closure == 0 {
                concrete(parameter_type(parameter, self.item), self.arguments)
            } else {
                type_part(type_part(self.closure_type(), SIGNATURE_PARAMETERS), number)
            };
            push_argument(self.reserve_for_type(type_id), type_id);
            number += 1;
            parameter = tree(parameter).next;
        }
        let needs_location = self.closure == 0 && is_tracked(self.item);
        self.own_site = if needs_location {
            self.reserve_in_frame(8, 8)
        } else {
            NO_PLACE
        };
        self.arguments_end = self.top;
        // It makes places in the frame, so it is after the arguments
        let is_called_once = self.closure != 0 && runs_only_once(self.closure);
        if is_called_once {
            self.own_captures();
        }
        let mut i = start;
        parameter = first;
        while parameter != 0 {
            let place = new_place(false, ARGUMENTS[i], ARGUMENTS[i + 1]);
            if tree(parameter).kind == Node::SelfParameter {
                self.set_variable_place(parameter, place.frame_place);
                self.drop_with_scope(parameter, &place, Role::Variable);
            } else {
                let mut whole = new_place(false, place.frame_place, place.type_id);
                whole.path = self.drop_with_scope(parameter, &place, Role::Variable);
                self.write_pattern(tree(parameter).first, &whole, 0);
                self.bind_pattern(tree(parameter).first, &whole);
            }
            i += 2;
            parameter = tree(parameter).next;
        }
        ARGUMENTS_COUNT = start;
        if self.closure == 0 {
            self.keep_block(body, self.result);
        } else {
            self.write_value(body, self.result);
        }
        self.end_scope(0);
    }
}

impl Builder {
    unsafe fn push_tuple(&mut self, tuple: u32, tuple_type: u32) {
        let count = type_(tuple_type).count;
        let mut i: u32 = 0;
        while i < count {
            push_argument(
                tuple + field_offset(tuple_type, 0, i) as u32,
                type_part(tuple_type, i),
            );
            i += 1;
        }
    }
}

// Run the function test of the last crate and write its result
unsafe fn put_run() {
    collect_impls();
    find_core();
    init_lower();
    let binding = find_binding(crate_(CRATES_COUNT).root, VALUES, name_number(b"test"));
    let mut result: u64 = 0;
    let function = definition(bound_definition(binding)).tree;
    let function_instance = instance(PLAIN, function, UNIT);
    run(function_instance, &raw mut result as *mut u8, 8);
    put_number(result);
    put(b"\n");
}
