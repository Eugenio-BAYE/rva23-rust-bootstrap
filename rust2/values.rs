// Copyright (C) 2026 Eugenio BAYE

// Read the values: a + 1, f(x), [1, 2], Name { a: 1 }...

// Operators with a higher number are done first
const LEVEL_ASSIGN: u32 = 1;
const LEVEL_RANGE: u32 = 2;
const LEVEL_AND: u32 = 4;
const LEVEL_COMPARE: u32 = 5;
const LEVEL_CAST: u32 = 12;

// 0 if it is not an operator between two values
fn level(operator: u32) -> u32 {
    let first_character = operator as u8;
    let second_character = (operator >> 8) as u8;
    let third_character = (operator >> 16) as u8;
    if second_character == 0 {
        return match first_character {
            b'=' => LEVEL_ASSIGN,
            b'<' | b'>' => LEVEL_COMPARE,
            b'|' => 6,
            b'^' => 7,
            b'&' => 8,
            b'+' | b'-' => 10,
            b'*' | b'/' | b'%' => 11,
            _ => 0,
        };
    }
    if first_character == b'.' {
        return LEVEL_RANGE;
    }
    if third_character == b'=' {
        return LEVEL_ASSIGN;
    }
    if second_character == b'=' {
        return match first_character {
            b'=' | b'!' | b'<' | b'>' => LEVEL_COMPARE,
            _ => LEVEL_ASSIGN,
        };
    }
    if first_character != second_character {
        return 0;
    }
    return match first_character {
        b'|' => 3,
        b'&' => LEVEL_AND,
        b'<' | b'>' => 9,
        _ => 0,
    };
}

const TWO_DOTS: u32 = 0x2E2E;

impl Parser {
    unsafe fn read_value(&mut self) -> u32 {
        return self.read_limited_value(0);
    }

    unsafe fn read_limited_value(&mut self, limits: u32) -> u32 {
        let before = self.limits;
        self.limits = limits;
        let attributes = self.read_attributes(false);
        let value_tree = self.read_first_value(attributes, 0);
        self.limits = before;
        return value_tree;
    }

    // A value like if { }, that does not need ; after it
    unsafe fn is_complete(&self, value_tree: u32) -> bool {
        if self.limits & STATEMENT == 0 {
            return false;
        }
        return match tree(value_tree).kind {
            Node::If
            | Node::Match
            | Node::BlockValue
            | Node::While
            | Node::Loop
            | Node::For
            | Node::TryBlock
            | Node::ConstBlock => true,
            _ => false,
        };
    }

    // A value with the operators of this level and of higher ones
    unsafe fn read_value_from(&mut self, lowest: u32) -> u32 {
        let attributes = self.read_attributes(false);
        return self.read_first_value(attributes, lowest);
    }

    unsafe fn read_first_value(&mut self, attributes: u32, lowest: u32) -> u32 {
        if self.is_range() {
            let range = self.start_tree(Node::Range);
            set_attributes(range, attributes);
            self.add_nothing(range);
            return self.read_range_end(range);
        }
        let first = self.read_unary();
        if attributes != 0 {
            set_attributes(first, attributes);
        }
        return self.read_operators(first, lowest);
    }

    unsafe fn read_range_end(&mut self, range: u32) -> u32 {
        tree(range).value = self.next_operator();
        self.accept_operator(tree(range).value);
        let is_block = self.next_is(b'{') && self.limits & NO_STRUCT != 0;
        let has_end = self.starts_value() && !is_block;
        let end = if has_end {
            self.read_value_from(LEVEL_RANGE + 1)
        } else {
            self.nothing_tree()
        };
        add_child(range, end);
        return self.finish_tree(range);
    }

