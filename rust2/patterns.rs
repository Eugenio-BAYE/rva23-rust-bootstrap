// Copyright (C) 2026 Eugenio BAYE

// Read the patterns, like Some(x), (a, .., b) or 1..=9

impl Parser {
    // A | B | C
    unsafe fn read_pattern(&mut self) -> u32 {
        let start = self.token_ahead(0).start;
        let starts_with_bar = self.next_is_only(b'|');
        if starts_with_bar {
            self.go_to_next_token();
        }
        let first = self.read_pattern_without_or();
        let has_one_pattern = !self.next_is_only(b'|') && !starts_with_bar;
        if has_one_pattern {
            return first;
        }
        let all = new_tree(Node::PatternOr, start);
        add_child(all, first);
        while self.next_is_only(b'|') {
            self.go_to_next_token();
            add_child(all, self.read_pattern_without_or());
        }
        return self.finish_tree(all);
    }

    unsafe fn is_range(&self) -> bool {
        return self.next_operator() as u16 == TWO_DOTS as u16;
    }

    unsafe fn starts_range_end(&self) -> bool {
        return self.is_literal()
            || is_part(self.token_ahead(0), K_EXPR)
            || self.next_is(b'-')
            || self.next_is(b'(')
            || self.starts_path()
            || self.is_word(K_CONST);
    }

    // The first or last value of a range
    unsafe fn read_pattern_value(&mut self) -> u32 {
        if self.next_is(b'-') {
            return self.read_unary();
        }
        let is_whole_value =
            self.next_is(b'(') || self.is_word(K_CONST) || is_part(self.token_ahead(0), K_EXPR);
        if is_whole_value {
            return self.read_primary();
        }
        if self.is_literal() {
            return self.read_literal();
        }
        let value_tree = self.start_tree(Node::ValuePath);
        add_child(value_tree, self.read_path(Style::Value));
        return self.finish_tree(value_tree);
    }

    // After the first value. first is 0 if there is none
    unsafe fn read_pattern_range(&mut self, pattern: u32, first: u32) -> u32 {
        tree(pattern).kind = Node::PatternRange;
        let operator = self.next_operator();
        tree(pattern).value = operator;
        self.accept_operator(operator);
        add_child(pattern, self.tree_or_nothing(first));
        let end = if self.starts_range_end() {
            self.read_pattern_value()
        } else {
            self.nothing_tree()
        };
        add_child(pattern, end);
        return self.finish_tree(pattern);
    }

    // Patterns with , between them, up to the token that closes. True if there is
    // a comma after the last one
    unsafe fn add_patterns(&mut self, pattern: u32, end: u8) -> bool {
        let mut has_last_comma = false;
        while !self.next_is(end) {
            let attributes = self.read_attributes(false);
            let one = self.read_pattern();
            set_attributes(one, attributes);
            add_child(pattern, one);
            has_last_comma = self.accept(b',');
            if !has_last_comma {
                break;
            }
        }
        self.expect(end);
        return has_last_comma;
    }

    // After &
    unsafe fn read_pattern_reference(&mut self, pattern: u32) -> u32 {
        tree(pattern).kind = Node::PatternReference;
        if self.is_pinned() {
            self.go_to_next_token();
            self.accept_word(K_CONST);
        }
        if self.is_word(K_MUT) {
            self.go_to_next_token();
            tree(pattern).flags = FLAG_MUT;
        }
        add_child(pattern, self.read_pattern_without_or());
        return self.finish_tree(pattern);
    }

    // After (: a tuple, or only parentheses around a pattern
    unsafe fn read_pattern_tuple(&mut self, pattern: u32) -> u32 {
        let has_last_comma = self.add_patterns(pattern, b')');
        tree(pattern).kind = Node::PatternTuple;
        let is_only_parentheses = has_one_child(pattern)
            && !has_last_comma
            && tree(tree(pattern).first).kind != Node::PatternRest;
        if is_only_parentheses {
            tree(pattern).kind = Node::PatternParen;
        }
        return self.finish_tree(pattern);
    }

    // .. or ..=9
    unsafe fn read_pattern_range_to(&mut self, pattern: u32) -> u32 {
        let operator = self.next_operator();
        self.accept_operator(operator);
        tree(pattern).kind = Node::PatternRest;
        if !self.starts_range_end() {
            return self.finish_tree(pattern);
        }
        tree(pattern).kind = Node::PatternRange;
        tree(pattern).value = operator;
        self.add_nothing(pattern);
        add_child(pattern, self.read_pattern_value());
        return self.finish_tree(pattern);
    }

