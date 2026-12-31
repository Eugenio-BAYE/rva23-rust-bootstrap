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
    put_known_names(node);
    put(b"\t");
    put_meaning(node);
    put(b"\n");
}

// a::b in a::b::c, if only a::b has a meaning before the types
unsafe fn put_known_names(path: &Tree) {
    let mut names_left = 1 + segments_after(path.first) - path.rest;
    let mut segment = path.first;
    while names_left > 0 {
        if segment != path.first {
            put(b"::");
        }
        if tree(segment).value == K_DOLLAR_CRATE {
            put(b"$crate");
        } else {
            put(tree_name(segment));
        }
        segment = tree(segment).next;
        names_left -= 1;
    }
}

unsafe fn put_meaning(path: &Tree) {
    if path.value == MEANS_SELF {
        put(b"Self");
        return;
    }
    if path.value == MEANS_DEFINITION {
        match definition(path.other).kind {
            Def::Constructor => put(b"value "),
            Def::Primitive => put(b"primitive "),
            _ => put(b"item "),
        }
        put_definition(path.other);
        return;
    }
    put(b"local ");
    let local = tree(path.other);
    let mut start = local.start;
    if local.kind == Node::TypeParameter {
        start = token(local.token as usize).start;
    }
    // The place is the one of ref or mut, that can be in another file
    let has_word = local.kind == Node::PatternName && local.flags & (FLAG_REF | FLAG_MUT) != 0;
    put_file_place(local.token - has_word as u32, start);
}

unsafe fn put_file_place(token_id: u32, start: u32) {
    let file_info = file_with_number(token(token_id as usize).file);
    put(text_of_path(file_info.path));
    put(b" ");
    put_number(start as u64);
}

// core::option::Option
unsafe fn put_definition(meaning: u32) {
    let info = definition(meaning);
    if info.kind == Def::Constructor {
        put_definition(info.parent);
        return;
    }
    if info.parent == 0 {
        let mut name = info.name;
        if info.kind != Def::Primitive {
            // The first module has the name of the crate
            name = crate_(info.owner).name;
        }
        put(name_text(name));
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
