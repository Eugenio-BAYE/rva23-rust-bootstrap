// Copyright (C) 2026 Eugenio BAYE

// Read all the files of a crate, replace the macros, and find what each module has

// Macros that are visible at this place in the source
static mut SCOPE: u32 = 0;

// Macros that need an import that is not known yet
#[derive(Clone, Copy)]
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
// rustc stops at 128, or at the recursion_limit of the crate. This is more than the crates ask
const NESTED_CALLS_MAX: u32 = 1024;
// Added to the number of the import of the prelude, until it is found
const PRELUDE_IMPORT: u32 = 0x80000000;

// The crate where a macro with #[macro_export(local_inner_macros)] finds the macros that it
// calls. 0 if the token is not from such a macro
unsafe fn inner_macros_crate(token_id: u32) -> u32 {
    let context = token(token_id as usize).context;
    if context == 0 {
        return 0;
    }
    let macro_number = context_with_number(context).macro_number;
    let macro_info = macro_with_number(macro_number);
    let after_name = find_attribute(macro_info.tree, K_MACRO_EXPORT);
    let has_option = after_name != 0
        && is_open(after_name, b'(')
        && token(after_name + 1).value == K_LOCAL_INNER_MACROS;
    if has_option {
        return macro_info.owner;
    }
    return 0;
}

// The definition of a macro from its path, 0 if it is not found
unsafe fn find_macro(path: u32, module: u32) -> u32 {
    let segment = tree(path).first;
    let is_one_name = segment == tree(path).last;
    if is_one_name {
        let inner_crate = inner_macros_crate(tree(segment).token);
        let mut binding: u32 = 0;
        if inner_crate != 0 {
            binding = find_binding(crate_(inner_crate).root, MACROS, tree(segment).value);
        }
        if binding != 0 {
            return bound_definition(binding);
        }
    }
    let first = path_steps(path);
    let meaning = find_path(first, STEPS_COUNT, module, MACROS, SCOPE, false);
    STEPS_COUNT = first;
    return meaning;
}

// How many macros made this call: 1 for b!() if a!() gives b!()
unsafe fn calls_around(call: u32) -> u32 {
    let mut count: u32 = 0;
    let mut context = token(call as usize).context;
    while context != 0 {
        count += 1;
        context = token(context_with_number(context).call as usize).context;
    }
    return count;
}

// Expand a call. The result is the first new token, 0 if the tree must stay
unsafe fn expand_call(meaning: u32, open: usize, call: u32, module: u32) -> usize {
    let macro_number = definition(meaning).macro_number;
    if CONTEXTS_COUNT > CONTEXTS_MAX {
        call_fail(call, b"too many macros");
    }
    if calls_around(call) > NESTED_CALLS_MAX {
        call_fail(call, b"this macro calls itself too many times");
    }
    let macro_info = macro_with_number(macro_number);
    if macro_info.builtin == 0 {
        return expand_rules(macro_number, open, call, 0);
    }
    if macro_info.builtin == K_PROC_MACRO {
        return expand_outside(meaning, open, call, module);
    }
    if macro_info.builtin == K_INCLUDE {
        let place = first_call(call);
        let written_path = text_argument(open, module, call);
        return read_tokens(path_near(place.file, written_path), call_edition(call));
    }
    let start = TOKENS_COUNT;
    if !expand_builtin(macro_number, open, call, module) {
        return 0;
    }
    note_call(start, call);
    finish_tokens(start);
    if macro_info.builtin == K_CONCAT {
        // The macros in the arguments wrote tokens before: the text is the last one, before End
        return TOKENS_COUNT - 2;
    }
    return start;
}

