// Copyright (C) 2026 Eugenio BAYE

// The field that a.name or a.0 means, and its type

// Field by its name, or by its place if the name is 0
unsafe fn named_field(fields: u32, name: u32, place: u32) -> u32 {
    let mut wanted_place = place;
    let is_number = name != 0 && is_digit(name_text(name)[0]);
    if is_number {
        // The name 0 in a.0
        wanted_place = integer_value(name_text(name)).low as u32;
    }
    let has_name = name != 0 && !is_number;
    let mut field = tree(fields).first;
    let mut field_place: u32 = 0;
    while field != 0 {
        let is_wanted = if has_name {
            tree(field).value == name
        } else {
            field_place == wanted_place
        };
        if is_wanted {
            return field;
        }
        field_place += 1;
        field = tree(field).next;
    }
    return 0;
}

// Type of a field, or 0. module is where the field is used, 0 to see the private ones
unsafe fn field_type(type_id: u32, name: u32, place: u32, module: u32) -> u32 {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Tuple {
        let has_place = name == 0 && place < type_info.count;
        if has_place {
            return type_part(type_id, place);
        }
        return 0;
    }
    if type_info.kind != TypeKind::Named {
        return 0;
    }
    let meaning = definition(type_info.subject);
    let has_no_fields = meaning.kind != Def::Struct && meaning.kind != Def::Union;
    if has_no_fields {
        return 0;
    }
    let field = named_field(child(meaning.tree, STRUCT_FIELDS), name, place);
    if field == 0 {
        return 0;
    }
    let is_private = module != 0 && !is_visible(visibility_module(field, meaning.parent), module);
    if is_private {
        return 0;
    }
    return type_of_field(field, type_id);
}
