// Copyright (C) 2026 Eugenio BAYE

// The attributes: #[cfg(unix)], #[derive(Clone)], #[inline]. An item with a cfg that is false is
// removed

// The token of the name. The name of unsafe(no_mangle) is no_mangle
unsafe fn meta_place(attribute: u32) -> usize {
    let token_id = tree(attribute).other as usize;
    let is_in_unsafe = token(token_id).kind == TokenKind::Name
        && token(token_id).value == K_UNSAFE
        && token(token_id + 1).kind == TokenKind::Open;
    if is_in_unsafe {
        return token_id + 2;
    }
    return token_id;
}

// The name of an attribute, 0 for a path like rustc_diagnostic::x
unsafe fn meta_name(attribute: u32) -> u32 {
    let token_id = tree(attribute).other as usize;
    let is_long_path = is_symbol(token_id + 1, b':') && is_symbol(token_id + 2, b':');
    if is_long_path {
        return 0;
    }
    return token(meta_place(attribute)).value;
}

// The token after the name of an attribute, 0 if the tree does not have it
unsafe fn find_attribute(tree_id: u32, name: u32) -> usize {
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        if meta_name(attribute) == name {
            return meta_place(attribute) + 1;
        }
        attribute = tree(attribute).next;
    }
    return 0;
}

// a, b in #[cfg_attr(condition, a, b)], then the attribute after it. Only this last one if
// the condition is false
unsafe fn attributes_of_cfg_attr(open: usize, owner: u32, after: u32) -> u32 {
    let mut parser = new_parser(open + 1, 2021);
    let is_true = parser.read_cfg_condition(owner);
    let mut first: u32 = 0;
    let mut last: u32 = 0;
    while is_true && parser.accept(b',') && !parser.next_is(b')') {
        let meta = parser.read_meta();
        if first == 0 {
            first = meta;
        } else {
            tree(last).next = meta;
        }
        last = meta;
    }
    if first == 0 {
        return after;
    }
    tree(last).next = after;
    return first;
}

// Replace the cfg_attr, and see if all the cfg are true
unsafe fn is_enabled(tree_id: u32, owner: u32) -> bool {
    let mut attribute = attributes_of(tree_id);
    let mut before: u32 = 0;
    while attribute != 0 {
        // The brackets of $( #[$m] )* are not a name
        while is_hidden(token(tree(attribute).other as usize)) {
            tree(attribute).other += 1;
        }
        let open = tree(attribute).other as usize + 1;
        let name = meta_name(attribute);
        let is_for_tests = name == K_TEST || name == K_BENCH || name == K_TEST_CASE;
        let is_removed = is_for_tests || is_false_cfg(name, open, owner);
        if is_removed {
            return false;
        }
        let after = tree(attribute).next;
        if name != K_CFG_ATTR {
            before = attribute;
            attribute = after;
            continue;
        }
        attribute = attributes_of_cfg_attr(open, owner, after);
        if before == 0 {
            set_attributes(tree_id, attribute);
        } else {
            tree(before).next = attribute;
        }
    }
    return true;
}

unsafe fn is_false_cfg(name: u32, open: usize, owner: u32) -> bool {
    let has_condition = name == K_CFG && is_open(open, b'(');
    if !has_condition {
        return false;
    }
    let mut parser = new_parser(open + 1, 2021);
    return !parser.read_cfg_condition(owner);
}

impl Parser {
    // all(unix, not(feature = "a"))
    unsafe fn read_cfg_condition(&mut self, owner: u32) -> bool {
        let name = self.token_ahead(0).value;
        let kind = self.token_ahead(0).kind;
        let is_not_a_name = kind != TokenKind::Name && kind != TokenKind::RawName;
        if is_not_a_name {
            self.fail(b"wrong cfg");
        }
        self.go_to_next_token();
        if !self.next_is(b'(') {
            let is_written_boolean = name == K_TRUE || name == K_FALSE;
            if is_written_boolean {
                return name == K_TRUE;
            }
            if !self.accept_operator(operator_made_of(b'=', 0, 0)) {
                return has_option(owner, name, 0);
            }
            let text = text_value(TokenKind::Text, token_text(self.token_ahead(0)));
            let value = name_number(text);
            self.go_to_next_token();
            return has_option(owner, name, value);
        }
        if name == K_VERSION {
            self.skip_group();
            return true;
        }
        self.go_to_next_token();
        let mut are_all_true = true;
        let mut is_one_true = false;
        while !self.next_is(b')') {
            if self.read_cfg_condition(owner) {
                is_one_true = true;
            } else {
                are_all_true = false;
            }
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        return match name {
            K_ALL => are_all_true,
            K_ANY => is_one_true,
            K_NOT => !is_one_true,
            _ => {
                self.fail(b"unknown cfg");
                false
            }
        };
    }

    // The inside of an attribute: path, path = value or path( )
    unsafe fn read_meta(&mut self) -> u32 {
        let attribute = self.start_tree(Node::Attribute);
        // unsafe(no_mangle)
        let is_in_unsafe = self.is_word(K_UNSAFE);
        if is_in_unsafe {
            self.go_to_next_token();
            self.expect(b'(');
        }
        tree(attribute).other = self.at as u32;
        self.read_path(Style::Plain);
        if self.token_ahead(0).kind == TokenKind::Open {
            self.skip_group();
        } else if self.accept_operator(operator_made_of(b'=', 0, 0)) {
            self.read_value();
        }
        if is_in_unsafe {
            self.expect(b')');
        }
        return self.finish_tree(attribute);
    }
}
