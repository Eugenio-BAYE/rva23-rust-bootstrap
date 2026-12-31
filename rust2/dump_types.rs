// Copyright (C) 2026 Eugenio BAYE

// Write types, in a short way: only the last name of a path, and no lifetimes

unsafe fn put_types(type_id: u32, first: u32, end: u32) {
    let mut i = first;
    while i < end {
        if i > first {
            put(b", ");
        }
        put_type(type_part(type_id, i));
        i += 1;
    }
}

unsafe fn put_arguments(type_id: u32) {
    if type_(type_id).count == 0 {
        return;
    }
    put(b"<");
    put_types(type_id, 0, type_(type_id).count);
    put(b">");
}

unsafe fn put_type(type_id: u32) {
    let type_info = type_(type_id);
    match type_info.kind {
        TypeKind::Unknown => put(b"_"),
        TypeKind::Primitive => put(name_text(type_info.subject)),
        TypeKind::Never => put(b"!"),
        TypeKind::Named | TypeKind::TraitUse | TypeKind::Projection => {
            put(definition_name(type_info.subject));
            put_arguments(type_id);
        }
        TypeKind::Reference => {
            let is_mut = type_info.subject != 0;
            if is_mut {
                put(b"&mut ");
            } else {
                put(b"&");
            }
            put_type(type_part(type_id, INSIDE_TYPE));
        }
        TypeKind::Pointer => {
            let is_mut = type_info.subject != 0;
            if is_mut {
                put(b"*mut ");
            } else {
                put(b"*const ");
            }
            put_type(type_part(type_id, INSIDE_TYPE));
        }
        TypeKind::Slice => {
            put(b"[");
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b"]");
        }
        TypeKind::Array => {
            put(b"[");
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b"; ");
            put_type(type_part(type_id, ARRAY_COUNT));
            put(b"]");
        }
        TypeKind::Tuple => {
            put(b"(");
            put_types(type_id, 0, type_info.count);
            put(b")");
        }
        TypeKind::FunctionPointer => {
            put(b"fn(");
            put_types(type_id, 0, type_info.count - 1);
            put(b") -> ");
            put_type(type_part(type_id, type_info.count - 1));
        }
        TypeKind::FunctionItem => {
            put(b"fn ");
            if is_constructor(type_info) {
                put(definition_name(type_info.subject));
            } else {
                put(tree_name(type_info.subject));
            }
            put_arguments(type_id);
        }
        TypeKind::Closure => put(b"closure"),
        TypeKind::Dyn => {
            put(b"dyn");
            let mut i: u32 = 0;
            while i < type_info.count {
                put(b" ");
                put_type(type_part(type_id, i));
                i += 1;
            }
        }
        TypeKind::Parameter => put(name_text(type_info.detail)),
        TypeKind::Opaque => put(b"opaque"),
        TypeKind::Pattern => {
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b" is");
        }
        TypeKind::Equal => {
            put(definition_name(type_info.subject));
            put(b"=");
            put_type(type_part(type_id, EQUAL_TYPE));
        }
        TypeKind::Number => put_number(number_value(type_id)),
        TypeKind::Computation => put(b"?"),
        TypeKind::Variable => put(b"_"),
    }
}

