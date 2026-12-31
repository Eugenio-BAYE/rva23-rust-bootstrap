// Copyright (C) 2026 Eugenio BAYE

// The parts of a macro rule, like $a:expr: which tokens can start one, and where it ends

// The hidden bracket around a part of another macro. Then token.start is the kind of the part
fn is_group_of_part(token_info: &Token) -> bool {
    return token_info.kind == TokenKind::Open && token_info.symbol == 0;
}

// Can a part of this kind start here?
unsafe fn can_start(token_id: usize, to: usize, part: u32, edition: u32) -> bool {
    if token_id >= to {
        return false;
    }
    let token_info = token(token_id);
    if token_info.kind == TokenKind::Close {
        return false;
    }
    let is_group = is_group_of_part(token_info);
    let parser = new_parser(token_id, edition);
    return match part {
        K_TT | K_ITEM | K_STMT => true,
        // It can be empty, but only before these
        K_VIS => {
            is_group
                || token_info.kind == TokenKind::Name
                || token_info.kind == TokenKind::RawName
                || token_info.symbol == b','
                || can_start(token_id, to, K_TY, edition)
        }
        K_IDENT => {
            token_info.kind == TokenKind::RawName
                || token_info.kind == TokenKind::Name && token_info.value != K__
        }
        K_LIFETIME => token_info.kind == TokenKind::Lifetime,
        K_LITERAL if is_group => token_info.start == K_LITERAL,
        K_LITERAL => parser.is_literal() || is_symbol(token_id, b'-'),
        K_BLOCK if is_group => token_info.start == K_BLOCK,
        K_BLOCK => token_info.symbol == b'{',
        K_PATH | K_META => can_start_path(token_id, edition),
        K_TY => can_start_type(token_id, edition),
        K_PAT | K_PAT_PARAM => can_start_pattern(token_id, part, edition),
        K_EXPR | K_EXPR_2021 => can_start_value(token_id, part, edition),
        _ => {
            parser.fail(b"unknown kind of part in a macro");
            false
        }
    };
}

unsafe fn can_start_path(token_id: usize, edition: u32) -> bool {
    let token_info = token(token_id);
    if is_group_of_part(token_info) {
        let kind = token_info.start;
        return kind == K_PATH || kind == K_TY || kind == K_META;
    }
    let parser = new_parser(token_id, edition);
    return token_info.kind == TokenKind::Name
        || token_info.kind == TokenKind::RawName
        || parser.next_operator() == operator_made_of(b':', b':', 0);
}

unsafe fn can_start_type(token_id: usize, edition: u32) -> bool {
    let token_info = token(token_id);
    if is_group_of_part(token_info) {
        return token_info.start == K_TY || token_info.start == K_PATH;
    }
    let parser = new_parser(token_id, edition);
    let word = token_info.value;
    let symbol = token_info.symbol;
    return match token_info.kind {
        TokenKind::Name => {
            parser.starts_path()
                || word == K__
                || word == K_FOR
                || word == K_IMPL
                || word == K_FN
                || word == K_UNSAFE
                || word == K_EXTERN
                || word == K_DYN
        }
        TokenKind::RawName | TokenKind::Lifetime => true,
        TokenKind::Open => symbol == b'(' || symbol == b'[',
        TokenKind::Symbol => {
            parser.starts_path()
                || symbol == b'!'
                || symbol == b'*'
                || symbol == b'&'
                || symbol == b'?'
        }
        _ => false,
    };
}

unsafe fn can_start_pattern(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    if is_group_of_part(token_info) {
        return !is_never_value(token_info.start);
    }
    let parser = new_parser(token_id, edition);
    let word = token_info.value;
    let symbol = token_info.symbol;
    return match token_info.kind {
        TokenKind::Name => {
            !parser.is_reserved(word)
                || parser.starts_path()
                || parser.is_literal()
                || word == K__
                || word == K_REF
                || word == K_MUT
                || word == K_BOX
                || word == K_CONST
        }
        TokenKind::RawName => true,
        TokenKind::Open => symbol != b'{',
        TokenKind::Symbol => {
            parser.starts_path()
                || parser.is_range()
                || symbol == b'&'
                || symbol == b'-'
                || symbol == b'!'
                || symbol == b'|' && part == K_PAT
        }
        TokenKind::Lifetime => false,
        _ => true,
    };
}

// A part of this kind is never a value or a pattern
fn is_never_value(part: u32) -> bool {
    return part == K_ITEM || part == K_STMT || part == K_META || part == K_VIS;
}

unsafe fn can_start_value(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    if is_group_of_part(token_info) {
        return !is_never_value(token_info.start) && token_info.start != K_PAT;
    }
    let is_name = token_info.kind == TokenKind::Name;
    let is_let = is_name && token_info.value == K_LET;
    if is_let {
        return false;
    }
    // _ and const { } are values for a macro only since the edition 2024
    let is_const_block = token_info.value == K_CONST && is_open(token_id + 1, b'{');
    let is_new_value = is_name && (token_info.value == K__ || is_const_block);
    let is_refused = is_new_value && (part == K_EXPR_2021 || edition < 2024);
    if is_refused {
        return false;
    }
    return new_parser(token_id, edition).starts_value();
}

// Token after a part that starts here
unsafe fn part_end(token_id: usize, part: u32, edition: u32) -> usize {
    let token_info = token(token_id);
    // A value can go on after a part that is a value: $a + 1
    let can_go_on =
        part == K_EXPR || part == K_EXPR_2021 || part == K_TY || part == K_PAT || part == K_STMT;
    let is_whole_group = is_group_of_part(token_info) && part == token_info.start && !can_go_on;
    let is_one_tree = part == K_TT || is_whole_group;
    if is_one_tree {
        if token_info.kind == TokenKind::Open {
            return token_info.value as usize + 1;
        }
        return token_id + token_size(token_id);
    }
    let is_always_one_token = part == K_IDENT || part == K_LIFETIME;
    if is_always_one_token {
        return token_id + 1;
    }
    let mut parser = new_parser(token_id, edition);
    match part {
        K_EXPR | K_EXPR_2021 => parser.read_value(),
        K_TY => parser.read_type(),
        K_PAT => parser.read_pattern(),
        K_PAT_PARAM => parser.read_pattern_without_or(),
        K_PATH => parser.read_path(Style::Type),
        K_BLOCK => parser.read_block(),
        K_LITERAL => {
            if parser.next_is(b'-') {
                parser.read_unary()
            } else {
                parser.read_literal()
            }
        }
        K_VIS => parser.read_visibility(),
        K_META => parser.read_meta(),
        K_ITEM => {
            let attributes = parser.read_attributes(false);
            parser.read_item(attributes, false)
        }
        _ => parser.read_statement_part(),
    };
    let mut end = parser.used;
    // Also the hidden brackets that were opened in the part
    while token(end).kind == TokenKind::Close
        && token(end).symbol == 0
        && token(end).value as usize >= token_id
    {
        end += 1;
    }
    return end;
}
