// Copyright (C) 2026 Eugenio BAYE

// Find the variables in the text of format_args!, like x in "{x}"

unsafe fn is_format_align(character: u8) -> bool {
    return character == b'<' || character == b'^' || character == b'>';
}

// Size in bytes of the character that starts with this byte, in UTF-8
fn character_size(first_byte: u8) -> usize {
    return match first_byte {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xFF => 4,
        _ => 1,
    };
}

// In {name:*<+#0width$}, the place after *<+#0
unsafe fn skip_format_flags(text: &[u8], from: usize) -> usize {
    let mut i = from;
    // The character before < ^ > fills the empty places
    let align = i + character_size(text[i]);
    let has_fill = align < text.len() && is_format_align(text[align]);
    if has_fill {
        i = align;
    }
    while is_format_align(text[i]) || text[i] == b'+' || text[i] == b'-' || text[i] == b'#' {
        i += 1;
    }
    // 0width$ is 0 and the variable width
    let is_zero_fill = text[i] == b'0' && text[i + 1] != b'$';
    if is_zero_fill {
        return i + 1;
    }
    return i;
}

impl Resolver {
    // format_args!("{x}") uses the variable x
    unsafe fn resolve_format(&mut self, tree_id: u32) {
        self.resolve_children(tree_id);
        let mut literal = tree(tree_id).first;
        while tree(literal).kind == Node::Paren {
            literal = tree(literal).first;
        }
        if tree(literal).kind != Node::Literal {
            tree_fail(literal, b"text expected");
        }
        let place = tree(literal).value;
        let text = text_in_token(place as usize);
        let mut i: usize = 0;
        while i < text.len() {
            if text[i] != b'{' {
                i += 1;
                continue;
            }
            let is_written_bracket = text[i + 1] == b'{';
            if is_written_bracket {
                // {{ writes {
                i += 2;
                continue;
            }
            i = self.resolve_format_part(tree_id, text, i + 1, place);
        }
    }

    // {name:width$.precision$}, from the place after {. The result is the place after }
    unsafe fn resolve_format_part(
        &mut self,
        tree_id: u32,
        text: &'static [u8],
        from: usize,
        place: u32,
    ) -> usize {
        let mut i = from;
        let mut is_first = true;
        while text[i] != b'}' {
            let start = i;
            while is_in_name(text[i]) {
                i += 1;
            }
            let is_name = i > start && !is_digit(text[start]) && (is_first || text[i] == b'$');
            if is_name {
                self.resolve_capture(tree_id, name_number(&text[start..i]), place);
            }
            is_first = false;
            let is_other_sign = text[i] != b'}' && i == start;
            if text[i] == b':' {
                i = skip_format_flags(text, i + 1);
            } else if is_other_sign || text[i] == b'$' {
                i += 1;
            }
        }
        return i + 1;
    }

    // Add name = name to the arguments, if it is not there
    unsafe fn resolve_capture(&mut self, tree_id: u32, name: u32, place: u32) {
        let mut argument = tree(tree_id).first;
        while argument != 0 {
            let is_captured =
                tree(argument).kind == Node::StructField && tree(argument).value == name;
            if is_captured {
                return;
            }
            argument = tree(argument).next;
        }
        let field = tree_from(Node::StructField, tree_id);
        tree(field).value = name;
        tree(field).flags = FLAG_SHORT;
        let value_tree = tree_from(Node::ValuePath, tree_id);
        let path = tree_from(Node::Path, tree_id);
        let segment = tree_from(Node::Segment, tree_id);
        tree(segment).token = place;
        tree(segment).value = name;
        add_child(path, segment);
        add_child(value_tree, path);
        add_child(field, value_tree);
        add_child(tree_id, field);
        self.resolve_path(path, VALUES);
    }
}
