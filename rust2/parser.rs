// Copyright (C) 2026 Eugenio BAYE

// From tokens to a tree. Each function reads one part of the grammar, and starts
// at its first token

// What is not possible in a value: a struct after if, match, while and for
const NO_STRUCT: u32 = 1;
// At the start of a statement, a value like if { } is complete after its }
const STATEMENT: u32 = 2;

// True if there is nothing between two symbols
fn is_joined(left: &Token, right: &Token) -> bool {
    return right.kind == TokenKind::Symbol && left.end == right.start && left.file == right.file;
}

// The longest operator that starts at a token, 0 if there is none. The one after
// it in memory always exists, because the End token is not a symbol
unsafe fn operator_of(token_info: *mut Token) -> u32 {
    let first = &*token_info;
    if first.kind != TokenKind::Symbol {
        return 0;
    }
    let first_character = first.symbol;
    let mut second_character: u8 = 0;
    let mut third_character: u8 = 0;
    let second = &*token_info.add(1);
    if is_joined(first, second) {
        second_character = second.symbol;
        let third = &*token_info.add(2);
        if is_joined(second, third) {
            third_character = third.symbol;
        }
    }
    let is_shift =
        first_character == second_character && (first_character == b'<' || first_character == b'>');
    if is_shift {
        let equal_sign = if third_character == b'=' {
            third_character
        } else {
            0
        };
        return operator_made_of(first_character, second_character, equal_sign);
    }
    let is_range = first_character == b'.' && second_character == b'.';
    if is_range {
        let has_three_characters = third_character == b'=' || third_character == b'.';
        let last_character = if has_three_characters {
            third_character
        } else {
            0
        };
        return operator_made_of(first_character, second_character, last_character);
    }
    let is_double = first_character == second_character
        && (first_character == b'&' || first_character == b'|' || first_character == b':');
    if is_double {
        return operator_made_of(first_character, second_character, 0);
    }
    let is_arrow = first_character == b'-' && second_character == b'>'
        || first_character == b'=' && second_character == b'>';
    if is_arrow {
        return operator_made_of(first_character, second_character, 0);
    }
    let with_equal = match first_character {
        b'=' | b'!' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'&' | b'|' => {
            second_character == b'='
        }
        _ => false,
    };
    return operator_made_of(
        first_character,
        if with_equal { second_character } else { 0 },
        0,
    );
}

// The parts of a macro that the parser sees
unsafe fn is_part(token_info: &Token, part: u32) -> bool {
    return token_info.kind == TokenKind::Open
        && token_info.symbol == 0
        && token_info.end == 1
        && token_info.start == part;
}

struct Parser {
    // Next token
    at: usize,
    // The one after the last token that was read, also if it is hidden
    used: usize,
    // End of the last token
    last: u32,
    limits: u32,
    edition: u32,
}

// Arguments after a name: not possible, a<b> or a::<b>
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    Type,
    Value,
}

// An operator of up to 3 characters is one number
fn operator_made_of(left: u8, second: u8, third: u8) -> u32 {
    return left as u32 | (second as u32) << 8 | (third as u32) << 16;
}

fn is_hidden(token_info: &Token) -> bool {
    let is_bracket = token_info.kind == TokenKind::Open || token_info.kind == TokenKind::Close;
    return token_info.symbol == 0 && is_bracket && token_info.end == 0
        || token_info.kind == TokenKind::Doc;
}

unsafe fn new_parser(first: usize, edition: u32) -> Parser {
    let mut parser = Parser {
        at: 0,
        used: first,
        last: 0,
        limits: 0,
        edition,
    };
    parser.go_to_token(first);
    return parser;
}

impl Parser {
    unsafe fn fail(&self, message: &[u8]) {
        let token_info = self.token_ahead(0);
        fail_at(token_info.file, token_info.start as usize, message);
    }

    // Tokens

    // Brackets that cannot be seen are not given to the parser, except the ones of
    // a value or of a type
    unsafe fn visible(&self, first: usize) -> usize {
        let mut token_id = first;
        while is_hidden(token(token_id)) {
            token_id += 1;
        }
        return token_id;
    }

