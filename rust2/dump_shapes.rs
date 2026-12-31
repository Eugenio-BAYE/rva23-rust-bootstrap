// Copyright (C) 2026 Eugenio BAYE

// Write a tree without places, to compare it with what rustc writes after the macros. The ( ) are
// not the same there, so they are not written

// The code of #[automatically_derived] is written too
static mut SHOWS_DERIVED: bool = false;

fn is_silent(kind: Node) -> bool {
    return match kind {
        Node::Paren
        | Node::TypeParen
        | Node::PatternParen
        | Node::Items
        | Node::Nothing
        | Node::StatementEmpty => true,
        _ => false,
    };
}

fn has_operator(kind: Node) -> bool {
    return match kind {
        Node::Binary | Node::AssignOperator | Node::Unary | Node::Range | Node::PatternRange => {
            true
        }
        _ => false,
    };
}

unsafe fn is_assembly_call(tree_id: u32) -> bool {
    if tree(tree_id).kind == Node::Assembly {
        return true;
    }
    if tree(tree_id).kind != Node::MacroValue {
        return false;
    }
    let last_segment = tree(tree(tree_id).first).last;
    let name = tree(last_segment).value;
    return name == K_ASM || name == K_NAKED_ASM;
}

// What the derives of macro programs gave, that is not in the tree of the crate
unsafe fn put_derived() {
    SHOWS_DERIVED = true;
    let mut i: usize = 0;
    while i < DERIVED_COUNT {
        let file = (*DERIVED.add(i)).item;
        if tree(file).other != 0 {
            put_shape(file, 0);
        }
        i += 1;
    }
    SHOWS_DERIVED = false;
}

// format_args!, asm!, naked_asm! and global_asm! are parts of their own for rustc
unsafe fn keep_builtin_macro(tree_id: u32) {
    let node = tree(tree_id);
    let path = match node.kind {
        Node::MacroValue | Node::StatementMacro => node.first,
        Node::MacroItem => child(tree_id, MACRO_ITEM_PATH),
        _ => return,
    };
    let last_segment = tree(path).last;
    match tree(last_segment).value {
        K_FORMAT_ARGS | K_FORMAT_ARGS_NL | K_CONST_FORMAT_ARGS => node.kind = Node::FormatArguments,
        K_ASM | K_NAKED_ASM | K_GLOBAL_ASM => node.kind = Node::Assembly,
        _ => {}
    }
}

// $crate is the name of the crate of the macro, or crate
unsafe fn write_crate_name(node: &mut Tree) {
    let is_crate_name = node.kind == Node::Segment && node.value == K_DOLLAR_CRATE;
    if !is_crate_name {
        return;
    }
    let owner = token(node.token as usize).end;
    node.value = K_CRATE;
    if owner != CRATES_COUNT {
        node.value = crate_(owner).name;
    }
}

// The impls of the derives do not have the same code as in rustc, and rustc adds the names of std
unsafe fn is_not_compared(tree_id: u32) -> bool {
    let node = tree(tree_id);
    if node.kind == Node::ExternCrate {
        return true;
    }
    if node.kind == Node::Use {
        return find_attribute(tree_id, K_PRELUDE_IMPORT) != 0;
    }
    let item = if node.kind == Node::StatementItem {
        node.first
    } else {
        tree_id
    };
    return !SHOWS_DERIVED
        && tree(item).kind == Node::Impl
        && find_attribute(item, K_AUTOMATICALLY_DERIVED) != 0;
}

// The name, the operator, or the text of a part
unsafe fn put_shape_value(node: &Tree) {
    if node.kind == Node::TupleField {
        return;
    }
    if node.kind == Node::Literal {
        put_literal(token(node.value as usize));
        return;
    }
    let has_name = node.value != 0
        && node.value <= NAMES_COUNT
        && node.kind != Node::QualifiedPath
        && !has_operator(node.kind);
    if has_name {
        put(name_text(node.value));
    } else {
        put_number(node.value as u64);
    }
}

unsafe fn put_literal(literal: &Token) {
    let written = token_text(literal);
    if literal.kind == TokenKind::Integer {
        let number_info = integer_value(written);
        put_number(number_info.high);
        put(b":");
        put_number(number_info.low);
        put(&written[number_info.suffix..]);
    } else if literal.kind == TokenKind::Text {
        let start = TEXTS_SIZE;
        put_text(text_value(literal.kind, written));
        TEXTS_SIZE = start;
    } else {
        put(written);
    }
}

// Write the tree after the macros, to compare it with the one of rustc. Each line has the depth,
// the kind and the value
unsafe fn put_shape(tree_id: u32, depth: u32) {
    let node = tree(tree_id);
    let mut inside = depth;
    if node.kind == Node::TypeMacro {
        node.kind = Node::TypePattern;
    }
    keep_builtin_macro(tree_id);
    write_crate_name(node);
    if is_not_compared(tree_id) {
        return;
    }
    let is_statement = node.kind == Node::StatementValue || node.kind == Node::StatementSemicolon;
    let is_assembly = is_statement && is_assembly_call(node.first);
    let has_line = !is_silent(node.kind) && !is_assembly;
    if has_line {
        put_number(depth as u64);
        put(b" ");
        put_number(node.kind as u64);
        put(b" ");
        put_shape_value(node);
        put(b"\n");
        inside += 1;
    }
    let has_no_children = node.kind == Node::FormatArguments
        || node.kind == Node::Assembly
        || node.kind == Node::TypePattern;
    if has_no_children {
        return;
    }
    let mut current = node.first;
    while current != 0 {
        put_shape(current, inside);
        current = tree(current).next;
    }
}

// Without spaces, because rustc writes the ones of assert!() in another way
unsafe fn put_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        let is_visible_byte = text[i] != b'\n' && text[i] != b' ';
        if is_visible_byte {
            put_byte(text[i]);
        }
        i += 1;
    }
}