// rustc writes the type that is hidden in the function
unsafe fn has_opaque(type_id: u32) -> bool {
    if type_(type_id).kind == TypeKind::Opaque {
        return true;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if has_opaque(type_part(type_id, i)) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn put_typed(tree_id: u32, known: u32) {
    if has_opaque(known) {
        return;
    }
    let is_made_by_compiler = tree_file(tree_id) == 0;
    if is_made_by_compiler {
        return;
    }
    put_file_place(tree(tree_id).token, tree(tree_id).start);
    put(b" ");
    put_number(end_of_tree(tree_id) as u64);
    put(b"\t");
    put_type(known);
    put(b"\n");
}

unsafe fn put_signature(function: u32) {
    enter_item(function);
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let is_self = tree(parameter).kind == Node::SelfParameter;
        let written = if is_self {
            parameter
        } else {
            tree(parameter).first
        };
        let known = without_projections(parameter_type(parameter, function));
        put_typed(written, known);
        parameter = tree(parameter).next;
    }
    let result = without_projections(written_result(function));
    put_typed(child(function, FUNCTION_BODY), result);
}

unsafe fn put_signatures() {
    collect_impls();
    let mut i: u32 = 0;
    while i < FUNCTIONS_COUNT {
        let function = *FUNCTIONS.add(i as usize);
        if function > LAST_CRATE_TREE {
            put_signature(function);
        }
        i += 1;
    }
}

fn is_pattern(kind: Node) -> bool {
    return kind as u32 >= Node::PatternAny as u32 && kind as u32 <= Node::PatternMacro as u32;
}

// The function that a method call uses, at the place of its name
unsafe fn put_called_method(call: u32) {
    let called = used_by_tree(call);
    if called == 0 {
        return;
    }
    let segment = child(call, METHOD_SEGMENT);
    let name = token(tree(segment).token as usize);
    let is_made_by_compiler = name.file == 0;
    if is_made_by_compiler {
        return;
    }
    put_file_place(tree(segment).token, name.start);
    put(b" ");
    put_number(name.end as u64);
    put(b"\t");
    put_type(simplest_type(called));
    put(b"\n");
}

// The type of a value, then its type after each change that the compiler adds: * and &
unsafe fn put_types_of_value(tree_id: u32) {
    let found = type_of_tree(tree_id);
    if found == 0 {
        return;
    }
    put_typed(tree_id, simplest_type(found));
    if !is_pattern(tree(tree_id).kind) {
        let mut inside = simplest_type(found);
        let mut derefs_left = derefs_count_of(tree_id);
        while derefs_left > 0 {
            inside = resolve_all_variables(without_projections(type_after_deref(inside)));
            put_typed(tree_id, inside);
            derefs_left -= 1;
        }
        let borrow = borrow_type_of(tree_id);
        if borrow != 0 {
            put_typed(tree_id, simplest_type(borrow));
        }
    }
    let changed = changed_type_of(tree_id);
    if changed != 0 {
        put_typed(tree_id, simplest_type(changed));
    }
}

// Types of the values and of the patterns inside a tree
unsafe fn put_value_types(tree_id: u32) {
    if tree(tree_id).kind == Node::MethodCall {
        put_called_method(tree_id);
    }
    let kind = tree(tree_id).kind;
    let has_no_type = is_item(kind) || kind == Node::Nothing;
    if has_no_type {
        return;
    }
    let is_parenthesis = kind == Node::Paren || kind == Node::PatternParen;
    if !is_parenthesis {
        put_types_of_value(tree_id);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        put_value_types(current);
        current = tree(current).next;
    }
}

unsafe fn put_values() {
    collect_impls();
    find_core();
    let mut i: u32 = 0;
    while i < FUNCTIONS_COUNT {
        let function = *FUNCTIONS.add(i as usize);
        if function > LAST_CRATE_TREE {
            infer_item(function);
            put_value_types(child(function, FUNCTION_PARAMETERS));
            put_value_types(child(function, FUNCTION_BODY));
        }
        i += 1;
    }
    i = 0;
    while i < CONSTANTS_COUNT {
        let constant = *CONSTANTS.add(i as usize);
        if constant > LAST_CRATE_TREE {
            infer_item(constant);
            put_value_types(constant_value(constant));
        }
        i += 1;
    }
}

// Size and alignment of the type X = ... of the last crate
unsafe fn put_sizes() {
    collect_impls();
    find_core();
    init_lower();
    let mut binding = first_binding_inside(crate_(CRATES_COUNT).root);
    while binding != 0 {
        let binding_info = binding_with_number(binding);
        let meaning = definition(binding_info.definition);
        if meaning.kind == Def::TypeAlias {
            let aliased = concrete(aliased_type(meaning.tree), UNIT);
            let own_layout = layout_of(aliased);
            put(name_text(meaning.name));
            put(b" ");
            put_number(own_layout.size);
            put(b" ");
            put_number(own_layout.align);
            put(b"\n");
        }
        binding = binding_info.after;
    }
}