// The new tokens from start know the call that made them
unsafe fn note_call(start: usize, call: u32) {
    CONTEXTS_COUNT += 1;
    *context_with_number(CONTEXTS_COUNT) = Context {
        macro_number: 0,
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

// To read the tokens that a macro made
unsafe fn macro_parser(meaning: u32, first: usize, call: u32) -> Parser {
    let macro_info = macro_with_number(definition(meaning).macro_number);
    let mut edition = if macro_info.builtin == 0 {
        crate_(macro_info.owner).edition
    } else if macro_info.builtin == K_PROC_MACRO {
        call_edition(call)
    } else {
        // A builtin macro copies the tokens of the call
        file_edition(token(first).file)
    };
    if edition == 0 {
        edition = 2021;
    }
    return new_parser(first, edition);
}

unsafe fn check_end(parser: &Parser) {
    if parser.token_ahead(0).kind != TokenKind::End {
        parser.fail(b"end of the macro expected");
    }
}

unsafe fn add_later(item: u32, module: u32) {
    *LATER.add(LATER_COUNT) = new_later(item, module);
    LATER_COUNT += 1;
}

unsafe fn new_later(item: u32, module: u32) -> Later {
    return Later {
        item,
        module,
        scope: SCOPE,
    };
}

unsafe fn add_body(item: u32, module: u32) {
    *BODIES.add(BODIES_COUNT) = new_later(item, module);
    BODIES_COUNT += 1;
}

// Try again the macros that wait. False if none of them was found
unsafe fn expand_later() -> bool {
    let count_before = LATER_COUNT;
    let scope_before = SCOPE;
    let mut kept: usize = 0;
    let mut i: usize = 0;
    // The list can grow during the loop
    while i < LATER_COUNT {
        let later = *LATER.add(i);
        SCOPE = later.scope;
        i += 1;
        if !expand_item(later.item, later.module) {
            *LATER.add(kept) = new_later(later.item, later.module);
            kept += 1;
        }
    }
    LATER_COUNT = kept;
    SCOPE = scope_before;
    return kept < count_before;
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
        // #[prelude_import] use path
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
    // std::prelude::rust_2021
    let all_preludes = find_binding(root, TYPES, K_PRELUDE);
    if all_preludes == 0 {
        return;
    }
    let name = prelude_name(crate_info.edition);
    let prelude = find_binding(bound_definition(all_preludes), TYPES, name);
    if prelude != 0 {
        crate_info.prelude = bound_definition(prelude);
    }
}

fn prelude_name(edition: u32) -> u32 {
    return match edition {
        2015 => K_RUST_2015,
        2018 => K_RUST_2018,
        2021 => K_RUST_2021,
        _ => K_RUST_2024,
    };
}

/// Reads a crate, and finds what all its names mean.
///
/// 1. Each item defines its name: `mod a;` also reads the file `a.rs`.
/// 2. A macro between the items can make imports, and an import can give the name of a macro. Both
///    are repeated until nothing is left.
/// 3. The macros inside the functions are replaced.
unsafe fn load_crate(crate_number: u32) {
    let crate_info = crate_(crate_number);
    if crate_info.is_program {
        load_macros(crate_number);
        return;
    }
    crate_info.trees = TREES_COUNT;
    let first_token = read_tokens(crate_info.path, crate_info.edition);
    let mut parser = new_parser(first_token, crate_info.edition);
    let file = parser.read_file();
    let root = define(Def::Module, crate_info.name, 0, file);
    definition(root).owner = crate_number;
    definition(root).folder = name_number(bytes(crate_info.path, folder_size(crate_info.path)));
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
    expand_all_items(crate_number);
    list_macros(root);
    expand_bodies();
    IMPORTS_DONE = 0;
    resolve_imports();
}

unsafe fn expand_all_items(crate_number: u32) {
    loop {
        if crate_(crate_number).prelude >= PRELUDE_IMPORT {
            find_prelude(crate_number);
        }
        resolve_imports();
        if LATER_COUNT == 0 {
            return;
        }
        if !expand_later() {
            fail_later();
        }
    }
}

// The macros inside the functions and the other items
unsafe fn expand_bodies() {
    let mut i: usize = 0;
    // The list can grow during the loop
    while i < BODIES_COUNT {
        let body = *BODIES.add(i);
        SCOPE = body.scope;
        IMPORTS_DONE = IMPORTS_COUNT;
        expand_children(body.item, body.module);
        i += 1;
    }
    if LATER_COUNT != 0 {
        fail_later();
    }
    BODIES_COUNT = 0;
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
    DERIVED = reserve_memory() as *mut Later;
    VISIBLE_NAMES = reserve_memory() as *mut VisibleName;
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
