// Copyright (C) 2026 Eugenio BAYE

// Read the types, like &'a [u8], fn(A) -> B or dyn Trait + Send

impl Parser {
    // -> type, or nothing
    unsafe fn read_result_type(&mut self, with_plus: bool) -> u32 {
        if !self.accept_operator(operator_made_of(b'-', b'>', 0)) {
            return self.nothing_tree();
        }
        return if with_plus {
            self.read_type()
        } else {
            self.read_type_without_plus()
        };
    }

    unsafe fn read_type(&mut self) -> u32 {
        let start = self.token_ahead(0).start;
        let tree_id = self.read_type_without_plus();
        // A trait without dyn, in old sources
        let kind = tree(tree_id).kind;
        let has_no_more_bounds = !self.next_is(b'+')
            || self.next_operator() != operator_made_of(b'+', 0, 0)
            || kind != Node::TypePath && kind != Node::TypeParen && kind != Node::TypeDyn;
        if has_no_more_bounds {
            return tree_id;
        }
        let dyn_type = new_tree(Node::TypeDyn, start);
        let bounds = new_tree(Node::Bounds, start);
        if kind == Node::TypeDyn {
            // The start was for<'a> Trait
            add_child(bounds, tree(tree(tree_id).first).first);
        } else {
            let bound = new_tree(Node::TraitBound, start);
            self.add_nothing(bound);
            let mut inside = tree_id;
            while tree(inside).kind == Node::TypeParen {
                inside = tree(inside).first;
            }
            add_child(bound, tree(inside).first);
            add_child(bounds, self.finish_tree(bound));
        }
        while self.accept(b'+') {
            if !self.starts_bound() {
                break;
            }
            add_child(bounds, self.read_bound());
        }
        add_child(dyn_type, self.finish_tree(bounds));
        return self.finish_tree(dyn_type);
    }

    unsafe fn is_function_type(&self) -> bool {
        let mut index: usize = 0;
        let has_safety_word = self.is_word_at(index, K_UNSAFE) || self.is_word_at(index, K_SAFE);
        if has_safety_word {
            index += 1;
        }
        if self.is_word_at(index, K_EXTERN) {
            index += 1;
            if self.token_ahead(index).kind == TokenKind::Text {
                index += 1;
            }
        }
        return self.is_word_at(index, K_FN);
    }

    // $type::name
    unsafe fn is_part_of_path(&self) -> bool {
        let end = self.token_ahead(0).value as usize;
        let after = self.visible(end + 1);
        return operator_of(TOKENS.add(after)) == operator_made_of(b':', b':', 0);
    }

    // &pin mut T, &pin const T
    unsafe fn is_pinned(&self) -> bool {
        return self.is_word(K_PIN) && (self.is_word_at(1, K_MUT) || self.is_word_at(1, K_CONST));
    }

    // After the & of a type
    unsafe fn read_reference_type(&mut self, tree_id: u32) {
        tree(tree_id).kind = Node::TypeReference;
        let lifetime = if self.token_ahead(0).kind == TokenKind::Lifetime {
            self.read_lifetime()
        } else {
            self.nothing_tree()
        };
        add_child(tree_id, lifetime);
        if self.is_pinned() {
            self.go_to_next_token();
            tree(tree_id).other = 1;
            self.accept_word(K_CONST);
        }
        if self.accept_word(K_MUT) {
            tree(tree_id).flags = FLAG_MUT;
        }
        add_child(tree_id, self.read_type_without_plus());
    }

    // for<'a> Trait, after the generics
    unsafe fn read_trait_type_with_generics(&mut self, tree_id: u32, generics: u32) {
        let bounds = new_tree(Node::Bounds, tree(tree_id).start);
        let bound = new_tree(Node::TraitBound, tree(tree_id).start);
        add_child(bound, generics);
        add_child(bound, self.read_path(Style::Type));
        add_child(bounds, self.finish_tree(bound));
        add_child(tree_id, self.finish_tree(bounds));
        tree(tree_id).kind = Node::TypeDyn;
    }

