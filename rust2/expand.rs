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
// Added to the number of an import, for a trait that has no name: use Trait as _
const FIRST_HIDDEN_NAME: u32 = 0x80000000;
// Added to the number of the import of the prelude, until it is found
const PRELUDE_IMPORT: u32 = 0x80000000;

unsafe fn new_macro(macro_tree: u32, builtin: u32, module: u32) -> u32 {
    MACROS_COUNT += 1;
    *macro_with_number(MACROS_COUNT) = Macro {
        tree: macro_tree,
        builtin,
        owner: definition(module).owner,
        module,
        first_rule: 0,
        number: 0,
    };
    return MACROS_COUNT;
}

unsafe fn add_scope(name: u32, meaning: u32) {
    SCOPES_COUNT += 1;
    *SCOPES.add(SCOPES_COUNT as usize) = Scope {
        name,
        code: meaning,
        before: SCOPE,
    };
    SCOPE = SCOPES_COUNT;
}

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

// Items

unsafe fn visibility_module(item: u32, module: u32) -> u32 {
    let visibility_tree = tree(item).first;
    if tree(visibility_tree).kind == Node::Nothing {
        return real_module(module);
    }
    if tree(visibility_tree).first == 0 {
        return 0;
    }
    let first = path_steps(tree(visibility_tree).first);
    let meaning = find_path(first, STEPS_COUNT, module, TYPES, 0, true);
    STEPS_COUNT = first;
    if meaning == 0 {
        return real_module(module);
    }
    return meaning;
}

unsafe fn add_import(first: usize, module: u32, name: u32, visibility: u32, is_star: bool) {
    IMPORTS_COUNT += 1;
    *import_with_number(IMPORTS_COUNT) = Import {
        module,
        first,
        end: STEPS_COUNT,
        name,
        scope: SCOPE,
        visibility,
        is_star,
        definition: 0,
        after: 0,
    };
}

// before is the first step of the path around, up to end
unsafe fn add_use(use_tree: u32, before: usize, end: usize, module: u32, visibility: u32) {
    let first = STEPS_COUNT;
    let mut i = before;
    while i < end {
        let step = step_with_number(i);
        add_step(step.name, step.token);
        i += 1;
    }
    let path = tree(use_tree).first;
    path_steps(path);
    let flags = tree(use_tree).flags;
    if flags & FLAG_LIST != 0 {
        let last = STEPS_COUNT;
        let mut child = tree(path).next;
        while child != 0 {
            add_use(child, first, last, module, visibility);
            child = tree(child).next;
        }
        return;
    }
    if flags & FLAG_STAR != 0 {
        if STEPS_COUNT == first {
            add_step(K_SELF, 0);
        }
        add_import(first, module, 0, visibility, true);
        return;
    }
    let mut name = step_with_number(STEPS_COUNT - 1).name;
    let is_self_in_braces = name == K_SELF && STEPS_COUNT > first + 1;
    if is_self_in_braces {
        name = step_with_number(STEPS_COUNT - 2).name;
    }
    if tree(use_tree).other != 0 {
        name = tree(use_tree).other;
    }
    if name == K__ {
        // Only for the methods of a trait: each one has its own name
        name = FIRST_HIDDEN_NAME + IMPORTS_COUNT;
    }
    add_import(first, module, name, visibility, false);
}

unsafe fn collect_items(parent: u32, module: u32) {
    let first = tree(parent).first;
    let mut item = first;
    let mut last: u32 = 0;
    while item != 0 {
        let next = tree(item).next;
        let is_disabled = is_item(tree(item).kind) && !is_enabled(item, definition(module).owner);
        if is_disabled {
            if last == 0 {
                tree(parent).first = next;
            } else {
                tree(last).next = next;
            }
        } else {
            if is_item(tree(item).kind) {
                collect_item(item, module);
            }
            last = item;
        }
        item = next;
    }
    tree(parent).last = last;
}

fn is_item(kind: Node) -> bool {
    return kind as u32 >= Node::Function as u32 && kind as u32 <= Node::Macro as u32;
}

