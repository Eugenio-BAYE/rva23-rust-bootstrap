// Copyright (C) 2026 Eugenio BAYE

// The macros inside the functions and the types: in values, in patterns, in types and in blocks

// Module of the block that is read, 0 if it has no items yet
static mut BLOCK_MODULE: u32 = 0;

unsafe fn replace_tree(tree_id: u32, other: u32) {
    let next = tree(tree_id).next;
    *TREES.add(tree_id as usize) = copy_tree(other);
    set_attributes(tree_id, attributes_of(other));
    tree(tree_id).next = next;
}

unsafe fn copy_tree(tree_id: u32) -> Tree {
    let node = tree(tree_id);
    return Tree {
        kind: node.kind,
        token: node.token,
        token_end: node.token_end,
        start: node.start,
        value: node.value,
        other: node.other,
        flags: node.flags,
        first: node.first,
        last: node.last,
        next: node.next,
        rest: node.rest,
    };
}

unsafe fn macro_or_fail(path: u32, module: u32) -> u32 {
    let meaning = find_macro(path, module);
    if meaning == 0 {
        let token_info = token(tree(path).token as usize);
        let last_segment = tree(path).last;
        write(2, tree_name(last_segment));
        write(2, b"! ");
        call_fail(tree(path).token, b"unknown macro");
    }
    return meaning;
}

// Replace a macro in a value, a type or a pattern by what it gives. The tree keeps its
// number, so the trees around do not change
unsafe fn expand_value(tree_id: u32, module: u32) {
    let path = tree(tree_id).first;
    let call = tree(path).token;
    let meaning = macro_or_fail(path, module);
    let open = tree(tree_id).other as usize;
    let first = expand_call(meaning, open, call, module);
    if first == 0 {
        let builtin = macro_with_number(definition(meaning).code).builtin;
        let is_format = builtin == K_FORMAT_ARGS
            || builtin == K_FORMAT_ARGS_NL
            || builtin == K_CONST_FORMAT_ARGS;
        if is_format {
            read_format(tree_id, open, module, call);
        } else {
            read_assembly(tree_id, open, module);
        }
        return;
    }
    let mut parser = macro_parser(meaning, first, call);
    let kind = tree(tree_id).kind;
    let mut other: u32 = 0;
    if kind == Node::TypeMacro {
        other = parser.read_type();
    } else if kind == Node::PatternMacro {
        other = parser.read_pattern();
    } else {
        other = parser.read_value();
        parser.accept(b';');
    }
    check_end(&parser);
    // In a value, what a macro gives is like between ( )
    if kind == Node::MacroValue {
        let next = tree(tree_id).next;
        *TREES.add(tree_id as usize) = empty_tree(Node::Paren, tree(other).start);
        set_attributes(tree_id, 0);
        tree(tree_id).token = tree(other).token;
        tree(tree_id).next = next;
        add_child(tree_id, other);
    } else {
        replace_tree(tree_id, other);
    }
    expand_tree(tree_id, module);
}

unsafe fn expand_type_macro(tree_id: u32, module: u32) {
    let meaning = macro_or_fail(tree(tree_id).first, module);
    let is_other_macro = macro_with_number(definition(meaning).code).builtin != K_PATTERN_TYPE;
    if is_other_macro {
        expand_value(tree_id, module);
        return;
    }
    // u32 is 1..=5
    let open = tree(tree_id).other as usize;
    let edition = file_edition(token(open).file);
    let mut parser = new_parser(open + 1, edition);
    tree(tree_id).kind = Node::TypePattern;
    tree(tree_id).first = 0;
    add_child(tree_id, parser.read_type());
    parser.go_to_next_token();
    add_child(tree_id, parser.read_pattern());
    expand_children(tree_id, module);
}

unsafe fn expand_children(tree_id: u32, module: u32) {
    let mut current = tree(tree_id).first;
    let mut last: u32 = 0;
    let owner = definition(module).owner;
    while current != 0 {
        let next = tree(current).next;
        let is_disabled = attributes_of(current) != 0 && !is_enabled(current, owner);
        if is_disabled {
            if last == 0 {
                tree(tree_id).first = next;
            } else {
                tree(last).next = next;
            }
        } else {
            expand_tree(current, module);
            last = current;
        }
        current = next;
    }
    tree(tree_id).last = last;
}

