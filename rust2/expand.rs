// Copyright (C) 2026 Eugenio BAYE

// Read all the files of a crate, replace the macros, and find what each module has

// Macros that are visible at this place in the source
static mut SCOPE: u32 = 0;

// Macros that need an import that is not known yet
struct Later {
    item: u32,
    module: u32,
    scope: u32,
}

static mut LATER: *mut Later = 0 as *mut Later;
static mut LATER_COUNT: usize = 0;
// Items whose inside is not expanded yet
static mut BODIES: *mut Later = 0 as *mut Later;
static mut BODIES_COUNT: usize = 0;

const CONTEXTS_MAX: u32 = 0x10000000;
// Added to the number of the import of the prelude, until it is found
const PRELUDE_IMPORT: u32 = 0x80000000;

// The crate where a macro with #[macro_export(local_inner_macros)] finds the macros that it
// calls. 0 if the token is not from such a macro
unsafe fn inner_macros_crate(token_id: u32) -> u32 {
    let context = token(token_id as usize).context;
    if context == 0 {
        return 0;
    }
    let code = context_with_number(context).code;
    let macro_info = macro_with_number(code);
    let after_name = find_attribute(macro_info.tree, K_MACRO_EXPORT);
    let has_option = after_name != 0
        && is_open(after_name, b'(')
        && token(after_name + 1).value == K_LOCAL_INNER_MACROS;
    return if has_option { macro_info.owner } else { 0 };
}

// The definition of a macro from its path, 0 if it is not found
unsafe fn find_macro(path: u32, module: u32) -> u32 {
    let segment = tree(path).first;
    let is_one_name = segment == tree(path).last;
    let inner_crate = if is_one_name {
        inner_macros_crate(tree(segment).token)
    } else {
        0
    };
    if inner_crate != 0 {
        let binding = find_binding(crate_(inner_crate).root, MACROS, tree(segment).value);
        if binding != 0 {
            return bound_definition(binding);
        }
    }
    let first = path_steps(path);
    let meaning = find_path(first, STEPS_COUNT, module, MACROS, SCOPE, false);
    STEPS_COUNT = first;
    return meaning;
}

// Expand a call. The result is the first new token, 0 if the tree must stay
unsafe fn expand_call(meaning: u32, open: usize, call: u32, module: u32) -> usize {
    let code = definition(meaning).code;
    if CONTEXTS_COUNT > CONTEXTS_MAX {
        call_fail(call, b"too many macros");
    }
    let macro_info = macro_with_number(code);
    if macro_info.builtin == 0 {
        return expand_rules(code, open, call, 0);
    }
    if macro_info.builtin == K_PROC_MACRO {
        return expand_outside(meaning, open, call, module);
    }
    if macro_info.builtin == K_INCLUDE {
        let place = first_call(call);
        let given = text_argument(open, module, call);
        return read_tokens(path_near(place.file, given), call_edition(call));
    }
    // Macros in the arguments also write tokens, so this is done in two times
    let start = TOKENS_COUNT;
    if !expand_builtin(code, open, call, module) {
        return 0;
    }
    note_call(start, call);
    finish_tokens(start);
    return if macro_info.builtin == K_CONCAT {
        TOKENS_COUNT - 2
    } else {
        start
    };
}

// The new tokens from start know the call that made them
unsafe fn note_call(start: usize, call: u32) {
    CONTEXTS_COUNT += 1;
    *context_with_number(CONTEXTS_COUNT) = Context {
        code: 0,
        parent: 0,
        call,
    };
    let mut token_id = start;
    while token_id < TOKENS_COUNT {
        let token_info = token(token_id);
        let is_made_by_macro = token_info.file == 0 && token_info.context == 0;
        if is_made_by_macro {
            token_info.context = CONTEXTS_COUNT;
        }
        token_id += 1;
    }
}

