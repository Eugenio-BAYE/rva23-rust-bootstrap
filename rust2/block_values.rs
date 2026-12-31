// Copyright (C) 2026 Eugenio BAYE

// Read the values that have blocks inside: if, match, loops, closures. Also return and break

impl Parser {
    // Words before the | of a closure
    unsafe fn is_closure_word(&self, place: usize) -> bool {
        return match self.word_at(place) {
            K_CONST | K_STATIC | K_ASYNC | K_MOVE | K_USE | K_GEN => true,
            _ => false,
        };
    }

    // Is there a closure here, after const, static, async and move?
    unsafe fn is_closure(&self) -> bool {
        let mut index: usize = 0;
        while self.is_closure_word(index) {
            index += 1;
        }
        let is_async_block = index > 0 && self.edition < 2018 && self.is_word(K_ASYNC);
        if is_async_block {
            return false;
        }
        let has_for_parameters = self.is_word_at(index, K_FOR) && self.is_at(index + 1, b'<');
        if has_for_parameters {
            return self.token_ahead(index + 2).kind == TokenKind::Lifetime
                || self.is_at(index + 2, b'>');
        }
        return self.is_at(index, b'|');
    }

    // unsafe { }, async move { }...
    unsafe fn is_block_with(&self, word: u32) -> bool {
        if !self.is_word(word) {
            return false;
        }
        if self.is_at(1, b'{') {
            return true;
        }
        return word != K_UNSAFE
            && word != K_CONST
            && self.is_word_at(1, K_MOVE)
            && self.is_at(2, b'{');
    }

    // async move { ... }, gen { ... }
    unsafe fn read_async_block(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::AsyncBlock;
        if self.accept_word(K_ASYNC) {
            tree(value_tree).flags |= FLAG_ASYNC;
        }
        if self.is_word(K_GEN) {
            self.go_to_next_token();
            tree(value_tree).flags |= FLAG_GEN;
        }
        if self.accept_word(K_MOVE) {
            tree(value_tree).flags |= FLAG_MOVE;
        }
        add_child(value_tree, self.read_block());
        return self.finish_tree(value_tree);
    }

    unsafe fn read_keyword_value(&mut self, value_tree: u32, word: u32) -> u32 {
        self.go_to_next_token();
        match word {
            K__ => tree(value_tree).kind = Node::AnyPlace,
            K_TRY => self.try_value(value_tree),
            K_IF => self.read_if_value(value_tree),
            K_LET => {
                tree(value_tree).kind = Node::LetCondition;
                add_child(value_tree, self.read_pattern());
                self.expect(b'=');
                let limits = self.limits;
                self.limits = limits & !STATEMENT;
                add_child(value_tree, self.read_value_from(LEVEL_AND + 1));
                self.limits = limits;
            }
            K_WHILE | K_FOR | K_LOOP => self.read_any_loop(value_tree, word),
            K_MATCH => self.read_match_value(value_tree),
            K_RETURN | K_YIELD | K_BECOME | K_DO | K_BREAK => {
                self.read_exit_value(value_tree, word)
            }
            K_CONTINUE => {
                tree(value_tree).kind = Node::Continue;
                if self.token_ahead(0).kind == TokenKind::Lifetime {
                    tree(value_tree).value = self.token_ahead(0).value;
                    self.go_to_next_token();
                }
            }
            _ => {
                self.fail(b"value expected");
            }
        }
        return self.finish_tree(value_tree);
    }

