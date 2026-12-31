// Copyright (C) 2026 Eugenio BAYE

// The field that a.name or a.0 means, and its type

// Field by its name, or by its place if the name is 0
unsafe fn named_field(fields: u32, name: u32, place: u32) -> u32 {
    let mut field = tree(fields).first;
    let mut index: u32 = 0;
    let is_place = name != 0 && is_digit(name_text(name)[0]);
    let mut wanted = place;
    if is_place {
        wanted = integer_value(name_text(name)).low as u32;
    }
    while field != 0 {
        let is_place_wanted = name == 0 || is_place;
        if is_place_wanted {
            if index == wanted {
                return field;
            }
        } else {
            if tree(field).value == name {
                return field;
            }
        }
        index += 1;
        field = tree(field).next;
    }
    return 0;
}

// module is where the field is used, 0 to see the private ones
unsafe fn field_type(type_id: u32, name: u32, place: u32, module: u32) -> u32 {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Tuple {
        let is_tuple_field = name == 0 && place < type_info.count;
        return if is_tuple_field {
            type_part(type_id, place)
        } else {
            0
        };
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
    let cannot_be_used =
        field == 0 || module != 0 && !is_visible(visibility_module(field, meaning.parent), module);
    if cannot_be_used {
        return 0;
    }
    let written = type_from(child(field, FIELD_TYPE), meaning.tree);
    return replace_parameters(written, type_id);
}
