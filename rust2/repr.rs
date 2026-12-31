// Copyright (C) 2026 Eugenio BAYE

// The words of #[repr(...)], that change the layout of a type

struct Repr {
    is_c: bool,
    // The name in repr(u8), 0 if there is none
    integer: u32,
    // The largest alignment of a field, 0 if there is no limit
    packed: u64,
    align: u64,
}

const PLAIN_REPR: Repr = Repr {
    is_c: false,
    integer: 0,
    packed: 0,
    align: 1,
};

// The words in #[repr(...)]
unsafe fn read_repr(attribute: u32, found_repr: &mut Repr) {
    // After the word repr and its parenthesis
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        let word = token(i).value;
        // align(8), but packed alone is packed(1)
        let has_number = is_open(i + 1, b'(');
        let mut number: u64 = 1;
        if has_number {
            number = integer_value(token_text(token(i + 2))).low;
        }
        if word == K_PACKED {
            found_repr.packed = number;
        }
        if word == K_ALIGN {
            found_repr.align = higher_of(found_repr.align, number);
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
    let mut found_repr = PLAIN_REPR;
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
