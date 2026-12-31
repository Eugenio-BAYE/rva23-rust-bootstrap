// Copyright (C) 2026 Eugenio BAYE

// Operators of one to three characters, and which ones are done first

// Operators with a higher number are done first
const LEVEL_ASSIGN: u32 = 1;
const LEVEL_RANGE: u32 = 2;
const LEVEL_OR: u32 = 3;
const LEVEL_AND: u32 = 4;
const LEVEL_COMPARE: u32 = 5;
const LEVEL_BIT_OR: u32 = 6;
const LEVEL_BIT_XOR: u32 = 7;
const LEVEL_BIT_AND: u32 = 8;
const LEVEL_SHIFT: u32 = 9;
const LEVEL_ADD: u32 = 10;
const LEVEL_MULTIPLY: u32 = 11;
const LEVEL_CAST: u32 = 12;

const TWO_COLONS: u32 = (b':' as u32) | ((b':' as u32) << 8);
const TWO_DOTS: u32 = (b'.' as u32) | ((b'.' as u32) << 8);
const THREE_DOTS: u32 = TWO_DOTS | ((b'.' as u32) << 16);
const THIN_ARROW: u32 = (b'-' as u32) | ((b'>' as u32) << 8);
const THICK_ARROW: u32 = (b'=' as u32) | ((b'>' as u32) << 8);
const LESS_OR_EQUAL: u32 = (b'<' as u32) | ((b'=' as u32) << 8);

// The level of an operator, 0 if it is not an operator between two values
fn level(operator: u32) -> u32 {
    let first_character = operator as u8;
    let second_character = (operator >> 8) as u8;
    let third_character = (operator >> 16) as u8;
    if second_character == 0 {
        return match first_character {
            b'=' => LEVEL_ASSIGN,
            b'<' | b'>' => LEVEL_COMPARE,
            b'|' => LEVEL_BIT_OR,
            b'^' => LEVEL_BIT_XOR,
            b'&' => LEVEL_BIT_AND,
            b'+' | b'-' => LEVEL_ADD,
            b'*' | b'/' | b'%' => LEVEL_MULTIPLY,
            _ => 0,
        };
    }
    if first_character == b'.' {
        return LEVEL_RANGE;
    }
    if third_character == b'=' {
        return LEVEL_ASSIGN;
    }
    if second_character == b'=' {
        return match first_character {
            b'=' | b'!' | b'<' | b'>' => LEVEL_COMPARE,
            _ => LEVEL_ASSIGN,
        };
    }
    if first_character != second_character {
        return 0;
    }
    return match first_character {
        b'|' => LEVEL_OR,
        b'&' => LEVEL_AND,
        b'<' | b'>' => LEVEL_SHIFT,
        _ => 0,
    };
}

// True if there is nothing between two symbols
fn is_joined(left: &Token, right: &Token) -> bool {
    return right.kind == TokenKind::Symbol && left.end == right.start && left.file == right.file;
}

unsafe fn operator_of(token_info: *mut Token) -> u32 {
    let first = &*token_info;
    if first.kind != TokenKind::Symbol {
        return 0;
    }
    // The next token always exists, because the last one is End
    let second = &*token_info.add(1);
    let has_second = is_joined(first, second) && is_double_operator(first.symbol, second.symbol);
    if !has_second {
        return operator_made_of(first.symbol, 0, 0);
    }
    let third = &*token_info.add(2);
    let has_third =
        is_joined(second, third) && is_triple_operator(first.symbol, second.symbol, third.symbol);
    if !has_third {
        return operator_made_of(first.symbol, second.symbol, 0);
    }
    return operator_made_of(first.symbol, second.symbol, third.symbol);
}

fn is_double_operator(first: u8, second: u8) -> bool {
    return match second {
        b'=' => match first {
            b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'&' | b'|' => {
                true
            }
            _ => false,
        },
        b'>' => first == b'-' || first == b'=' || first == b'>',
        b'<' | b'&' | b'|' | b':' | b'.' => first == second,
        _ => false,
    };
}

// <<= >>= ..= and ...
fn is_triple_operator(first: u8, second: u8, third: u8) -> bool {
    let is_shift = first == second && (first == b'<' || first == b'>');
    let is_range = first == b'.' && second == b'.';
    return match third {
        b'=' => is_shift || is_range,
        b'.' => is_range,
        _ => false,
    };
}

// An operator of up to 3 characters is one number
fn operator_made_of(left: u8, second: u8, third: u8) -> u32 {
    return (left as u32) | ((second as u32) << 8) | ((third as u32) << 16);
}