// Folder of the modules of a file: for a/b.rs it is a/b, and for a/mod.rs it is a
unsafe fn file_folder(path: *mut u8) -> u32 {
    let mut size = length(path);
    let mut start = size;
    while start > 0 && *path.add(start - 1) != b'/' {
        start -= 1;
    }
    let name = bytes(path.add(start), size - start);
    let owns_folder = same_text(name, b"mod.rs") || start == 0;
    if owns_folder {
        return name_number(bytes(path, start));
    }
    // .rs becomes /
    let text = TEXTS_SIZE;
    add_all_text(bytes(path, size - 3));
    add_text(b'/');
    return name_number(bytes(TEXTS.add(text), TEXTS_SIZE - text));
}

unsafe fn file_exists(path: *mut u8) -> bool {
    let file = open_file(path, READ_ONLY);
    if file < 0 {
        return false;
    }
    close_file(file);
    return true;
}

// The text of #[path = "text"], empty if there is none
unsafe fn path_attribute<'a>(item: u32) -> &'a [u8] {
    let attribute_token = find_attribute(item, K_PATH);
    if attribute_token == 0 {
        return b"";
    }
    return text_in_token(attribute_token + 1);
}

// mod a; reads a.rs, or a/mod.rs if there is no a.rs
unsafe fn read_module(item: u32, meaning: u32, module: u32) {
    let folder_name = definition(real_module(module)).folder;
    let folder = name_text(folder_name);
    let file = tree_file(item);
    let given = path_attribute(item);
    let mut path: *mut u8 = 0 as *mut u8;
    let start = TEXTS_SIZE;
    if given.len() > 0 {
        path = path_near(file, given);
    } else {
        add_all_text(folder);
        add_all_text(tree_name(item));
        add_all_text(b".rs");
        add_text(0);
        path = TEXTS.add(start);
        if !file_exists(path) {
            TEXTS_SIZE -= 4;
            add_all_text(b"/mod.rs");
            add_text(0);
        }
    }
    let owner = definition(meaning).owner;
    let first = read_tokens(path, crate_(owner).edition);
    let mut parser = new_parser(first, crate_(owner).edition);
    let file_number = parser.read_file();
    // For #[path], the modules inside are in the same folder
    if given.len() > 0 {
        let mut size = length(path);
        while size > 0 && *path.add(size - 1) != b'/' {
            size -= 1;
        }
        definition(meaning).folder = name_number(bytes(path, size));
    } else {
        definition(meaning).folder = file_folder(path);
    }
    if tree(file_number).first != 0 {
        tree(tree(item).last).next = tree(file_number).first;
        tree(item).last = tree(file_number).last;
    }
    add_attributes(item, attributes_of(file_number));
}