    // Read the operators after a value. lowest is the level of the operator before: an
    // operator that is done later than it stays for the caller
    unsafe fn read_operators(&mut self, first: u32, lowest: u32) -> u32 {
        let mut left = first;
        if self.is_complete(left) {
            return left;
        }
        self.limits &= !STATEMENT;
        loop {
            let is_cast = self.is_word(K_AS);
            let operator = if is_cast { 0 } else { self.next_operator() };
            let own_level = if is_cast { LEVEL_CAST } else { level(operator) };
            let is_operator_later = own_level == 0 || own_level < lowest;
            if is_operator_later {
                return left;
            }
            let value_tree = tree_from(Node::Binary, left);
            add_child(value_tree, left);
            if is_cast {
                self.go_to_next_token();
                tree(value_tree).kind = Node::Cast;
                add_child(value_tree, self.read_type_without_plus());
                left = self.finish_tree(value_tree);
                continue;
            }
            if own_level == LEVEL_RANGE {
                tree(value_tree).kind = Node::Range;
                left = self.read_range_end(value_tree);
                continue;
            }
            self.accept_operator(operator);
            tree(value_tree).value = operator;
            if own_level == LEVEL_ASSIGN {
                tree(value_tree).kind = if operator == operator_made_of(b'=', 0, 0) {
                    Node::Assign
                } else {
                    Node::AssignOperator
                };
                add_child(value_tree, self.read_value_from(LEVEL_ASSIGN));
            } else {
                add_child(value_tree, self.read_value_from(own_level + 1));
            }
            left = self.finish_tree(value_tree);
        }
    }

    unsafe fn starts_value(&self) -> bool {
        let token_info = self.token_ahead(0);
        return match token_info.kind {
            TokenKind::Close | TokenKind::End => false,
            TokenKind::Symbol => match self.character(0) {
                b'!' | b'-' | b'*' | b'|' | b'&' | b'<' | b'#' => true,
                b'.' => self.is_range(),
                b':' => self.next_operator() == operator_made_of(b':', b':', 0),
                _ => false,
            },
            TokenKind::Name => {
                if !self.is_reserved(token_info.value) {
                    return true;
                }
                match token_info.value {
                    K_ASYNC | K_DO | K_BREAK | K_CONST | K_CONTINUE | K_FALSE | K_FOR | K_IF
                    | K_LET | K_LOOP | K_MATCH | K_MOVE | K_RETURN | K_TRUE | K_TRY | K_UNSAFE
                    | K_WHILE | K_YIELD | K_STATIC | K_BECOME | K_GEN | K_SELF | K_SELF_TYPE
                    | K_SUPER | K_CRATE | K__ => true,
                    _ => false,
                }
            }
            _ => true,
        };
    }

    unsafe fn read_unary(&mut self) -> u32 {
        let character = self.character(0);
        let has_no_operator = self.token_ahead(0).kind != TokenKind::Symbol
            || character != b'-' && character != b'!' && character != b'*' && character != b'&';
        if has_no_operator {
            let first = self.read_primary();
            return self.read_after(first);
        }
        let value_tree = self.start_tree(Node::Unary);
        tree(value_tree).value = character as u32;
        self.go_to_next_token();
        if character == b'&' {
            tree(value_tree).kind = Node::Reference;
            // &raw const x, or &pin const x
            let has_mode =
                self.is_word_at(1, K_MUT) || self.is_word_at(1, K_CONST) && !self.is_at(2, b'{');
            let is_raw_reference = self.is_word(K_RAW) && has_mode;
            let is_pinned = self.is_word(K_PIN) && has_mode;
            if is_raw_reference {
                self.go_to_next_token();
                tree(value_tree).flags = FLAG_RAW;
                self.accept_word(K_CONST);
            } else if is_pinned {
                self.go_to_next_token();
                self.accept_word(K_CONST);
            }
            if self.accept_word(K_MUT) {
                tree(value_tree).flags |= FLAG_MUT;
            }
        }
        let attributes = self.read_attributes(false);
        let inside = self.read_unary();
        if attributes != 0 {
            set_attributes(inside, attributes);
        }
        add_child(value_tree, inside);
        return self.finish_tree(value_tree);
    }

    // Values with , between them, up to the token that closes
    unsafe fn add_values(&mut self, value_tree: u32, end: u8) -> bool {
        let mut comma = false;
        while !self.next_is(end) {
            add_child(value_tree, self.read_value());
            comma = self.accept(b',');
            if !comma {
                break;
            }
        }
        self.expect(end);
        return comma;
    }

    // What can follow a value: ? .name .name() () []
    unsafe fn read_after(&mut self, first: u32) -> u32 {
        let mut left = first;
        loop {
            let is_dot = self.next_operator() == operator_made_of(b'.', 0, 0);
            let is_finished = !is_dot
                && !self.next_is(b'?')
                && (self.is_complete(left) || !self.next_is(b'(') && !self.next_is(b'['));
            if is_finished {
                return left;
            }
            let value_tree = tree_from(Node::Try, left);
            add_child(value_tree, left);
            if self.accept(b'(') {
                tree(value_tree).kind = Node::Call;
                self.add_values(value_tree, b')');
            } else if self.accept(b'[') {
                tree(value_tree).kind = Node::Index;
                add_child(value_tree, self.read_value());
                self.expect(b']');
            } else {
                self.go_to_next_token();
                if is_dot {
                    left = self.read_member(value_tree);
                    continue;
                }
            }
            left = self.finish_tree(value_tree);
        }
    }