unsafe fn expand_tree(tree_id: u32, module: u32) {
    match tree(tree_id).kind {
        Node::MacroValue | Node::PatternMacro => expand_value(tree_id, module),
        Node::TypeMacro => expand_type_macro(tree_id, module),
        Node::Block => expand_block(tree_id, module),
        _ => expand_children(tree_id, module),
    }
}

unsafe fn expand_block(block: u32, outside: u32) {
    let scope = SCOPE;
    let around = BLOCK_MODULE;
    BLOCK_MODULE = 0;
    let first = tree(block).first;
    tree(block).first = 0;
    tree(block).last = 0;
    // The items are visible before their place in the block
    let imports = IMPORTS_COUNT;
    add_statements(block, first, outside);
    tree(block).other = BLOCK_MODULE;
    BLOCK_MODULE = around;
    SCOPE = scope;
    if IMPORTS_COUNT != imports {
        resolve_imports();
    }
}

unsafe fn add_statements(block: u32, first: u32, outside: u32) {
    let mut step = first;
    while step != 0 {
        let next = tree(step).next;
        tree(step).next = 0;
        add_statement(block, step, outside);
        step = next;
    }
}

// The attributes of a statement can be on its value
unsafe fn is_statement_enabled(statement: u32, owner: u32) -> bool {
    let is_disabled = attributes_of(statement) != 0 && !is_enabled(statement, owner);
    if is_disabled {
        return false;
    }
    let inside = tree(statement).first;
    return inside == 0 || attributes_of(inside) == 0 || is_enabled(inside, owner);
}

// Add a statement to a block after its macros. The first item in a block makes a module
// for the names of this block
unsafe fn add_statement(block: u32, statement: u32, outside: u32) {
    let kind = tree(statement).kind;
    let module = if BLOCK_MODULE != 0 {
        BLOCK_MODULE
    } else {
        outside
    };
    let owner = definition(outside).owner;
    let inside = tree(statement).first;
    if !is_statement_enabled(statement, owner) {
        return;
    }
    if kind == Node::StatementMacro {
        expand_statement(block, statement, outside, module);
        return;
    }
    if kind == Node::StatementItem {
        if BLOCK_MODULE == 0 {
            BLOCK_MODULE = define(Def::Block, 0, outside, block);
        }
        add_child(block, statement);
        let imports = IMPORTS_COUNT;
        collect_item(inside, BLOCK_MODULE);
        if IMPORTS_COUNT != imports {
            resolve_imports();
        }
        return;
    }
    add_child(block, statement);
    expand_children(statement, module);
}

// A macro can give several statements: they go in the block around, in place of the macro
unsafe fn expand_statement(block: u32, statement: u32, outside: u32, module: u32) {
    let path = tree(statement).first;
    let meaning = macro_or_fail(path, module);
    let open = tree(statement).other as usize;
    let is_finished = tree(statement).flags & FLAG_SEMICOLON != 0;
    let first = expand_call(meaning, open, tree(path).token, module);
    if first == 0 {
        tree(statement).kind = if is_finished {
            Node::StatementSemicolon
        } else {
            Node::StatementValue
        };
        let value_tree = tree_from(Node::MacroValue, path);
        tree(path).next = 0;
        add_child(value_tree, path);
        tree(value_tree).other = open as u32;
        tree(statement).first = value_tree;
        tree(statement).last = value_tree;
        add_child(block, statement);
        expand_tree(value_tree, module);
        return;
    }
    let mut parser = macro_parser(meaning, first, tree(path).token);
    let list = parser.start_tree(Node::Block);
    while parser.token_ahead(0).kind != TokenKind::End {
        add_child(list, parser.read_statement());
    }
    // The last one that has no false cfg
    let mut last: u32 = 0;
    let mut one = tree(list).first;
    while one != 0 {
        let is_enabled_here = is_statement_enabled(one, definition(outside).owner);
        if is_enabled_here {
            last = one;
        }
        one = tree(one).next;
    }
    let is_last_a_value = is_finished && last != 0;
    if is_last_a_value {
        if tree(last).kind == Node::StatementValue {
            tree(last).kind = Node::StatementSemicolon;
        }
        if tree(last).kind == Node::StatementMacro {
            tree(last).flags |= FLAG_SEMICOLON;
        }
    }
    add_statements(block, tree(list).first, outside);
}
