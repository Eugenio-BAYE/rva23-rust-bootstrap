// Copyright (C) 2026 Eugenio BAYE

// Which function a call really runs.
//
// `x.clone()` calls the function `clone` of a trait. When the type of `x` is known, this is the one
// of an impl, or a function that the compiler makes itself. For a function of another language, it
// is the one that has the same name in another crate.

// Kinds of a call

// The function has its code in the source
const WRITTEN_FUNCTION: u32 = 0;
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

// Answers of choose_function: the kind of the call, the function, and the tuple of its types
static mut CALL_KIND: u32 = 0;
static mut CALLED_ITEM: u32 = 0;
static mut CALLED_ARGUMENTS: u32 = 0;

// The code of a trait function in an impl, or in a more general impl if this one does not
// write it. 0 if only the trait has it
unsafe fn member_of_impl(impl_tree: u32, trait_use_id: u32, function: u32) -> u32 {
    let kind = tree(function).kind;
    let name = tree(function).value;
    let member = impl_member(impl_tree, kind, name);
    if member != 0 {
        return member;
    }
    let general_impl = impl_with_member(trait_use_id, kind, name);
    if general_impl == 0 {
        return 0;
    }
    try_impl(general_impl, trait_use_id);
    return impl_member(impl_with_number(general_impl).tree, kind, name);
}

// The function of a trait: find it in the impl for this type
unsafe fn choose_in_trait(type_id: u32, trait_tree: u32) {
    let function = type_(type_id).subject;
    let trait_use_id = use_of_trait(trait_tree, type_id);
    let answer = solve(trait_use_id);
    let impl_tree = FOUND_IMPL;
    if impl_tree != 0 {
        let member = member_of_impl(impl_tree, trait_use_id, function);
        if member != 0 {
            choose_member(member, type_id, trait_tree);
        }
        // Without a member, the code is in the trait itself
        return;
    }
    if answer == NO {
        fail_type(b"no impl for ", trait_use_id);
    }
    let is_for_dyn = type_(type_part(type_id, USE_SELF)).kind == TypeKind::Dyn;
    if is_for_dyn && !has_own_code(function) {
        CALL_KIND = METHOD_OF_TABLE;
        return;
    }
    let used_trait = tree(trait_tree).other;
    if is_core_trait(used_trait) {
        choose_without_impl(function, used_trait);
    }
}

// The function of the impl gets the types that the impl found, then its own ones
unsafe fn choose_member(member: u32, type_id: u32, trait_tree: u32) {
    let function = type_(type_id).subject;
    if is_tracked(function) {
        set_is_tracked_method(member, true);
    }
    let start = STACK_COUNT;
    push_parts(FOUND_ARGUMENTS);
    push_after(type_id, parameters_count(trait_tree));
    let all_arguments = new_type(TypeKind::Tuple, 0, 0, start);
    CALLED_ARGUMENTS = finish_type(resolve_all_variables(all_arguments));
    CALLED_ITEM = member;
}

// Some traits of core are true for types without any impl in the source: the compiler makes the
// function. For example, a function pointer has Fn, and (u8, u8) has Clone
unsafe fn choose_without_impl(function: u32, used_trait: u32) {
    if is_function_trait(used_trait) {
        CALL_KIND = FUNCTION_TRAIT;
    }
    let trait_name = definition(used_trait).name;
    let is_clone = trait_name == K_DERIVE_CLONE && same_text(tree_name(function), b"clone");
    if is_clone {
        CALL_KIND = CLONE;
    }
    let has_no_body = tree(child(function, FUNCTION_BODY)).kind != Node::Block;
    let is_same_address = trait_name == K_FNPTR && has_no_body;
    if is_same_address {
        CALL_KIND = SAME_ADDRESS;
    }
}

/// Finds the function that a call runs, from the type of the function.
///
/// For `x.clone()` with `x: String`, the type says "`clone` of `Clone`, for `String`". The answer is
/// in CALLED_ITEM: the function `clone` in `impl Clone for String`.
unsafe fn choose_function(type_id: u32) {
    let start = STACK_COUNT;
    push_parts(type_id);
    let arguments = new_type(TypeKind::Tuple, 0, 0, start);
    CALL_KIND = WRITTEN_FUNCTION;
    CALLED_ITEM = type_(type_id).subject;
    CALLED_ARGUMENTS = arguments;
    let owner = outside_item(CALLED_ITEM);
    let is_in_trait = owner != 0 && tree(owner).kind == Node::Trait;
    if is_in_trait {
        choose_in_trait(type_id, owner);
    }
    let function = CALLED_ITEM;
    let is_plain_function = tree(function).kind == Node::Function && CALL_KIND == WRITTEN_FUNCTION;
    if !is_plain_function {
        return;
    }
    let is_made_here = find_attribute(function, K_RUSTC_INTRINSIC) != 0 || is_drop_glue(function);
    let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
    if is_made_here {
        CALL_KIND = INTRINSIC;
    } else if !has_body {
        CALL_KIND = FOREIGN;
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

// The function that has the code of a function that is only declared, or 0
unsafe fn find_symbol(function: u32) -> u32 {
    let mut name = attribute_text(function, K_LINK_NAME);
    if name == 0 {
        name = tree(function).value;
    }
    if tree_of_symbol(name) != 0 {
        return tree_of_symbol(name);
    }
    let text = name_text(name);
    let start_of_name = b"__rust_";
    if !starts_with(text, start_of_name) {
        return 0;
    }
    // std has __rdl_alloc for __rust_alloc, if the program does not give its own one
    let start = TEXTS_SIZE;
    add_texts(b"__rdl_", 0);
    add_texts(text, start_of_name.len());
    let default_name = name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
    TEXTS_SIZE = start;
    return tree_of_symbol(default_name);
}

unsafe fn add_texts(text: &[u8], first: usize) {
    let mut i = first;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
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
            // Only a test: the variables of the types must not keep what it finds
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
    let needs_shim = CALL_KIND != WRITTEN_FUNCTION || is_tracked(CALLED_ITEM);
    if needs_shim {
        return instance(SHIM, type_id, UNIT);
    }
    return instance(PLAIN, CALLED_ITEM, CALLED_ARGUMENTS);
}
