// Copyright (C) 2026 Eugenio BAYE

// Attributes, and the macros that are not made of rules

// Tokens that rust2 writes. Their text is added to file 0

unsafe fn write_source(text: &[u8]) -> u32 {
    let file_info = &mut *FILES;
    let start = file_info.size;
    let mut i: usize = 0;
    while i < text.len() {
        *file_info.text.add(file_info.size) = text[i];
        file_info.size += 1;
        i += 1;
    }
    return start as u32;
}

unsafe fn add_source_token(kind: TokenKind, start: u32, value: u32) {
    add_token(Token {
        kind,
        symbol: 0,
        file: 0,
        context: 0,
        start,
        end: (*FILES).size as u32,
        value,
    });
}

// Tokens of a small text. $crate is core
unsafe fn emit(text: &[u8]) {
    let first = TOKENS_COUNT;
    let start = write_source(text);
    let mut lexer = Lexer {
        file: 0,
        text: file_text(0),
        at: start as usize,
        open: 0,
    };
    lexer.all_open();
    // So that two texts never touch
    write_source(b" ");
    let mut to = first;
    let mut token_id = first;
    while token_id < TOKENS_COUNT {
        *TOKENS.add(to) = copy_token(token_id);
        let is_crate_name = is_symbol(token_id, b'$') && token_id + 1 < TOKENS_COUNT;
        if is_crate_name {
            *TOKENS.add(to) = crate_token(find_crate(K_CORE));
            token_id += 1;
        }
        token_id += 1;
        to += 1;
    }
    TOKENS_COUNT = to;
}

unsafe fn crate_token(owner: u32) -> Token {
    return Token {
        kind: TokenKind::Name,
        symbol: 0,
        file: 0,
        context: 0,
        start: 0,
        end: owner,
        value: K_DOLLAR_CRATE,
    };
}

unsafe fn emit_name(name: u32) {
    let start = write_source(name_text(name));
    let kind = if name > LAST_RESERVED {
        TokenKind::Name
    } else {
        // A field like r#type
        TokenKind::RawName
    };
    add_source_token(kind, start, name);
    write_source(b" ");
}

unsafe fn emit_crate(owner: u32) {
    add_token(crate_token(owner));
}

unsafe fn add_number_token(number: u64, call: u32) {
    let mut digits: [u8; 20] = [0; 20];
    let mut at: usize = 20;
    let mut rest = number;
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest = rest / 10;
        if rest == 0 {
            break;
        }
    }
    let start = write_source(&digits[at..20]);
    add_source_token(TokenKind::Integer, start, 0);
    write_source(b" ");
}

// "text" or b"text"
unsafe fn add_text_token(kind: TokenKind, text: &[u8]) {
    let start = write_source(if kind == TokenKind::Text {
        b"\""
    } else {
        b"b\""
    });
    let digits = b"0123456789ABCDEF";
    let mut i: usize = 0;
    while i < text.len() {
        let character = text[i];
        let needs_backslash = character == b'"' || character == b'\\';
        let is_not_ascii_byte = kind == TokenKind::ByteText && character >= 0x80;
        let needs_code = character == b'\r' || is_not_ascii_byte;
        if needs_backslash {
            write_source(b"\\");
            write_source(&text[i..i + 1]);
        } else if needs_code {
            let code = [
                b'\\',
                b'x',
                digits[(character >> 4) as usize],
                digits[(character & 15) as usize],
            ];
            write_source(&code);
        } else {
            write_source(&text[i..i + 1]);
        }
        i += 1;
    }
    write_source(b"\"");
    add_source_token(kind, start, 0);
    write_source(b" ");
}

unsafe fn copy_tokens(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        add_token_copy(token_id);
        token_id += 1;
    }
}

// Attributes

