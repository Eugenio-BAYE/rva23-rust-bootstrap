// Copyright (C) 2026 Eugenio BAYE

// The arguments of format_args!() and of asm!(), which stay in the tree for the next steps

// The values of format_args!("text {}", a, b = c)
unsafe fn read_format(tree_id: u32, open: usize, module: u32, call: u32) {
    let path = tree(tree_id).first;
    tree(tree_id).kind = Node::FormatArguments;
    // With a new line at the end
    let macro_number = definition(find_macro(path, module)).code;
    let has_new_line = macro_with_number(macro_number).builtin == K_FORMAT_ARGS_NL;
    if has_new_line {
        tree(tree_id).flags = FLAG_STAR;
    }
    tree(tree_id).first = 0;
    tree(tree_id).last = 0;
    let edition = file_edition(token(open).file);
    let mut parser = new_parser(open + 1, edition);
    while parser.token_ahead(0).kind != TokenKind::Close {
        let has_name = parser.operator_at(1) == operator_made_of(b'=', 0, 0)
            && (parser.token_ahead(0).kind == TokenKind::Name
                || parser.token_ahead(0).kind == TokenKind::RawName);
        if has_name {
            let field = parser.start_tree(Node::StructField);
            tree(field).value = parser.token_ahead(0).value;
            parser.go_to_next_token();
            parser.go_to_next_token();
            add_child(field, parser.read_value());
            add_child(tree_id, parser.finish_tree(field));
        } else {
            add_child(tree_id, parser.read_value());
        }
        if !parser.accept(b',') {
            break;
        }
    }
    expand_children(tree_id, module);
}

// asm!("text {}", in(reg) a, x = out("t0") b, inout(reg) c => d, options(nostack))
unsafe fn read_assembly(tree_id: u32, open: usize, module: u32) {
    tree(tree_id).kind = Node::Assembly;
    tree(tree_id).first = 0;
    tree(tree_id).last = 0;
    let edition = file_edition(token(open).file);
    let mut parser = new_parser(open + 1, edition);
    while parser.token_ahead(0).kind != TokenKind::Close {
        // cfg can be on an operand
        let attributes = parser.read_attributes(false);
        let operand = parser.read_assembly_operand();
        set_attributes(operand, attributes);
        add_child(tree_id, operand);
        if !parser.accept(b',') {
            break;
        }
    }
    if parser.token_ahead(0).kind != TokenKind::Close {
        parser.fail(b", expected");
    }
    expand_children(tree_id, module);
}

impl Parser {
    // in(reg) a, const N, options(...) or a text, in asm!()
    unsafe fn read_assembly_operand(&mut self) -> u32 {
        let operator = self.start_tree(Node::AssemblyOperand);
        let has_name = self.operator_at(1) == operator_made_of(b'=', 0, 0)
            && self.token_ahead(0).kind != TokenKind::Text;
        if has_name {
            tree(operator).rest = self.token_ahead(0).value;
            self.go_to_next_token();
            self.go_to_next_token();
        }
        let word = if self.token_ahead(0).kind == TokenKind::Name {
            self.token_ahead(0).value
        } else {
            0
        };
        match word {
            K_IN | K_OUT | K_LATEOUT | K_INOUT | K_INLATEOUT => {
                tree(operator).value = word;
                self.go_to_next_token();
                tree(operator).other = self.skip_group();
                add_child(operator, self.read_value());
                if self.accept_operator(operator_made_of(b'=', b'>', 0)) {
                    add_child(operator, self.read_value());
                }
            }
            K_CONST | K_SYM | K_LABEL => {
                tree(operator).value = word;
                self.go_to_next_token();
                add_child(operator, self.read_value());
            }
            K_OPTIONS | K_CLOBBER_ABI => {
                tree(operator).value = word;
                self.go_to_next_token();
                tree(operator).other = self.skip_group();
            }
            // Text
            _ => add_child(operator, self.read_value()),
        }
        return self.finish_tree(operator);
    }
}