    unsafe fn token_ahead<'a>(&self, place: usize) -> &'a mut Token {
        let mut token_id = self.at;
        let mut i: usize = 0;
        while i < place && token(token_id).kind != TokenKind::End {
            token_id = self.visible(token_id + 1);
            i += 1;
        }
        return token(token_id);
    }

    // Go to a token
    unsafe fn go_to_token(&mut self, token_id: usize) {
        self.at = self.visible(token_id);
    }

    unsafe fn go_to_next_token(&mut self) {
        self.last = self.token_ahead(0).end;
        self.used = self.at + 1;
        if self.token_ahead(0).kind != TokenKind::End {
            self.go_to_token(self.at + 1);
        }
    }

    unsafe fn character(&self, place: usize) -> u8 {
        return self.token_ahead(place).symbol;
    }

    unsafe fn is_at(&self, place: usize, character: u8) -> bool {
        return self.token_ahead(place).symbol == character;
    }

    // One character. It can be the start of an operator
    unsafe fn next_is(&self, character: u8) -> bool {
        return self.is_at(0, character);
    }

    unsafe fn accept(&mut self, character: u8) -> bool {
        if !self.next_is(character) {
            return false;
        }
        self.go_to_next_token();
        return true;
    }

    unsafe fn expect(&mut self, character: u8) {
        if self.accept(character) {
            return;
        }
        let message = [
            b'"', character, b'"', b' ', b'e', b'x', b'p', b'e', b'c', b't', b'e', b'd',
        ];
        self.fail(&message);
    }

    unsafe fn operator_at(&self, place: usize) -> u32 {
        return operator_of(self.token_ahead(place));
    }

    unsafe fn next_operator(&self) -> u32 {
        return self.operator_at(0);
    }

    unsafe fn accept_operator(&mut self, operator: u32) -> bool {
        if self.next_operator() != operator {
            return false;
        }
        let mut rest = operator;
        while rest != 0 {
            self.go_to_next_token();
            rest = rest >> 8;
        }
        return true;
    }

    unsafe fn expect_operator(&mut self, operator: u32) {
        if self.accept_operator(operator) {
            return;
        }
        if operator == operator_made_of(b':', b':', 0) {
            self.fail(b"\"::\" expected");
        }
        if operator == operator_made_of(b'=', b'>', 0) {
            self.fail(b"\"=>\" expected");
        }
        self.fail(b"operator expected");
    }

    // Number of the name at a place, or 0 if it is not a name
    unsafe fn word_at(&self, place: usize) -> u32 {
        let token_info = self.token_ahead(place);
        return if token_info.kind == TokenKind::Name {
            token_info.value
        } else {
            0
        };
    }

    unsafe fn is_word_at(&self, place: usize, word: u32) -> bool {
        return self.token_ahead(place).kind == TokenKind::Name
            && self.token_ahead(place).value == word;
    }

    unsafe fn is_word(&self, word: u32) -> bool {
        return self.is_word_at(0, word);
    }

    unsafe fn accept_word(&mut self, word: u32) -> bool {
        if !self.is_word(word) {
            return false;
        }
        self.go_to_next_token();
        return true;
    }

    unsafe fn expect_word(&mut self, word: u32) {
        if !self.accept_word(word) {
            self.fail(b"another keyword expected");
        }
    }

    unsafe fn is_reserved(&self, word: u32) -> bool {
        if word > LAST_RESERVED {
            return false;
        }
        if word <= K_YIELD {
            return true;
        }
        if word == K_GEN {
            return self.edition >= 2024;
        }
        return self.edition >= 2018;
    }

    // True for a name that is not a keyword
    unsafe fn is_name_at(&self, place: usize) -> bool {
        let token_info = self.token_ahead(place);
        return token_info.kind == TokenKind::RawName
            || token_info.kind == TokenKind::Name && !self.is_reserved(token_info.value);
    }

    unsafe fn read_name(&mut self) -> u32 {
        if !self.is_name_at(0) {
            self.fail(b"name expected");
        }
        let name = self.token_ahead(0).value;
        self.go_to_next_token();
        return name;
    }

    // Trees

    unsafe fn start_tree(&self, kind: Node) -> u32 {
        let tree_id = new_tree(kind, self.token_ahead(0).start);
        tree(tree_id).token = self.at as u32;
        return tree_id;
    }