impl Parser {
    // all(unix, not(feature = "a"))
    unsafe fn read_cfg_condition(&mut self, owner: u32) -> bool {
        let name = self.token_ahead(0).value;
        let kind = self.token_ahead(0).kind;
        let is_not_a_name = kind != TokenKind::Name && kind != TokenKind::RawName;
        if is_not_a_name {
            self.fail(b"wrong cfg");
        }
        self.go_to_next_token();
        if !self.next_is(b'(') {
            let is_written_boolean = name == K_TRUE || name == K_FALSE;
            if is_written_boolean {
                return name == K_TRUE;
            }
            if !self.accept_operator(operator_made_of(b'=', 0, 0)) {
                return has_option(owner, name, 0);
            }
            let start = TEXTS_SIZE;
            let text = text_value(TokenKind::Text, token_text(self.token_ahead(0)));
            let value = name_number(text);
            self.go_to_next_token();
            return has_option(owner, name, value);
        }
        if name == K_VERSION {
            self.skip_group();
            return true;
        }
        self.go_to_next_token();
        let mut all = true;
        let mut any = false;
        while !self.next_is(b')') {
            if self.read_cfg_condition(owner) {
                any = true;
            } else {
                all = false;
            }
            if !self.accept(b',') {
                break;
            }
        }
        self.expect(b')');
        return match name {
            K_ALL => all,
            K_ANY => any,
            K_NOT => !any,
            _ => {
                self.fail(b"unknown cfg");
                false
            }
        };
    }

    // The inside of an attribute: path, path = value or path( )
    unsafe fn read_meta(&mut self) -> u32 {
        let attribute = self.start_tree(Node::Attribute);
        let is_group = self.is_word(K_UNSAFE);
        if is_group {
            self.go_to_next_token();
            self.expect(b'(');
        }
        tree(attribute).other = self.at as u32;
        self.read_path(Style::Plain);
        if self.token_ahead(0).kind == TokenKind::Open {
            self.skip_group();
        } else if self.accept_operator(operator_made_of(b'=', 0, 0)) {
            self.read_value();
        }
        if is_group {
            self.expect(b')');
        }
        return self.finish_tree(attribute);
    }
}

// unsafe(no_mangle) is no_mangle
unsafe fn meta_place(left: u32) -> usize {
    let token_id = tree(left).other as usize;
    let is_unsafe_list = token(token_id).kind == TokenKind::Name
        && token(token_id).value == K_UNSAFE
        && token(token_id + 1).kind == TokenKind::Open;
    return if is_unsafe_list {
        token_id + 2
    } else {
        token_id
    };
}

unsafe fn meta_name(left: u32) -> u32 {
    let token_id = tree(left).other as usize;
    // rustc_diagnostic::x has no meaning here
    let is_long_path = is_symbol(token_id + 1, b':') && is_symbol(token_id + 2, b':');
    if is_long_path {
        return 0;
    }
    return token(meta_place(left)).value;
}

// The token after the name of an attribute, 0 if the tree does not have it
unsafe fn find_attribute(tree_id: u32, name: u32) -> usize {
    let mut attribute = attributes_of(tree_id);
    while attribute != 0 {
        if meta_name(attribute) == name {
            return meta_place(attribute) + 1;
        }
        attribute = tree(attribute).next;
    }
    return 0;
}

// a, b in #[cfg_attr(condition, a, b)], then the attribute after it. Only this last one if
// the condition is false
unsafe fn attributes_of_cfg_attr(open: usize, owner: u32, after: u32) -> u32 {
    let mut parser = new_parser(open + 1, 2021);
    let is_true = parser.read_cfg_condition(owner);
    let mut first: u32 = 0;
    let mut last: u32 = 0;
    while is_true && parser.accept(b',') && !parser.next_is(b')') {
        let meta = parser.read_meta();
        if first == 0 {
            first = meta;
        } else {
            tree(last).next = meta;
        }
        last = meta;
    }
    if first == 0 {
        return after;
    }
    tree(last).next = after;
    return first;
}

// Replace the cfg_attr, and see if all the cfg are true
unsafe fn is_enabled(tree_id: u32, owner: u32) -> bool {
    let mut attribute = attributes_of(tree_id);
    let mut before: u32 = 0;
    while attribute != 0 {
        // The brackets of $( #[$m] )* are not a name
        while is_hidden(token(tree(attribute).other as usize)) {
            tree(attribute).other += 1;
        }
        let open = tree(attribute).other as usize + 1;
        let name = meta_name(attribute);
        let has_condition = name == K_CFG && is_open(open, b'(');
        if has_condition {
            let mut parser = new_parser(open + 1, 2021);
            if !parser.read_cfg_condition(owner) {
                return false;
            }
        }
        let is_for_tests = name == K_TEST || name == K_BENCH || name == K_TEST_CASE;
        if is_for_tests {
            return false;
        }
        let after = tree(attribute).next;
        if name == K_CFG_ATTR {
            let first = attributes_of_cfg_attr(open, owner, after);
            if before == 0 {
                set_attributes(tree_id, first);
            } else {
                tree(before).next = first;
            }
            attribute = first;
            continue;
        }
        before = attribute;
        attribute = after;
    }
    return true;
}