    unsafe fn read_pattern_without_or(&mut self) -> u32 {
        let pattern = self.start_tree(Node::PatternAny);
        if self.is_word(K__) {
            self.go_to_next_token();
            return self.finish_tree(pattern);
        }
        if self.accept(b'&') {
            return self.read_pattern_reference(pattern);
        }
        if self.accept(b'(') {
            return self.read_pattern_tuple(pattern);
        }
        if self.accept(b'[') {
            tree(pattern).kind = Node::PatternSlice;
            self.add_patterns(pattern, b']');
            return self.finish_tree(pattern);
        }
        if self.is_range() {
            return self.read_pattern_range_to(pattern);
        }
        if self.accept(b'!') {
            tree(pattern).kind = Node::PatternNever;
            return self.finish_tree(pattern);
        }
        if self.is_word(K_BOX) {
            self.go_to_next_token();
            tree(pattern).kind = Node::PatternBox;
            add_child(pattern, self.read_pattern_without_or());
            return self.finish_tree(pattern);
        }
        let starts_value = self.is_literal()
            || self.next_is(b'-')
            || self.is_word(K_CONST)
            || is_part(self.token_ahead(0), K_EXPR);
        if starts_value {
            let value_tree = self.read_pattern_value();
            if self.is_range() {
                return self.read_pattern_range(pattern, value_tree);
            }
            tree(pattern).kind = Node::PatternValue;
            add_child(pattern, value_tree);
            return self.finish_tree(pattern);
        }
        let starts_name = self.is_word(K_REF) || self.is_word(K_MUT) || self.is_pattern_name();
        if starts_name {
            return self.read_pattern_name(pattern);
        }
        if !self.starts_path() {
            self.fail(b"pattern expected");
        }
        return self.read_pattern_path(pattern);
    }

    // A word alone is a new variable. Name(, Name {, name!( and a::b are paths
    unsafe fn is_pattern_name(&self) -> bool {
        let is_other_word = !self.is_name_at(0) && !self.is_word(K_SELF);
        if is_other_word {
            return false;
        }
        let starts_fields = self.is_at(1, b'(') || self.is_at(1, b'{');
        if starts_fields {
            return false;
        }
        let starts_macro = self.is_at(1, b'!') && self.token_ahead(2).kind == TokenKind::Open;
        if starts_macro {
            return false;
        }
        let operator = self.operator_at(1);
        return operator != TWO_COLONS && operator as u16 != TWO_DOTS as u16;
    }

    // a, mut a, ref a or a @ pattern
    unsafe fn read_pattern_name(&mut self, pattern: u32) -> u32 {
        tree(pattern).kind = Node::PatternName;
        if self.accept_word(K_MUT) {
            tree(pattern).flags = FLAG_MUT;
        }
        if self.accept_word(K_REF) {
            tree(pattern).flags |= FLAG_REF;
            // The flag of mut ref mut is lost, this is not stable
            if self.accept_word(K_MUT) {
                tree(pattern).flags |= FLAG_MUT;
            }
        }
        tree(pattern).value = self.token_ahead(0).value;
        tree(pattern).token = self.at as u32;
        if !self.accept_word(K_SELF) {
            self.read_name();
        }
        let inside = if self.accept(b'@') {
            self.read_pattern_without_or()
        } else {
            self.nothing_tree()
        };
        add_child(pattern, inside);
        return self.finish_tree(pattern);
    }

    // The fields between { and }
    unsafe fn add_pattern_fields(&mut self, pattern: u32) {
        while !self.next_is(b'}') {
            let attributes = self.read_attributes(false);
            if self.accept_operator(TWO_DOTS) {
                tree(pattern).flags = FLAG_REST;
                break;
            }
            add_child(pattern, self.read_pattern_field(attributes));
            if !self.accept(b',') {
                break;
            }
        }
    }

    // Name, Name(a, b), Name { a, b }, or a macro
    unsafe fn read_pattern_path(&mut self, pattern: u32) -> u32 {
        let start = self.token_ahead(0).start;
        let path = self.read_path(Style::Value);
        if self.starts_macro_call() {
            self.go_to_next_token();
            tree(pattern).kind = Node::PatternMacro;
            add_child(pattern, path);
            tree(pattern).other = self.skip_group();
            return self.finish_tree(pattern);
        }
        if self.is_range() {
            let value_tree = tree_from(Node::ValuePath, path);
            add_child(value_tree, path);
            return self.read_pattern_range(pattern, self.finish_tree(value_tree));
        }
        add_child(pattern, path);
        tree(pattern).kind = Node::PatternPath;
        if self.accept(b'(') {
            tree(pattern).kind = Node::PatternTupleStruct;
            self.add_patterns(pattern, b')');
        } else if self.accept(b'{') {
            tree(pattern).kind = Node::PatternStruct;
            self.add_pattern_fields(pattern);
            self.expect(b'}');
        }
        return self.finish_tree(pattern);
    }

    // The name of a field: a word, or a number for a tuple
    unsafe fn read_field_name(&mut self) -> u32 {
        if self.token_ahead(0).kind != TokenKind::Integer {
            return self.read_name();
        }
        let token_info = self.token_ahead(0);
        self.go_to_next_token();
        return name_number(token_text(token_info));
    }

    // name: pattern, or only the name with ref, mut or box
    unsafe fn read_pattern_field(&mut self, attributes: u32) -> u32 {
        let new_field = self.start_tree(Node::PatternField);
        set_attributes(new_field, attributes);
        if self.is_only_at(1, b':') {
            tree(new_field).value = self.read_field_name();
            self.go_to_next_token();
            add_child(new_field, self.read_pattern());
            return self.finish_tree(new_field);
        }
        tree(new_field).flags = FLAG_SHORT;
        let pattern = self.start_tree(Node::PatternName);
        if self.accept_word(K_BOX) {
            // box name
            tree(pattern).kind = Node::PatternBox;
            let inside = self.read_pattern_name(self.start_tree(Node::PatternName));
            tree(new_field).value = tree(inside).value;
            add_child(pattern, inside);
            self.finish_tree(pattern);
        } else {
            self.read_pattern_name(pattern);
            tree(new_field).value = tree(pattern).value;
        }
        add_child(new_field, pattern);
        return self.finish_tree(new_field);
    }
}
