// Copyright (C) 2026 Eugenio BAYE

// Find the variables in the text of format_args!, like x in "{x}"

unsafe fn is_format_align(character: u8) -> bool {
    return character == b'<' || character == b'^' || character == b'>';
}

// Size in bytes of the character that starts with c
fn character_size(character: u8) -> usize {
    return if character >= 0xF0 {
        4
    } else if character >= 0xE0 {
        3
    } else if character >= 0xC0 {
        2
    } else {
        1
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
    return if is_zero_fill { i + 1 } else { i };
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
            i += 1;
            if text[i] == b'{' {
                i += 1;
                continue;
            }
            // {name:width$.precision$}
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
                if text[i] == b':' {
                    i = skip_format_flags(text, i + 1);
                } else if text[i] != b'}' && i == start {
                    i += 1;
                } else if text[i] == b'$' {
                    i += 1;
                }
            }
            i += 1;
        }
    }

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
