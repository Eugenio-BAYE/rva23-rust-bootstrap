// Copyright (C) 2026 Eugenio BAYE

// Operators of one to three characters, and which ones are done first

// True if there is nothing between two symbols
fn is_joined(left: &Token, right: &Token) -> bool {
    return right.kind == TokenKind::Symbol && left.end == right.start && left.file == right.file;
}

// The longest operator that starts at a token, 0 if there is none. The one after
// it in memory always exists, because the End token is not a symbol
unsafe fn operator_of(token_info: *mut Token) -> u32 {
    let first = &*token_info;
    if first.kind != TokenKind::Symbol {
        return 0;
    }
    let first_character = first.symbol;
    let mut second_character: u8 = 0;
    let mut third_character: u8 = 0;
    let second = &*token_info.add(1);
    if is_joined(first, second) {
        second_character = second.symbol;
        let third = &*token_info.add(2);
        if is_joined(second, third) {
            third_character = third.symbol;
        }
    }
    let is_shift =
        first_character == second_character && (first_character == b'<' || first_character == b'>');
    if is_shift {
        let equal_sign = if third_character == b'=' {
            third_character
        } else {
            0
        };
        return operator_made_of(first_character, second_character, equal_sign);
    }
    let is_range = first_character == b'.' && second_character == b'.';
    if is_range {
        let has_three_characters = third_character == b'=' || third_character == b'.';
        let last_character = if has_three_characters {
            third_character
        } else {
            0
        };
        return operator_made_of(first_character, second_character, last_character);
    }
    let is_double = first_character == second_character
        && (first_character == b'&' || first_character == b'|' || first_character == b':');
    if is_double {
        return operator_made_of(first_character, second_character, 0);
    }
    let is_arrow = first_character == b'-' && second_character == b'>'
        || first_character == b'=' && second_character == b'>';
    if is_arrow {
        return operator_made_of(first_character, second_character, 0);
    }
    let with_equal = match first_character {
        b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'&' | b'|' => {
            second_character == b'='
        }
        _ => false,
    };
    return operator_made_of(
        first_character,
        if with_equal { second_character } else { 0 },
        0,
    );
}

// An operator of up to 3 characters is one number
fn operator_made_of(left: u8, second: u8, third: u8) -> u32 {
    return left as u32 | (second as u32) << 8 | (third as u32) << 16;
}
