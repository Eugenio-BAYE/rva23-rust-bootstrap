// Copyright (C) 2026 Eugenio BAYE

// Read the blocks and the statements inside

impl Parser {
    unsafe fn read_block(&mut self) -> u32 {
        let block_tree = self.start_tree(Node::Block);
        let limits = self.limits;
        self.expect(b'{');
        self.add_inner_attributes(block_tree);
        while !self.next_is(b'}') {
            add_child(block_tree, self.read_statement());
        }
        self.go_to_next_token();
        self.limits = limits;
        return self.finish_tree(block_tree);
    }

    unsafe fn read_statement_macro(&mut self, statement: u32, group: u32, with_brace: bool) -> u32 {
        tree(statement).kind = Node::StatementMacro;
        tree(statement).other = group;
        // The last value of the macro is not the one of the block
        let has_semicolon = !with_brace && self.next_is(b';');
        if has_semicolon {
            tree(statement).flags = FLAG_SEMICOLON;
        }
        self.accept(b';');
        return self.finish_tree(statement);
    }

    unsafe fn read_statement(&mut self) -> u32 {
        let start = self.token_ahead(0).start;
        if self.accept(b';') {
            return self.finish_tree(new_tree(Node::StatementEmpty, start));
        }
        let attributes = self.read_attributes(false);
        let statement_tree = self.start_tree(Node::Let);
        let is_super_let = self.is_word(K_SUPER) && self.is_word_at(1, K_LET);
        if is_super_let {
            self.go_to_next_token();
            tree(statement_tree).flags = FLAG_SUPER;
        }
        if self.is_word(K_LET) {
            set_attributes(statement_tree, attributes);
            return self.read_let_statement(statement_tree);
        }
        if self.starts_item() {
            tree(statement_tree).kind = Node::StatementItem;
            add_child(statement_tree, self.read_item(attributes, false));
            return self.finish_tree(statement_tree);
        }
        self.limits = STATEMENT;
        let mut value: u32 = 0;
        let is_builtin = self.is_word(K_BUILTIN) && self.is_at(1, b'#');
        let starts_macro_path = self.is_path_word_at(0) && !is_builtin
            || self.next_operator() == operator_made_of(b':', b':', 0);
        if starts_macro_path {
            // m! { } is complete, but m!(a) + 1 is a value
            let path = self.read_path(Style::Value);
            let is_macro_call = self.next_is(b'!') && self.token_ahead(1).kind == TokenKind::Open;
            if is_macro_call {
                self.go_to_next_token();
                let with_brace = self.next_is(b'{');
                let group = self.skip_group();
                let is_value =
                    self.next_operator() == operator_made_of(b'.', 0, 0) || self.next_is(b'?');
                let is_whole_statement =
                    with_brace && !is_value || self.next_is(b';') || self.is_end();
                if is_whole_statement {
                    set_attributes(statement_tree, attributes);
                    add_child(statement_tree, path);
                    return self.read_statement_macro(statement_tree, group, with_brace);
                }
                value = self.read_macro_value(path, group);
            } else {
                value = self.read_after_path(path);
            }
            value = self.read_after(value);
            value = self.read_operators(value, 0);
            set_attributes(value, attributes);
        } else {
            value = self.read_first_value(attributes, 0);
        }
        add_child(statement_tree, value);
        tree(statement_tree).kind = Node::StatementValue;
        if self.accept(b';') {
            tree(statement_tree).kind = Node::StatementSemicolon;
        } else if !self.next_is(b'}') && !self.is_end() && !self.is_complete(value) {
            self.fail(b"\";\" or \"}\" expected");
        }
        self.limits = 0;
        return self.finish_tree(statement_tree);
    }

    unsafe fn read_let_statement(&mut self, statement: u32) -> u32 {
        self.read_let_parts(statement);
        // A macro can end without ;
        if !self.is_end() {
            self.expect(b';');
        }
        return self.finish_tree(statement);
    }

    // let pattern: Type = value else { }
    unsafe fn read_let_parts(&mut self, statement: u32) {
        self.go_to_next_token();
        self.limits = 0;
        add_child(statement, self.read_pattern());
        let written_type = if self.accept(b':') {
            self.read_type()
        } else {
            self.nothing_tree()
        };
        add_child(statement, written_type);
        let first_value = if self.accept(b'=') {
            self.read_value()
        } else {
            self.nothing_tree()
        };
        add_child(statement, first_value);
        let else_block = if self.accept_word(K_ELSE) {
            self.read_block()
        } else {
            self.nothing_tree()
        };
        add_child(statement, else_block);
    }

    // $a:stmt, without its ;
    unsafe fn read_statement_part(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let statement = self.start_tree(Node::Let);
        set_attributes(statement, attributes);
        if self.is_word(K_LET) {
            self.read_let_parts(statement);
        } else if self.starts_item() {
            tree(statement).kind = Node::StatementItem;
            add_child(statement, self.read_item(attributes, false));
        } else {
            tree(statement).kind = Node::StatementValue;
            add_child(statement, self.read_limited_value(STATEMENT));
        }
        return self.finish_tree(statement);
    }

    unsafe fn is_end(&self) -> bool {
        return self.token_ahead(0).kind == TokenKind::End;
    }
}
