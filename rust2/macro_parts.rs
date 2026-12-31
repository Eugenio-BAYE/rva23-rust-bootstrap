// Copyright (C) 2026 Eugenio BAYE

// The parts of a macro rule, like $a:expr: which tokens can start one, and where it ends

// Can a part of this kind start here?
unsafe fn can_start(token_id: usize, to: usize, part: u32, edition: u32) -> bool {
    if token_id >= to {
        return false;
    }
    let token_info = token(token_id);
    if token_info.kind == TokenKind::Close {
        return false;
    }
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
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
        K_LITERAL => {
            if is_group {
                token_info.start == K_LITERAL
            } else {
                parser.is_literal() || is_symbol(token_id, b'-')
            }
        }
        K_BLOCK => {
            if is_group {
                token_info.start == K_BLOCK
            } else {
                token_info.symbol == b'{'
            }
        }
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
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start == K_PATH || token_info.start == K_TY || token_info.start == K_META
    } else {
        token_info.kind == TokenKind::Name
            || token_info.kind == TokenKind::RawName
            || parser.next_operator() == operator_made_of(b':', b':', 0)
    }
}

unsafe fn can_start_type(token_id: usize, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start == K_TY || token_info.start == K_PATH
    } else {
        match token_info.kind {
            TokenKind::Name => {
                parser.starts_path()
                    || token_info.value == K__
                    || token_info.value == K_FOR
                    || token_info.value == K_IMPL
                    || token_info.value == K_FN
                    || token_info.value == K_UNSAFE
                    || token_info.value == K_EXTERN
                    || token_info.value == K_DYN
            }
            TokenKind::RawName | TokenKind::Lifetime => true,
            TokenKind::Open => token_info.symbol == b'(' || token_info.symbol == b'[',
            TokenKind::Symbol => {
                parser.starts_path()
                    || token_info.symbol == b'!'
                    || token_info.symbol == b'*'
                    || token_info.symbol == b'&'
                    || token_info.symbol == b'?'
            }
            _ => false,
        }
    }
}

unsafe fn can_start_pattern(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start != K_ITEM
            && token_info.start != K_STMT
            && token_info.start != K_META
            && token_info.start != K_VIS
    } else {
        match token_info.kind {
            TokenKind::Name => {
                !parser.is_reserved(token_info.value)
                    || parser.starts_path()
                    || parser.is_literal()
                    || token_info.value == K__
                    || token_info.value == K_REF
                    || token_info.value == K_MUT
                    || token_info.value == K_BOX
                    || token_info.value == K_CONST
            }
            TokenKind::RawName => true,
            TokenKind::Open => token_info.symbol != b'{',
            TokenKind::Symbol => {
                parser.starts_path()
                    || parser.is_range()
                    || token_info.symbol == b'&'
                    || token_info.symbol == b'-'
                    || token_info.symbol == b'!'
                    || token_info.symbol == b'|' && part == K_PAT
            }
            TokenKind::Lifetime => false,
            _ => true,
        }
    }
}

unsafe fn can_start_value(token_id: usize, part: u32, edition: u32) -> bool {
    let token_info = token(token_id);
    let is_group = token_info.kind == TokenKind::Open && token_info.symbol == 0;
    let parser = new_parser(token_id, edition);
    if is_group {
        token_info.start != K_ITEM
            && token_info.start != K_STMT
            && token_info.start != K_META
            && token_info.start != K_VIS
            && token_info.start != K_PAT
    } else {
        let is_let = token_info.kind == TokenKind::Name && token_info.value == K_LET;
        if is_let {
            return false;
        }
        let is_new = token_info.kind == TokenKind::Name
            && (token_info.value == K__
                || token_info.value == K_CONST && is_open(token_id + 1, b'{'));
        let is_refused_value = is_new && (part == K_EXPR_2021 || edition < 2024);
        if is_refused_value {
            return false;
        }
        parser.starts_value()
    }
}

// Token after a part that starts here
unsafe fn part_end(token_id: usize, part: u32, edition: u32) -> usize {
    let token_info = token(token_id);
    // A value can go on after a part that is a value: $a + 1
    let can_go_on =
        part == K_EXPR || part == K_EXPR_2021 || part == K_TY || part == K_PAT || part == K_STMT;
    let is_one_token = part == K_TT
        || token_info.kind == TokenKind::Open
            && token_info.symbol == 0
            && part == token_info.start
            && !can_go_on;
    if is_one_token {
        return if token_info.kind == TokenKind::Open {
            token_info.value as usize + 1
        } else {
            token_id + token_size(token_id)
        };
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
    while token(end).kind == TokenKind::Close
        && token(end).symbol == 0
        && token(end).value as usize >= token_id
    {
        end += 1;
    }
    return end;
}
