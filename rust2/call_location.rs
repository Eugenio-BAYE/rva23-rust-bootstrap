// Copyright (C) 2026 Eugenio BAYE

// The file, the line and the column of a call, for the message of a panic.

// By tree: address of its core::panic::Location in the memory of the program
static mut CALL_PLACES: *mut u64 = 0 as *mut u64;
// a[i] that calls a method: its place is the one of [
static mut IS_INDEX_CALL: bool = false;

// The file, the line and the column of a call, for the message of a panic. The result is
// the address of a Location
unsafe fn call_location(tree_id: u32) -> u64 {
    let known = CALL_PLACES.add(tree_id as usize);
    if *known != 0 {
        return *known;
    }
    // For a method, its name
    let at = if tree(tree_id).kind == Node::MethodCall {
        tree(tree(tree_id).first).next
    } else {
        tree_id
    };
    let mut file = tree_file(at);
    let mut place = tree(at).start;
    let mut place_token = tree(at).token;
    let is_index = IS_INDEX_CALL && tree(tree_id).kind == Node::Index;
    if is_index {
        place_token = tree(child(tree_id, INDEX_NUMBER)).token - 1;
        // A macro can write [ with a hidden bracket after it
        while !is_open(place_token as usize, b'[') {
            place_token -= 1;
        }
        file = token(place_token as usize).file;
        place = token(place_token as usize).start;
    }
    let is_made_by_macro = token(place_token as usize).context != 0;
    if is_made_by_macro {
        let call = first_call(place_token);
        file = call.file;
        place = call.start;
    }
    let type_id = named_type(core_item(b"panic", b"Location"), 0);
    let memory = new_memory(layout_of(type_id).size, layout_of(type_id).align);
    let path = file_with_number(file).path;
    let name = FILE_NAMES.add(file as usize);
    if *name == 0 {
        *name = new_text(text_of_path(path));
    }
    let name_offset = offset_by_name(type_id, b"filename");
    let name_at = memory.add(name_offset as usize);
    write_number(name_at, *name, 8);
    write_number(name_at.add(8), length(path) as u64, 8);
    let line = line_of(file, place);
    let line_offset = offset_by_name(type_id, b"line");
    write_number(memory.add(line_offset as usize), line as u64, 4);
    let column_offset = offset_by_name(type_id, b"col");
    write_number(
        memory.add(column_offset as usize),
        column_of(file, place, line),
        4,
    );
    *known = memory as u64;
    return *known;
}

// Place of a field in a struct, from its name
unsafe fn offset_by_name(type_id: u32, name: &[u8]) -> u64 {
    let number = field_number(type_id, name_number(name));
    return field_offset(type_id, 0, number);
}