// Macros

// Like rustc: a . b is a.b
fn needs_space(left: &Token, right: &Token) -> bool {
    let is_before_name = left.symbol == b'.' && right.kind != TokenKind::Symbol;
    if is_before_name {
        return false;
    }
    let is_after_sign = (right.symbol == b',' || right.symbol == b';' || right.symbol == b'.')
        && left.kind != TokenKind::Symbol;
    if is_after_sign {
        return false;
    }
    return left.symbol != b'('
        && left.symbol != b'['
        && right.symbol != b')'
        && right.symbol != b']';
}

// Tokens of a part of the source, as a text
unsafe fn tokens_text<'a>(from: usize, to: usize) -> &'a [u8] {
    let start = TEXTS_SIZE;
    let mut before: usize = 0;
    let mut token_id = from;
    while token_id < to {
        let token_info = token(token_id);
        let is_part = token_info.symbol == 0
            && (token_info.kind == TokenKind::Open || token_info.kind == TokenKind::Close);
        if !is_part {
            let was_separated = before != 0
                && (token(before).file != token_info.file || token(before).end != token_info.start)
                && needs_space(token(before), token_info);
            if was_separated {
                add_text(b' ');
            }
            add_all_text(if token_info.kind == TokenKind::Name {
                name_text(token_info.value)
            } else {
                token_text(token_info)
            });
            before = token_id;
        }
        token_id += 1;
    }
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}

// Token of the source where the first of the calls is
unsafe fn first_call<'a>(call: u32) -> &'a Token {
    let mut token_info = token(call as usize);
    while token_info.context != 0 {
        token_info = token(context_with_number(token_info.context).call as usize);
    }
    return token_info;
}

unsafe fn call_fail(call: u32, message: &[u8]) {
    let token_info = first_call(call);
    fail_at(token_info.file, token_info.start as usize, message);
}

// A path in the folder of a file. The result ends with 0
unsafe fn path_near(file: u16, name: &[u8]) -> *mut u8 {
    let path = file_with_number(file).path;
    let mut size = length(path);
    while size > 0 && *path.add(size - 1) != b'/' {
        size -= 1;
    }
    let start = TEXTS_SIZE;
    let is_relative = name.len() == 0 || name[0] != b'/';
    if is_relative {
        add_all_text(bytes(path, size));
    }
    add_all_text(name);
    add_text(0);
    return TEXTS.add(start);
}

// 0x10 as 16
unsafe fn add_integer_text(text: &[u8], call: u32) {
    let number_info = integer_value(text);
    if number_info.high != 0 {
        call_fail(call, b"number too large for concat!()");
    }
    add_number_token(number_info.low, call);
    TOKENS_COUNT -= 1;
    let last_text = token_text(token(TOKENS_COUNT));
    add_all_text(last_text);
}

// Without its type
unsafe fn add_float_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() && text[i] != b'f' {
        if text[i] != b'_' {
            add_text(text[i]);
        }
        i += 1;
    }
}

// The value of a literal, as concat!() writes it
unsafe fn add_literal_text(value_tree: u32, call: u32) {
    let kind = tree(value_tree).kind;
    if kind == Node::Paren {
        add_literal_text(tree(value_tree).first, call);
        return;
    }
    let is_negative = kind == Node::Unary && tree(value_tree).value == b'-' as u32;
    if is_negative {
        add_text(b'-');
        add_literal_text(tree(value_tree).first, call);
        return;
    }
    if kind != Node::Literal {
        call_fail(call, b"concat!() needs literals");
    }
    let token_info = token(tree(value_tree).value as usize);
    let text = token_text(token_info);
    match token_info.kind {
        TokenKind::Text => {
            text_value(TokenKind::Text, text);
        }
        TokenKind::Character => add_character(character_value(text, 1).value),
        TokenKind::Integer => add_integer_text(text, call),
        TokenKind::Name => add_all_text(name_text(token_info.value)),
        TokenKind::Float => add_float_text(text),
        _ => call_fail(call, b"concat!() needs literals"),
    }
}

// The first argument of a macro, that can be another macro like concat!()
unsafe fn text_argument<'a>(open: usize, module: u32, call: u32) -> &'a [u8] {
    let mut parser = new_parser(open + 1, call_edition(call));
    let value_tree = parser.read_value();
    expand_tree(value_tree, module);
    let start = TEXTS_SIZE;
    add_literal_text(value_tree, call);
    return bytes(TEXTS.add(start), TEXTS_SIZE - start);
}

