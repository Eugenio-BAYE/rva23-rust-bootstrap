// Copyright (C) 2026 Eugenio BAYE

// Patterns, statements and values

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
    // Patterns

    unsafe fn pattern(&mut self) -> u32 {
        let start = self.token(0).start;
        let with_bar = self.operator() == op(b'|', 0, 0);
        if with_bar {
            self.next();
        }
        let first = self.pattern_without_or();
        let has_one_pattern = self.operator() != op(b'|', 0, 0) && !with_bar;
        if has_one_pattern {
            return first;
        }
        let all = new_tree(Node::PatternOr, start);
        add_child(all, first);
        while self.operator() == op(b'|', 0, 0) {
            self.next();
            add_child(all, self.pattern_without_or());
        }
        return self.close(all);
    }

    unsafe fn is_range(&self) -> bool {
        return self.operator() as u16 == TWO_DOTS as u16;
    }

    unsafe fn starts_range_end(&self) -> bool {
        return self.is_literal()
            || is_part(self.token(0), K_EXPR)
            || self.is(b'-')
            || self.is(b'(')
            || self.starts_path()
            || self.is_word(K_CONST);
    }

    // The first or last value of a range
    unsafe fn pattern_value(&mut self) -> u32 {
        if self.is(b'-') {
            return self.unary();
        }
        let is_whole_value =
            self.is(b'(') || self.is_word(K_CONST) || is_part(self.token(0), K_EXPR);
        if is_whole_value {
            return self.primary();
        }
        if self.is_literal() {
            return self.literal();
        }
        let value_tree = self.open(Node::ValuePath);
        add_child(value_tree, self.path(Style::Value));
        return self.close(value_tree);
    }

    // After the first value. first is 0 if there is none
    unsafe fn pattern_range(&mut self, pattern: u32, first: u32) -> u32 {
        tree(pattern).kind = Node::PatternRange;
        let operator = self.operator();
        tree(pattern).value = operator;
        self.accept_operator(operator);
        add_child(pattern, if first == 0 { self.nothing() } else { first });
        let end = if self.starts_range_end() {
            self.pattern_value()
        } else {
            self.nothing()
        };
        add_child(pattern, end);
        return self.close(pattern);
    }

    // Patterns with , between them, up to the token that closes. True if there is
    // a comma after the last one
    unsafe fn add_patterns(&mut self, pattern: u32, end: u8) -> bool {
        let mut comma = false;
        while !self.is(end) {
            let attributes = self.attributes(false);
            let one = self.pattern();
            set_attributes(one, attributes);
            add_child(pattern, one);
            comma = self.accept(b',');
            if !comma {
                break;
            }
        }
        self.expect(end);
        return comma;
    }

    // After &
    unsafe fn pattern_reference(&mut self, pattern: u32) -> u32 {
        tree(pattern).kind = Node::PatternReference;
        if self.is_pinned() {
            self.next();
            self.accept_word(K_CONST);
        }
        if self.is_word(K_MUT) {
            self.next();
            tree(pattern).flags = FLAG_MUT;
        }
        add_child(pattern, self.pattern_without_or());
        return self.close(pattern);
    }

    // After (: a tuple, or only parentheses around a pattern
    unsafe fn pattern_tuple(&mut self, pattern: u32) -> u32 {
        let comma = self.add_patterns(pattern, b')');
        let first = tree(pattern).first;
        let is_one = first != 0
            && first == tree(pattern).last
            && !comma
            && tree(first).kind != Node::PatternRest;
        tree(pattern).kind = if is_one {
            Node::PatternParen
        } else {
            Node::PatternTuple
        };
        return self.close(pattern);
    }

    // .. or ..=9
    unsafe fn pattern_range_to(&mut self, pattern: u32) -> u32 {
        let operator = self.operator();
        self.accept_operator(operator);
        tree(pattern).kind = Node::PatternRest;
        if !self.starts_range_end() {
            return self.close(pattern);
        }
        tree(pattern).kind = Node::PatternRange;
        tree(pattern).value = operator;
        self.add_nothing(pattern);
        add_child(pattern, self.pattern_value());
        return self.close(pattern);
    }

    unsafe fn pattern_without_or(&mut self) -> u32 {
        let pattern = self.open(Node::PatternAny);
        if self.is_word(K__) {
            self.next();
            return self.close(pattern);
        }
        if self.accept(b'&') {
            return self.pattern_reference(pattern);
        }
        if self.accept(b'(') {
            return self.pattern_tuple(pattern);
        }
        if self.accept(b'[') {
            tree(pattern).kind = Node::PatternSlice;
            self.add_patterns(pattern, b']');
            return self.close(pattern);
        }
        if self.is_range() {
            return self.pattern_range_to(pattern);
        }
        if self.accept(b'!') {
            tree(pattern).kind = Node::PatternNever;
            return self.close(pattern);
        }
        if self.is_word(K_BOX) {
            self.next();
            tree(pattern).kind = Node::PatternBox;
            add_child(pattern, self.pattern_without_or());
            return self.close(pattern);
        }
        let starts_value = self.is_literal()
            || self.is(b'-')
            || self.is_word(K_CONST)
            || is_part(self.token(0), K_EXPR);
        if starts_value {
            let value_tree = self.pattern_value();
            if self.is_range() {
                return self.pattern_range(pattern, value_tree);
            }
            tree(pattern).kind = Node::PatternValue;
            add_child(pattern, value_tree);
            return self.close(pattern);
        }
        let starts_name = self.is_word(K_REF) || self.is_word(K_MUT) || self.is_pattern_name();
        if starts_name {
            return self.pattern_name(pattern);
        }
        if !self.starts_path() {
            self.fail(b"pattern expected");
        }
        return self.pattern_path(pattern);
    }

    unsafe fn is_pattern_name(&self) -> bool {
        let is_other_word = !self.is_name_at(0) && !self.is_word(K_SELF);
        if is_other_word {
            return false;
        }
        let starts_fields = self.is_at(1, b'(') || self.is_at(1, b'{');
        if starts_fields {
            return false;
        }
        let starts_macro = self.is_at(1, b'!') && self.token(2).kind == Kind::Open;
        if starts_macro {
            return false;
        }
        let operator = self.operator_at(1);
        return operator != op(b':', b':', 0) && operator as u16 != TWO_DOTS as u16;
    }

    // a, mut a, ref a or a @ pattern
    unsafe fn pattern_name(&mut self, pattern: u32) -> u32 {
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
        tree(pattern).value = self.token(0).value;
        tree(pattern).token = self.at as u32;
        if !self.accept_word(K_SELF) {
            self.name();
        }
        let inside = if self.accept(b'@') {
            self.pattern_without_or()
        } else {
            self.nothing()
        };
        add_child(pattern, inside);
        return self.close(pattern);
    }

    unsafe fn pattern_path(&mut self, pattern: u32) -> u32 {
        let start = self.token(0).start;
        let path = self.path(Style::Value);
        let is_macro_call = self.is(b'!') && self.token(1).kind == Kind::Open;
        if is_macro_call {
            self.next();
            tree(pattern).kind = Node::PatternMacro;
            add_child(pattern, path);
            tree(pattern).other = self.skip_group();
            return self.close(pattern);
        }
        if self.is_range() {
            let value_tree = tree_from(Node::ValuePath, path);
            add_child(value_tree, path);
            return self.pattern_range(pattern, self.close(value_tree));
        }
        add_child(pattern, path);
        tree(pattern).kind = Node::PatternPath;
        if self.accept(b'(') {
            tree(pattern).kind = Node::PatternTupleStruct;
            self.add_patterns(pattern, b')');
        } else if self.accept(b'{') {
            tree(pattern).kind = Node::PatternStruct;
            while !self.is(b'}') {
                let attributes = self.attributes(false);
                if self.accept_operator(TWO_DOTS) {
                    tree(pattern).flags = FLAG_REST;
                    break;
                }
                add_child(pattern, self.pattern_field(attributes));
                if !self.accept(b',') {
                    break;
                }
            }
            self.expect(b'}');
        }
        return self.close(pattern);
    }

    // The name of a field: a word, or a number for a tuple
    unsafe fn field_name(&mut self) -> u32 {
        if self.token(0).kind != Kind::Integer {
            return self.name();
        }
        let token_info = self.token(0);
        self.next();
        return name_number(token_text(token_info));
    }

    unsafe fn pattern_field(&mut self, attributes: u32) -> u32 {
        let new_field = self.open(Node::PatternField);
        set_attributes(new_field, attributes);
        if self.operator_at(1) == op(b':', 0, 0) {
            tree(new_field).value = self.field_name();
            self.next();
            add_child(new_field, self.pattern());
            return self.close(new_field);
        }
        tree(new_field).flags = FLAG_SHORT;
        let pattern = self.open(Node::PatternName);
        if self.accept_word(K_BOX) {
            // box name
            tree(pattern).kind = Node::PatternBox;
            let inside = self.pattern_name(self.open(Node::PatternName));
            tree(new_field).value = tree(inside).value;
            add_child(pattern, inside);
            self.close(pattern);
        } else {
            self.pattern_name(pattern);
            tree(new_field).value = tree(pattern).value;
        }
        add_child(new_field, pattern);
        return self.close(new_field);
    }

    // Statements

    unsafe fn block(&mut self) -> u32 {
        let block_tree = self.open(Node::Block);
        let limits = self.limits;
        self.expect(b'{');
        self.add_inner_attributes(block_tree);
        while !self.is(b'}') {
            add_child(block_tree, self.statement());
        }
        self.next();
        self.limits = limits;
        return self.close(block_tree);
    }

    unsafe fn statement_macro(&mut self, statement: u32, group: u32, with_brace: bool) -> u32 {
        tree(statement).kind = Node::StatementMacro;
        tree(statement).other = group;
        // The last value of the macro is not the one of the block
        let has_semicolon = !with_brace && self.is(b';');
        if has_semicolon {
            tree(statement).flags = FLAG_SEMICOLON;
        }
        self.accept(b';');
        return self.close(statement);
    }

    unsafe fn statement(&mut self) -> u32 {
        let start = self.token(0).start;
        if self.accept(b';') {
            return self.close(new_tree(Node::StatementEmpty, start));
        }
        let attributes = self.attributes(false);
        let statement_tree = self.open(Node::Let);
        let is_super_let = self.is_word(K_SUPER) && self.is_word_at(1, K_LET);
        if is_super_let {
            self.next();
            tree(statement_tree).flags = FLAG_SUPER;
        }
        if self.is_word(K_LET) {
            set_attributes(statement_tree, attributes);
            return self.let_statement(statement_tree);
        }
        if self.starts_item() {
            tree(statement_tree).kind = Node::StatementItem;
            add_child(statement_tree, self.item(attributes, false));
            return self.close(statement_tree);
        }
        self.limits = STATEMENT;
        let mut value: u32 = 0;
        let is_builtin = self.is_word(K_BUILTIN) && self.is_at(1, b'#');
        let starts_macro_path =
            self.is_path_word_at(0) && !is_builtin || self.operator() == op(b':', b':', 0);
        if starts_macro_path {
            // m! { } is complete, but m!(a) + 1 is a value
            let path = self.path(Style::Value);
            let is_macro_call = self.is(b'!') && self.token(1).kind == Kind::Open;
            if is_macro_call {
                self.next();
                let with_brace = self.is(b'{');
                let group = self.skip_group();
                let is_value = self.operator() == op(b'.', 0, 0) || self.is(b'?');
                let is_whole_statement = with_brace && !is_value || self.is(b';') || self.is_end();
                if is_whole_statement {
                    set_attributes(statement_tree, attributes);
                    add_child(statement_tree, path);
                    return self.statement_macro(statement_tree, group, with_brace);
                }
                value = self.macro_value(path, group);
            } else {
                value = self.after_path(path);
            }
            value = self.after(value);
            value = self.operators(value, 0);
            set_attributes(value, attributes);
        } else {
            value = self.first_value(attributes, 0);
        }
        add_child(statement_tree, value);
        tree(statement_tree).kind = Node::StatementValue;
        if self.accept(b';') {
            tree(statement_tree).kind = Node::StatementSemicolon;
        } else if !self.is(b'}') && !self.is_end() && !self.is_complete(value) {
            self.fail(b"\";\" or \"}\" expected");
        }
        self.limits = 0;
        return self.close(statement_tree);
    }

    unsafe fn let_statement(&mut self, statement: u32) -> u32 {
        self.let_parts(statement);
        // A macro can end without ;
        if !self.is_end() {
            self.expect(b';');
        }
        return self.close(statement);
    }

    // let pattern: Type = value else { }
    unsafe fn let_parts(&mut self, statement: u32) {
        self.next();
        self.limits = 0;
        add_child(statement, self.pattern());
        let written_type = if self.accept(b':') {
            self.type_()
        } else {
            self.nothing()
        };
        add_child(statement, written_type);
        let first_value = if self.accept(b'=') {
            self.value()
        } else {
            self.nothing()
        };
        add_child(statement, first_value);
        let else_block = if self.accept_word(K_ELSE) {
            self.block()
        } else {
            self.nothing()
        };
        add_child(statement, else_block);
    }

    // $a:stmt, without its ;
    unsafe fn statement_part(&mut self) -> u32 {
        let attributes = self.attributes(false);
        let statement = self.open(Node::Let);
        set_attributes(statement, attributes);
        if self.is_word(K_LET) {
            self.let_parts(statement);
        } else if self.starts_item() {
            tree(statement).kind = Node::StatementItem;
            add_child(statement, self.item(attributes, false));
        } else {
            tree(statement).kind = Node::StatementValue;
            add_child(statement, self.limited_value(STATEMENT));
        }
        return self.close(statement);
    }

    unsafe fn is_end(&self) -> bool {
        return self.token(0).kind == Kind::End;
    }

    // Values

    unsafe fn value(&mut self) -> u32 {
        return self.limited_value(0);
    }

    unsafe fn limited_value(&mut self, limits: u32) -> u32 {
        let before = self.limits;
        self.limits = limits;
        let attributes = self.attributes(false);
        let value_tree = self.first_value(attributes, 0);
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
    unsafe fn value_from(&mut self, lowest: u32) -> u32 {
        let attributes = self.attributes(false);
        return self.first_value(attributes, lowest);
    }

    unsafe fn first_value(&mut self, attributes: u32, lowest: u32) -> u32 {
        if self.is_range() {
            let range = self.open(Node::Range);
            set_attributes(range, attributes);
            self.add_nothing(range);
            return self.range_end(range);
        }
        let first = self.unary();
        if attributes != 0 {
            set_attributes(first, attributes);
        }
        return self.operators(first, lowest);
    }

    unsafe fn range_end(&mut self, range: u32) -> u32 {
        tree(range).value = self.operator();
        self.accept_operator(tree(range).value);
        let is_block = self.is(b'{') && self.limits & NO_STRUCT != 0;
        let has_end = self.starts_value() && !is_block;
        let end = if has_end {
            self.value_from(LEVEL_RANGE + 1)
        } else {
            self.nothing()
        };
        add_child(range, end);
        return self.close(range);
    }

    // Read the operators after a value. lowest is the level of the operator before: an
    // operator that is done later than it stays for the caller
    unsafe fn operators(&mut self, first: u32, lowest: u32) -> u32 {
        let mut left = first;
        if self.is_complete(left) {
            return left;
        }
        self.limits &= !STATEMENT;
        loop {
            let is_cast = self.is_word(K_AS);
            let operator = if is_cast { 0 } else { self.operator() };
            let own_level = if is_cast { LEVEL_CAST } else { level(operator) };
            let is_operator_later = own_level == 0 || own_level < lowest;
            if is_operator_later {
                return left;
            }
            let value_tree = tree_from(Node::Binary, left);
            add_child(value_tree, left);
            if is_cast {
                self.next();
                tree(value_tree).kind = Node::Cast;
                add_child(value_tree, self.type_without_plus());
                left = self.close(value_tree);
                continue;
            }
            if own_level == LEVEL_RANGE {
                tree(value_tree).kind = Node::Range;
                left = self.range_end(value_tree);
                continue;
            }
            self.accept_operator(operator);
            tree(value_tree).value = operator;
            if own_level == LEVEL_ASSIGN {
                tree(value_tree).kind = if operator == op(b'=', 0, 0) {
                    Node::Assign
                } else {
                    Node::AssignOperator
                };
                add_child(value_tree, self.value_from(LEVEL_ASSIGN));
            } else {
                add_child(value_tree, self.value_from(own_level + 1));
            }
            left = self.close(value_tree);
        }
    }

    unsafe fn starts_value(&self) -> bool {
        let token_info = self.token(0);
        return match token_info.kind {
            Kind::Close | Kind::End => false,
            Kind::Symbol => match self.character(0) {
                b'!' | b'-' | b'*' | b'|' | b'&' | b'<' | b'#' => true,
                b'.' => self.is_range(),
                b':' => self.operator() == op(b':', b':', 0),
                _ => false,
            },
            Kind::Name => {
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

    unsafe fn unary(&mut self) -> u32 {
        let character = self.character(0);
        let has_no_operator = self.token(0).kind != Kind::Symbol
            || character != b'-' && character != b'!' && character != b'*' && character != b'&';
        if has_no_operator {
            let first = self.primary();
            return self.after(first);
        }
        let value_tree = self.open(Node::Unary);
        tree(value_tree).value = character as u32;
        self.next();
        if character == b'&' {
            tree(value_tree).kind = Node::Reference;
            // &raw const x, or &pin const x
            let has_mode =
                self.is_word_at(1, K_MUT) || self.is_word_at(1, K_CONST) && !self.is_at(2, b'{');
            let is_raw_reference = self.is_word(K_RAW) && has_mode;
            let is_pinned = self.is_word(K_PIN) && has_mode;
            if is_raw_reference {
                self.next();
                tree(value_tree).flags = FLAG_RAW;
                self.accept_word(K_CONST);
            } else if is_pinned {
                self.next();
                self.accept_word(K_CONST);
            }
            if self.accept_word(K_MUT) {
                tree(value_tree).flags |= FLAG_MUT;
            }
        }
        let attributes = self.attributes(false);
        let inside = self.unary();
        if attributes != 0 {
            set_attributes(inside, attributes);
        }
        add_child(value_tree, inside);
        return self.close(value_tree);
    }

    // Values with , between them, up to the token that closes
    unsafe fn add_values(&mut self, value_tree: u32, end: u8) -> bool {
        let mut comma = false;
        while !self.is(end) {
            add_child(value_tree, self.value());
            comma = self.accept(b',');
            if !comma {
                break;
            }
        }
        self.expect(end);
        return comma;
    }

    // What can follow a value: ? .name .name() () []
    unsafe fn after(&mut self, first: u32) -> u32 {
        let mut left = first;
        loop {
            let is_dot = self.operator() == op(b'.', 0, 0);
            let is_finished = !is_dot
                && !self.is(b'?')
                && (self.is_complete(left) || !self.is(b'(') && !self.is(b'['));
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
                add_child(value_tree, self.value());
                self.expect(b']');
            } else {
                self.next();
                if is_dot {
                    left = self.member(value_tree);
                    continue;
                }
            }
            left = self.close(value_tree);
        }
    }

    // After the dot
    unsafe fn member(&mut self, value_tree: u32) -> u32 {
        let token_info = self.token(0);
        if token_info.kind == Kind::Integer {
            tree(value_tree).kind = Node::TupleField;
            tree(value_tree).value = self.at as u32;
            self.next();
            return self.close(value_tree);
        }
        if token_info.kind == Kind::Float {
            return self.two_fields(value_tree);
        }
        let is_await = self.is_word(K_AWAIT) && self.edition >= 2018;
        if is_await {
            tree(value_tree).kind = Node::Await;
            self.next();
            return self.close(value_tree);
        }
        let step = self.segment(Style::Value);
        if self.accept(b'(') {
            tree(value_tree).kind = Node::MethodCall;
            add_child(value_tree, step);
            self.add_values(value_tree, b')');
        } else {
            tree(value_tree).kind = Node::FieldValue;
            tree(value_tree).value = tree(step).value;
        }
        return self.close(value_tree);
    }

    // The lexer makes one number of 0.1 in a.0.1, and of 0. in a.0. 1
    unsafe fn two_fields(&mut self, value_tree: u32) -> u32 {
        let token_info = self.token(0);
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
        self.next();
        let second = tree_from(Node::TupleField, value_tree);
        add_child(second, value_tree);
        if dot + 1 == token_info.end {
            return self.member(second);
        }
        tree(second).value = tree(value_tree).value;
        tree(second).other = 2;
        return self.close(second);
    }

    unsafe fn literal(&mut self) -> u32 {
        let literal_tree = self.open(Node::Literal);
        tree(literal_tree).value = self.at as u32;
        self.next();
        return self.close(literal_tree);
    }

    unsafe fn macro_value(&mut self, path: u32, group: u32) -> u32 {
        let macro_tree = tree_from(Node::MacroValue, path);
        add_child(macro_tree, path);
        tree(macro_tree).other = group;
        return self.close(macro_tree);
    }

    // Is there a closure at token n, after const, static, async and move?
    // Words before the | of a closure
    unsafe fn is_closure_word(&self, place: usize) -> bool {
        return match self.word_at(place) {
            K_CONST | K_STATIC | K_ASYNC | K_MOVE | K_USE | K_GEN => true,
            _ => false,
        };
    }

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
            return self.token(index + 2).kind == Kind::Lifetime || self.is_at(index + 2, b'>');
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

    // A value without operator before it: a number, a name, ( ), [ ], a block
    unsafe fn builtin_value(&mut self, value_tree: u32) -> u32 {
        // builtin # offset_of(type, field)
        self.next();
        self.next();
        tree(value_tree).kind = Node::BuiltinValue;
        tree(value_tree).value = self.token(0).value;
        self.next();
        tree(value_tree).other = self.at as u32;
        let has_field_argument =
            tree(value_tree).value == K_OFFSET_OF || tree(value_tree).value == K_FIELD_OF;
        if has_field_argument {
            self.next();
            add_child(value_tree, self.type_());
            self.go(tree(value_tree).other as usize);
            self.skip_group();
            return self.close(value_tree);
        }
        // builtin # type_ascribe(value, type)
        self.expect(b'(');
        add_child(value_tree, self.value());
        if self.accept(b',') {
            add_child(value_tree, self.type_());
        }
        self.expect(b')');
        return self.close(value_tree);
    }

    // async move { ... }, gen { ... }
    unsafe fn async_block(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::AsyncBlock;
        if self.accept_word(K_ASYNC) {
            tree(value_tree).flags |= FLAG_ASYNC;
        }
        if self.is_word(K_GEN) {
            self.next();
            tree(value_tree).flags |= FLAG_GEN;
        }
        if self.accept_word(K_MOVE) {
            tree(value_tree).flags |= FLAG_MOVE;
        }
        add_child(value_tree, self.block());
        return self.close(value_tree);
    }

    unsafe fn primary(&mut self) -> u32 {
        if self.is_literal() {
            return self.literal();
        }
        let value_tree = self.open(Node::Paren);
        let token_info = self.token(0);
        if token_info.kind == Kind::Lifetime {
            return self.labeled(value_tree);
        }
        if is_part(token_info, K_EXPR) {
            let inside = self.part();
            // vec![1, #[cfg(windows)] 2]: the cfg removes all of this value
            set_attributes(value_tree, attributes_of(inside));
            set_attributes(inside, 0);
            add_child(value_tree, inside);
            return self.close(value_tree);
        }
        if self.accept(b'(') {
            let comma = self.add_values(value_tree, b')');
            let is_one = tree(value_tree).first != 0
                && tree(value_tree).first == tree(value_tree).last
                && !comma;
            if !is_one {
                tree(value_tree).kind = Node::Tuple;
            }
            return self.close(value_tree);
        }
        if self.accept(b'[') {
            return self.array(value_tree);
        }
        if self.is(b'{') {
            tree(value_tree).kind = Node::BlockValue;
            add_child(value_tree, self.block());
            return self.close(value_tree);
        }
        let is_builtin = self.is_word(K_BUILTIN) && self.is_at(1, b'#');
        if is_builtin {
            return self.builtin_value(value_tree);
        }
        if self.is_closure() {
            return self.closure(value_tree);
        }
        if self.starts_path() {
            let path = self.path(Style::Value);
            let is_macro_call = self.is(b'!')
                && self.operator() == op(b'!', 0, 0)
                && self.token(1).kind == Kind::Open;
            if is_macro_call {
                self.next();
                let group = self.skip_group();
                return self.macro_value(path, group);
            }
            return self.after_path(path);
        }
        if token_info.kind != Kind::Name {
            self.fail(b"value expected");
        }
        if self.is_block_with(K_UNSAFE) {
            self.next();
            tree(value_tree).kind = Node::BlockValue;
            tree(value_tree).flags = FLAG_UNSAFE;
            add_child(value_tree, self.block());
            tree(tree(value_tree).first).start = tree(value_tree).start;
            return self.close(value_tree);
        }
        if self.is_block_with(K_CONST) {
            self.next();
            tree(value_tree).kind = Node::ConstBlock;
            add_child(value_tree, self.block());
            return self.close(value_tree);
        }
        let is_async_block = self.is_word(K_ASYNC) || self.is_block_with(K_GEN);
        if is_async_block {
            return self.async_block(value_tree);
        }
        return self.keyword_value(value_tree, token_info.value);
    }

    unsafe fn keyword_value(&mut self, value_tree: u32, word: u32) -> u32 {
        self.next();
        match word {
            K__ => tree(value_tree).kind = Node::AnyPlace,
            K_TRY => self.try_value(value_tree),
            K_IF => self.if_value(value_tree),
            K_LET => {
                tree(value_tree).kind = Node::LetCondition;
                add_child(value_tree, self.pattern());
                self.expect(b'=');
                let limits = self.limits;
                self.limits = limits & !STATEMENT;
                add_child(value_tree, self.value_from(LEVEL_AND + 1));
                self.limits = limits;
            }
            K_WHILE | K_FOR | K_LOOP => self.any_loop(value_tree, word),
            K_MATCH => self.match_value(value_tree),
            K_RETURN | K_YIELD | K_BECOME | K_DO | K_BREAK => self.exit_value(value_tree, word),
            K_CONTINUE => {
                tree(value_tree).kind = Node::Continue;
                if self.token(0).kind == Kind::Lifetime {
                    tree(value_tree).value = self.token(0).value;
                    self.next();
                }
            }
            _ => {
                self.fail(b"value expected");
            }
        }
        return self.close(value_tree);
    }

    unsafe fn try_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::TryBlock;
        let mut result: u32 = 0;
        let has_type_word = self.is_word(K_AS) || self.is_word(K_DO);
        if has_type_word {
            self.next();
        }
        if !self.is(b'{') {
            result = self.type_();
        }
        add_child(value_tree, self.block());
        add_child(
            value_tree,
            if result == 0 { self.nothing() } else { result },
        );
    }

    unsafe fn if_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::If;
        add_child(value_tree, self.limited_value(NO_STRUCT));
        add_child(value_tree, self.block());
        if !self.accept_word(K_ELSE) {
            self.add_nothing(value_tree);
        } else {
            let attributes = self.attributes(false);
            let is_wrong_else = !self.is_word(K_IF) && !self.is(b'{');
            if is_wrong_else {
                self.fail(b"\"{\" expected");
            }
            let other = self.primary();
            set_attributes(other, attributes);
            add_child(value_tree, other);
        }
    }

    unsafe fn match_value(&mut self, value_tree: u32) {
        tree(value_tree).kind = Node::Match;
        add_child(value_tree, self.limited_value(NO_STRUCT));
        self.expect(b'{');
        self.add_inner_attributes(value_tree);
        while !self.is(b'}') {
            add_child(value_tree, self.arm());
        }
        self.next();
    }

    // return, break, yield and become, with or without a value
    unsafe fn exit_value(&mut self, value_tree: u32, word: u32) {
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
            && self.token(0).kind == Kind::Lifetime
            && self.operator_at(1) != op(b':', 0, 0);
        if has_label {
            tree(value_tree).value = self.token(0).value;
            self.next();
        }
        let is_block = self.is(b'{') && self.limits & NO_STRUCT != 0;
        let has_value = self.starts_value() && !is_block;
        let given_value = if has_value {
            self.limited_value(self.limits & NO_STRUCT)
        } else {
            self.nothing()
        };
        add_child(value_tree, given_value);
    }

    unsafe fn any_loop(&mut self, value_tree: u32, word: u32) {
        if word == K_LOOP {
            tree(value_tree).kind = Node::Loop;
        } else if word == K_WHILE {
            tree(value_tree).kind = Node::While;
            add_child(value_tree, self.limited_value(NO_STRUCT));
        } else {
            tree(value_tree).kind = Node::For;
            add_child(value_tree, self.pattern());
            self.expect_word(K_IN);
            add_child(value_tree, self.limited_value(NO_STRUCT));
        }
        add_child(value_tree, self.block());
        // The attributes inside are the ones of the loop
        let body = tree(value_tree).last;
        set_attributes(value_tree, attributes_of(body));
        set_attributes(body, 0);
    }

    // 'name: before a loop or a block
    unsafe fn labeled(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).value = self.token(0).value;
        self.next();
        self.expect(b':');
        let word = self.token(0).value;
        let is_loop = self.is_word(K_LOOP) || self.is_word(K_WHILE) || self.is_word(K_FOR);
        if self.is(b'{') {
            tree(value_tree).kind = Node::BlockValue;
            add_child(value_tree, self.block());
            tree(tree(value_tree).first).start = tree(value_tree).start;
        } else if is_loop {
            self.next();
            self.any_loop(value_tree, word);
        } else {
            self.fail(b"loop or block expected");
        }
        return self.close(value_tree);
    }

    unsafe fn arm(&mut self) -> u32 {
        let attributes = self.attributes(false);
        let arm_tree = self.open(Node::Arm);
        set_attributes(arm_tree, attributes);
        add_child(arm_tree, self.pattern());
        let condition = if self.accept_word(K_IF) {
            self.value()
        } else {
            self.nothing()
        };
        add_child(arm_tree, condition);
        if !self.accept_operator(op(b'=', b'>', 0)) {
            // Only possible for a pattern that never matches
            self.add_nothing(arm_tree);
            if !self.is(b'}') {
                self.expect(b',');
            }
            return self.close(arm_tree);
        }
        let value_tree = self.limited_value(STATEMENT);
        add_child(arm_tree, value_tree);
        self.close(arm_tree);
        let limits = self.limits;
        self.limits = STATEMENT;
        let is_complete = self.is_complete(value_tree);
        self.limits = limits;
        let needs_comma = !self.accept(b',') && !is_complete && !self.is(b'}');
        if needs_comma {
            self.fail(b"\",\" expected");
        }
        return arm_tree;
    }

    unsafe fn array(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::Array;
        if self.accept(b']') {
            return self.close(value_tree);
        }
        add_child(value_tree, self.value());
        if self.accept(b';') {
            tree(value_tree).kind = Node::Repeat;
            add_child(value_tree, self.value());
            self.expect(b']');
        } else if self.accept(b',') {
            self.add_values(value_tree, b']');
        } else {
            self.expect(b']');
        }
        return self.close(value_tree);
    }

    // Path, or Path { field: value, ..base }
    unsafe fn after_path(&mut self, path: u32) -> u32 {
        let value_tree = tree_from(Node::ValuePath, path);
        add_child(value_tree, path);
        let is_only_a_path = !self.is(b'{') || self.limits & NO_STRUCT != 0;
        if is_only_a_path {
            return self.close(value_tree);
        }
        self.next();
        tree(value_tree).kind = Node::StructValue;
        while !self.is(b'}') {
            let attributes = self.attributes(false);
            if self.accept_operator(TWO_DOTS) {
                tree(value_tree).flags = FLAG_REST;
                let base = if self.is(b'}') {
                    self.nothing()
                } else {
                    self.value()
                };
                add_child(value_tree, base);
                break;
            }
            let field = self.open(Node::StructField);
            set_attributes(field, attributes);
            if self.operator_at(1) == op(b':', 0, 0) {
                tree(field).value = self.field_name();
                self.next();
                add_child(field, self.value());
            } else {
                tree(field).flags = FLAG_SHORT;
                tree(field).value = self.token(0).value;
                let name = self.open(Node::ValuePath);
                add_child(name, self.path(Style::Plain));
                add_child(field, self.close(name));
            }
            add_child(value_tree, self.close(field));
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'}');
        return self.close(value_tree);
    }

    // The words before the first |. It returns the generics of for<'a>, or 0
    unsafe fn closure_words(&mut self, value_tree: u32) -> u32 {
        let mut generics: u32 = 0;
        loop {
            if self.accept_word(K_FOR) {
                generics = self.generics();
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

    unsafe fn closure_parameter(&mut self) -> u32 {
        let attributes = self.attributes(false);
        let parameter = self.open(Node::Parameter);
        set_attributes(parameter, attributes);
        add_child(parameter, self.pattern_without_or());
        let given_type = if self.accept(b':') {
            self.type_()
        } else {
            self.nothing()
        };
        add_child(parameter, given_type);
        return self.close(parameter);
    }

    unsafe fn closure(&mut self, value_tree: u32) -> u32 {
        tree(value_tree).kind = Node::Closure;
        let generics = self.closure_words(value_tree);
        let given_generics = if generics == 0 {
            self.nothing()
        } else {
            generics
        };
        add_child(value_tree, given_generics);
        let list = self.open(Node::Parameters);
        self.expect(b'|');
        while !self.is(b'|') {
            add_child(list, self.closure_parameter());
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b'|');
        add_child(value_tree, self.close(list));
        let result = self.result_type(true);
        add_child(value_tree, result);
        // With a type, the closure ends after the block: || -> u8 { 1 }() is a call
        let with_type = tree(result).kind != Node::Nothing;
        let body = if with_type {
            self.primary()
        } else {
            self.limited_value(self.limits & NO_STRUCT)
        };
        add_child(value_tree, body);
        return self.close(value_tree);
    }
}