    // The part is finished: it ends at the last token
    unsafe fn finish_tree(&self, tree_id: u32) -> u32 {
        tree(tree_id).token_end = self.used as u32;
        return tree_id;
    }

    unsafe fn nothing_tree(&self) -> u32 {
        return new_tree(Node::Nothing, self.last);
    }

    unsafe fn add_nothing(&self, tree_id: u32) {
        add_child(tree_id, self.nothing_tree());
    }

    // After the token that opens, go to the one after the token that closes
    unsafe fn skip_group(&mut self) -> u32 {
        if self.token_ahead(0).kind != TokenKind::Open {
            self.fail(b"( [ or { expected");
        }
        let start = self.at;
        self.go_to_token(self.token_ahead(0).value as usize);
        self.go_to_next_token();
        return start as u32;
    }

    unsafe fn is_attribute(&self, inner: bool) -> bool {
        if !self.next_is(b'#') {
            return false;
        }
        if inner {
            return self.is_at(1, b'!') && self.is_at(2, b'[');
        }
        return self.is_at(1, b'[');
    }

    // The first of a list of attributes, 0 if there is none
    unsafe fn read_attributes(&mut self, inner: bool) -> u32 {
        let mut first: u32 = 0;
        let mut last: u32 = 0;
        while self.is_attribute(inner) {
            let attribute = self.start_tree(Node::Attribute);
            self.go_to_next_token();
            if inner {
                self.go_to_next_token();
                tree(attribute).flags = FLAG_INNER;
            }
            tree(attribute).other = self.skip_group() + 1;
            self.finish_tree(attribute);
            if first == 0 {
                first = attribute;
            } else {
                tree(last).next = attribute;
            }
            last = attribute;
        }
        return first;
    }

    unsafe fn add_inner_attributes(&mut self, tree_id: u32) {
        let inner = self.read_attributes(true);
        if inner == 0 {
            return;
        }
        let mut last = attributes_of(tree_id);
        if last == 0 {
            set_attributes(tree_id, inner);
            return;
        }
        while tree(last).next != 0 {
            last = tree(last).next;
        }
        tree(last).next = inner;
    }

    // Paths

    unsafe fn is_path_word_at(&self, place: usize) -> bool {
        // $crate is a name for the parser
        if self.is_name_at(place) {
            return true;
        }
        return self.is_word_at(place, K_SELF)
            || self.is_word_at(place, K_SELF_TYPE)
            || self.is_word_at(place, K_SUPER)
            || self.is_word_at(place, K_CRATE);
    }

    // The value or the type inside the brackets of a macro
    unsafe fn read_macro_part(&mut self) -> u32 {
        let is_type = is_part(self.token_ahead(0), K_TY);
        self.go_to_next_token();
        let inside = if is_type {
            self.read_type()
        } else {
            self.read_value()
        };
        let is_not_finished =
            self.token_ahead(0).kind != TokenKind::Close || self.token_ahead(0).symbol != 0;
        if is_not_finished {
            self.fail(b"end of the part of a macro expected");
        }
        self.go_to_next_token();
        return inside;
    }

    unsafe fn path_of_type(&self, type_tree: u32) -> u32 {
        if tree(type_tree).kind != Node::TypePath {
            self.fail(b"path expected");
        }
        return tree(type_tree).first;
    }

    // $type::name, or $type alone if it is a path
    unsafe fn read_part_path(&mut self, style: Style) -> u32 {
        let qualified = self.start_tree(Node::QualifiedPath);
        let inside = self.read_macro_part();
        if self.next_operator() != operator_made_of(b':', b':', 0) {
            return self.path_of_type(inside);
        }
        self.go_to_next_token();
        self.go_to_next_token();
        add_child(qualified, inside);
        let path = self.start_tree(Node::Path);
        self.add_segments(path, style);
        add_child(qualified, self.finish_tree(path));
        return self.finish_tree(qualified);
    }

    unsafe fn starts_path(&self) -> bool {
        return self.is_path_word_at(0)
            || is_part(self.token_ahead(0), K_TY)
            || self.next_operator() == operator_made_of(b':', b':', 0)
            || self.is_qualified();
    }

    unsafe fn is_qualified(&self) -> bool {
        return self.next_is(b'<') && self.next_operator() != operator_made_of(b'<', b'=', 0);
    }

