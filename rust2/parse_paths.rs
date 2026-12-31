// Copyright (C) 2026 Eugenio BAYE

// Read the paths, like a::b, Vec::<u8>::new or <T as Trait>::name

impl Parser {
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
        if self.next_operator() != TWO_COLONS {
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
            || self.next_operator() == TWO_COLONS
            || self.is_angle_bracket();
    }

    // < that opens a list of types
    unsafe fn is_angle_bracket(&self) -> bool {
        return self.next_is(b'<') && self.next_operator() != LESS_OR_EQUAL;
    }

    // Are there arguments after this name? In a type they are a<b> or Fn(a), in a value a::<b>
    unsafe fn starts_arguments(&self, style: Style) -> bool {
        if style == Style::Plain {
            return false;
        }
        let is_after_colons =
            self.next_operator() == TWO_COLONS && (self.is_at(2, b'<') || self.is_at(2, b'('));
        if style == Style::Value {
            return is_after_colons;
        }
        // In $type << 2, the type ends before <
        let after = token(self.used);
        let ends_part = after.kind == TokenKind::Close && is_hidden(after);
        if ends_part {
            return false;
        }
        return self.is_angle_bracket() || self.next_is(b'(') || is_after_colons;
    }

    // One name of a path, with its arguments
    unsafe fn read_segment(&mut self, style: Style) -> u32 {
        let step = self.start_tree(Node::Segment);
        if !self.is_path_word_at(0) {
            self.fail(b"name expected");
        }
        tree(step).value = self.token_ahead(0).value;
        self.go_to_next_token();
        if !self.starts_arguments(style) {
            self.add_nothing(step);
            return self.finish_tree(step);
        }
        self.accept_operator(TWO_COLONS);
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
            let is_last_segment =
                self.next_operator() != TWO_COLONS || self.is_at(2, b'{') || self.is_at(2, b'*');
            if is_last_segment {
                break;
            }
            self.accept_operator(TWO_COLONS);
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
        if self.accept_operator(TWO_COLONS) {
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
            if self.accept_operator(TWO_COLONS) {
                tree(path).flags = FLAG_GLOBAL;
            }
            self.add_segments(path, Style::Type);
            // How many names are from the trait
            tree(qualified).value = children_count(path);
        }
        self.expect(b'>');
        self.expect_operator(TWO_COLONS);
        self.add_segments(path, style);
        add_child(qualified, self.finish_tree(path));
        return self.finish_tree(qualified);
    }

    unsafe fn read_lifetime(&mut self) -> u32 {
        let lifetime_tree = self.start_tree(Node::Lifetime);
        if !self.is_lifetime() {
            self.fail(b"lifetime expected");
        }
        tree(lifetime_tree).value = self.read_lifetime_name();
        return self.finish_tree(lifetime_tree);
    }
}
