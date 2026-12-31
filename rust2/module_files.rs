// Copyright (C) 2026 Eugenio BAYE

// The files of the modules: mod a; reads a.rs or a/mod.rs

// Folder of the modules of a file: for a/b.rs it is a/b, and for a/mod.rs it is a
unsafe fn file_folder(path: *mut u8) -> u32 {
    let size = length(path);
    let folder_size = folder_size(path);
    let name = bytes(path.add(folder_size), size - folder_size);
    let owns_folder = same_text(name, b"mod.rs") || folder_size == 0;
    if owns_folder {
        return name_number(bytes(path, folder_size));
    }
    // .rs becomes /
    let start = TEXTS_SIZE;
    add_all_text(bytes(path, size - 3));
    add_text(b'/');
    return name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
}

// Size of a/b/ in a/b/c.rs
unsafe fn folder_size(path: *mut u8) -> usize {
    let mut size = length(path);
    while size > 0 && *path.add(size - 1) != b'/' {
        size -= 1;
    }
    return size;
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
    let written_path = path_attribute(item);
    let has_written_path = written_path.len() > 0;
    let path = if has_written_path {
        path_near(tree_file(item), written_path)
    } else {
        module_path(item, module)
    };
    let edition = crate_(definition(meaning).owner).edition;
    let first_token = read_tokens(path, edition);
    let mut parser = new_parser(first_token, edition);
    let file = parser.read_file();
    // For #[path], the modules inside are in the same folder
    definition(meaning).folder = if has_written_path {
        name_number(bytes(path, folder_size(path)))
    } else {
        file_folder(path)
    };
    if tree(file).first != 0 {
        tree(tree(item).last).next = tree(file).first;
        tree(item).last = tree(file).last;
    }
    add_attributes(item, attributes_of(file));
}

// a.rs in the folder of the module around, or a/mod.rs
unsafe fn module_path(item: u32, module: u32) -> *mut u8 {
    let start = TEXTS_SIZE;
    add_all_text(name_text(definition(real_module(module)).folder));
    add_all_text(tree_name(item));
    let end_of_name = TEXTS_SIZE;
    add_all_text(b".rs");
    add_text(0);
    let path = TEXTS.add(start);
    if !file_exists(path) {
        TEXTS_SIZE = end_of_name;
        add_all_text(b"/mod.rs");
        add_text(0);
    }
    return path;
}

// Folder for the modules inside mod a { }: a/ in the folder of the module around
unsafe fn inside_folder(item: u32, module: u32) -> u32 {
    let written_path = path_attribute(item);
    let start = TEXTS_SIZE;
    add_all_text(name_text(definition(real_module(module)).folder));
    if written_path.len() > 0 {
        add_all_text(written_path);
    } else {
        add_all_text(tree_name(item));
    }
    add_text(b'/');
    return name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
}

// Add attributes after the ones of a tree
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
