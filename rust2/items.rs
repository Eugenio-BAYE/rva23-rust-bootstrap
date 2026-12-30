// Copyright (C) 2026 Eugenio BAYE

// Items: functions, types, modules... The same function reads them everywhere:
// in a file, a block, a trait, an impl and an extern block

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

    // Without the macros like a!()
    unsafe fn starts_item(&self) -> bool {
        if self.token_ahead(0).kind != TokenKind::Name {
            return false;
        }
        let word = self.token_ahead(0).value;
        if word > K_PIN {
            return false;
        }
        if self.starts_function(0) {
            return true;
        }
        return match word {
            K_PUB | K_STRUCT | K_ENUM | K_TRAIT | K_IMPL | K_MOD | K_TYPE | K_EXTERN | K_MACRO => {
                true
            }
            K_USE | K_STATIC => !self.is_closure(),
            K_CONST => !self.is_closure() && !self.is_at(1, b'{') && !self.is_word_at(1, K_ASYNC),
            K_UNSAFE => !self.is_at(1, b'{'),
            K_UNION => self.is_name_at(1),
            K_AUTO => self.is_word_at(1, K_TRAIT),
            K_SAFE => self.is_word_at(1, K_STATIC),
            K_DEFAULT => self.is_default(),
            K_MACRO_RULES => self.is_at(1, b'!') && self.is_name_at(2),
            _ => false,
        };
    }

    // const unsafe auto trait, const impl
    unsafe fn is_constant_trait(&self) -> bool {
        if !self.is_word(K_CONST) {
            return false;
        }
        let mut place: usize = 1;
        if self.is_word_at(place, K_UNSAFE) {
            place += 1;
        }
        if self.is_word_at(place, K_AUTO) {
            place += 1;
        }
        return self.is_word_at(place, K_TRAIT) || self.is_word_at(place, K_IMPL);
    }

    unsafe fn is_default(&self) -> bool {
        if !self.is_word(K_DEFAULT) {
            return false;
        }
        return self.starts_function(1)
            || self.is_word_at(1, K_IMPL)
            || self.is_word_at(1, K_TYPE)
            || self.is_word_at(1, K_CONST)
            || self.is_word_at(1, K_UNSAFE)
            || self.is_word_at(1, K_STATIC);
    }

    unsafe fn read_file(&mut self) -> u32 {
        let file_tree = self.start_tree(Node::File);
        set_attributes(file_tree, self.read_attributes(true));
        while self.token_ahead(0).kind != TokenKind::End {
            self.add_item(file_tree, false);
        }
        return self.finish_tree(file_tree);
    }

    unsafe fn add_item(&mut self, parent: u32, in_trait: bool) {
        // Not needed, but rustc accepts it
        if self.accept(b';') {
            return;
        }
        let attributes = self.read_attributes(false);
        add_child(parent, self.read_item(attributes, in_trait));
    }

    unsafe fn add_items(&mut self, parent: u32, in_trait: bool) {
        self.expect(b'{');
        self.add_inner_attributes(parent);
        while !self.next_is(b'}') {
            self.add_item(parent, in_trait);
        }
        self.go_to_next_token();
    }

    // After ( : crate), self), super) or in path)
    unsafe fn is_place_word_at(&self, place: usize) -> bool {
        if self.is_word_at(place, K_IN) {
            return true;
        }
        return (self.is_word_at(place, K_CRATE)
            || self.is_word_at(place, K_SELF)
            || self.is_word_at(place, K_SUPER))
            && self.is_at(place + 1, b')');
    }

    unsafe fn read_visibility(&mut self) -> u32 {
        let visibility_tree = self.start_tree(Node::Visibility);
        if !self.accept_word(K_PUB) {
            return self.nothing_tree();
        }
        if self.next_is(b'(') {
            // In struct S(pub (A, B)), this is a type
            if self.is_place_word_at(1) {
                self.go_to_next_token();
                self.accept_word(K_IN);
                add_child(visibility_tree, self.read_path(Style::Plain));
                self.expect(b')');
            }
        }
        return self.finish_tree(visibility_tree);
    }

    // in_trait is only for the edition 2015: fn f(u8); is possible in a trait
    unsafe fn read_item(&mut self, attributes: u32, in_trait: bool) -> u32 {
        let item_tree = self.start_tree(Node::Function);
        set_attributes(item_tree, attributes);
        add_child(item_tree, self.read_visibility());
        if self.is_default() {
            self.go_to_next_token();
            tree(item_tree).flags = FLAG_DEFAULT;
        }
        if self.starts_function(0) {
            self.read_function(item_tree, in_trait);
            return self.finish_tree(item_tree);
        }
        if !self.starts_item() {
            if !self.starts_path() {
                self.fail(b"item expected");
            }
            tree(item_tree).kind = Node::MacroItem;
            add_child(item_tree, self.read_path(Style::Plain));
            self.expect(b'!');
            let with_brace = self.next_is(b'{');
            tree(item_tree).other = self.skip_group();
            let needs_semicolon = !with_brace && !self.is_end();
            if needs_semicolon {
                self.expect(b';');
            }
            return self.finish_tree(item_tree);
        }
        let is_restricted = self.is_word(K_IMPL) && self.is_at(1, b'(') && self.is_place_word_at(2);
        if is_restricted {
            // impl(crate) trait: where an impl of the trait is possible
            self.go_to_next_token();
            self.skip_group();
        }
        if self.is_constant_trait() {
            self.go_to_next_token();
            tree(item_tree).flags |= FLAG_CONST;
        }
        if self.accept_word(K_UNSAFE) {
            tree(item_tree).flags |= FLAG_UNSAFE;
        }
        if self.is_word(K_SAFE) {
            self.go_to_next_token();
            tree(item_tree).flags |= FLAG_SAFE;
        }
        let word = self.token_ahead(0).value;
        self.go_to_next_token();
        match word {
            K_CONST => self.read_constant(item_tree),
            K_STATIC => self.read_static_item(item_tree),
            K_TYPE => self.read_type_alias(item_tree),
            K_STRUCT | K_UNION => self.read_struct(item_tree, word),
            K_ENUM => self.read_enum_item(item_tree),
            K_AUTO => {
                self.go_to_next_token();
                tree(item_tree).flags |= FLAG_AUTO;
                self.read_trait(item_tree);
            }
            K_TRAIT => self.read_trait(item_tree),
            K_IMPL => self.read_impl(item_tree),
            K_MOD => self.read_module_item(item_tree),
            K_EXTERN => self.read_extern_item(item_tree),
            K_USE => {
                tree(item_tree).kind = Node::Use;
                add_child(item_tree, self.use_tree());
                self.expect(b';');
            }
            K_MACRO_RULES => self.read_macro_rules_item(item_tree),
            K_MACRO => self.read_macro_item(item_tree),
            _ => self.fail(b"item expected"),
        }
        return self.finish_tree(item_tree);
    }

    unsafe fn read_static_item(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Static;
        if self.accept_word(K_MUT) {
            tree(item_tree).flags |= FLAG_MUT;
        }
        tree(item_tree).value = self.read_name();
        self.expect(b':');
        add_child(item_tree, self.read_type());
        let given_value = if self.accept(b'=') {
            self.read_value()
        } else {
            self.nothing_tree()
        };
        add_child(item_tree, given_value);
        self.expect(b';');
    }

    unsafe fn read_type_alias(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::TypeAlias;
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        let bounds = if self.accept(b':') {
            self.read_bounds()
        } else {
            self.nothing_tree()
        };
        add_child(item_tree, bounds);
        let before = self.read_where_clause();
        let given_type = if self.accept(b'=') {
            self.read_type()
        } else {
            self.nothing_tree()
        };
        add_child(item_tree, given_type);
        add_child(item_tree, before);
        add_child(item_tree, self.read_where_clause());
        self.expect(b';');
    }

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

    unsafe fn read_module_item(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Module;
        tree(item_tree).value = self.read_name();
        if self.accept(b';') {
            tree(item_tree).flags |= FLAG_OUTSIDE;
        } else {
            self.add_items(item_tree, false);
        }
    }

    unsafe fn read_extern_item(&mut self, item_tree: u32) {
        if self.accept_word(K_CRATE) {
            tree(item_tree).kind = Node::ExternCrate;
            tree(item_tree).value = self.token_ahead(0).value;
            if !self.accept_word(K_SELF) {
                self.read_name();
            }
            if self.accept_word(K_AS) {
                tree(item_tree).other = self.read_name_or_any();
            }
            self.expect(b';');
        } else {
            tree(item_tree).kind = Node::ExternBlock;
            if self.token_ahead(0).kind == TokenKind::Text {
                tree(item_tree).other = self.at as u32;
                self.go_to_next_token();
            }
            self.add_items(item_tree, false);
        }
    }

    unsafe fn read_macro_rules_item(&mut self, item_tree: u32) {
        let with_brace = self.next_is(b'{');
        self.go_to_next_token();
        tree(item_tree).kind = Node::MacroRules;
        tree(item_tree).value = self.read_name();
        let with_brace = self.next_is(b'{');
        tree(item_tree).other = self.skip_group();
        if !with_brace {
            self.expect(b';');
        }
    }

    unsafe fn read_macro_item(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Macro;
        tree(item_tree).value = self.read_name();
        tree(item_tree).other = self.at as u32;
        if self.next_is(b'(') {
            self.skip_group();
        }
        self.skip_group();
    }

    unsafe fn read_name_or_any(&mut self) -> u32 {
        if self.accept_word(K__) {
            return K__;
        }
        return self.read_name();
    }

    unsafe fn read_constant(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Constant;
        tree(item_tree).value = self.read_name_or_any();
        add_child(item_tree, self.read_generics());
        self.expect(b':');
        add_child(item_tree, self.read_type());
        let given_value = if self.accept(b'=') {
            self.read_value()
        } else {
            self.nothing_tree()
        };
        add_child(item_tree, given_value);
        add_child(item_tree, self.read_where_clause());
        self.expect(b';');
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

    unsafe fn read_struct(&mut self, item_tree: u32, word: u32) {
        tree(item_tree).kind = if word == K_STRUCT {
            Node::Struct
        } else {
            Node::Union
        };
        tree(item_tree).value = self.read_name();
        add_child(item_tree, self.read_generics());
        let mut condition = self.read_where_clause();
        let fields = self.read_fields();
        let with_brace = tree(fields).flags & FLAG_BRACE != 0;
        if self.is_word(K_WHERE) {
            condition = self.read_where_clause();
        }
        add_child(item_tree, condition);
        add_child(item_tree, fields);
        if !with_brace {
            self.expect(b';');
        }
    }

    // (type, type), { name: type }, or nothing
    unsafe fn read_fields(&mut self) -> u32 {
        let list = self.start_tree(Node::Fields);
        let with_brace = self.next_is(b'{');
        let has_no_fields = !with_brace && !self.next_is(b'(');
        if has_no_fields {
            return list;
        }
        tree(list).flags = if with_brace { FLAG_BRACE } else { FLAG_PAREN };
        let end = if with_brace { b'}' } else { b')' };
        self.go_to_next_token();
        while !self.next_is(end) {
            let attributes = self.read_attributes(false);
            let field = self.start_tree(Node::Field);
            set_attributes(field, attributes);
            add_child(field, self.read_visibility());
            if with_brace {
                if self.accept_word(K_UNSAFE) {
                    tree(field).flags = FLAG_UNSAFE;
                }
                tree(field).value = self.read_name_or_any();
                self.expect(b':');
            }
            add_child(field, self.read_type());
            let default_value = if self.accept(b'=') {
                self.read_value()
            } else {
                self.nothing_tree()
            };
            add_child(field, default_value);
            add_child(list, self.finish_tree(field));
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
        let number = if self.accept(b'=') {
            self.read_value()
        } else {
            self.nothing_tree()
        };
        add_child(variant_tree, number);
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
        add_child(
            item_tree,
            if bounds == 0 {
                self.nothing_tree()
            } else {
                bounds
            },
        );
        add_child(item_tree, self.read_where_clause());
        self.add_items(item_tree, true);
    }

    // impl<T> Trait for Type where T: Bound { }
    unsafe fn read_impl(&mut self, item_tree: u32) {
        tree(item_tree).kind = Node::Impl;
        // impl <A as B>::C { } has no generics
        let with_generics = self.next_is(b'<')
            && (self.is_at(1, b'>')
                || self.is_at(1, b'#')
                || self.is_word_at(1, K_CONST)
                || (self.token_ahead(1).kind == TokenKind::Lifetime || self.is_name_at(1))
                    && (self.is_at(2, b'>')
                        || self.is_at(2, b',')
                        || self.is_at(2, b'=')
                        || self.operator_at(2) == operator_made_of(b':', 0, 0)));
        let generics = if with_generics {
            self.read_generics()
        } else {
            self.nothing_tree()
        };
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

    // The path of a use, without the * or the { } after it
    unsafe fn use_path(&mut self) -> u32 {
        // use $type::*
        if is_part(self.token_ahead(0), K_TY) {
            let type_tree = self.read_macro_part();
            return self.path_of_type(type_tree);
        }
        let path = self.start_tree(Node::Path);
        if self.accept_operator(operator_made_of(b':', b':', 0)) {
            tree(path).flags = FLAG_GLOBAL;
        }
        let is_empty = self.next_is(b'{') || self.next_is(b'*');
        if is_empty {
            return path;
        }
        self.add_segments(path, Style::Plain);
        return self.finish_tree(path);
    }

    // a::b, a::{b, c}, a::* or a::b as c
    unsafe fn use_tree(&mut self) -> u32 {
        let new_use = self.start_tree(Node::UseTree);
        let path = self.use_path();
        add_child(new_use, path);
        let has_path = tree(path).first != 0;
        if has_path {
            if self.accept_word(K_AS) {
                tree(new_use).other = self.read_name_or_any();
            }
            if !self.accept_operator(operator_made_of(b':', b':', 0)) {
                return self.finish_tree(new_use);
            }
        }
        if self.accept(b'*') {
            tree(new_use).flags = FLAG_STAR;
            return self.finish_tree(new_use);
        }
        tree(new_use).flags = FLAG_LIST;
        self.expect(b'{');
        while !self.next_is(b'}') {
            add_child(new_use, self.use_tree());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
        return self.finish_tree(new_use);
    }
}