unsafe fn add_attributes(tree_id: u32, more: u32) {
    if attributes_of(tree_id) == 0 {
        set_attributes(tree_id, more);
        return;
    }
    let mut last = attributes_of(tree_id);
    while tree(last).next != 0 {
        last = tree(last).next;
    }
    tree(last).next = more;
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

unsafe fn define_type(kind: Def, item: u32, module: u32, visibility: u32) -> u32 {
    let meaning = define(kind, tree(item).value, module, item);
    bind(
        module,
        TYPES,
        tree(item).value,
        meaning,
        visibility,
        0,
        false,
    );
    if tree(item).kind != Node::ExternCrate {
        tree(item).other = meaning;
    }
    return meaning;
}

// The value of a struct or of a variant that is written S(1) or S
unsafe fn define_constructor(meaning: u32, module: u32, fields: u32, visibility: u32) {
    if tree(fields).flags & FLAG_BRACE != 0 {
        return;
    }
    let constructor = define(
        Def::Constructor,
        definition(meaning).name,
        meaning,
        definition(meaning).tree,
    );
    bind(
        module,
        VALUES,
        definition(meaning).name,
        constructor,
        visibility,
        0,
        false,
    );
}

unsafe fn collect_macro(item: u32, module: u32, visibility: u32) {
    let owner = definition(module).owner;
    let name = tree(item).value;
    let mut builtin: u32 = 0;
    let attribute = find_attribute(item, K_RUSTC_BUILTIN_MACRO);
    if attribute != 0 {
        builtin = if is_open(attribute, b'(') {
            token(attribute + 1).value
        } else {
            name
        };
    }
    let meaning = define(Def::Macro, name, module, item);
    definition(meaning).code = new_macro(item, builtin, module);
    if tree(item).kind == Node::Macro {
        bind(module, MACROS, name, meaning, visibility, 0, false);
        return;
    }
    add_scope(name, meaning);
    if find_attribute(item, K_MACRO_EXPORT) != 0 {
        bind(crate_(owner).root, MACROS, name, meaning, 0, 0, false);
    }
}

// Define the names of an item, before the paths of the other items are read
unsafe fn collect_item(item: u32, module: u32) {
    if outside_attribute(item) != 0 {
        if !expand_item(item, module) {
            add_later(item, module);
        }
        return;
    }
    let visibility = visibility_module(item, module);
    let kind = tree(item).kind;
    let name = tree(item).value;
    match kind {
        Node::Function => {
            let meaning = define(Def::Function, name, module, item);
            bind(module, VALUES, name, meaning, visibility, 0, false);
            note_macro_function(item);
        }
        Node::Constant => {
            if name != K__ {
                let meaning = define(Def::Constant, name, module, item);
                bind(module, VALUES, name, meaning, visibility, 0, false);
            }
        }
        Node::Static => {
            let meaning = define(Def::Static, name, module, item);
            bind(module, VALUES, name, meaning, visibility, 0, false);
            if find_attribute(item, K_GLOBAL_ALLOCATOR) != 0 {
                add_allocator(item, module);
            }
        }
        Node::TypeAlias => {
            define_type(Def::TypeAlias, item, module, visibility);
        }
        Node::Struct | Node::Union | Node::Enum => {
            remove_disabled(item, definition(module).owner);
            collect_type(item, module, visibility);
            expand_derives(item, module);
        }
        Node::Trait => {
            define_type(Def::Trait, item, module, visibility);
            collect_members(item, module);
        }
        Node::TraitAlias => {
            define_type(Def::TraitAlias, item, module, visibility);
        }
        Node::Impl => {
            tree(item).other = module;
            collect_members(item, module);
        }
        Node::Module => {
            collect_module(item, module);
            return;
        }
        Node::ExternBlock => {
            collect_foreign(item, module);
            return;
        }
        Node::ExternCrate => {
            collect_extern_crate(item, module);
            return;
        }
        Node::Use => {
            let is_prelude = find_attribute(item, K_PRELUDE_IMPORT) != 0;
            let use_tree = tree(tree(item).first).next;
            add_use(use_tree, 0, 0, module, visibility);
            if is_prelude {
                crate_of(module).prelude = PRELUDE_IMPORT + IMPORTS_COUNT;
            }
            return;
        }
        Node::MacroRules | Node::Macro => {
            collect_macro(item, module, visibility);
            return;
        }
        Node::MacroItem => {
            if !expand_item(item, module) {
                add_later(item, module);
            }
            return;
        }
        _ => return,
    }
    add_body(item, module);
}

// The macros of a module are lost at its end, except with macro_use
unsafe fn collect_module(item: u32, module: u32) {
    let visibility = visibility_module(item, module);
    let name = tree(item).value;
    let scope = SCOPE;
    let meaning = define(Def::Module, name, module, item);
    if tree(item).flags & FLAG_OUTSIDE != 0 {
        read_module(item, meaning, module);
        let is_file_disabled = !is_enabled(item, definition(module).owner);
        if is_file_disabled {
            // The file starts with a cfg that is false
            tree(item).kind = Node::Items;
            tree(item).first = 0;
            return;
        }
    } else {
        let start = TEXTS_SIZE;
        let folder_name = definition(real_module(module)).folder;
        add_all_text(name_text(folder_name));
        let given = path_attribute(item);
        add_all_text(if given.len() > 0 {
            given
        } else {
            name_text(name)
        });
        add_text(b'/');
        definition(meaning).folder = name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start));
    }
    bind(module, TYPES, name, meaning, visibility, 0, false);
    collect_items(item, meaning);
    if find_attribute(item, K_MACRO_USE) == 0 {
        SCOPE = scope;
    }
}

