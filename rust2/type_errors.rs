// Copyright (C) 2026 Eugenio BAYE

// The first wrong type of an item. The error is shown at the end, when more types are known

static mut ERRORS: u32 = 0;
// The first error: tree, its type and the wanted one
static mut WRONG_TREE: u32 = 0;
static mut WRONG_TYPE: u32 = 0;
static mut WRONG_WANT: u32 = 0;

// tree_id is 0 if it is not known
unsafe fn wrong_type(tree_id: u32, found_type: u32, wanted_type: u32) {
    if ERRORS == 0 {
        WRONG_TREE = tree_id;
        WRONG_TYPE = found_type;
        WRONG_WANT = wanted_type;
    }
    ERRORS += 1;
}

// Stop if the types of an item are wrong
unsafe fn check_types(item: u32) {
    if ERRORS == 0 {
        return;
    }
    flush();
    put(b"type ");
    put_type(resolve_all_variables(WRONG_TYPE));
    if WRONG_WANT != 0 {
        put(b" and not ");
        put_type(resolve_all_variables(WRONG_WANT));
    }
    put(b"\n");
    let mut wrong_tree = WRONG_TREE;
    if wrong_tree == 0 {
        wrong_tree = item;
    }
    let node = tree(wrong_tree);
    let file = token(node.token as usize).file;
    fail_at(file, node.start as usize, b"wrong type here");
}