    // After the dot
    unsafe fn read_member(&mut self, value_tree: u32) -> u32 {
        let token_info = self.token_ahead(0);
        if token_info.kind == TokenKind::Integer {
            tree(value_tree).kind = Node::TupleField;
            tree(value_tree).value = self.at as u32;
            self.go_to_next_token();
            return self.finish_tree(value_tree);
        }
        if token_info.kind == TokenKind::Float {
            return self.read_two_fields(value_tree);
        }
        let is_await = self.is_word(K_AWAIT) && self.edition >= 2018;
        if is_await {
            tree(value_tree).kind = Node::Await;
            self.go_to_next_token();
            return self.finish_tree(value_tree);
        }
        let step = self.read_segment(Style::Value);
        if self.accept(b'(') {
            tree(value_tree).kind = Node::MethodCall;
            add_child(value_tree, step);
            self.add_values(value_tree, b')');
        } else {
            tree(value_tree).kind = Node::FieldValue;
            tree(value_tree).value = tree(step).value;
        }
        return self.finish_tree(value_tree);
    }

    // The lexer makes one number of 0.1 in a.0.1, and of 0. in a.0. 1
    unsafe fn read_two_fields(&mut self, value_tree: u32) -> u32 {
        let token_info = self.token_ahead(0);
        let mut dot = token_info.start;
        while file_text(token_info.file)[dot as usize] != b'.' {
            dot += 1;
            if dot == token_info.end {
                self.fail(b"name of a field expected");
            }
        }
        tree(value_tree).kind = Node::TupleField;
        tree(value_tree).value = self.at as u32;
        tree(value_tree).other = 1;
        self.go_to_next_token();
        let second = tree_from(Node::TupleField, value_tree);
        add_child(second, value_tree);
        if dot + 1 == token_info.end {
            return self.read_member(second);
        }
        tree(second).value = tree(value_tree).value;
        tree(second).other = 2;
        return self.finish_tree(second);
    }

    unsafe fn read_literal(&mut self) -> u32 {
        let literal_tree = self.start_tree(Node::Literal);
        tree(literal_tree).value = self.at as u32;
        self.go_to_next_token();
        return self.finish_tree(literal_tree);
    }

    unsafe fn read_macro_value(&mut self, path: u32, group: u32) -> u32 {
        let macro_tree = tree_from(Node::MacroValue, path);
        add_child(macro_tree, path);
        tree(macro_tree).other = group;
        return self.finish_tree(macro_tree);
    }

    unsafe fn read_builtin_value(&mut self, value_tree: u32) -> u32 {
        // builtin # offset_of(type, field)
        self.go_to_next_token();
        self.go_to_next_token();
        tree(value_tree).kind = Node::BuiltinValue;
        tree(value_tree).value = self.token_ahead(0).value;
        self.go_to_next_token();
        tree(value_tree).other = self.at as u32;
        let has_field_argument =
            tree(value_tree).value == K_OFFSET_OF || tree(value_tree).value == K_FIELD_OF;
        if has_field_argument {
            self.go_to_next_token();
            add_child(value_tree, self.read_type());
            self.go_to_token(tree(value_tree).other as usize);
            self.skip_group();
            return self.finish_tree(value_tree);
        }
        // builtin # type_ascribe(value, type)
        self.expect(b'(');
        add_child(value_tree, self.read_value());
        if self.accept(b',') {
            add_child(value_tree, self.read_type());
        }
        self.expect(b')');
        return self.finish_tree(value_tree);
    }