    unsafe fn read_type_without_plus(&mut self) -> u32 {
        let tree_id = self.start_tree(Node::TypePath);
        if self.next_is(b'(') {
            return self.read_tuple_type(tree_id);
        }
        let is_macro_part = is_part(self.token_ahead(0), K_TY) && !self.is_part_of_path();
        if is_macro_part {
            return self.read_macro_part();
        }
        if self.accept(b'!') {
            tree(tree_id).kind = Node::TypeNever;
        } else if self.accept(b'*') {
            tree(tree_id).kind = Node::TypePointer;
            if self.accept_word(K_MUT) {
                tree(tree_id).flags = FLAG_MUT;
            } else {
                self.expect_word(K_CONST);
            }
            add_child(tree_id, self.read_type_without_plus());
        } else if self.accept(b'[') {
            add_child(tree_id, self.read_type());
            tree(tree_id).kind = Node::TypeSlice;
            if self.accept(b';') {
                tree(tree_id).kind = Node::TypeArray;
                add_child(tree_id, self.read_value());
            }
            self.expect(b']');
        } else if self.accept(b'&') {
            self.read_reference_type(tree_id);
        } else if self.accept_word(K_IMPL) {
            tree(tree_id).kind = Node::TypeImpl;
            add_child(tree_id, self.read_bounds());
        } else if self.is_word(K_DYN) && self.is_dyn() {
            self.go_to_next_token();
            tree(tree_id).kind = Node::TypeDyn;
            add_child(tree_id, self.read_bounds());
        } else if self.is_word(K__) {
            self.go_to_next_token();
            tree(tree_id).kind = Node::TypeInfer;
        } else if self.is_function_type() {
            return self.read_function_type(tree_id, self.nothing_tree());
        } else if self.is_word(K_FOR) {
            self.go_to_next_token();
            let generics = self.read_generics();
            if self.is_function_type() {
                return self.read_function_type(tree_id, generics);
            }
            self.read_trait_type_with_generics(tree_id, generics);
        } else if self.is_word(K_UNSAFE) && self.is_at(1, b'<') {
            self.go_to_next_token();
            tree(tree_id).kind = Node::TypeBinder;
            add_child(tree_id, self.read_generics());
            add_child(tree_id, self.read_type());
        } else if self.next_operator() == operator_made_of(b'.', b'.', b'.') {
            self.accept_operator(operator_made_of(b'.', b'.', b'.'));
            tree(tree_id).kind = Node::TypeVariadic;
        } else if self.starts_path() {
            add_child(tree_id, self.read_path(Style::Type));
            let is_macro_call = self.next_is(b'!')
                && self.next_operator() == operator_made_of(b'!', 0, 0)
                && self.token_ahead(1).kind == TokenKind::Open;
            if is_macro_call {
                self.go_to_next_token();
                tree(tree_id).kind = Node::TypeMacro;
                tree(tree_id).other = self.skip_group();
            }
        } else if self.next_is(b'?') || self.token_ahead(0).kind == TokenKind::Lifetime {
            tree(tree_id).kind = Node::TypeDyn;
            add_child(tree_id, self.read_bounds());
        } else {
            self.fail(b"type expected");
        }
        return self.finish_tree(tree_id);
    }

    // In the edition 2015, dyn can be a name
    unsafe fn is_dyn(&self) -> bool {
        if self.edition >= 2018 {
            return true;
        }
        let next = self.token_ahead(1).kind;
        return next == TokenKind::Lifetime
            || self.is_path_word_at(1) && !self.is_word_at(1, K_AS)
            || self.is_at(1, b'?')
            || self.is_word_at(1, K_FOR)
            || self.is_at(1, b'(');
    }

    unsafe fn read_tuple_type(&mut self, tree_id: u32) -> u32 {
        let mut comma = false;
        self.expect(b'(');
        while !self.next_is(b')') {
            add_child(tree_id, self.read_type());
            comma = self.accept(b',');
            if !comma {
                break;
            }
        }
        self.expect(b')');
        let is_one =
            tree(tree_id).first != 0 && tree(tree_id).first == tree(tree_id).last && !comma;
        tree(tree_id).kind = if is_one {
            Node::TypeParen
        } else {
            Node::TypeTuple
        };
        return self.finish_tree(tree_id);
    }

    unsafe fn read_function_type(&mut self, tree_id: u32, generics: u32) -> u32 {
        tree(tree_id).kind = Node::TypeFunction;
        add_child(tree_id, generics);
        if self.accept_word(K_UNSAFE) {
            tree(tree_id).flags = FLAG_UNSAFE;
        }
        self.read_extern_abi(tree_id);
        self.expect_word(K_FN);
        let list = self.start_tree(Node::Parameters);
        self.expect(b'(');
        while !self.next_is(b')') {
            let attributes = self.read_attributes(false);
            let parameter = self.start_tree(Node::Parameter);
            set_attributes(parameter, attributes);
            // The names are not needed
            let mut index: usize = 0;
            if self.is_word(K_MUT) {
                index = 1;
            }
            let has_parameter_name = (self.is_name_at(index)
                || self.is_word_at(index, K__)
                || self.is_word_at(index, K_SELF))
                && self.operator_at(index + 1) == operator_made_of(b':', 0, 0);
            if has_parameter_name {
                add_child(parameter, self.read_pattern_without_or());
                self.expect(b':');
            } else {
                self.add_nothing(parameter);
            }
            add_child(parameter, self.read_type());
            add_child(list, self.finish_tree(parameter));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(tree_id, self.finish_tree(list));
        add_child(tree_id, self.read_result_type(false));
        return self.finish_tree(tree_id);
    }

    unsafe fn read_extern_abi(&mut self, tree_id: u32) {
        if !self.accept_word(K_EXTERN) {
            return;
        }
        tree(tree_id).flags |= FLAG_EXTERN;
        if self.token_ahead(0).kind == TokenKind::Text {
            tree(tree_id).other = self.at as u32;
            self.go_to_next_token();
        }
    }
}
