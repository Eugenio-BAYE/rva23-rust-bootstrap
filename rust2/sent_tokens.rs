// Copyright (C) 2026 Eugenio BAYE

// Send the tokens of a call to a macro program

// Kinds of tokens in the messages
const SENT_NAME: u32 = 0;
const SENT_RAW_NAME: u32 = 1;
const SENT_LIFETIME: u32 = 2;
const SENT_LITERAL: u32 = 3;
const SENT_SYMBOL: u32 = 4;
const SENT_JOINED_SYMBOL: u32 = 5;
const SENT_OPEN: u32 = 6;
const SENT_CLOSE: u32 = 7;

// A symbol that touches the next one, like the first one of ->
unsafe fn is_joined_symbol(token_id: usize) -> bool {
    return token(token_id).kind == TokenKind::Symbol
        && is_joined(token(token_id), token(token_id + 1));
}

unsafe fn sent_kind(token_id: usize) -> u32 {
    if is_joined_symbol(token_id) {
        return SENT_JOINED_SYMBOL;
    }
    return match token(token_id).kind {
        TokenKind::Name => SENT_NAME,
        TokenKind::RawName => SENT_RAW_NAME,
        TokenKind::Lifetime => SENT_LIFETIME,
        TokenKind::Symbol => SENT_SYMBOL,
        TokenKind::Open => SENT_OPEN,
        TokenKind::Close => SENT_CLOSE,
        _ => SENT_LITERAL,
    };
}

unsafe fn send_token(token_id: usize, place: u32) {
    let token_info = token(token_id);
    send_number(sent_kind(token_id));
    send_number(place);
    let is_name = token_info.kind == TokenKind::Name || token_info.kind == TokenKind::RawName;
    // The brackets around what $a:expr found have no text
    let is_without_text = is_hidden_bracket(token_id, TokenKind::Open)
        || is_hidden_bracket(token_id, TokenKind::Close);
    if is_name {
        send_text(name_text(token_info.value));
    } else if is_without_text {
        send_text(b"");
    } else {
        send_text(token_text(token_info));
    }
}

// What $a:vis found is between brackets without text
unsafe fn is_hidden_bracket(token_id: usize, kind: TokenKind) -> bool {
    return token(token_id).kind == kind && token(token_id).symbol == 0;
}

// An item can start or end inside hidden brackets, then only one of the two is in its tokens
unsafe fn is_hidden_bracket_without_other(token_id: usize, from: usize, to: usize) -> bool {
    let is_hidden = is_hidden_bracket(token_id, TokenKind::Open)
        || is_hidden_bracket(token_id, TokenKind::Close);
    if !is_hidden {
        return false;
    }
    let other = token(token_id).value as usize;
    return other < from || other >= to;
}

// Send the tokens between two places. The result is their count, like for the other functions
// that send a part
unsafe fn send_part(from: usize, to: usize) -> u32 {
    let mut count: u32 = 0;
    let mut token_id = from;
    while token_id < to {
        if is_hidden_bracket_without_other(token_id, from, to) {
            token_id += 1;
            continue;
        }
        if token(token_id).kind == TokenKind::Doc {
            count += send_doc(token_id);
        } else {
            send_token(token_id, token_id as u32);
            count += 1;
        }
        token_id += 1;
    }
    return count;
}

// /// text is #[doc = "text"] for a macro
unsafe fn send_doc(comment: usize) -> u32 {
    let first = TOKENS_COUNT;
    emit_doc(token_text(token(comment)));
    let end = TOKENS_COUNT;
    let mut token_id = first;
    while token_id < end {
        send_token(token_id, comment as u32);
        token_id += 1;
    }
    TOKENS_COUNT = first;
    return (end - first) as u32;
}

// //! text is about the file or the module, not about the next item
unsafe fn is_doc_of_next(token_id: usize) -> bool {
    if token(token_id).kind != TokenKind::Doc {
        return false;
    }
    return token_text(token(token_id))[2] != b'!';
}

// The comments just before an attribute, an item or a field
unsafe fn send_docs_before(place: usize) -> u32 {
    let mut first = place;
    while is_doc_of_next(first - 1) {
        first -= 1;
    }
    return send_part(first, place);
}

unsafe fn send_symbol(symbol: &[u8], place: usize) -> u32 {
    send_number(SENT_SYMBOL);
    send_number(place as u32);
    send_text(symbol);
    return 1;
}

unsafe fn send_bracket(kind: u32, symbol: &[u8], place: usize) -> u32 {
    send_number(kind);
    send_number(place as u32);
    send_text(symbol);
    return 1;
}