// extern crate a as b;
unsafe fn collect_extern_crate(item: u32, module: u32) {
    let visibility = visibility_module(item, module);
    let kind = tree(item).kind;
    let name = tree(item).value;
    let owner = definition(module).owner;
    let root = if name == K_SELF {
        crate_(owner).root
    } else {
        extern_crate(owner, name)
    };
    if root == 0 {
        fail_at(tree_file(item), tree(item).start as usize, b"unknown crate");
    }
    let new_name = if tree(item).other != 0 {
        tree(item).other
    } else {
        name
    };
    if new_name != K__ {
        bind(module, TYPES, new_name, root, visibility, 0, false);
        if definition(module).parent == 0 {
            // Then all the modules can also name it
            new_setting(Subject::Use, owner, new_name, crate_of(root).name);
        }
    }
    if find_attribute(item, K_MACRO_USE) != 0 {
        use_macros(root);
    }
}

// #[macro_use] extern crate
unsafe fn use_macros(root: u32) {
    let mut binding = first_binding_inside(root);
    while binding != 0 {
        let binding_info = binding_with_number(binding);
        let is_visible_macro = binding_info.space == MACROS && binding_info.visibility == 0;
        if is_visible_macro {
            add_scope(binding_info.name, binding_info.definition);
        }
        binding = binding_info.after;
    }
}

unsafe fn collect_foreign(block: u32, module: u32) {
    collect_members(block, module);
    add_body(block, module);
}

unsafe fn define_foreign_value(kind: Def, item: u32, module: u32) {
    let name = tree(item).value;
    let meaning = define(kind, name, module, item);
    let visibility = visibility_module(item, module);
    bind(module, VALUES, name, meaning, visibility, 0, false);
}

unsafe fn collect_foreign_items(block: u32, module: u32) {
    let mut item = tree(block).first;
    while item != 0 {
        match tree(item).kind {
            Node::Items => collect_foreign_items(item, module),
            Node::TypeAlias => {
                let visibility = visibility_module(item, module);
                define_type(Def::ForeignType, item, module, visibility);
            }
            Node::Function => define_foreign_value(Def::Function, item, module),
            Node::Static => define_foreign_value(Def::Static, item, module),
            _ => {}
        }
        item = tree(item).next;
    }
}

unsafe fn child(tree_id: u32, number: u32) -> u32 {
    let mut current = tree(tree_id).first;
    let mut i = number;
    while i > 0 {
        current = tree(current).next;
        i -= 1;
    }
    return current;
}

unsafe fn collect_type(item: u32, module: u32, visibility: u32) {
    if tree(item).kind != Node::Enum {
        let is_struct = tree(item).kind == Node::Struct;
        let meaning = define_type(
            if is_struct { Def::Struct } else { Def::Union },
            item,
            module,
            visibility,
        );
        if is_struct {
            define_constructor(meaning, module, child(item, STRUCT_FIELDS), visibility);
        }
    } else {
        let meaning = define_type(Def::Enum, item, module, visibility);
        let mut variant_tree = child(item, FIRST_VARIANT);
        while variant_tree != 0 {
            let variant = define(
                Def::Variant,
                tree(variant_tree).value,
                meaning,
                variant_tree,
            );
            bind(
                meaning,
                TYPES,
                tree(variant_tree).value,
                variant,
                0,
                0,
                false,
            );
            define_constructor(variant, meaning, child(variant_tree, VARIANT_FIELDS), 0);
            variant_tree = tree(variant_tree).next;
        }
    }
}

// Remove the fields, variants... with a cfg that is false
unsafe fn remove_disabled(tree_id: u32, owner: u32) {
    let mut current = tree(tree_id).first;
    let mut last: u32 = 0;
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
            remove_disabled(current, owner);
            last = current;
        }
        current = next;
    }
    tree(tree_id).last = last;
}