    // Style: how arguments are written after a name
    unsafe fn read_segment(&mut self, style: Style) -> u32 {
        let step = self.start_tree(Node::Segment);
        if !self.is_path_word_at(0) {
            self.fail(b"name expected");
        }
        tree(step).value = self.token_ahead(0).value;
        self.go_to_next_token();
        // In $type << 2, the type ends before <
        let after = token(self.used);
        let ends_part = after.kind == TokenKind::Close && is_hidden(after);
        let mut with_arguments = false;
        let is_type_that_goes_on = style == Style::Type && !ends_part;
        if is_type_that_goes_on {
            with_arguments = self.next_is(b'<')
                && self.next_operator() != operator_made_of(b'<', b'=', 0)
                || self.next_is(b'(')
                || self.next_operator() == operator_made_of(b':', b':', 0)
                    && (self.is_at(2, b'<') || self.is_at(2, b'('));
        } else if style == Style::Value {
            with_arguments = self.next_operator() == operator_made_of(b':', b':', 0)
                && (self.is_at(2, b'<') || self.is_at(2, b'('));
        }
        if !with_arguments {
            self.add_nothing(step);
            return self.finish_tree(step);
        }
        self.accept_operator(operator_made_of(b':', b':', 0));
        let arguments = if self.next_is(b'<') {
            self.read_generic_arguments()
        } else {
            self.read_paren_arguments()
        };
        add_child(step, arguments);
        return self.finish_tree(step);
    }

    unsafe fn add_segments(&mut self, path: u32, style: Style) {
        loop {
            add_child(path, self.read_segment(style));
            // In use a::{b, c} and a::*, the path ends before ::
            let is_last_segment = self.next_operator() != operator_made_of(b':', b':', 0)
                || self.is_at(2, b'{')
                || self.is_at(2, b'*');
            if is_last_segment {
                break;
            }
            self.accept_operator(operator_made_of(b':', b':', 0));
        }
    }

    // Path or QualifiedPath
    unsafe fn read_path(&mut self, style: Style) -> u32 {
        if self.next_is(b'<') {
            return self.read_qualified_path(style);
        }
        if is_part(self.token_ahead(0), K_TY) {
            return self.read_part_path(style);
        }
        let path = self.start_tree(Node::Path);
        if self.accept_operator(operator_made_of(b':', b':', 0)) {
            tree(path).flags = FLAG_GLOBAL;
        }
        self.add_segments(path, style);
        return self.finish_tree(path);
    }

    // <type as trait>::name
    unsafe fn read_qualified_path(&mut self, style: Style) -> u32 {
        let qualified = self.start_tree(Node::QualifiedPath);
        self.expect(b'<');
        add_child(qualified, self.read_type());
        let path = self.start_tree(Node::Path);
        if self.accept_word(K_AS) {
            tree(path).start = self.token_ahead(0).start;
            if self.accept_operator(operator_made_of(b':', b':', 0)) {
                tree(path).flags = FLAG_GLOBAL;
            }
            self.add_segments(path, Style::Type);
            let mut segment = tree(path).first;
            while segment != 0 {
                tree(qualified).value += 1;
                segment = tree(segment).next;
            }
        }
        self.expect(b'>');
        self.expect_operator(operator_made_of(b':', b':', 0));
        self.add_segments(path, style);
        add_child(qualified, self.finish_tree(path));
        return self.finish_tree(qualified);
    }

    unsafe fn read_lifetime(&mut self) -> u32 {
        let lifetime_tree = self.start_tree(Node::Lifetime);
        if self.token_ahead(0).kind != TokenKind::Lifetime {
            self.fail(b"lifetime expected");
        }
        tree(lifetime_tree).value = self.token_ahead(0).value;
        self.go_to_next_token();
        return self.finish_tree(lifetime_tree);
    }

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

    unsafe fn is_literal(&self) -> bool {
        return match self.token_ahead(0).kind {
            TokenKind::Integer
            | TokenKind::Float
            | TokenKind::Character
            | TokenKind::Byte
            | TokenKind::Text
            | TokenKind::ByteText
            | TokenKind::CText => true,
            _ => self.is_word(K_TRUE) || self.is_word(K_FALSE),
        };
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

    // Types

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

    // Bounds and generics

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