    unsafe fn try_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::TryBlock;
        let mut result: u32 = 0;
        let has_type_word = self.is_word(K_AS) || self.is_word(K_DO);
        if has_type_word {
            self.go_to_next_token();
        }
        if !self.next_is(b'{') {
            result = self.read_type();
        }
        add_child(value_tree, self.read_block());
        add_child(
            value_tree,
            if result == 0 {
                self.nothing_tree()
            } else {
                result
            },
        );
    }

    unsafe fn read_if_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::If;
        add_child(value_tree, self.read_limited_value(NO_STRUCT));
        add_child(value_tree, self.read_block());
        if !self.accept_word(K_ELSE) {
            self.add_nothing(value_tree);
        } else {
            let attributes = self.read_attributes(false);
            let is_wrong_else = !self.is_word(K_IF) && !self.next_is(b'{');
            if is_wrong_else {
                self.fail(b"\"{\" expected");
            }
            let other = self.read_primary();
            set_attributes(other, attributes);
            add_child(value_tree, other);
        }
    }

    unsafe fn read_match_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::Match;
        add_child(value_tree, self.read_limited_value(NO_STRUCT));
        self.expect(b'{');
        self.add_inner_attributes(value_tree);
        while !self.next_is(b'}') {
            add_child(value_tree, self.read_arm());
        }
        self.go_to_next_token();
    }

    // return, break, yield and become, with or without a value
    unsafe fn read_exit_value(&mut self, value_tree: u32, word: u32) {
        tree(value_tree).kind = match word {
            K_RETURN => Node::Return,
            K_YIELD => Node::Yield,
            K_BECOME => Node::Become,
            K_DO => Node::Yeet,
            _ => Node::Break,
        };
        if word == K_DO {
            self.expect_word(K_YEET);
        }
        let has_label = word == K_BREAK
            && self.token_ahead(0).kind == TokenKind::Lifetime
            && self.operator_at(1) != operator_made_of(b':', 0, 0);
        if has_label {
            tree(value_tree).value = self.token_ahead(0).value;
            self.go_to_next_token();
        }
        let is_block = self.next_is(b'{') && self.limits & NO_STRUCT != 0;
        let has_value = self.starts_value() && !is_block;
        let given_value = if has_value {
            self.read_limited_value(self.limits & NO_STRUCT)
        } else {
            self.nothing_tree()
        };
        add_child(value_tree, given_value);
    }

    unsafe fn read_any_loop(&mut self, value_tree: u32, word: u32) {
        if word == K_LOOP {
            tree(value_tree).kind = Node::Loop;
        } else if word == K_WHILE {
            tree(value_tree).kind = Node::While;
            add_child(value_tree, self.read_limited_value(NO_STRUCT));
        } else {
            tree(value_tree).kind = Node::For;
            add_child(value_tree, self.read_pattern());
            self.expect_word(K_IN);
            add_child(value_tree, self.read_limited_value(NO_STRUCT));
        }
        add_child(value_tree, self.read_block());
        // The attributes inside are the ones of the loop
        let body = tree(value_tree).last;
        set_attributes(value_tree, attributes_of(body));
        set_attributes(body, 0);
    }

    // 'name: before a loop or a block
    unsafe fn read_labeled(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).value = self.token_ahead(0).value;
        self.go_to_next_token();
        self.expect(b':');
        let word = self.token_ahead(0).value;
        let is_loop = self.is_word(K_LOOP) || self.is_word(K_WHILE) || self.is_word(K_FOR);
        if self.next_is(b'{') {
            tree(value_tree).kind = Node::BlockValue;
            add_child(value_tree, self.read_block());
            tree(tree(value_tree).first).start = tree(value_tree).start;
        } else if is_loop {
            self.go_to_next_token();
            self.read_any_loop(value_tree, word);
        } else {
            self.fail(b"loop or block expected");
        }
        return self.finish_tree(value_tree);
    }

    unsafe fn read_arm(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let arm_tree = self.start_tree(Node::Arm);
        set_attributes(arm_tree, attributes);
        add_child(arm_tree, self.read_pattern());
        let condition = if self.accept_word(K_IF) {
            self.read_value()
        } else {
            self.nothing_tree()
        };
        add_child(arm_tree, condition);
        if !self.accept_operator(operator_made_of(b'=', b'>', 0)) {
            // Only possible for a pattern that never matches
            self.add_nothing(arm_tree);
            if !self.next_is(b'}') {
                self.expect(b',');
            }
            return self.finish_tree(arm_tree);
        }
        let value_tree = self.read_limited_value(STATEMENT);
        add_child(arm_tree, value_tree);
        self.finish_tree(arm_tree);
        let limits = self.limits;
        self.limits = STATEMENT;
        let is_complete = self.is_complete(value_tree);
        self.limits = limits;
        let needs_comma = !self.accept(b',') && !is_complete && !self.next_is(b'}');
        if needs_comma {
            self.fail(b"\",\" expected");
        }
        return arm_tree;
    }

    // The words before the first |. It returns the generics of for<'a>, or 0
    unsafe fn read_closure_words(&mut self, value_tree: u32) -> u32 {
        let mut generics: u32 = 0;
        loop {
            if self.accept_word(K_FOR) {
                generics = self.read_generics();
            } else if self.accept_word(K_CONST) {
                tree(value_tree).flags |= FLAG_CONST;
            } else if self.accept_word(K_STATIC) {
                tree(value_tree).flags |= FLAG_STATIC;
            } else if self.accept_word(K_ASYNC) {
                tree(value_tree).flags |= FLAG_ASYNC;
            } else if self.accept_word(K_GEN) {
                tree(value_tree).flags |= FLAG_GEN;
            } else if self.accept_word(K_MOVE) || self.accept_word(K_USE) {
                tree(value_tree).flags |= FLAG_MOVE;
            } else {
                break;
            }
        }
        return generics;
    }

    unsafe fn read_closure_parameter(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let parameter = self.start_tree(Node::Parameter);
        set_attributes(parameter, attributes);
        add_child(parameter, self.read_pattern_without_or());
        let given_type = if self.accept(b':') {
            self.read_type()
        } else {
            self.nothing_tree()
        };
        add_child(parameter, given_type);
        return self.finish_tree(parameter);
    }

    unsafe fn read_closure(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::Closure;
        let generics = self.read_closure_words(value_tree);
        let given_generics = if generics == 0 {
            self.nothing_tree()
        } else {
            generics
        };
        add_child(value_tree, given_generics);
        let list = self.start_tree(Node::Parameters);
        self.expect(b'|');
        while !self.next_is(b'|') {
            add_child(list, self.read_closure_parameter());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'|');
        add_child(value_tree, self.finish_tree(list));
        let result = self.read_result_type(true);
        add_child(value_tree, result);
        // With a type, the closure ends after the block: || -> u8 { 1 }() is a call
        let with_type = tree(result).kind != Node::Nothing;
        let body = if with_type {
            self.read_primary()
        } else {
            self.read_limited_value(self.limits & NO_STRUCT)
        };
        add_child(value_tree, body);
        return self.finish_tree(value_tree);
    }
}
