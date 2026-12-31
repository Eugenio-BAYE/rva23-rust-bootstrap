// Copyright (C) 2026 Eugenio BAYE

// Write what each path means

static mut LAST_CRATE_TREE: u32 = 0;

// What each path of the last crate means: place, names and meaning
unsafe fn put_names() {
    let mut i = LAST_CRATE_TREE;
    while i < TREES_COUNT {
        let node = tree(i);
        let has_meaning = node.kind == Node::Path
            && node.value != MEANS_NOTHING
            && token(node.token as usize).file != 0;
        if has_meaning {
            put_name(i);
        }
        i += 1;
    }
}

// Write a path of the source and what it means
unsafe fn put_name(path: u32) {
    let node = tree(path);
    let is_builtin_name = token(tree(node.first).token as usize).kind == TokenKind::Text;
    if is_builtin_name {
        put(b"text");
    } else {
        // $crate starts at $
        let is_dollar = tree(node.first).value == K_DOLLAR_CRATE;
        put_file_place(node.token, node.start - is_dollar as u32);
    }
    put(b"\t");
    let mut count: u32 = 0;
    let mut step = node.first;
    while step != 0 {
        count += 1;
        step = tree(step).next;
    }
    step = node.first;
    while count > node.rest {
        if step != node.first {
            put(b"::");
        }
        if tree(step).value == K_DOLLAR_CRATE {
            put(b"$crate");
        } else {
            put(tree_name(step));
        }
        step = tree(step).next;
        count -= 1;
    }
    put(b"\t");
    let other = tree(node.other);
    if node.value == MEANS_DEFINITION {
        let meaning = definition(node.other);
        put(if meaning.kind == Def::Constructor {
            b"value "
        } else if meaning.kind == Def::Primitive {
            b"primitive "
        } else {
            b"item "
        });
        put_definition(node.other);
    } else if node.value == MEANS_SELF {
        put(b"Self");
    } else {
        put(b"local ");
        let start = if other.kind == Node::TypeParameter {
            token(other.token as usize).start
        } else {
            other.start
        };
        // The place is the one of ref or mut, that can be in another file
        let before = other.kind == Node::PatternName && other.flags & (FLAG_REF | FLAG_MUT) != 0;
        put_file_place(other.token - before as u32, start);
    }
    put(b"\n");
}

unsafe fn put_file_place(token_id: u32, start: u32) {
    let file_info = file_with_number(token(token_id as usize).file);
    put(bytes(file_info.path, length(file_info.path)));
    put(b" ");
    put_number(start as u64);
}

unsafe fn put_definition(meaning: u32) {
    let info = definition(meaning);
    if info.kind == Def::Constructor {
        put_definition(info.parent);
        return;
    }
    if info.parent == 0 {
        put(if info.kind == Def::Primitive {
            name_text(info.name)
        } else {
            name_text(crate_(info.owner).name)
        });
        return;
    }
    put_definition(info.parent);
    put(b"::");
    if info.kind == Def::Block {
        put(b"*");
    } else {
        put(name_text(info.name));
    }
}
