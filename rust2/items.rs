// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Items: functions, types, modules... The same function reads them everywhere:
// in a file, a block, a trait, an impl and an extern block

impl Parser {
    // Words before the fn of a function
    unsafe fn is_function_word(&self, n: usize) -> bool {
        return match self.word_at(n) {
            K_CONST | K_ASYNC | K_UNSAFE | K_SAFE | K_GEN | K_FINAL => true,
            _ => false,
        };
    }

    unsafe fn starts_function(&self, from: usize) -> bool {
        let mut n = from;
        loop {
            if self.is_function_word(n) {
                n += 1;
            } else if self.is_word_at(n, K_EXTERN) {
                n += 1;
                if self.token(n).kind == Kind::Text {
                    n += 1;
                }
            } else {
                return self.is_word_at(n, K_FN);
            }
        }
    }

    // Without the macros like a!()
    unsafe fn starts_item(&self) -> bool {
        if self.token(0).kind != Kind::Name {
            return false;
        }
        let word = self.token(0).value;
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
        let mut n: usize = 1;
        if self.is_word_at(n, K_UNSAFE) {
            n += 1;
        }
        if self.is_word_at(n, K_AUTO) {
            n += 1;
        }
        return self.is_word_at(n, K_TRAIT) || self.is_word_at(n, K_IMPL);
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

    unsafe fn file(&mut self) -> u32 {
        let f = self.open(Node::File);
        tree(f).attributes = self.attributes(true);
        while self.token(0).kind != Kind::End {
            self.add_item(f, false);
        }
        return self.close(f);
    }

    unsafe fn add_item(&mut self, parent: u32, in_trait: bool) {
        // Not needed, but rustc accepts it
        if self.accept(b';') {
            return;
        }
        let attributes = self.attributes(false);
        add_child(parent, self.item(attributes, in_trait));
    }

    unsafe fn add_items(&mut self, parent: u32, in_trait: bool) {
        self.expect(b'{');
        self.add_inner_attributes(parent);
        while !self.is(b'}') {
            self.add_item(parent, in_trait);
        }
        self.next();
    }

    // After ( : crate), self), super) or in path)
    unsafe fn is_place_word_at(&self, n: usize) -> bool {
        if self.is_word_at(n, K_IN) {
            return true;
        }
        return (self.is_word_at(n, K_CRATE)
            || self.is_word_at(n, K_SELF)
            || self.is_word_at(n, K_SUPER))
            && self.is_at(n + 1, b')');
    }

    unsafe fn visibility(&mut self) -> u32 {
        let v = self.open(Node::Visibility);
        if !self.accept_word(K_PUB) {
            return self.nothing();
        }
        if self.is(b'(') {
            // In struct S(pub (A, B)), this is a type
            if self.is_place_word_at(1) {
                self.next();
                self.accept_word(K_IN);
                add_child(v, self.path(Style::Plain));
                self.expect(b')');
            }
        }
        return self.close(v);
    }

    // in_trait is only for the edition 2015: fn f(u8); is possible in a trait
    unsafe fn item(&mut self, attributes: u32, in_trait: bool) -> u32 {
        let i = self.open(Node::Function);
        tree(i).attributes = attributes;
        add_child(i, self.visibility());
        if self.is_default() {
            self.next();
            tree(i).flags = FLAG_DEFAULT;
        }
        if self.starts_function(0) {
            self.function(i, in_trait);
            return self.close(i);
        }
        if !self.starts_item() {
            if !self.starts_path() {
                self.fail(b"item expected");
            }
            tree(i).kind = Node::MacroItem;
            add_child(i, self.path(Style::Plain));
            self.expect(b'!');
            let with_brace = self.is(b'{');
            tree(i).other = self.skip_group();
            let needs_semicolon = !with_brace && !self.is_end();
            if needs_semicolon {
                self.expect(b';');
            }
            return self.close(i);
        }
        let is_restricted = self.is_word(K_IMPL) && self.is_at(1, b'(') && self.is_place_word_at(2);
        if is_restricted {
            // impl(crate) trait: where an impl of the trait is possible
            self.next();
            self.skip_group();
        }
        if self.is_constant_trait() {
            self.next();
            tree(i).flags |= FLAG_CONST;
        }
        if self.accept_word(K_UNSAFE) {
            tree(i).flags |= FLAG_UNSAFE;
        }
        if self.is_word(K_SAFE) {
            self.next();
            tree(i).flags |= FLAG_SAFE;
        }
        let word = self.token(0).value;
        self.next();
        match word {
            K_CONST => self.constant(i),
            K_STATIC => self.static_item(i),
            K_TYPE => self.type_alias(i),
            K_STRUCT | K_UNION => self.structure(i, word),
            K_ENUM => self.enum_item(i),
            K_AUTO => {
                self.next();
                tree(i).flags |= FLAG_AUTO;
                self.trait_(i);
            }
            K_TRAIT => self.trait_(i),
            K_IMPL => self.impl_(i),
            K_MOD => self.module_item(i),
            K_EXTERN => self.extern_item(i),
            K_USE => {
                tree(i).kind = Node::Use;
                add_child(i, self.use_tree());
                self.expect(b';');
            }
            K_MACRO_RULES => self.macro_rules_item(i),
            K_MACRO => self.macro_item(i),
            _ => self.fail(b"item expected"),
        }
        return self.close(i);
    }

    unsafe fn static_item(&mut self, i: u32) {
        tree(i).kind = Node::Static;
        if self.accept_word(K_MUT) {
            tree(i).flags |= FLAG_MUT;
        }
        tree(i).value = self.name();
        self.expect(b':');
        add_child(i, self.type_());
        add_child(
            i,
            if self.accept(b'=') {
                self.value()
            } else {
                self.nothing()
            },
        );
        self.expect(b';');
    }

    unsafe fn type_alias(&mut self, i: u32) {
        tree(i).kind = Node::TypeAlias;
        tree(i).value = self.name();
        add_child(i, self.generics());
        add_child(
            i,
            if self.accept(b':') {
                self.bounds()
            } else {
                self.nothing()
            },
        );
        let before = self.where_clause();
        add_child(
            i,
            if self.accept(b'=') {
                self.type_()
            } else {
                self.nothing()
            },
        );
        add_child(i, before);
        add_child(i, self.where_clause());
        self.expect(b';');
    }

    unsafe fn enum_item(&mut self, i: u32) {
        tree(i).kind = Node::Enum;
        tree(i).value = self.name();
        add_child(i, self.generics());
        add_child(i, self.where_clause());
        self.expect(b'{');
        while !self.is(b'}') {
            add_child(i, self.variant());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
    }

    unsafe fn module_item(&mut self, i: u32) {
        tree(i).kind = Node::Module;
        tree(i).value = self.name();
        if self.accept(b';') {
            tree(i).flags |= FLAG_OUTSIDE;
        } else {
            self.add_items(i, false);
        }
    }

    unsafe fn extern_item(&mut self, i: u32) {
        if self.accept_word(K_CRATE) {
            tree(i).kind = Node::ExternCrate;
            tree(i).value = self.token(0).value;
            if !self.accept_word(K_SELF) {
                self.name();
            }
            if self.accept_word(K_AS) {
                tree(i).other = self.name_or_any();
            }
            self.expect(b';');
        } else {
            tree(i).kind = Node::ExternBlock;
            if self.token(0).kind == Kind::Text {
                tree(i).other = self.at as u32;
                self.next();
            }
            self.add_items(i, false);
        }
    }

    unsafe fn macro_rules_item(&mut self, i: u32) {
        let with_brace = self.is(b'{');
        self.next();
        tree(i).kind = Node::MacroRules;
        tree(i).value = self.name();
        let with_brace = self.is(b'{');
        tree(i).other = self.skip_group();
        if !with_brace {
            self.expect(b';');
        }
    }

    unsafe fn macro_item(&mut self, i: u32) {
        tree(i).kind = Node::Macro;
        tree(i).value = self.name();
        tree(i).other = self.at as u32;
        if self.is(b'(') {
            self.skip_group();
        }
        self.skip_group();
    }

    unsafe fn name_or_any(&mut self) -> u32 {
        if self.accept_word(K__) {
            return K__;
        }
        return self.name();
    }

    unsafe fn constant(&mut self, i: u32) {
        tree(i).kind = Node::Constant;
        tree(i).value = self.name_or_any();
        add_child(i, self.generics());
        self.expect(b':');
        add_child(i, self.type_());
        add_child(
            i,
            if self.accept(b'=') {
                self.value()
            } else {
                self.nothing()
            },
        );
        add_child(i, self.where_clause());
        self.expect(b';');
    }

    unsafe fn function(&mut self, i: u32, in_trait: bool) {
        loop {
            if self.accept_word(K_CONST) {
                tree(i).flags |= FLAG_CONST;
            } else if self.accept_word(K_ASYNC) {
                tree(i).flags |= FLAG_ASYNC;
            } else if self.accept_word(K_UNSAFE) {
                tree(i).flags |= FLAG_UNSAFE;
            } else if self.accept_word(K_SAFE) {
                tree(i).flags |= FLAG_SAFE;
            } else if self.accept_word(K_GEN) {
                tree(i).flags |= FLAG_GEN;
            } else if self.accept_word(K_FINAL) {
                // No impl can replace it
                tree(i).flags |= FLAG_FINAL;
            } else if self.is_word(K_EXTERN) {
                self.extern_abi(i);
            } else {
                break;
            }
        }
        self.expect_word(K_FN);
        tree(i).value = self.name();
        add_child(i, self.generics());
        let list = self.open(Node::Parameters);
        self.expect(b'(');
        while !self.is(b')') {
            let attributes = self.attributes(false);
            let parameter = if tree(list).first == 0 && self.is_self() {
                self.self_parameter()
            } else {
                self.parameter(in_trait)
            };
            tree(parameter).attributes = attributes;
            add_child(list, parameter);
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        add_child(i, self.close(list));
        add_child(i, self.result_type(true));
        add_child(i, self.where_clause());
        if self.accept(b';') {
            self.add_nothing(i);
            return;
        }
        let body = self.block();
        add_child(i, body);
        // The attributes inside are the ones of the function
        self.move_attributes(body, i);
    }

    unsafe fn move_attributes(&self, from: u32, to: u32) {
        let first = tree(from).attributes;
        tree(from).attributes = 0;
        if tree(to).attributes == 0 {
            tree(to).attributes = first;
            return;
        }
        let mut last = tree(to).attributes;
        while tree(last).next != 0 {
            last = tree(last).next;
        }
        tree(last).next = first;
    }

    // self, mut self, &self, &'a mut self
    unsafe fn is_self(&self) -> bool {
        let mut n: usize = 0;
        if self.is(b'&') {
            n = 1;
            if self.token(1).kind == Kind::Lifetime {
                n = 2;
            }
            if self.is_word_at(n, K_PIN) {
                n += 1;
            }
            if self.is_word_at(n, K_CONST) {
                n += 1;
            }
        }
        if self.is_word_at(n, K_MUT) {
            n += 1;
        }
        return self.is_word_at(n, K_SELF) && self.operator_at(n + 1) != op(b':', b':', 0);
    }

    unsafe fn self_parameter(&mut self) -> u32 {
        let p = self.open(Node::SelfParameter);
        if self.accept(b'&') {
            tree(p).flags = FLAG_REF;
        }
        add_child(
            p,
            if self.token(0).kind == Kind::Lifetime {
                self.lifetime()
            } else {
                self.nothing()
            },
        );
        if self.is_word(K_PIN) {
            self.next();
            tree(p).other = 1;
            self.accept_word(K_CONST);
        }
        if self.accept_word(K_MUT) {
            tree(p).flags |= FLAG_MUT;
        }
        self.expect_word(K_SELF);
        add_child(
            p,
            if self.accept(b':') {
                self.type_()
            } else {
                self.nothing()
            },
        );
        return self.close(p);
    }

    unsafe fn parameter(&mut self, in_trait: bool) -> u32 {
        let p = self.open(Node::Parameter);
        let mut with_name = self.operator() != op(b'.', b'.', b'.');
        let can_lack_name = in_trait && self.edition < 2018;
        if can_lack_name {
            let mut n: usize = 0;
            while self.is_at(n, b'&') || self.is_word_at(n, K_MUT) {
                n += 1;
            }
            with_name = (self.is_name_at(n) || self.is_word_at(n, K__))
                && self.operator_at(n + 1) == op(b':', 0, 0);
        }
        if with_name {
            add_child(p, self.pattern_without_or());
            self.expect(b':');
        } else {
            self.add_nothing(p);
        }
        add_child(p, self.type_());
        return self.close(p);
    }

    unsafe fn structure(&mut self, i: u32, word: u32) {
        tree(i).kind = if word == K_STRUCT {
            Node::Struct
        } else {
            Node::Union
        };
        tree(i).value = self.name();
        add_child(i, self.generics());
        let mut condition = self.where_clause();
        let fields = self.fields();
        let with_brace = tree(fields).flags & FLAG_BRACE != 0;
        if self.is_word(K_WHERE) {
            condition = self.where_clause();
        }
        add_child(i, condition);
        add_child(i, fields);
        if !with_brace {
            self.expect(b';');
        }
    }

    // (type, type), { name: type }, or nothing
    unsafe fn fields(&mut self) -> u32 {
        let list = self.open(Node::Fields);
        let with_brace = self.is(b'{');
        let has_no_fields = !with_brace && !self.is(b'(');
        if has_no_fields {
            tree(list).end = tree(list).start;
            return list;
        }
        tree(list).flags = if with_brace { FLAG_BRACE } else { FLAG_PAREN };
        let end = if with_brace { b'}' } else { b')' };
        self.next();
        while !self.is(end) {
            let attributes = self.attributes(false);
            let f = self.open(Node::Field);
            tree(f).attributes = attributes;
            add_child(f, self.visibility());
            if with_brace {
                if self.accept_word(K_UNSAFE) {
                    tree(f).flags = FLAG_UNSAFE;
                }
                tree(f).value = self.name_or_any();
                self.expect(b':');
            }
            add_child(f, self.type_());
            add_child(
                f,
                if self.accept(b'=') {
                    self.value()
                } else {
                    self.nothing()
                },
            );
            add_child(list, self.close(f));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(end);
        return self.close(list);
    }

    unsafe fn variant(&mut self) -> u32 {
        let attributes = self.attributes(false);
        let v = self.open(Node::Variant);
        tree(v).attributes = attributes;
        add_child(v, self.visibility());
        tree(v).value = self.name();
        add_child(v, self.fields());
        add_child(
            v,
            if self.accept(b'=') {
                self.value()
            } else {
                self.nothing()
            },
        );
        return self.close(v);
    }

    unsafe fn trait_(&mut self, i: u32) {
        tree(i).kind = Node::Trait;
        tree(i).value = self.name();
        add_child(i, self.generics());
        let mut bounds: u32 = 0;
        if self.accept(b':') {
            bounds = self.bounds();
        }
        if self.accept(b'=') {
            tree(i).kind = Node::TraitAlias;
            add_child(i, self.bounds());
            add_child(i, self.where_clause());
            self.expect(b';');
            return;
        }
        add_child(i, if bounds == 0 { self.nothing() } else { bounds });
        add_child(i, self.where_clause());
        self.add_items(i, true);
    }

    unsafe fn impl_(&mut self, i: u32) {
        tree(i).kind = Node::Impl;
        // impl <A as B>::C { } has no generics
        let with_generics = self.is(b'<')
            && (self.is_at(1, b'>')
                || self.is_at(1, b'#')
                || self.is_word_at(1, K_CONST)
                || (self.token(1).kind == Kind::Lifetime || self.is_name_at(1))
                    && (self.is_at(2, b'>')
                        || self.is_at(2, b',')
                        || self.is_at(2, b'=')
                        || self.operator_at(2) == op(b':', 0, 0)));
        let generics = if with_generics {
            self.generics()
        } else {
            self.nothing()
        };
        tree(generics).kind = Node::Generics;
        add_child(i, generics);
        if self.accept_word(K_CONST) {
            tree(i).flags |= FLAG_CONST;
        }
        let is_negative_impl = self.is(b'!') && !self.is_at(1, b'{');
        if is_negative_impl {
            self.next();
            tree(i).flags |= FLAG_NOT;
        }
        let name = self.open(Node::TraitName);
        let first = self.type_();
        if self.accept_word(K_FOR) {
            if tree(first).kind != Node::TypePath {
                self.fail(b"trait expected before \"for\"");
            }
            add_child(name, tree(first).first);
            tree(name).end = tree(first).end;
            add_child(i, name);
            add_child(i, self.type_());
        } else {
            self.add_nothing(i);
            add_child(i, first);
        }
        add_child(i, self.where_clause());
        self.add_items(i, false);
    }

    unsafe fn use_tree(&mut self) -> u32 {
        let u = self.open(Node::UseTree);
        let path = self.open(Node::Path);
        if self.accept_operator(op(b':', b':', 0)) {
            tree(path).flags = FLAG_GLOBAL;
        }
        let has_path = !self.is(b'{') && !self.is(b'*');
        if has_path {
            self.add_segments(path, Style::Plain);
            add_child(u, self.close(path));
            if self.accept_word(K_AS) {
                tree(u).other = self.name_or_any();
            }
            if !self.accept_operator(op(b':', b':', 0)) {
                return self.close(u);
            }
        } else {
            add_child(u, path);
        }
        if self.accept(b'*') {
            tree(u).flags = FLAG_STAR;
            return self.close(u);
        }
        tree(u).flags = FLAG_LIST;
        self.expect(b'{');
        while !self.is(b'}') {
            add_child(u, self.use_tree());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
        return self.close(u);
    }
}
