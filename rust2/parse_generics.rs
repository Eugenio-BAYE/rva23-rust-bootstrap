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

    // 4, -1, { N + 1 } or the path of a constant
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
        let is_lifetime = self.is_lifetime() && !self.is_at(1, b'+');
        if is_lifetime {
            return self.read_lifetime();
        }
        if self.starts_constant() {
            return self.read_constant_argument();
        }
        let start = self.token_ahead(0).start;
        let tree_id = self.read_type();
        let is_equal = self.next_is_only(b'=');
        let is_only_type = !is_equal && !self.next_is_only(b':');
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
        if self.accept_operator(TWO_DOTS) {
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
        let can_be_bound = self.is_lifetime() || self.starts_path();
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
            if !self.next_is_only(b'+') {
                break;
            }
            self.go_to_next_token();
        }
        return self.finish_tree(list);
    }

    // for<'a>. 0 if there is none
    unsafe fn read_for_generics(&mut self) -> u32 {
        if self.accept_word(K_FOR) {
            return self.read_generics();
        }
        return 0;
    }

    // ?Sized, !Trait, ~const Trait, [const] Trait, const Trait, async Fn()
    unsafe fn read_bound_words(&mut self, bound_tree: u32) {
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
    }

    // 'a, or a trait with the words before it
    unsafe fn read_bound(&mut self) -> u32 {
        if self.is_lifetime() {
            return self.read_lifetime();
        }
        let bound_tree = self.start_tree(Node::TraitBound);
        if self.accept_word(K_USE) {
            tree(bound_tree).kind = Node::UseBound;
            add_child(bound_tree, self.read_capture_list());
            return self.finish_tree(bound_tree);
        }
        let with_paren = self.accept(b'(');
        let mut generics = self.read_for_generics();
        self.read_bound_words(bound_tree);
        if generics == 0 {
            generics = self.read_for_generics();
        }
        add_child(bound_tree, self.tree_or_nothing(generics));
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
            if self.is_lifetime() {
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

    // 'a: 'b, T: Trait = type, or const N: type = value
    unsafe fn read_generic_parameter(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let parameter = self.start_tree(Node::TypeParameter);
        set_attributes(parameter, attributes);
        if self.is_lifetime() {
            tree(parameter).kind = Node::LifetimeParameter;
            tree(parameter).value = self.read_lifetime_name();
            self.add_bounds_after(b':', parameter);
            return self.finish_tree(parameter);
        }
        if !self.accept_word(K_CONST) {
            tree(parameter).value = self.read_name();
            self.add_bounds_after(b':', parameter);
            self.add_type_after(b'=', parameter);
            return self.finish_tree(parameter);
        }
        tree(parameter).kind = Node::ConstParameter;
        tree(parameter).value = self.read_name();
        self.expect(b':');
        add_child(parameter, self.read_type());
        let mut default_value: u32 = 0;
        if self.accept(b'=') {
            default_value = self.read_constant_argument();
        }
        add_child(parameter, self.tree_or_nothing(default_value));
        return self.finish_tree(parameter);
    }

    // <'a: 'b, T: Trait = type, const N: type = value>, or nothing inside
    unsafe fn read_generics(&mut self) -> u32 {
        let list = self.start_tree(Node::Generics);
        if !self.next_is(b'<') {
            return list;
        }
        self.go_to_next_token();
        while !self.next_is(b'>') {
            add_child(list, self.read_generic_parameter());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'>');
        return self.finish_tree(list);
    }

    // 'a: 'b, or for<'a> T: Trait
    unsafe fn read_predicate(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let predicate = self.start_tree(Node::Predicate);
        set_attributes(predicate, attributes);
        if self.is_lifetime() {
            self.add_nothing(predicate);
            add_child(predicate, self.read_lifetime());
        } else {
            let generics = self.read_for_generics();
            add_child(predicate, self.tree_or_nothing(generics));
            add_child(predicate, self.read_type_without_plus());
        }
        self.expect(b':');
        add_child(predicate, self.read_bounds());
        return self.finish_tree(predicate);
    }

    unsafe fn ends_where(&self) -> bool {
        return self.next_is(b'{')
            || self.next_is(b';')
            || self.next_is_only(b'=')
            || self.token_ahead(0).kind == TokenKind::End;
    }

    unsafe fn read_where_clause(&mut self) -> u32 {
        if !self.is_word(K_WHERE) {
            return self.nothing_tree();
        }
        let list = self.start_tree(Node::Where);
        self.go_to_next_token();
        while !self.ends_where() {
            add_child(list, self.read_predicate());
            if !self.accept(b',') {
                break;
            }
        }
        return self.finish_tree(list);
    }
}