// The names in a trait, for paths like Trait::name
unsafe fn define_members(tree_id: u32, meaning: u32) {
    let mut item = tree(tree_id).first;
    while item != 0 {
        let name = tree(item).value;
        match tree(item).kind {
            Node::Items => define_members(item, meaning),
            Node::Function => {
                bind(
                    meaning,
                    VALUES,
                    name,
                    define(Def::TraitFunction, name, meaning, item),
                    0,
                    0,
                    false,
                );
            }
            Node::Constant => {
                bind(
                    meaning,
                    VALUES,
                    name,
                    define(Def::TraitConstant, name, meaning, item),
                    0,
                    0,
                    false,
                );
            }
            Node::TypeAlias => {
                bind(
                    meaning,
                    TYPES,
                    name,
                    define(Def::TraitType, name, meaning, item),
                    0,
                    0,
                    false,
                );
            }
            _ => {}
        }
        item = tree(item).next;
    }
}

// The inside of a trait, of an impl or of an extern block
unsafe fn collect_members(tree_id: u32, module: u32) {
    if !finish_members(tree_id, module) {
        add_later(tree_id, module);
    }
}

// False if the name of a macro inside has no meaning yet
unsafe fn finish_members(tree_id: u32, module: u32) -> bool {
    if !expand_members(tree_id, module) {
        return false;
    }
    match tree(tree_id).kind {
        Node::Trait => define_members(tree_id, tree(tree_id).other),
        Node::ExternBlock => collect_foreign_items(tree_id, module),
        _ => {}
    }
    return true;
}

// Macros between the members. False if one is not found
unsafe fn expand_members(tree_id: u32, module: u32) -> bool {
    let mut item = tree(tree_id).first;
    let mut last: u32 = 0;
    let mut is_finished = true;
    while item != 0 {
        let next = tree(item).next;
        let is_disabled = is_item(tree(item).kind) && !is_enabled(item, definition(module).owner);
        if is_disabled {
            if last == 0 {
                tree(tree_id).first = next;
            } else {
                tree(last).next = next;
            }
            item = next;
            continue;
        }
        if !expand_member(item, module) {
            is_finished = false;
        }
        last = item;
        item = next;
    }
    tree(tree_id).last = last;
    return is_finished;
}

unsafe fn expand_member(item: u32, module: u32) -> bool {
    let attribute = outside_attribute(item);
    if attribute != 0 {
        return expand_outside_attribute(item, attribute, module) && expand_members(item, module);
    }
    if tree(item).kind == Node::Items {
        return expand_members(item, module);
    }
    if tree(item).kind != Node::MacroItem {
        return true;
    }
    let path = child(item, MACRO_ITEM_PATH);
    let meaning = find_macro(path, module);
    if meaning == 0 {
        return false;
    }
    let first = expand_call(meaning, tree(item).other as usize, tree(path).token, module);
    let mut parser = macro_parser(meaning, first, tree(path).token);
    let file = parser.read_file();
    tree(item).kind = Node::Items;
    tree(item).first = tree(file).first;
    tree(item).last = tree(file).last;
    return expand_members(item, module);
}

// A macro that makes items. False if its name has no meaning yet
unsafe fn expand_item(item: u32, module: u32) -> bool {
    if tree(item).kind == Node::LaterDerive {
        return expand_outside_derive(tree(item).other, child(item, MACRO_ITEM_PATH), module);
    }
    let attribute = outside_attribute(item);
    if attribute != 0 {
        if !expand_outside_attribute(item, attribute, module) {
            return false;
        }
        collect_items(item, module);
        return true;
    }
    if tree(item).kind != Node::MacroItem {
        return finish_members(item, module);
    }
    let path = child(item, MACRO_ITEM_PATH);
    let meaning = find_macro(path, module);
    if meaning == 0 {
        return false;
    }
    let first = expand_call(meaning, tree(item).other as usize, tree(path).token, module);
    if first == 0 {
        // global_asm!
        read_assembly(item, tree(item).other as usize, module);
        return true;
    }
    let mut parser = macro_parser(meaning, first, tree(path).token);
    let file = parser.read_file();
    tree(item).kind = Node::Items;
    tree(item).first = tree(file).first;
    tree(item).last = tree(file).last;
    collect_items(item, module);
    return true;
}

// The inside of functions, types...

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

// Module of the block that is read, 0 if it has no items yet
static mut BLOCK_MODULE: u32 = 0;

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

// Crates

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
