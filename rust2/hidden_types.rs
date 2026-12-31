// Copyright (C) 2026 Eugenio BAYE

// The real type of `impl Trait`. The function that returns it gives the type, and the other
// functions only know its traits

// Function that is read now: inside it, its impl Trait can be any type
static mut DEFINING_FUNCTION: u32 = 0;
// The variable that holds this type, by TypeImpl tree
static mut HIDDEN: *mut u32 = 0 as *mut u32;

// With type X = impl Trait, this function gives the real type
struct Definer {
    alias: u32,
    function: u32,
}

static mut DEFINERS: *mut Definer = 0 as *mut Definer;
static mut DEFINERS_COUNT: usize = 0;

unsafe fn definer_with_number<'a>(number: usize) -> &'a mut Definer {
    return &mut *DEFINERS.add(number);
}

unsafe fn add_definer(alias: u32, function: u32) {
    *definer_with_number(DEFINERS_COUNT) = Definer { alias, function };
    DEFINERS_COUNT += 1;
}

// Read which functions of a crate give the real type of an alias
unsafe fn find_definers(first: u32) {
    let mut tree_id = first;
    while tree_id <= TREES_COUNT {
        let kind = tree(tree_id).kind;
        if kind == Node::Function {
            add_named_definers(tree_id);
        } else if kind == Node::Impl {
            add_impl_definers(tree_id);
        }
        tree_id += 1;
    }
}

// #[define_opaque(X, Y)]
unsafe fn add_named_definers(function: u32) {
    let open = find_attribute(function, K_DEFINE_OPAQUE);
    let has_names = open != 0 && child(function, FUNCTION_BODY) != 0;
    if !has_names {
        return;
    }
    let module = tree(child(function, FUNCTION_BODY)).rest;
    let mut token_id = open + 1;
    while token_id < token(open).value as usize {
        let binding = find_binding(module, TYPES, token(token_id).value);
        let is_found = token(token_id).kind == TokenKind::Name && binding != 0;
        if is_found {
            let alias = definition(bound_definition(binding)).tree;
            add_definer(alias, function);
        }
        token_id += 1;
    }
}

// In an impl, a function whose result has the name of the alias, such as Self::IntoIter
unsafe fn add_impl_definers(impl_tree: u32) {
    let mut alias = tree(impl_tree).first;
    while alias != 0 {
        let is_hidden = tree(alias).kind == Node::TypeAlias
            && has_kind_inside(child(alias, ALIAS_TYPE), Node::TypeImpl);
        if is_hidden {
            add_definers_of_alias(impl_tree, alias);
        }
        alias = tree(alias).next;
    }
}

unsafe fn add_definers_of_alias(impl_tree: u32, alias: u32) {
    let mut function = tree(impl_tree).first;
    while function != 0 {
        let gives_alias = tree(function).kind == Node::Function
            && has_name_inside(child(function, FUNCTION_RESULT), tree(alias).value);
        if gives_alias {
            add_definer(alias, function);
        }
        function = tree(function).next;
    }
}

unsafe fn has_kind_inside(tree_id: u32, kind: Node) -> bool {
    if tree(tree_id).kind == kind {
        return true;
    }
    let mut inside = tree(tree_id).first;
    while inside != 0 {
        if has_kind_inside(inside, kind) {
            return true;
        }
        inside = tree(inside).next;
    }
    return false;
}

unsafe fn has_name_inside(tree_id: u32, name: u32) -> bool {
    let is_here = tree(tree_id).kind == Node::Segment && tree(tree_id).value == name;
    if is_here {
        return true;
    }
    let mut inside = tree(tree_id).first;
    while inside != 0 {
        if has_name_inside(inside, name) {
            return true;
        }
        inside = tree(inside).next;
    }
    return false;
}

// The function that gives the real type of the impl Trait of an item
unsafe fn definer_of(item: u32) -> u32 {
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        if definer.alias == item {
            return definer.function;
        }
        i += 1;
    }
    return item;
}

// If the function that is read now gives the real type of an impl Trait
unsafe fn is_defining(type_id: u32) -> bool {
    let is_possible = DEFINING_FUNCTION != 0 && type_(type_id).kind == TypeKind::Opaque;
    if !is_possible {
        return false;
    }
    let item = opaque_item(type_(type_id).subject);
    if item == DEFINING_FUNCTION {
        return true;
    }
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        let is_definer = definer.alias == item && definer.function == DEFINING_FUNCTION;
        if is_definer {
            return true;
        }
        i += 1;
    }
    return false;
}

// The real type of an impl Trait, or a variable if the function did not give it yet
unsafe fn hidden_type(type_id: u32) -> u32 {
    let hidden = HIDDEN.add(type_(type_id).subject as usize);
    // Another item that knows this type can have been read before without giving it
    let has_no_type = *hidden == 0 || *hidden == UNKNOWN;
    if has_no_type {
        keep_type(hidden, new_variable(ANY));
    }
    return *hidden;
}

// Function of a TypeImpl
unsafe fn opaque_item(tree_id: u32) -> u32 {
    return tree(tree_id).other;
}
