// Copyright (C) 2026 Eugenio BAYE

// The names that each item defines, before the paths of the other items are read. A macro between
// the items is replaced at once if its name is known, or it waits in LATER

// Added to the number of an import, for a trait that has no name: use Trait as _
const FIRST_HIDDEN_NAME: u32 = 0x80000000;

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

// The module that can use an item: pub(in a::b) gives a::b. 0 for pub, that all can use
unsafe fn visibility_module(item: u32, module: u32) -> u32 {
    let visibility_tree = tree(item).first;
    if !is_written(visibility_tree) {
        return real_module(module);
    }
    let is_public = tree(visibility_tree).first == 0;
    if is_public {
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

// use a::{b, c} is read as use a::b and use a::c. The steps from before to end are the path around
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
        let mut inside = tree(path).next;
        while inside != 0 {
            add_use(inside, first, last, module, visibility);
            inside = tree(inside).next;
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
    // use a::b gives the name b, and use a::{self} the name a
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

// Define the names of all the items of a module. The ones with a cfg that is false are removed
unsafe fn collect_items(parent: u32, module: u32) {
    let mut item = tree(parent).first;
    let mut last: u32 = 0;
    while item != 0 {
        let next = tree(item).next;
        if is_disabled_item(item, module) {
            link_after(parent, last, next);
            item = next;
            continue;
        }
        if is_item(tree(item).kind) {
            collect_item(item, module);
        }
        last = item;
        item = next;
    }
    tree(parent).last = last;
}

unsafe fn is_disabled_item(item: u32, module: u32) -> bool {
    return is_item(tree(item).kind) && !is_enabled(item, definition(module).owner);
}

fn is_item(kind: Node) -> bool {
    return Node::Function as u32 <= kind as u32 && kind as u32 <= Node::Macro as u32;
}

unsafe fn define_type(kind: Def, item: u32, module: u32, visibility: u32) -> u32 {
    let meaning = define(kind, tree(item).value, module, item);
    bind_item(module, TYPES, tree(item).value, meaning, visibility);
    if tree(item).kind != Node::ExternCrate {
        tree(item).other = meaning;
    }
    return meaning;
}

// The value of a struct or of a variant that is written S(1) or S
unsafe fn define_constructor(meaning: u32, module: u32, fields: u32, visibility: u32) {
    let has_named_fields = tree(fields).flags & FLAG_BRACE != 0;
    if has_named_fields {
        return;
    }
    let name = definition(meaning).name;
    let constructor = define(Def::Constructor, name, meaning, definition(meaning).tree);
    bind_item(module, VALUES, name, constructor, visibility);
}

unsafe fn collect_macro(item: u32, module: u32, visibility: u32) {
    let owner = definition(module).owner;
    let name = tree(item).value;
    let mut builtin: u32 = 0;
    let attribute = find_attribute(item, K_RUSTC_BUILTIN_MACRO);
    if attribute != 0 {
        // #[rustc_builtin_macro(name)], or the name of the macro
        let has_name = is_open(attribute, b'(');
        builtin = if has_name {
            token(attribute + 1).value
        } else {
            name
        };
    }
    let meaning = define(Def::Macro, name, module, item);
    definition(meaning).code = new_macro(item, builtin, module);
    if tree(item).kind == Node::Macro {
        bind_item(module, MACROS, name, meaning, visibility);
        return;
    }
    add_scope(name, meaning);
    if find_attribute(item, K_MACRO_EXPORT) != 0 {
        bind_item(crate_(owner).root, MACROS, name, meaning, 0);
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
            bind_item(module, VALUES, name, meaning, visibility);
            note_macro_function(item);
        }
        Node::Constant => {
            if name != K__ {
                let meaning = define(Def::Constant, name, module, item);
                bind_item(module, VALUES, name, meaning, visibility);
            }
        }
        Node::Static => {
            let meaning = define(Def::Static, name, module, item);
            bind_item(module, VALUES, name, meaning, visibility);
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
            collect_members(item, module);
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
    let scope_before = SCOPE;
    let meaning = define(Def::Module, name, module, item);
    let is_in_other_file = tree(item).flags & FLAG_OUTSIDE != 0;
    if is_in_other_file {
        read_module(item, meaning, module);
        let is_file_disabled = !is_enabled(item, definition(module).owner);
        if is_file_disabled {
            // The file starts with a cfg that is false
            tree(item).kind = Node::Items;
            tree(item).first = 0;
            return;
        }
    } else {
        definition(meaning).folder = inside_folder(item, module);
    }
    bind_item(module, TYPES, name, meaning, visibility);
    collect_items(item, meaning);
    if find_attribute(item, K_MACRO_USE) == 0 {
        SCOPE = scope_before;
    }
}

// extern crate a as b;
unsafe fn collect_extern_crate(item: u32, module: u32) {
    let visibility = visibility_module(item, module);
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
    let mut new_name = tree(item).other;
    if new_name == 0 {
        new_name = name;
    }
    if new_name != K__ {
        bind_item(module, TYPES, new_name, root, visibility);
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

unsafe fn define_foreign_value(kind: Def, item: u32, module: u32) {
    let name = tree(item).value;
    let meaning = define(kind, name, module, item);
    let visibility = visibility_module(item, module);
    bind_item(module, VALUES, name, meaning, visibility);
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

unsafe fn collect_type(item: u32, module: u32, visibility: u32) {
    match tree(item).kind {
        Node::Enum => {
            let meaning = define_type(Def::Enum, item, module, visibility);
            define_variants(item, meaning);
        }
        Node::Struct => {
            let meaning = define_type(Def::Struct, item, module, visibility);
            define_constructor(meaning, module, child(item, STRUCT_FIELDS), visibility);
        }
        _ => {
            define_type(Def::Union, item, module, visibility);
        }
    }
}

// The variants are names inside the enum, like Option::None
unsafe fn define_variants(item: u32, enum_meaning: u32) {
    let mut variant_tree = child(item, FIRST_VARIANT);
    while variant_tree != 0 {
        let name = tree(variant_tree).value;
        let variant = define(Def::Variant, name, enum_meaning, variant_tree);
        bind_item(enum_meaning, TYPES, name, variant, 0);
        define_constructor(
            variant,
            enum_meaning,
            child(variant_tree, VARIANT_FIELDS),
            0,
        );
        variant_tree = tree(variant_tree).next;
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
            link_after(tree_id, last, next);
        } else {
            remove_disabled(current, owner);
            last = current;
        }
        current = next;
    }
    tree(tree_id).last = last;
}

// The names in a trait, for paths like Trait::name
unsafe fn define_members(tree_id: u32, trait_meaning: u32) {
    let mut item = tree(tree_id).first;
    while item != 0 {
        match tree(item).kind {
            Node::Items => define_members(item, trait_meaning),
            Node::Function => define_member(Def::TraitFunction, VALUES, item, trait_meaning),
            Node::Constant => define_member(Def::TraitConstant, VALUES, item, trait_meaning),
            Node::TypeAlias => define_member(Def::TraitType, TYPES, item, trait_meaning),
            _ => {}
        }
        item = tree(item).next;
    }
}

unsafe fn define_member(kind: Def, space: u32, item: u32, trait_meaning: u32) {
    let name = tree(item).value;
    let meaning = define(kind, name, trait_meaning, item);
    bind_item(trait_meaning, space, name, meaning, 0);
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
        if is_disabled_item(item, module) {
            link_after(tree_id, last, next);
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
    let meaning = find_macro(child(item, MACRO_ITEM_PATH), module);
    if meaning == 0 {
        return false;
    }
    replace_by_items(item, meaning, module);
    return expand_members(item, module);
}

// The macro item becomes the list of the items that it makes. False for global_asm!, which makes
// no items
unsafe fn replace_by_items(item: u32, meaning: u32, module: u32) -> bool {
    let call = tree(child(item, MACRO_ITEM_PATH)).token;
    let open = tree(item).other as usize;
    let first_token = expand_call(meaning, open, call, module);
    if first_token == 0 {
        return false;
    }
    let mut parser = macro_parser(meaning, first_token, call);
    let file = parser.read_file();
    tree(item).kind = Node::Items;
    tree(item).first = tree(file).first;
    tree(item).last = tree(file).last;
    return true;
}

// A macro that makes items. False if its name has no meaning yet
unsafe fn expand_item(item: u32, module: u32) -> bool {
    if tree(item).kind == Node::LaterDerive {
        let derive_path = child(item, MACRO_ITEM_PATH);
        return expand_outside_derive(tree(item).other, derive_path, module);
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
    let meaning = find_macro(child(item, MACRO_ITEM_PATH), module);
    if meaning == 0 {
        return false;
    }
    if replace_by_items(item, meaning, module) {
        collect_items(item, module);
    } else {
        read_assembly(item, tree(item).other as usize, module);
    }
    return true;
}
