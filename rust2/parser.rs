// Copyright (C) 2026 Eugenio BAYE

// From tokens to a tree. Each function reads one part of the grammar, and starts
// at its first token

// What is not possible in a value: a struct after if, match, while and for
const NO_STRUCT: u32 = 1;
// At the start of a statement, a value like if { } is complete after its }
const STATEMENT: u32 = 2;

// The parts of a macro that the parser sees
unsafe fn is_part(token_info: &Token, part: u32) -> bool {
    return token_info.kind == TokenKind::Open
        && token_info.symbol == 0
        && token_info.end == 1
        && token_info.start == part;
}

/// Reads tokens and makes trees. Each function `read_...` starts at the first token of its part,
/// goes to the token after it, and returns the tree.
///
/// `accept` goes to the next token only if it is the given one. `expect` stops with an error if it
/// is another one.
struct Parser {
    // Next token
    at: usize,
    // The one after the last token that was read, also if it is hidden
    used: usize,
    // End of the last token
    last: u32,
    // NO_STRUCT and STATEMENT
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

fn is_hidden(token_info: &Token) -> bool {
    let is_bracket = token_info.kind == TokenKind::Open || token_info.kind == TokenKind::Close;
    return token_info.symbol == 0 && is_bracket && token_info.end == 0
        || token_info.kind == TokenKind::Doc;
}

// (a) has one child without a comma after it, and is not a tuple
unsafe fn has_one_child(tree_id: u32) -> bool {
    let first = tree(tree_id).first;
    return first != 0 && first == tree(tree_id).last;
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

    // The next token is at place 0
    unsafe fn token_ahead<'a>(&self, place: usize) -> &'a mut Token {
        let mut token_id = self.at;
        let mut i: usize = 0;
        while i < place && token(token_id).kind != TokenKind::End {
            token_id = self.visible(token_id + 1);
            i += 1;
        }
        return token(token_id);
    }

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

    // One character that is not the start of a longer operator: = but not ==
    unsafe fn is_only_at(&self, place: usize, character: u8) -> bool {
        return self.operator_at(place) == operator_made_of(character, 0, 0);
    }

    unsafe fn next_is_only(&self, character: u8) -> bool {
        return self.is_only_at(0, character);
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
        if operator == TWO_COLONS {
            self.fail(b"\"::\" expected");
        }
        if operator == THICK_ARROW {
            self.fail(b"\"=>\" expected");
        }
        self.fail(b"operator expected");
    }

    // Number of the name at a place, or 0 if it is not a name
    unsafe fn word_at(&self, place: usize) -> u32 {
        let token_info = self.token_ahead(place);
        if token_info.kind == TokenKind::Name {
            return token_info.value;
        }
        return 0;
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

    unsafe fn is_lifetime(&self) -> bool {
        return self.token_ahead(0).kind == TokenKind::Lifetime;
    }

    // 'a, or the 'a of a loop
    unsafe fn read_lifetime_name(&mut self) -> u32 {
        let name = self.token_ahead(0).value;
        self.go_to_next_token();
        return name;
    }

    // ! and a bracket, after the path of a macro
    unsafe fn starts_macro_call(&self) -> bool {
        return self.next_is(b'!') && self.token_ahead(1).kind == TokenKind::Open;
    }

    // A keyword, which cannot be a name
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

    unsafe fn tree_or_nothing(&self, tree_id: u32) -> u32 {
        if tree_id == 0 {
            return self.nothing_tree();
        }
        return tree_id;
    }

    // Parts that are not always there. The parent gets Nothing in their place, to have the other
    // parts always at the same number

    unsafe fn add_type_after(&mut self, sign: u8, parent: u32) {
        let mut part: u32 = 0;
        if self.accept(sign) {
            part = self.read_type();
        }
        add_child(parent, self.tree_or_nothing(part));
    }

    unsafe fn add_value_after(&mut self, sign: u8, parent: u32) {
        let mut part: u32 = 0;
        if self.accept(sign) {
            part = self.read_value();
        }
        add_child(parent, self.tree_or_nothing(part));
    }

    unsafe fn add_bounds_after(&mut self, sign: u8, parent: u32) {
        let mut part: u32 = 0;
        if self.accept(sign) {
            part = self.read_bounds();
        }
        add_child(parent, self.tree_or_nothing(part));
    }

    unsafe fn add_lifetime(&mut self, parent: u32) {
        let mut part: u32 = 0;
        if self.is_lifetime() {
            part = self.read_lifetime();
        }
        add_child(parent, self.tree_or_nothing(part));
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
}