unsafe fn macro_parser(meaning: u32, first: usize, call: u32) -> Parser {
    let macro_info = macro_with_number(definition(meaning).code);
    // A builtin macro copies the tokens of the call
    let edition = if macro_info.builtin == 0 {
        crate_(macro_info.owner).edition
    } else if macro_info.builtin == K_PROC_MACRO {
        call_edition(call)
    } else {
        file_edition(token(first).file)
    };
    return new_parser(first, if edition == 0 { 2021 } else { edition });
}

unsafe fn check_end(parser: &Parser) {
    if parser.token_ahead(0).kind != TokenKind::End {
        parser.fail(b"end of the macro expected");
    }
}

unsafe fn add_later(item: u32, module: u32) {
    *LATER.add(LATER_COUNT) = Later {
        item,
        module,
        scope: SCOPE,
    };
    LATER_COUNT += 1;
}

unsafe fn add_body(item: u32, module: u32) {
    *BODIES.add(BODIES_COUNT) = Later {
        item,
        module,
        scope: SCOPE,
    };
    BODIES_COUNT += 1;
}

unsafe fn expand_later() -> bool {
    let count = LATER_COUNT;
    let mut kept: usize = 0;
    let mut i: usize = 0;
    let scope = SCOPE;
    while i < LATER_COUNT {
        let later = &*LATER.add(i);
        let item = later.item;
        let module = later.module;
        SCOPE = later.scope;
        i += 1;
        if !expand_item(item, module) {
            *LATER.add(kept) = Later {
                item,
                module,
                scope: SCOPE,
            };
            kept += 1;
        }
    }
    LATER_COUNT = kept;
    SCOPE = scope;
    return kept < count;
}

// The first macro that is not found
unsafe fn fail_later() {
    let later = &*LATER;
    SCOPE = later.scope;
    check_macro(later.item, later.module);
}

// Stop if the macro of an item, or one inside, is not found
unsafe fn check_macro(item: u32, module: u32) {
    let attribute = outside_attribute(item);
    if attribute != 0 {
        macro_or_fail(attribute_path(attribute), module);
        return;
    }
    let kind = tree(item).kind;
    let is_macro = kind == Node::MacroItem || kind == Node::LaterDerive;
    if is_macro {
        macro_or_fail(child(item, MACRO_ITEM_PATH), module);
        return;
    }
    let has_members = kind == Node::Trait
        || kind == Node::Impl
        || kind == Node::ExternBlock
        || kind == Node::Items;
    if !has_members {
        return;
    }
    let mut member = tree(item).first;
    while member != 0 {
        check_macro(member, module);
        member = tree(member).next;
    }
}

// The names that are visible everywhere, like Option
unsafe fn find_prelude(number: u32) {
    let crate_info = crate_(number);
    if crate_info.prelude >= PRELUDE_IMPORT {
        let import_info = import_with_number(crate_info.prelude - PRELUDE_IMPORT);
        crate_info.prelude = 0;
        crate_info.prelude = find_path(
            import_info.first,
            import_info.end,
            import_info.module,
            TYPES,
            0,
            true,
        );
        return;
    }
    let mut root = extern_crate(number, K_STD);
    let has_no_std = root == 0 || find_attribute(definition(crate_info.root).tree, K_NO_STD) != 0;
    if has_no_std {
        root = extern_crate(number, K_CORE);
    }
    if root == 0 {
        return;
    }
    let first = STEPS_COUNT;
    add_step(K_PRELUDE, 0);
    add_step(
        match crate_info.edition {
            2015 => K_RUST_2015,
            2018 => K_RUST_2018,
            2021 => K_RUST_2021,
            _ => K_RUST_2024,
        },
        0,
    );
    let binding = find_binding(root, TYPES, K_PRELUDE);
    if binding != 0 {
        let second_name = step_with_number(first + 1).name;
        let b2 = find_binding(bound_definition(binding), TYPES, second_name);
        if b2 != 0 {
            crate_info.prelude = bound_definition(b2);
        }
    }
    STEPS_COUNT = first;
}