unsafe fn call_edition(call: u32) -> u32 {
    return file_with_number(first_call(call).file).edition;
}

unsafe fn add_module_path(module: u32) {
    let meaning = definition(real_module(module));
    if meaning.parent == 0 {
        let crate_name = crate_(meaning.owner).name;
        add_all_text(name_text(crate_name));
        return;
    }
    add_module_path(meaning.parent);
    add_all_text(b"::");
    add_all_text(name_text(meaning.name));
}

// panic!() depends on the edition of the call
unsafe fn emit_panic(owner: u32, is_panic: bool, call: u32) {
    emit_crate(owner);
    emit(b"::panic::");
    let is_new = call_edition(call) >= 2021;
    emit(if is_panic {
        if is_new {
            b"panic_2021!"
        } else {
            b"panic_2015!"
        }
    } else if is_new {
        b"unreachable_2021!"
    } else {
        b"unreachable_2015!"
    });
}

// assert!(a, "text") becomes if !a { panic!("text") }
unsafe fn emit_assert(owner: u32, open: usize, call: u32) {
    let close = token(open).value as usize;
    let end = part_end(open + 1, K_EXPR, call_edition(call));
    let mut message = end;
    if is_symbol(message, b',') {
        message += 1;
    }
    emit(b"if !");
    add_part_bracket(TokenKind::Open, K_EXPR, true);
    copy_tokens(open + 1, end);
    add_part_bracket(TokenKind::Close, K_EXPR, true);
    emit(b"{");
    if message < close {
        emit_panic(owner, true, call);
        emit(b"(");
        copy_tokens(message, close);
        emit(b")");
    } else {
        emit_crate(owner);
        emit(b"::panicking::panic(");
        let start = TEXTS_SIZE;
        add_all_text(b"assertion failed: ");
        tokens_text(open + 1, end);
        add_text_token(TokenKind::Text, bytes(TEXTS.add(start), TEXTS_SIZE - start));
        emit(b")");
    }
    emit(b"}");
}

// cfg_select! { unix => { } _ => { } }
unsafe fn emit_select(open: usize, owner: u32, call: u32) {
    let mut parser = new_parser(open + 1, call_edition(call));
    while parser.token_ahead(0).kind != TokenKind::Close {
        let is_true = if parser.accept_word(K__) {
            true
        } else {
            parser.read_cfg_condition(owner)
        };
        parser.expect_operator(operator_made_of(b'=', b'>', 0));
        let start = parser.at;
        if parser.next_is(b'{') {
            parser.skip_group();
            if is_true {
                copy_tokens(start + 1, token(start).value as usize);
                return;
            }
        } else {
            let end = part_end(start, K_EXPR, parser.edition);
            if is_true {
                copy_tokens(start, end);
                return;
            }
            parser.go_to_token(end);
        }
        parser.accept(b',');
    }
}

// The new tokens are from first to the end. False if the call has a tree of its own
unsafe fn expand_builtin(code: u32, open: usize, call: u32, module: u32) -> bool {
    let macro_info = macro_with_number(code);
    let close = token(open).value as usize;
    let place = first_call(call);
    match macro_info.builtin {
        K_PANIC | K_CORE_PANIC | K_STD_PANIC | K_UNREACHABLE => {
            emit_panic(macro_info.owner, macro_info.builtin != K_UNREACHABLE, call);
            copy_tokens(open, close + 1);
        }
        K_ASSERT => emit_assert(macro_info.owner, open, call),
        K_CFG => {
            let mut parser = new_parser(open + 1, 2021);
            let is_condition_true = parser.read_cfg_condition(definition(module).owner);
            emit(if is_condition_true { b"true" } else { b"false" });
        }
        K_CFG_SELECT => emit_select(open, definition(module).owner, call),
        K_STRINGIFY => add_text_token(TokenKind::Text, tokens_text(open + 1, close)),
        K_CONCAT => expand_concat(open, call, module),
        K_LINE | K_COLUMN => expand_position(code, call),
        K_FILE => {
            let path = file_with_number(place.file).path;
            add_text_token(TokenKind::Text, text_of_path(path));
        }
        K_MODULE_PATH => {
            let start = TEXTS_SIZE;
            add_module_path(module);
            add_text_token(TokenKind::Text, bytes(TEXTS.add(start), TEXTS_SIZE - start));
        }
        K_INCLUDE_STR | K_INCLUDE_BYTES => expand_included_text(code, open, call, module),
        K_ENV | K_OPTION_ENV => expand_env(code, open, call, module),
        K_COMPILE_ERROR => call_fail(call, text_argument(open, module, call)),
        K_LOG_SYNTAX | K_TRACE_MACROS => {}
        K_FORMAT_ARGS | K_FORMAT_ARGS_NL | K_CONST_FORMAT_ARGS | K_ASM | K_GLOBAL_ASM
        | K_NAKED_ASM | K_PATTERN_TYPE => return false,
        _ => {
            write(2, name_text(macro_info.builtin));
            call_fail(call, b"this macro is not possible for now");
        }
    }
    return true;
}

