// Copyright (C) 2026 Eugenio BAYE

// The attributes: #[cfg(unix)], #[derive(Clone)], #[inline]. An item with a cfg that is false is
// removed

// unsafe(no_mangle) is no_mangle
unsafe fn meta_place(left: u32) -> usize {
    let token_id = tree(left).other as usize;
    let is_unsafe_list = token(token_id).kind == TokenKind::Name
        && token(token_id).value == K_UNSAFE
        && token(token_id + 1).kind == TokenKind::Open;
    return if is_unsafe_list {
        token_id + 2
    } else {
        token_id
    };
}

unsafe fn meta_name(left: u32) -> u32 {
    let token_id = tree(left).other as usize;
    // rustc_diagnostic::x has no meaning here
    let is_long_path = is_symbol(token_id + 1, b':') && is_symbol(token_id + 2, b':');
    if is_long_path {
        return 0;
    }
    return token(meta_place(left)).value;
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
        let has_condition = name == K_CFG && is_open(open, b'(');
        if has_condition {
            let mut parser = new_parser(open + 1, 2021);
            if !parser.read_cfg_condition(owner) {
                return false;
            }
        }
        let is_for_tests = name == K_TEST || name == K_BENCH || name == K_TEST_CASE;
        if is_for_tests {
            return false;
        }
        let after = tree(attribute).next;
        if name == K_CFG_ATTR {
            let first = attributes_of_cfg_attr(open, owner, after);
            if before == 0 {
                set_attributes(tree_id, first);
            } else {
                tree(before).next = first;
            }
            attribute = first;
            continue;
        }
        before = attribute;
        attribute = after;
    }
    return true;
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
            let start = TEXTS_SIZE;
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
        let mut all = true;
        let mut any = false;
        while !self.next_is(b')') {
            if self.read_cfg_condition(owner) {
                any = true;
            } else {
                all = false;
            }
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        return match name {
            K_ALL => all,
            K_ANY => any,
            K_NOT => !any,
            _ => {
                self.fail(b"unknown cfg");
                false
            }
        };
    }

    // The inside of an attribute: path, path = value or path( )
    unsafe fn read_meta(&mut self) -> u32 {
        let attribute = self.start_tree(Node::Attribute);
        let is_group = self.is_word(K_UNSAFE);
        if is_group {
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
        if is_group {
            self.expect(b')');
        }
        return self.finish_tree(attribute);
    }
}
