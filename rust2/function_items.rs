// Copyright (C) 2026 Eugenio BAYE

// Read the functions: their words, their parameters and their body

impl Parser {
    // Words before the fn of a function
    unsafe fn is_function_word(&self, place: usize) -> bool {
        return match self.word_at(place) {
            K_CONST | K_ASYNC | K_UNSAFE | K_SAFE | K_GEN | K_FINAL => true,
            _ => false,
        };
    }

    unsafe fn starts_function(&self, from: usize) -> bool {
        let mut place = from;
        loop {
            if self.is_function_word(place) {
                place += 1;
            } else if self.is_word_at(place, K_EXTERN) {
                place += 1;
                if self.token_ahead(place).kind == TokenKind::Text {
                    place += 1;
                }
            } else {
                return self.is_word_at(place, K_FN);
            }
        }
    }

    unsafe fn read_function(&mut self, item_tree: u32, in_trait: bool) {
        loop {
            if self.accept_word(K_CONST) {
                tree(item_tree).flags |= FLAG_CONST;
            } else if self.accept_word(K_ASYNC) {
                tree(item_tree).flags |= FLAG_ASYNC;
            } else if self.accept_word(K_UNSAFE) {
                tree(item_tree).flags |= FLAG_UNSAFE;
            } else if self.accept_word(K_SAFE) {
                tree(item_tree).flags |= FLAG_SAFE;
            } else if self.accept_word(K_GEN) {
                tree(item_tree).flags |= FLAG_GEN;
            } else if self.accept_word(K_FINAL) {
                // No impl can replace it
                tree(item_tree).flags |= FLAG_FINAL;
            } else if self.is_word(K_EXTERN) {
                self.read_extern_abi(item_tree);
            } else {
                break;
            }
        }
        self.expect_word(K_FN);
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        let list = self.start_tree(Node::Parameters);
        self.expect(b'(');
        while !self.next_is(b')') {
            let attributes = self.read_attributes(false);
            let is_self_first = tree(list).first == 0 && self.is_self();
            let parameter = if is_self_first {
                self.read_self_parameter()
            } else {
                self.read_parameter(in_trait)
            };
            set_attributes(parameter, attributes);
            add_child(list, parameter);
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(item_tree, self.finish_tree(list));
        add_child(item_tree, self.read_result_type(true));
        add_child(item_tree, self.read_where_clause());
        if self.accept(b';') {
            self.add_nothing(item_tree);
            return;
        }
        let body = self.read_block();
        add_child(item_tree, body);
        // The attributes inside are the ones of the function
        self.move_attributes(body, item_tree);
    }

    unsafe fn move_attributes(&self, from: u32, to: u32) {
        let first = attributes_of(from);
        set_attributes(from, 0);
        if attributes_of(to) == 0 {
            set_attributes(to, first);
            return;
        }
        let mut last = attributes_of(to);
        while tree(last).next != 0 {
            last = tree(last).next;
        }
        tree(last).next = first;
    }

    // self, mut self, &self, &'a mut self
    unsafe fn is_self(&self) -> bool {
        let mut index: usize = 0;
        if self.next_is(b'&') {
            index = 1;
            if self.token_ahead(1).kind == TokenKind::Lifetime {
                index = 2;
            }
            if self.is_word_at(index, K_PIN) {
                index += 1;
            }
            if self.is_word_at(index, K_CONST) {
                index += 1;
            }
        }
        if self.is_word_at(index, K_MUT) {
            index += 1;
        }
        return self.is_word_at(index, K_SELF)
            && self.operator_at(index + 1) != operator_made_of(b':', b':', 0);
    }

    // self, mut self, &self, &'a mut self or self: Type
    unsafe fn read_self_parameter(&mut self) -> u32 {
        let parameter = self.start_tree(Node::SelfParameter);
        if self.accept(b'&') {
            tree(parameter).flags = FLAG_REF;
        }
        let lifetime = if self.token_ahead(0).kind == TokenKind::Lifetime {
            self.read_lifetime()
        } else {
            self.nothing_tree()
        };
        add_child(parameter, lifetime);
        if self.is_word(K_PIN) {
            self.go_to_next_token();
            tree(parameter).other = 1;
            self.accept_word(K_CONST);
        }
        if self.accept_word(K_MUT) {
            tree(parameter).flags |= FLAG_MUT;
        }
        self.expect_word(K_SELF);
        let given_type = if self.accept(b':') {
            self.read_type()
        } else {
            self.nothing_tree()
        };
        add_child(parameter, given_type);
        return self.finish_tree(parameter);
    }

    unsafe fn read_parameter(&mut self, in_trait: bool) -> u32 {
        let new_parameter = self.start_tree(Node::Parameter);
        let mut with_name = self.next_operator() != operator_made_of(b'.', b'.', b'.');
        let can_lack_name = in_trait && self.edition < 2018;
        if can_lack_name {
            let mut index: usize = 0;
            while self.is_at(index, b'&') || self.is_word_at(index, K_MUT) {
                index += 1;
            }
            with_name = (self.is_name_at(index) || self.is_word_at(index, K__))
                && self.operator_at(index + 1) == operator_made_of(b':', 0, 0);
        }
        if with_name {
            add_child(new_parameter, self.read_pattern_without_or());
            self.expect(b':');
        } else {
            self.add_nothing(new_parameter);
        }
        add_child(new_parameter, self.read_type());
        return self.finish_tree(new_parameter);
    }
}
