// Copyright (C) 2026 Eugenio BAYE

// The words of #[repr(...)], that change the layout of a type

struct Repr {
    is_c: bool,
    // 0 if there is none
    integer: u32,
    packed: u64,
    align: u64,
}

// The words in #[repr(...)]
unsafe fn read_repr(attribute: u32, found_repr: &mut Repr) {
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        let word = token(i).value;
        let has_number = is_open(i + 1, b'(');
        let number_info = if has_number {
            integer_value(token_text(token(i + 2))).low
        } else {
            1
        };
        if word == K_PACKED {
            found_repr.packed = number_info;
        }
        let is_larger_align = word == K_ALIGN && number_info > found_repr.align;
        if is_larger_align {
            found_repr.align = number_info;
        }
        if is_integer_name(word) {
            found_repr.integer = word;
        }
        let is_word_c = token(i).kind == TokenKind::Name && same_text(token_text(token(i)), b"C");
        if is_word_c {
            found_repr.is_c = true;
        }
        i += if has_number { 4 } else { 1 };
    }
}

unsafe fn repr_of(item: u32) -> Repr {
    let mut found_repr = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    let mut attribute = attributes_of(item);
    while attribute != 0 {
        if meta_name(attribute) == K_REPR {
            read_repr(attribute, &mut found_repr);
        }
        attribute = tree(attribute).next;
    }
    return found_repr;
}

unsafe fn is_unsigned_repr(repr: &Repr) -> bool {
    return repr.integer != 0 && name_text(repr.integer)[0] == b'u';
}