unsafe fn expand_concat(open: usize, call: u32, module: u32) {
    let mut parser = new_parser(open + 1, call_edition(call));
    let start = TEXTS_SIZE;
    while parser.token_ahead(0).kind != TokenKind::Close {
        let value_tree = parser.read_value();
        // The macros inside also use TEXTS
        let before = TEXTS_SIZE;
        expand_tree(value_tree, module);
        if TEXTS_SIZE != before {
            let text = TEXTS_SIZE;
            add_all_text(bytes(TEXTS.add(start), before - start));
            add_literal_text(value_tree, call);
            let size = TEXTS_SIZE - text;
            copy_memory(TEXTS.add(start), TEXTS.add(text), size);
            TEXTS_SIZE = start + size;
        } else {
            add_literal_text(value_tree, call);
        }
        if !parser.accept(b',') {
            break;
        }
    }
    add_text_token(TokenKind::Text, bytes(TEXTS.add(start), TEXTS_SIZE - start));
}

// The last place of a file where the lines were counted. The next one is often after it
struct Counted {
    at: usize,
    // From 0
    line: u64,
    column: u64,
}

// By file
static mut COUNTED: *mut Counted = 0 as *mut Counted;

unsafe fn count_lines<'a>(file: u16, place: usize) -> &'a Counted {
    let counted = &mut *COUNTED.add(file as usize);
    if counted.at > place {
        *counted = Counted {
            at: 0,
            line: 0,
            column: 0,
        };
    }
    let text = file_text(file);
    while counted.at < place {
        counted.column += 1;
        if text[counted.at] == b'\n' {
            counted.line += 1;
            counted.column = 0;
        }
        counted.at += 1;
    }
    return counted;
}

unsafe fn expand_position(code: u32, call: u32) {
    let macro_info = macro_with_number(code);
    let place = first_call(call);
    let counted = count_lines(place.file, place.start as usize);
    let is_line = macro_info.builtin == K_LINE;
    let number = if is_line {
        counted.line
    } else {
        counted.column
    };
    add_number_token(number + 1, call);
}

unsafe fn expand_included_text(code: u32, open: usize, call: u32, module: u32) {
    let macro_info = macro_with_number(code);
    let place = first_call(call);
    let given = text_argument(open, module, call);
    let text = read_file(path_near(place.file, given));
    let kind = if macro_info.builtin == K_INCLUDE_STR {
        TokenKind::Text
    } else {
        TokenKind::ByteText
    };
    add_text_token(kind, text);
}

// env!("NAME") and option_env!("NAME"). The values come from the description of the
// program
unsafe fn expand_env(code: u32, open: usize, call: u32, module: u32) {
    let macro_info = macro_with_number(code);
    let given = text_argument(open, module, call);
    let step = find_setting(Subject::Env, definition(module).owner, name_number(given));
    let is_option = macro_info.builtin == K_OPTION_ENV;
    if is_option {
        emit_crate(macro_info.owner);
        emit(if step == 0 {
            b"::option::Option::None::<&'static str>"
        } else {
            b"::option::Option::Some"
        });
    }
    let is_missing = step == 0 && !is_option;
    if is_missing {
        call_fail(call, b"unknown name in env!()");
    }
    if step != 0 {
        if is_option {
            emit(b"(");
        }
        let setting = setting_with_number(step - 1);
        let setting_value = name_text(setting.value);
        add_text_token(TokenKind::Text, setting_value);
        if is_option {
            emit(b")");
        }
    }
}

unsafe fn copy_memory(to: *mut u8, from: *mut u8, size: usize) {
    let mut i: usize = 0;
    while i < size {
        *to.add(i) = *from.add(i);
        i += 1;
    }
}
