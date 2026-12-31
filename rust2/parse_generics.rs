// Copyright (C) 2026 Eugenio BAYE

// Read what is between < and >, the bounds like Trait + 'a, and the where

impl Parser {
    // <'a, type, value, name = type, name: bounds>
    unsafe fn read_generic_arguments(&mut self) -> u32 {
        let list = self.start_tree(Node::GenericArguments);
        self.expect(b'<');
        while !self.next_is(b'>') {
            self.read_attributes(false);
            add_child(list, self.read_generic_argument());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.finish_tree(list);
    }

    // A value where a type is also possible: number, -number or { }
    unsafe fn starts_constant(&self) -> bool {
        return self.is_literal()
            || is_part(self.token_ahead(0), K_EXPR)
            || self.next_is(b'-')
            || self.next_is(b'{')
            || self.is_word(K_CONST) && self.is_at(1, b'{');
    }

    unsafe fn read_constant_argument(&mut self) -> u32 {
        if self.next_is(b'-') {
            return self.read_unary();
        }
        let is_whole_value =
            self.next_is(b'{') || self.is_word(K_CONST) || is_part(self.token_ahead(0), K_EXPR);
        if is_whole_value {
            return self.read_primary();
        }
        if self.is_literal() {
            return self.read_literal();
        }
        let value_tree = self.start_tree(Node::ValuePath);
        add_child(value_tree, self.read_path(Style::Type));
        return self.finish_tree(value_tree);
    }

    unsafe fn read_generic_argument(&mut self) -> u32 {
        let is_lifetime = self.token_ahead(0).kind == TokenKind::Lifetime && !self.is_at(1, b'+');
        if is_lifetime {
            return self.read_lifetime();
        }
        if self.starts_constant() {
            return self.read_constant_argument();
        }
        let start = self.token_ahead(0).start;
        let tree_id = self.read_type();
        let is_equal = self.next_operator() == operator_made_of(b'=', 0, 0);
        let is_only_type = !is_equal && self.next_operator() != operator_made_of(b':', 0, 0);
        if is_only_type {
            return tree_id;
        }
        // It was not a type, but the name of a type of a trait
        let has_no_name =
            tree(tree_id).kind != Node::TypePath || tree(tree(tree_id).first).kind != Node::Path;
        if has_no_name {
            self.fail(b"\",\" expected");
        }
        let segment = tree(tree(tree_id).first).first;
        let constraint = new_tree(Node::Constraint, start);
        tree(constraint).value = tree(segment).value;
        let arguments = tree(segment).first;
        add_child(constraint, arguments);
        self.go_to_next_token();
        if !is_equal {
            add_child(constraint, self.read_bounds());
        } else if self.starts_constant() {
            add_child(constraint, self.read_constant_argument());
        } else {
            add_child(constraint, self.read_type());
        }
        return self.finish_tree(constraint);
    }

    // (type, type) -> type, or (..)
    unsafe fn read_paren_arguments(&mut self) -> u32 {
        let list = self.start_tree(Node::ParenArguments);
        self.expect(b'(');
        if self.accept_operator(operator_made_of(b'.', b'.', 0)) {
            tree(list).flags = FLAG_REST;
            self.expect(b')');
            return self.finish_tree(list);
        }
        let types = self.start_tree(Node::Parameters);
        while !self.next_is(b')') {
            self.read_attributes(false);
            add_child(types, self.read_type());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(list, self.finish_tree(types));
        add_child(list, self.read_result_type(false));
        return self.finish_tree(list);
    }

    unsafe fn starts_bound(&self) -> bool {
        let can_be_bound = self.token_ahead(0).kind == TokenKind::Lifetime || self.starts_path();
        if can_be_bound {
            return true;
        }
        if self.next_is(b'[') {
            return self.is_word_at(1, K_CONST) && self.is_at(2, b']');
        }
        return self.next_is(b'?')
            || self.next_is(b'~')
            || self.next_is(b'!')
            || self.next_is(b'(')
            || self.is_word(K_FOR)
            || self.is_word(K_CONST)
            || self.is_word(K_ASYNC)
            || self.is_word(K_USE);
    }

    unsafe fn read_bounds(&mut self) -> u32 {
        let list = self.start_tree(Node::Bounds);
        while self.starts_bound() {
            add_child(list, self.read_bound());
            if self.next_operator() != operator_made_of(b'+', 0, 0) {
                break;
            }
            self.go_to_next_token();
        }
        return self.finish_tree(list);
    }

    unsafe fn read_bound(&mut self) -> u32 {
        if self.token_ahead(0).kind == TokenKind::Lifetime {
            return self.read_lifetime();
        }
        let bound_tree = self.start_tree(Node::TraitBound);
        if self.accept_word(K_USE) {
            tree(bound_tree).kind = Node::UseBound;
            add_child(bound_tree, self.read_capture_list());
            return self.finish_tree(bound_tree);
        }
        let with_paren = self.accept(b'(');
        let mut generics: u32 = 0;
        if self.is_word(K_FOR) {
            self.go_to_next_token();
            generics = self.read_generics();
        }
        loop {
            if self.accept(b'?') {
                tree(bound_tree).flags |= FLAG_MAYBE;
            } else if self.accept(b'!') {
                tree(bound_tree).flags |= FLAG_NOT;
            } else if self.accept(b'~') {
                self.expect_word(K_CONST);
                tree(bound_tree).flags |= FLAG_MAYBE_CONST;
            } else if self.accept(b'[') {
                self.expect_word(K_CONST);
                self.expect(b']');
                tree(bound_tree).flags |= FLAG_MAYBE_CONST;
            } else if self.accept_word(K_CONST) {
                tree(bound_tree).flags |= FLAG_CONST;
            } else if self.is_word(K_ASYNC) && self.edition >= 2018 {
                self.go_to_next_token();
                tree(bound_tree).flags |= FLAG_ASYNC;
            } else {
                break;
            }
        }
        if self.is_word(K_FOR) {
            self.go_to_next_token();
            generics = self.read_generics();
        }
        if generics == 0 {
            generics = self.nothing_tree();
        }
        add_child(bound_tree, generics);
        add_child(bound_tree, self.read_path(Style::Type));
        if with_paren {
            self.expect(b')');
        }
        return self.finish_tree(bound_tree);
    }

    // use<'a, T>
    unsafe fn read_capture_list(&mut self) -> u32 {
        let list = self.start_tree(Node::GenericArguments);
        self.expect(b'<');
        while !self.next_is(b'>') {
            if self.token_ahead(0).kind == TokenKind::Lifetime {
                add_child(list, self.read_lifetime());
            } else {
                add_child(list, self.read_path(Style::Plain));
            }
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.finish_tree(list);
    }

    // <'a: 'b, T: Trait = type, const N: type = value>, or nothing inside
    unsafe fn read_generics(&mut self) -> u32 {
        let list = self.start_tree(Node::Generics);
        if !self.next_is(b'<') {
            return list;
        }
        self.go_to_next_token();
        while !self.next_is(b'>') {
            let attributes = self.read_attributes(false);
            let parameter = self.start_tree(Node::TypeParameter);
            set_attributes(parameter, attributes);
            if self.token_ahead(0).kind == TokenKind::Lifetime {
                tree(parameter).kind = Node::LifetimeParameter;
                tree(parameter).value = self.token_ahead(0).value;
                self.go_to_next_token();
                let bounds = if self.accept(b':') {
                    self.read_bounds()
                } else {
                    self.nothing_tree()
                };
                add_child(parameter, bounds);
            } else if self.accept_word(K_CONST) {
                tree(parameter).kind = Node::ConstParameter;
                tree(parameter).value = self.read_name();
                self.expect(b':');
                add_child(parameter, self.read_type());
                let default_value = if self.accept(b'=') {
                    self.read_constant_argument()
                } else {
                    self.nothing_tree()
                };
                add_child(parameter, default_value);
            } else {
                tree(parameter).value = self.read_name();
                let bounds = if self.accept(b':') {
                    self.read_bounds()
                } else {
                    self.nothing_tree()
                };
                add_child(parameter, bounds);
                let default_type = if self.accept(b'=') {
                    self.read_type()
                } else {
                    self.nothing_tree()
                };
                add_child(parameter, default_type);
            }
            add_child(list, self.finish_tree(parameter));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.finish_tree(list);
    }

    unsafe fn ends_where(&self) -> bool {
        return self.next_is(b'{')
            || self.next_is(b';')
            || self.next_operator() == operator_made_of(b'=', 0, 0)
            || self.token_ahead(0).kind == TokenKind::End;
    }

    unsafe fn read_where_clause(&mut self) -> u32 {
        if !self.is_word(K_WHERE) {
            return self.nothing_tree();
        }
        let list = self.start_tree(Node::Where);
        self.go_to_next_token();
        while !self.ends_where() {
            let attributes = self.read_attributes(false);
            let predicate = self.start_tree(Node::Predicate);
            set_attributes(predicate, attributes);
            if self.token_ahead(0).kind == TokenKind::Lifetime {
                self.add_nothing(predicate);
                add_child(predicate, self.read_lifetime());
            } else {
                if self.accept_word(K_FOR) {
                    add_child(predicate, self.read_generics());
                } else {
                    self.add_nothing(predicate);
                }
                add_child(predicate, self.read_type_without_plus());
            }
            self.expect(b':');
            add_child(predicate, self.read_bounds());
            add_child(list, self.finish_tree(predicate));
            if !self.accept(b',') {
                break;
            }
        }
        return self.finish_tree(list);
    }
}
