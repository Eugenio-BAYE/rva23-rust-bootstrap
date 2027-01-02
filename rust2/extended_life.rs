// Copyright (C) 2026 Eugenio BAYE

// Values that live longer than their statement
//
// In "let x = &String::new();", the String has no variable, but it must live as long as x.

// By value, 1 if its temporary place lives as long as the variable of the let
static mut IS_EXTENDED: *mut u8 = 0 as *mut u8;

unsafe fn has_extended_life(value_tree: u32) -> bool {
    return *IS_EXTENDED.add(value_tree as usize) != 0;
}

unsafe fn set_has_extended_life(value_tree: u32, is_true: bool) {
    *IS_EXTENDED.add(value_tree as usize) = is_true as u8;
}

unsafe fn extend_fields(first: u32) {
    let mut field = first;
    while field != 0 {
        if tree(field).kind == Node::StructField {
            extend_life(tree(field).first);
        }
        field = tree(field).next;
    }
}

// Values in let x = &value that live as long as x
unsafe fn extend_life(value_tree: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::Reference => extend_place(node.first),
        Node::Paren | Node::Cast => extend_life(node.first),
        Node::Tuple | Node::Array => extend_all(node.first),
        Node::StructValue => {
            extend_fields(tree(node.first).next);
        }
        Node::Call => {
            let type_info = type_(known_type_of(node.first));
            let makes_a_value = is_constructor(type_info);
            if makes_a_value {
                extend_all(tree(node.first).next);
            }
        }
        Node::FormatArguments => {
            let mut current = tree(node.first).next;
            while current != 0 {
                extend_place(value_without_name(current));
                current = tree(current).next;
            }
        }
        Node::BlockValue => extend_last(node.first),
        Node::If => {
            extend_last(child(value_tree, IF_BLOCK));
            extend_life(child(value_tree, IF_ELSE));
        }
        Node::Match => {
            let mut arm = tree(node.first).next;
            while arm != 0 {
                extend_life(child(arm, ARM_VALUE));
                arm = tree(arm).next;
            }
        }
        _ => {}
    }
}

unsafe fn extend_all(first: u32) {
    let mut current = first;
    while current != 0 {
        extend_life(current);
        current = tree(current).next;
    }
}

unsafe fn extend_last(block: u32) {
    // For its super let
    set_has_extended_life(block, true);
    let statement = tree(block).last;
    let ends_with_value = statement != 0 && tree(statement).kind == Node::StatementValue;
    if ends_with_value {
        extend_life(tree(statement).first);
    }
}

unsafe fn extend_place(value_tree: u32) {
    set_has_extended_life(value_tree, true);
    let node = tree(value_tree);
    match node.kind {
        Node::FieldValue | Node::TupleField | Node::Index | Node::Paren => extend_place(node.first),
        Node::Unary => {
            if node.value as u8 == b'*' {
                extend_place(node.first);
            }
        }
        _ => {}
    }
    extend_life(value_tree);
}

// If a pattern has a name with ref
unsafe fn has_reference(pattern: u32) -> bool {
    let takes_reference =
        tree(pattern).kind == Node::PatternName && tree(pattern).flags & FLAG_REF != 0;
    if takes_reference {
        return true;
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_one_inside = is_pattern(tree(current).kind) && has_reference(current);
        if has_one_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}
