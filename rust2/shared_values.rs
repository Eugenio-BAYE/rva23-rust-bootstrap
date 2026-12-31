// Copyright (C) 2026 Eugenio BAYE

// Values that are the same for all the calls of a function, like `&[1, 2, 3]`.
//
// A reference to such a value is valid for the whole program, so the value must not be in the frame
// of the function. Rust says which values are like this: they only have constants, and nothing
// changes them or drops them.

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
        // The other kind of field is ..base
        let is_field_fixed = tree(field).kind == Node::StructField && is_fixed(tree(field).first);
        if !is_field_fixed {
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
    let has_parameter = type_(real_type).has & HAS_PARAMETER != 0;
    if has_parameter {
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

/// Returns true if one value can be used by all the calls of a function.
///
/// The type is not enough: an `Option<String>` can have a `String` to drop, but its value `None`
/// does not. `arguments` is 0 if the types of the function are not known yet.
unsafe fn is_shared_value(value_tree: u32, arguments: u32) -> bool {
    let written_type = known_type_of(value_tree);
    let mut type_id = resolve_all_variables(written_type);
    if arguments != 0 {
        type_id = concrete(type_id, arguments);
    }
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
    let is_division = operator == operator_made_of(b'/', 0, 0);
    let is_remainder = operator == operator_made_of(b'%', 0, 0);
    let can_divide_by_zero = !is_literal_not_zero(child(value_tree, RIGHT_VALUE));
    let can_stop = (is_division || is_remainder) && can_divide_by_zero;
    let is_and = operator == operator_made_of(b'&', b'&', 0);
    let is_or = operator == operator_made_of(b'|', b'|', 0);
    let left_type = known_type_of(tree(value_tree).first);
    return !can_stop && !is_and && !is_or && is_plain_type(left_type);
}

/// Returns true if a value only has constants, so it is the same for each call.
///
/// `&[1, 2 * 3]` is one. `[x, 1]` is not, because `x` is a variable.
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
            let is_deref = node.value as u8 == b'*';
            if is_deref || !is_plain_type(known_type_of(node.first)) {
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
            let is_constructor = type_info.kind == TypeKind::FunctionItem && type_info.detail == 1;
            if !is_constructor {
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
    // The other kinds are fixed if all their parts are
    let mut part = node.first;
    while part != 0 {
        if !is_fixed(part) {
            return false;
        }
        part = tree(part).next;
    }
    return true;
}