    // A value without operator before it: a number, a name, ( ), [ ], a block
    unsafe fn read_primary(&mut self) -> u32 {
        if self.is_literal() {
            return self.read_literal();
        }
        let value_tree = self.start_tree(Node::Paren);
        let token_info = self.token_ahead(0);
        if token_info.kind == TokenKind::Lifetime {
            return self.read_labeled(value_tree);
        }
        if is_part(token_info, K_EXPR) {
            let inside = self.read_macro_part();
            // vec![1, #[cfg(windows)] 2]: the cfg removes all of this value
            set_attributes(value_tree, attributes_of(inside));
            set_attributes(inside, 0);
            add_child(value_tree, inside);
            return self.finish_tree(value_tree);
        }
        if self.accept(b'(') {
            let comma = self.add_values(value_tree, b')');
            let is_one = tree(value_tree).first != 0
                && tree(value_tree).first == tree(value_tree).last
                && !comma;
            if !is_one {
                tree(value_tree).kind = Node::Tuple;
            }
            return self.finish_tree(value_tree);
        }
        if self.accept(b'[') {
            return self.read_array(value_tree);
        }
        if self.next_is(b'{') {
            tree(value_tree).kind = Node::BlockValue;
            add_child(value_tree, self.read_block());
            return self.finish_tree(value_tree);
        }
        let is_builtin = self.is_word(K_BUILTIN) && self.is_at(1, b'#');
        if is_builtin {
            return self.read_builtin_value(value_tree);
        }
        if self.is_closure() {
            return self.read_closure(value_tree);
        }
        if self.starts_path() {
            let path = self.read_path(Style::Value);
            let is_macro_call = self.next_is(b'!')
                && self.next_operator() == operator_made_of(b'!', 0, 0)
                && self.token_ahead(1).kind == TokenKind::Open;
            if is_macro_call {
                self.go_to_next_token();
                let group = self.skip_group();
                return self.read_macro_value(path, group);
            }
            return self.read_after_path(path);
        }
        if token_info.kind != TokenKind::Name {
            self.fail(b"value expected");
        }
        if self.is_block_with(K_UNSAFE) {
            self.go_to_next_token();
            tree(value_tree).kind = Node::BlockValue;
            tree(value_tree).flags = FLAG_UNSAFE;
            add_child(value_tree, self.read_block());
            tree(tree(value_tree).first).start = tree(value_tree).start;
            return self.finish_tree(value_tree);
        }
        if self.is_block_with(K_CONST) {
            self.go_to_next_token();
            tree(value_tree).kind = Node::ConstBlock;
            add_child(value_tree, self.read_block());
            return self.finish_tree(value_tree);
        }
        let is_async_block = self.is_word(K_ASYNC) || self.is_block_with(K_GEN);
        if is_async_block {
            return self.read_async_block(value_tree);
        }
        return self.read_keyword_value(value_tree, token_info.value);
    }

    unsafe fn read_array(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::Array;
        if self.accept(b']') {
            return self.finish_tree(value_tree);
        }
        add_child(value_tree, self.read_value());
        if self.accept(b';') {
            tree(value_tree).kind = Node::Repeat;
            add_child(value_tree, self.read_value());
            self.expect(b']');
        } else if self.accept(b',') {
            self.add_values(value_tree, b']');
        } else {
            self.expect(b']');
        }
        return self.finish_tree(value_tree);
    }

    // Path, or Path { field: value, ..base }
    unsafe fn read_after_path(&mut self, path: u32) -> u32 {
        let value_tree = tree_from(Node::ValuePath, path);
        add_child(value_tree, path);
        let is_only_a_path = !self.next_is(b'{') || self.limits & NO_STRUCT != 0;
        if is_only_a_path {
            return self.finish_tree(value_tree);
        }
        self.go_to_next_token();
        tree(value_tree).kind = Node::StructValue;
        while !self.next_is(b'}') {
            let attributes = self.read_attributes(false);
            if self.accept_operator(TWO_DOTS) {
                tree(value_tree).flags = FLAG_REST;
                let base = if self.next_is(b'}') {
                    self.nothing_tree()
                } else {
                    self.read_value()
                };
                add_child(value_tree, base);
                break;
            }
            let field = self.start_tree(Node::StructField);
            set_attributes(field, attributes);
            if self.operator_at(1) == operator_made_of(b':', 0, 0) {
                tree(field).value = self.read_field_name();
                self.go_to_next_token();
                add_child(field, self.read_value());
            } else {
                tree(field).flags = FLAG_SHORT;
                tree(field).value = self.token_ahead(0).value;
                let name = self.start_tree(Node::ValuePath);
                add_child(name, self.read_path(Style::Plain));
                add_child(field, self.finish_tree(name));
            }
            add_child(value_tree, self.finish_tree(field));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
        return self.finish_tree(value_tree);
    }
}