// A list of tokens: their count, then the tokens
unsafe fn send_list(from: usize, to: usize) {
    let count_place = MESSAGE_SIZE;
    send_number(0);
    let count = send_part(from, to);
    write_number_at(count_place, count);
}

// The attributes of an item, a field or a variant, without the ones that rust2 has used
unsafe fn send_attributes(tree_id: u32) -> u32 {
    let mut count: u32 = 0;
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        let name = meta_name(attribute);
        let is_used = name == K_CFG
            || name == K_CFG_ATTR
            || derive_name(attribute) == K_DERIVE
            || derive_name(attribute) == K_DERIVE_CONST;
        if !is_used {
            count += send_attribute(attribute);
        }
        attribute = tree(attribute).next;
    }
    return count;
}

unsafe fn send_attribute(attribute: u32) -> u32 {
    let first = tree(attribute).other as usize;
    let before = token(first - 1);
    let is_whole = before.kind == TokenKind::Open && before.symbol == b'[';
    // What $a:meta found is between brackets without text
    let is_found_by_rule = before.kind == TokenKind::Open && before.symbol == 0;
    let has_brackets = is_whole || is_found_by_rule;
    // The one of a cfg_attr ends before a comma
    let mut end = tree(attribute).token_end as usize;
    if has_brackets {
        end = before.value as usize;
    }
    let mut count: u32 = 0;
    let mut hash = first;
    if is_whole {
        // It starts with # and [. Macros of rustc read the column of #
        hash = first - 2;
        count += send_docs_before(hash);
    }
    count += send_symbol(b"#", hash);
    count += send_bracket(SENT_OPEN, b"[", first);
    count += send_part(first, end);
    count += send_bracket(SENT_CLOSE, b"]", first);
    return count;
}

// The fields or the variants between two brackets, without the ones whose cfg is false
unsafe fn send_members(open: usize, first: u32) -> u32 {
    let close = token(open).value as usize;
    let mut count = send_part(open, open + 1);
    let mut member = first;
    while member != 0 {
        count += send_attributes(member);
        count += send_docs_before(first_token(member));
        count += send_type(member);
        count += send_symbol(b",", close);
        member = tree(member).next;
    }
    count += send_part(close, close + 1);
    return count;
}

// The token before from is a hidden bracket, closed at to or before
unsafe fn is_opened_before(from: usize, to: usize) -> bool {
    let bracket = from - 1;
    let is_closed_inside = token(bracket).value as usize <= to;
    return is_hidden_bracket(bracket, TokenKind::Open) && is_closed_inside;
}

// The token at to is a hidden bracket, opened at from or after
unsafe fn is_closed_after(from: usize, to: usize) -> bool {
    let is_opened_inside = token(to).value as usize >= from;
    return is_hidden_bracket(to, TokenKind::Close) && is_opened_inside;
}

// The first token of an item or a field, with the hidden brackets around its start
unsafe fn first_token(tree_id: u32) -> usize {
    let mut from = tree(tree_id).token as usize;
    let to = tree(tree_id).token_end as usize;
    while is_opened_before(from, to) {
        from -= 1;
    }
    return from;
}

// The token after an item or a field, and after the hidden brackets around its end
unsafe fn token_after(tree_id: u32) -> usize {
    let from = first_token(tree_id);
    let mut to = tree(tree_id).token_end as usize;
    while is_closed_after(from, to) {
        to += 1;
    }
    return to;
}

// A type or a variant, without its attributes
unsafe fn send_type(tree_id: u32) -> u32 {
    let from = first_token(tree_id);
    let to = token_after(tree_id);
    let mut open: usize = 0;
    // The first field or variant, and the bracket before it
    let mut first: u32 = 0;
    if tree(tree_id).kind == Node::Enum {
        open = token(tree(tree_id).token_end as usize - 1).value as usize;
        first = child(tree_id, FIRST_VARIANT);
    } else if tree(tree_id).kind != Node::Field {
        let fields = variant_fields(tree_id);
        first = tree(fields).first;
        open = tree(fields).token as usize;
    }
    if first == 0 {
        return send_part(from, to);
    }
    let close = token(open).value as usize;
    let mut count = send_part(from, open);
    count += send_members(open, first);
    count += send_part(close + 1, to);
    return count;
}

// Also derive, because the item is read again
unsafe fn send_all_attributes(tree_id: u32) -> u32 {
    let mut count: u32 = 0;
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        let name = meta_name(attribute);
        let is_used = name == K_CFG || name == K_CFG_ATTR;
        if !is_used {
            count += send_attribute(attribute);
        }
        attribute = tree(attribute).next;
    }
    return count;
}
