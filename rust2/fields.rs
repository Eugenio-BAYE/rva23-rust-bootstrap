// Copyright (C) 2026 Eugenio BAYE

// The numbers of the variants and of the fields, from their names or their trees.

// Number of a variant from the tree of its fields, 0 for a struct
unsafe fn variant_number(type_id: u32, fields: u32) -> u32 {
    if !is_named(type_(type_id), Def::Enum) {
        return 0;
    }
    let mut variant_tree = first_variant(type_tree(type_id));
    let mut index: u32 = 0;
    while variant_tree != 0 && child(variant_tree, VARIANT_FIELDS) != fields {
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    if variant_tree == 0 {
        stop_with_message(b"variant not found");
    }
    return index;
}

// The fields of the variant with this name
unsafe fn fields_of_variant(type_id: u32, name: u32) -> u32 {
    let mut variant_tree = first_variant(type_tree(type_id));
    while variant_tree != 0 && !same_text(tree_name(variant_tree), name_text(name)) {
        variant_tree = tree(variant_tree).next;
    }
    let has_fields = variant_tree != 0 && child(variant_tree, VARIANT_FIELDS) != 0;
    if !has_fields {
        stop_with_message(b"no variant with fields and this name");
    }
    return child(variant_tree, VARIANT_FIELDS);
}

unsafe fn variant_by_name(type_id: u32, name: &[u8]) -> u32 {
    let mut variant_tree = first_variant(type_tree(type_id));
    let mut index: u32 = 0;
    while variant_tree != 0 && !same_text(tree_name(variant_tree), name) {
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    return index;
}

unsafe fn has_negative(type_id: u32) -> bool {
    let mut i: u32 = 0;
    while i < layout_of(type_id).count {
        let is_negative = (shape_of(type_id, i).discriminant as i64) < 0;
        if is_negative {
            return true;
        }
        i += 1;
    }
    return false;
}

// Tag of a variant that is not the one with data
unsafe fn tag_of(type_id: u32, variant: u32) -> u64 {
    let own_layout = layout_of(type_id);
    let tag = if own_layout.data_variant == NO_VARIANT {
        shape_of(type_id, variant).discriminant
    } else {
        own_layout.first_tag + (variant - own_layout.tag_variant) as u64
    };
    return cut(tag, own_layout.tag_size);
}

unsafe fn field_place_number(fields: u32, name: u32) -> u32 {
    let wanted = named_field(fields, name, 0);
    let mut field = tree(fields).first;
    let mut index: u32 = 0;
    while field != wanted {
        index += 1;
        field = tree(field).next;
    }
    return index;
}

unsafe fn field_number(type_id: u32, name: u32) -> u32 {
    let fields = child(type_tree(type_id), STRUCT_FIELDS);
    return field_place_number(fields, name);
}

// Number in v.0. The lexer reads "0.1" of v.0.1 as one float: `other` of the tree is 1 for the part
// before the dot, and 2 for the part after
unsafe fn tuple_field_number(value_tree: u32) -> u32 {
    let node = tree(value_tree);
    let text = token_text(token(node.value as usize));
    let mut start: usize = 0;
    let mut end = text.len();
    if node.other != 0 {
        let mut dot: usize = 0;
        while text[dot] != b'.' {
            dot += 1;
        }
        let is_before_dot = node.other == 1;
        if is_before_dot {
            end = dot;
        } else {
            start = dot + 1;
        }
    }
    let mut number: u32 = 0;
    let mut place = start;
    while place < end {
        let digit = (text[place] - b'0') as u32;
        number = number * 10 + digit;
        place += 1;
    }
    return number;
}
