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

    unsafe fn read_statement_macro(&mut self, statement: u32, group: u32, has_braces: bool) -> u32 {
        tree(statement).kind = Node::StatementMacro;
        tree(statement).other = group;
        // The last value of the macro is not the one of the block
        let has_semicolon = !has_braces && self.next_is(b';');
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
        let statement = self.start_tree(Node::Let);
        let is_super_let = self.is_word(K_SUPER) && self.is_word_at(1, K_LET);
        if is_super_let {
            self.go_to_next_token();
            tree(statement).flags = FLAG_SUPER;
        }
        if self.is_word(K_LET) {
            set_attributes(statement, attributes);
            return self.read_let_statement(statement);
        }
        if self.starts_item() {
            tree(statement).kind = Node::StatementItem;
            add_child(statement, self.read_item(attributes, false));
            return self.finish_tree(statement);
        }
        self.limits = STATEMENT;
        let is_builtin = self.is_word(K_BUILTIN) && self.is_at(1, b'#');
        let starts_with_path =
            self.is_path_word_at(0) && !is_builtin || self.next_operator() == TWO_COLONS;
        if starts_with_path {
            return self.read_path_statement(statement, attributes);
        }
        let value = self.read_first_value(attributes, 0);
        return self.finish_value_statement(statement, value);
    }

    // A statement that starts with a path: a macro, or a value like a.b = 1
    unsafe fn read_path_statement(&mut self, statement: u32, attributes: u32) -> u32 {
        let path = self.read_path(Style::Value);
        if !self.starts_macro_call() {
            let first = self.read_after_path(path);
            return self.read_rest_of_statement(statement, attributes, first);
        }
        self.go_to_next_token();
        let has_braces = self.next_is(b'{');
        let group = self.skip_group();
        // m! { } is complete, but m!(a) + 1 and m! { }.b are values
        let is_followed = self.next_is_only(b'.') || self.next_is(b'?');
        let is_whole_statement = has_braces && !is_followed || self.next_is(b';') || self.is_end();
        if is_whole_statement {
            set_attributes(statement, attributes);
            add_child(statement, path);
            return self.read_statement_macro(statement, group, has_braces);
        }
        let first = self.read_macro_value(path, group);
        return self.read_rest_of_statement(statement, attributes, first);
    }

    // What follows the first part of the value, like .b = 1
    unsafe fn read_rest_of_statement(
        &mut self,
        statement: u32,
        attributes: u32,
        first: u32,
    ) -> u32 {
        let left = self.read_after(first);
        let value = self.read_operators(left, 0);
        set_attributes(value, attributes);
        return self.finish_value_statement(statement, value);
    }

    unsafe fn finish_value_statement(&mut self, statement: u32, value: u32) -> u32 {
        add_child(statement, value);
        tree(statement).kind = Node::StatementValue;
        if self.accept(b';') {
            tree(statement).kind = Node::StatementSemicolon;
        } else {
            let can_lack_semicolon = self.next_is(b'}') || self.is_end() || self.is_complete(value);
            if !can_lack_semicolon {
                self.fail(b"\";\" or \"}\" expected");
            }
        }
        self.limits = 0;
        return self.finish_tree(statement);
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
        self.add_type_after(b':', statement);
        self.add_value_after(b'=', statement);
        let mut else_block: u32 = 0;
        if self.accept_word(K_ELSE) {
            else_block = self.read_block();
        }
        add_child(statement, self.tree_or_nothing(else_block));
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
