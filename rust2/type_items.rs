// Copyright (C) 2026 Eugenio BAYE

// Read the structs, the enums, the traits and the impls

impl Parser {
    unsafe fn read_enum_item(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Enum;
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        add_child(item_tree, self.read_where_clause());
        self.expect(b'{');
        while !self.next_is(b'}') {
            add_child(item_tree, self.read_variant());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
    }

    unsafe fn read_struct(&mut self, item_tree: u32, word: u32) {
        tree(item_tree).kind = Node::Struct;
        if word == K_UNION {
            tree(item_tree).kind = Node::Union;
        }
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        let mut condition = self.read_where_clause();
        let fields = self.read_fields();
        let has_braces = tree(fields).flags & FLAG_BRACE != 0;
        if self.is_word(K_WHERE) {
            condition = self.read_where_clause();
        }
        add_child(item_tree, condition);
        add_child(item_tree, fields);
        if !has_braces {
            self.expect(b';');
        }
    }

    // pub type, or pub name: type = value
    unsafe fn read_field(&mut self, has_name: bool) -> u32 {
        let attributes = self.read_attributes(false);
        let field = self.start_tree(Node::Field);
        set_attributes(field, attributes);
        add_child(field, self.read_visibility());
        if has_name {
            if self.accept_word(K_UNSAFE) {
                tree(field).flags = FLAG_UNSAFE;
            }
            tree(field).value = self.read_name_or_any();
            self.expect(b':');
        }
        add_child(field, self.read_type());
        self.add_value_after(b'=', field);
        return self.finish_tree(field);
    }

    // (type, type), { name: type }, or nothing
    unsafe fn read_fields(&mut self) -> u32 {
        let list = self.start_tree(Node::Fields);
        let has_braces = self.next_is(b'{');
        let has_no_fields = !has_braces && !self.next_is(b'(');
        if has_no_fields {
            return list;
        }
        tree(list).flags = if has_braces { FLAG_BRACE } else { FLAG_PAREN };
        let end = if has_braces { b'}' } else { b')' };
        self.go_to_next_token();
        while !self.next_is(end) {
            add_child(list, self.read_field(has_braces));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(end);
        return self.finish_tree(list);
    }

    unsafe fn read_variant(&mut self) -> u32 {
        let attributes = self.read_attributes(false);
        let variant_tree = self.start_tree(Node::Variant);
        set_attributes(variant_tree, attributes);
        add_child(variant_tree, self.read_visibility());
        tree(variant_tree).value = self.read_name();
        add_child(variant_tree, self.read_fields());
        self.add_value_after(b'=', variant_tree);
        return self.finish_tree(variant_tree);
    }

    unsafe fn read_trait(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Trait;
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        let mut bounds: u32 = 0;
        if self.accept(b':') {
            bounds = self.read_bounds();
        }
        if self.accept(b'=') {
            tree(item_tree).kind = Node::TraitAlias;
            add_child(item_tree, self.read_bounds());
            add_child(item_tree, self.read_where_clause());
            self.expect(b';');
            return;
        }
        add_child(item_tree, self.tree_or_nothing(bounds));
        add_child(item_tree, self.read_where_clause());
        self.add_items(item_tree, true);
    }

    // impl<T> has generics, but impl <A as B>::C { } has none
    unsafe fn has_impl_generics(&self) -> bool {
        if !self.next_is(b'<') {
            return false;
        }
        let starts_list = self.is_at(1, b'>') || self.is_at(1, b'#') || self.is_word_at(1, K_CONST);
        if starts_list {
            return true;
        }
        let is_parameter = self.token_ahead(1).kind == TokenKind::Lifetime || self.is_name_at(1);
        let is_end_of_parameter = self.is_at(2, b'>')
            || self.is_at(2, b',')
            || self.is_at(2, b'=')
            || self.is_only_at(2, b':');
        return is_parameter && is_end_of_parameter;
    }

    // impl<T> Trait for Type where T: Bound { }
    unsafe fn read_impl(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Impl;
        let mut generics: u32 = 0;
        if self.has_impl_generics() {
            generics = self.read_generics();
        }
        generics = self.tree_or_nothing(generics);
        tree(generics).kind = Node::Generics;
        add_child(item_tree, generics);
        if self.accept_word(K_CONST) {
            tree(item_tree).flags |= FLAG_CONST;
        }
        let is_negative_impl = self.next_is(b'!') && !self.is_at(1, b'{');
        if is_negative_impl {
            self.go_to_next_token();
            tree(item_tree).flags |= FLAG_NOT;
        }
        let name = self.start_tree(Node::TraitName);
        let first = self.read_type();
        if self.accept_word(K_FOR) {
            if tree(first).kind != Node::TypePath {
                self.fail(b"trait expected before \"for\"");
            }
            add_child(name, tree(first).first);
            tree(name).token_end = tree(first).token_end;
            add_child(item_tree, name);
            add_child(item_tree, self.read_type());
        } else {
            self.add_nothing(item_tree);
            add_child(item_tree, first);
        }
        add_child(item_tree, self.read_where_clause());
        self.add_items(item_tree, false);
    }
}
