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

// Write the tree after the macros, to compare it with the one of rustc
unsafe fn put_shape(tree_id: u32, depth: u32) {
    let node = tree(tree_id);
    let mut inside = depth;
    if node.kind == Node::TypeMacro {
        node.kind = Node::TypePattern;
    }
    let is_macro = node.kind == Node::MacroValue
        || node.kind == Node::StatementMacro
        || node.kind == Node::MacroItem;
    if is_macro {
        // The ones that rustc also keeps
        let name = tree(
            tree(if node.kind == Node::MacroItem {
                child(tree_id, MACRO_ITEM_PATH)
            } else {
                node.first
            })
            .last,
        )
        .value;
        let is_format =
            name == K_FORMAT_ARGS || name == K_FORMAT_ARGS_NL || name == K_CONST_FORMAT_ARGS;
        let is_builtin_kept =
            is_format || name == K_ASM || name == K_NAKED_ASM || name == K_GLOBAL_ASM;
        if is_builtin_kept {
            node.kind = if is_format {
                Node::FormatArguments
            } else {
                Node::Assembly
            };
        }
    }
    let is_crate_name = node.kind == Node::Segment && node.value == K_DOLLAR_CRATE;
    if is_crate_name {
        let owner = token(node.token as usize).end;
        node.value = if owner == CRATES_COUNT {
            K_CRATE
        } else {
            crate_(owner).name
        };
    }
    // Not the same code as rustc, or added by rustc
    let is_derived_impl = !SHOWS_DERIVED
        && node.kind == Node::StatementItem
        && tree(node.first).kind == Node::Impl
        && find_attribute(node.first, K_AUTOMATICALLY_DERIVED) != 0;
    if is_derived_impl {
        return;
    }
    let is_derived = !SHOWS_DERIVED
        && node.kind == Node::Impl
        && find_attribute(tree_id, K_AUTOMATICALLY_DERIVED) != 0;
    if is_derived {
        return;
    }
    let is_added_by_compiler = node.kind == Node::Use
        && find_attribute(tree_id, K_PRELUDE_IMPORT) != 0
        || node.kind == Node::ExternCrate;
    if is_added_by_compiler {
        return;
    }
    let is_statement = node.kind == Node::StatementValue || node.kind == Node::StatementSemicolon;
    let is_assembly = is_statement && is_assembly_call(node.first);
    let is_written = !is_silent(node.kind) && !is_assembly;
    if is_written {
        put_number(depth as u64);
        put(b" ");
        put_number(node.kind as u64);
        put(b" ");
        let has_name = node.value != 0
            && node.value <= NAMES_COUNT
            && node.kind != Node::TupleField
            && node.kind != Node::QualifiedPath
            && !has_operator(node.kind);
        if node.kind == Node::Literal {
            let label = token(node.value as usize);
            if label.kind == TokenKind::Integer {
                let number_info = integer_value(token_text(label));
                put_number(number_info.high);
                put(b":");
                put_number(number_info.low);
                put(&token_text(label)[number_info.suffix..]);
            } else if label.kind == TokenKind::Text {
                let start = TEXTS_SIZE;
                let written = token_text(label);
                put_text(text_value(label.kind, written));
                TEXTS_SIZE = start;
            } else {
                put(token_text(label));
            }
        } else if has_name {
            put(name_text(node.value));
        } else if node.kind != Node::TupleField {
            put_number(node.value as u64);
        }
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
