// Copyright (C) 2026 Eugenio BAYE

// The file, the line and the column of a call, for the message of a panic.

// By tree: address of its core::panic::Location in the memory of the program
static mut CALL_PLACES: *mut u64 = 0 as *mut u64;
// a[i] that calls a method: its place is the one of [
static mut IS_INDEX_CALL: bool = false;

struct SourcePlace {
    file: u16,
    // Byte in the file
    start: u32,
    token: u32,
}

/// Gives the address of a `core::panic::Location` for a call.
///
/// When `v[9]` fails, the message has "main.rs:3:14". The program finds these three things there.
unsafe fn call_location(tree_id: u32) -> u64 {
    let known_address = CALL_PLACES.add(tree_id as usize);
    if *known_address != 0 {
        return *known_address;
    }
    let mut place = place_of_call(tree_id);
    let is_made_by_macro = token(place.token as usize).context != 0;
    if is_made_by_macro {
        let macro_call = first_call(place.token);
        place.file = macro_call.file;
        place.start = macro_call.start;
    }
    *known_address = write_location(place.file, place.start);
    return *known_address;
}

unsafe fn place_of_call(tree_id: u32) -> SourcePlace {
    let is_index = IS_INDEX_CALL && tree(tree_id).kind == Node::Index;
    if is_index {
        let mut bracket = tree(child(tree_id, INDEX_NUMBER)).token - 1;
        // A macro can write [ with a hidden bracket after it
        while !is_open(bracket as usize, b'[') {
            bracket -= 1;
        }
        let token_info = token(bracket as usize);
        return SourcePlace {
            file: token_info.file,
            start: token_info.start,
            token: bracket,
        };
    }
    // For a method, the place is the one of its name
    let mut shown_tree = tree_id;
    if tree(tree_id).kind == Node::MethodCall {
        shown_tree = tree(tree(tree_id).first).next;
    }
    return SourcePlace {
        file: tree_file(shown_tree),
        start: tree(shown_tree).start,
        token: tree(shown_tree).token,
    };
}

// Write a Location in the memory of the program
unsafe fn write_location(file: u16, start: u32) -> u64 {
    let type_id = named_type(core_item(b"panic", b"Location"), 0);
    let location_layout = layout_of(type_id);
    let location = new_memory(location_layout.size, location_layout.align);
    let path = file_with_number(file).path;
    let file_name = FILE_NAMES.add(file as usize);
    if *file_name == 0 {
        *file_name = new_text(text_of_path(path));
    }
    let line = line_of(file, start);
    let column = column_of(file, start, line);
    let name_place = location.add(offset_by_name(type_id, b"filename") as usize);
    let line_place = location.add(offset_by_name(type_id, b"line") as usize);
    let column_place = location.add(offset_by_name(type_id, b"col") as usize);
    write_number(name_place, *file_name, 8);
    write_number(name_place.add(8), length(path) as u64, 8);
    write_number(line_place, line as u64, 4);
    write_number(column_place, column as u64, 4);
    return location as u64;
}

// Place of a field in a struct, from its name
unsafe fn offset_by_name(type_id: u32, name: &[u8]) -> u64 {
    let number = field_number(type_id, name_number(name));
    return field_offset(type_id, 0, number);
}
