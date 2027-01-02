// Copyright (C) 2026 Eugenio BAYE

// The macros inside the functions and the types: in values, in patterns, in types and in blocks

// Module of the block that is read, 0 if it has no items yet
static mut BLOCK_MODULE: u32 = 0;

// tree_id becomes a copy of other, at the same place in the list around
unsafe fn replace_tree(tree_id: u32, other: u32) {
    let next = tree(tree_id).next;
    *tree(tree_id) = *tree(other);
    set_attributes(tree_id, attributes_of(other));
    tree(tree_id).next = next;
}

unsafe fn macro_or_fail(path: u32, module: u32) -> u32 {
    let meaning = find_macro(path, module);
    if meaning == 0 {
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
        let builtin = macro_with_number(definition(meaning).macro_number).builtin;
        let is_format = builtin == K_FORMAT_ARGS
            || builtin == K_FORMAT_ARGS_NL
            || builtin == K_CONST_FORMAT_ARGS;
        if is_format {
            read_format(tree_id, open, module);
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
    if kind == Node::MacroValue {
        put_in_parentheses(tree_id, other);
    } else {
        replace_tree(tree_id, other);
    }
    expand_tree(tree_id, module);
}

// The value that a macro gives is like (value). tree_id is the tree of the macro
unsafe fn put_in_parentheses(tree_id: u32, value_tree: u32) {
    let next = tree(tree_id).next;
    *tree(tree_id) = empty_tree(Node::Paren, tree(value_tree).start);
    set_attributes(tree_id, 0);
    tree(tree_id).token = tree(value_tree).token;
    tree(tree_id).next = next;
    add_child(tree_id, value_tree);
}

unsafe fn expand_type_macro(tree_id: u32, module: u32) {
    let meaning = macro_or_fail(tree(tree_id).first, module);
    let is_other_macro =
        macro_with_number(definition(meaning).macro_number).builtin != K_PATTERN_TYPE;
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
            link_after(tree_id, last, next);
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
    let scope_before = SCOPE;
    let module_around = BLOCK_MODULE;
    BLOCK_MODULE = 0;
    let first = tree(block).first;
    tree(block).first = 0;
    tree(block).last = 0;
    // The items are visible before their place in the block
    let imports_before = IMPORTS_COUNT;
    add_statements(block, first, outside);
    tree(block).other = BLOCK_MODULE;
    BLOCK_MODULE = module_around;
    SCOPE = scope_before;
    if IMPORTS_COUNT != imports_before {
        resolve_imports();
    }
}

unsafe fn add_statements(block: u32, first: u32, outside: u32) {
    let mut statement = first;
    while statement != 0 {
        let next = tree(statement).next;
        tree(statement).next = 0;
        add_statement(block, statement, outside);
        statement = next;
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
    if !is_statement_enabled(statement, definition(outside).owner) {
        return;
    }
    let mut module = BLOCK_MODULE;
    if module == 0 {
        module = outside;
    }
    match tree(statement).kind {
        Node::StatementMacro => expand_statement(block, statement, outside, module),
        Node::StatementItem => add_item_to_block(block, statement, outside),
        _ => {
            add_child(block, statement);
            expand_children(statement, module);
        }
    }
}

unsafe fn add_item_to_block(block: u32, statement: u32, outside: u32) {
    if BLOCK_MODULE == 0 {
        BLOCK_MODULE = define(Def::Block, 0, outside, block);
    }
    add_child(block, statement);
    let imports_before = IMPORTS_COUNT;
    collect_item(tree(statement).first, BLOCK_MODULE);
    if IMPORTS_COUNT != imports_before {
        resolve_imports();
    }
}

// A macro can give several statements: they go in the block around, in place of the macro
unsafe fn expand_statement(block: u32, statement: u32, outside: u32, module: u32) {
    let path = tree(statement).first;
    let call = tree(path).token;
    let meaning = macro_or_fail(path, module);
    let open = tree(statement).other;
    let first_token = expand_call(meaning, open as usize, call, module);
    if first_token == 0 {
        make_macro_value(statement, path, open);
        add_child(block, statement);
        expand_tree(tree(statement).first, module);
        return;
    }
    let mut parser = macro_parser(meaning, first_token, call);
    let list = parser.start_tree(Node::Block);
    while parser.token_ahead(0).kind != TokenKind::End {
        add_child(list, parser.read_statement());
    }
    let has_semicolon = tree(statement).flags & FLAG_SEMICOLON != 0;
    if has_semicolon {
        add_semicolon(last_enabled_statement(list, definition(outside).owner));
    }
    add_statements(block, tree(list).first, outside);
}

// format_args!() or asm!() as a statement: a value, with or without ;
unsafe fn make_macro_value(statement: u32, path: u32, open: u32) {
    let has_semicolon = tree(statement).flags & FLAG_SEMICOLON != 0;
    tree(statement).kind = if has_semicolon {
        Node::StatementSemicolon
    } else {
        Node::StatementValue
    };
    let value_tree = tree_from(Node::MacroValue, path);
    tree(path).next = 0;
    add_child(value_tree, path);
    tree(value_tree).other = open;
    tree(statement).first = value_tree;
    tree(statement).last = value_tree;
}

unsafe fn last_enabled_statement(list: u32, owner: u32) -> u32 {
    let mut last: u32 = 0;
    let mut statement = tree(list).first;
    while statement != 0 {
        if is_statement_enabled(statement, owner) {
            last = statement;
        }
        statement = tree(statement).next;
    }
    return last;
}

// The ; after the call of a macro is for its last statement. statement can be 0
unsafe fn add_semicolon(statement: u32) {
    let kind = tree(statement).kind;
    if kind == Node::StatementValue {
        tree(statement).kind = Node::StatementSemicolon;
    }
    if kind == Node::StatementMacro {
        tree(statement).flags |= FLAG_SEMICOLON;
    }
}