// Read a crate and find what all its names mean. A macro can give imports, and an import
// can give the name of a macro, so both are repeated until nothing is left
unsafe fn load_crate(crate_number: u32) {
    let crate_info = crate_(crate_number);
    if crate_info.is_program {
        load_macros(crate_number);
        return;
    }
    crate_info.trees = TREES_COUNT;
    let first = read_tokens(crate_info.path, crate_info.edition);
    let mut parser = new_parser(first, crate_info.edition);
    let file = parser.read_file();
    let root = define(Def::Module, crate_info.name, 0, file);
    definition(root).owner = crate_number;
    let mut size = length(crate_info.path);
    while size > 0 && *crate_info.path.add(size - 1) != b'/' {
        size -= 1;
    }
    definition(root).folder = name_number(bytes(crate_info.path, size));
    crate_info.root = root;
    if !is_enabled(file, crate_number) {
        return;
    }
    SCOPE = 0;
    IMPORTS_DONE = IMPORTS_COUNT;
    if find_attribute(file, K_PRELUDE) == 0 {
        find_prelude(crate_number);
    }
    collect_items(file, root);
    loop {
        if crate_info.prelude >= PRELUDE_IMPORT {
            find_prelude(crate_number);
        }
        resolve_imports();
        if LATER_COUNT == 0 {
            break;
        }
        if !expand_later() {
            fail_later();
        }
    }
    list_macros(root);
    let mut i: usize = 0;
    while i < BODIES_COUNT {
        let body = &*BODIES.add(i);
        SCOPE = body.scope;
        IMPORTS_DONE = IMPORTS_COUNT;
        expand_children(body.item, body.module);
        i += 1;
    }
    if LATER_COUNT != 0 {
        fail_later();
    }
    BODIES_COUNT = 0;
    IMPORTS_DONE = 0;
    resolve_imports();
}

unsafe fn init_expand() {
    CRATES = reserve_memory() as *mut Crate;
    SEEN_CRATES = reserve_memory();
    SETTINGS = reserve_memory() as *mut Setting;
    LAST_SETTING = reserve_memory() as *mut u32;
    COUNTED = reserve_memory() as *mut Counted;
    DEFINITIONS = reserve_memory() as *mut Definition;
    BINDINGS = reserve_memory() as *mut Binding;
    BINDING_FIRST = reserve_memory() as *mut u32;
    INSIDE = reserve_memory() as *mut u32;
    STEPS = reserve_memory() as *mut Step;
    SCOPES = reserve_memory() as *mut Scope;
    IMPORTS = reserve_memory() as *mut Import;
    MACROS_ = reserve_memory() as *mut Macro;
    RULES = reserve_memory() as *mut Rule;
    LOCATIONS = reserve_memory() as *mut Location;
    EVENTS = reserve_memory() as *mut Event;
    THREADS = reserve_memory() as *mut Thread;
    THREADS_NEXT = reserve_memory() as *mut Thread;
    FOUNDS = reserve_memory() as *mut Found;
    CONTEXTS = reserve_memory() as *mut Context;
    LATER = reserve_memory() as *mut Later;
    BODIES = reserve_memory() as *mut Later;
    init_outside();
    init_types();
    init_traits();
    init_infer();
    UNNAMED = reserve_memory() as *mut u32;
    DERIVED = reserve_memory() as *mut Later;
    RIBS = reserve_memory() as *mut Rib;
    *FILES = File {
        path: b"code made by rust2\0".as_ptr() as *mut u8,
        text: reserve_memory(),
        size: 0,
        edition: 2021,
    };
    FILES_COUNT = 1;
    // Token 0 is not used
    add_token(Token {
        kind: TokenKind::End,
        symbol: 0,
        file: 0,
        context: 0,
        start: 0,
        end: 0,
        value: 0,
    });
    let mut name = K_BOOL;
    while name <= K_F128 {
        PRIMITIVES[(name - K_BOOL) as usize] = define(Def::Primitive, name, 0, 0);
        name += 1;
    }
}
