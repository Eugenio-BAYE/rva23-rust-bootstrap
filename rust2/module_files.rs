// Copyright (C) 2026 Eugenio BAYE

// The files of the modules: mod a; reads a.rs or a/mod.rs

// Folder of the modules of a file: for a/b.rs it is a/b, and for a/mod.rs it is a
unsafe fn file_folder(path: *mut u8) -> u32 {
    let mut size = length(path);
    let mut start = size;
    while start > 0 && *path.add(start - 1) != b'/' {
        start -= 1;
    }
    let name = bytes(path.add(start), size - start);
    let owns_folder = same_text(name, b"mod.rs") || start == 0;
    if owns_folder {
        return name_number(bytes(path, start));
    }
    // .rs becomes /
    let text = TEXTS_SIZE;
    add_all_text(bytes(path, size - 3));
    add_text(b'/');
    return name_number(bytes(TEXTS.add(text), TEXTS_SIZE - text));
}

unsafe fn file_exists(path: *mut u8) -> bool {
    let file = open_file(path, READ_ONLY);
    if file < 0 {
        return false;
    }
    close_file(file);
    return true;
}

// The text of #[path = "text"], empty if there is none
unsafe fn path_attribute<'a>(item: u32) -> &'a [u8] {
    let attribute_token = find_attribute(item, K_PATH);
    if attribute_token == 0 {
        return b"";
    }
    return text_in_token(attribute_token + 1);
}

// mod a; reads a.rs, or a/mod.rs if there is no a.rs
unsafe fn read_module(item: u32, meaning: u32, module: u32) {
    let folder_name = definition(real_module(module)).folder;
    let folder = name_text(folder_name);
    let file = tree_file(item);
    let given = path_attribute(item);
    let mut path: *mut u8 = 0 as *mut u8;
    let start = TEXTS_SIZE;
    if given.len() > 0 {
        path = path_near(file, given);
    } else {
        add_all_text(folder);
        add_all_text(tree_name(item));
        add_all_text(b".rs");
        add_text(0);
        path = TEXTS.add(start);
        if !file_exists(path) {
            TEXTS_SIZE -= 4;
            add_all_text(b"/mod.rs");
            add_text(0);
        }
    }
    let owner = definition(meaning).owner;
    let first = read_tokens(path, crate_(owner).edition);
    let mut parser = new_parser(first, crate_(owner).edition);
    let file_number = parser.read_file();
    // For #[path], the modules inside are in the same folder
    if given.len() > 0 {
        let mut size = length(path);
        while size > 0 && *path.add(size - 1) != b'/' {
            size -= 1;
        }
        definition(meaning).folder = name_number(bytes(path, size));
    } else {
        definition(meaning).folder = file_folder(path);
    }
    if tree(file_number).first != 0 {
        tree(tree(item).last).next = tree(file_number).first;
        tree(item).last = tree(file_number).last;
    }
    add_attributes(item, attributes_of(file_number));
}

unsafe fn add_attributes(tree_id: u32, more: u32) {
    if attributes_of(tree_id) == 0 {
        set_attributes(tree_id, more);
        return;
    }
    let mut last = attributes_of(tree_id);
    while tree(last).next != 0 {
        last = tree(last).next;
    }
    tree(last).next = more;
}
