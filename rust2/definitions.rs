// Copyright (C) 2026 Eugenio BAYE

// What the names mean. A definition is something that has a name: a module, a
// type, a function... Some of them have names inside, like modules and enums

#[derive(Clone, Copy, PartialEq)]
enum Def {
    None,
    Module,
    // Block that has items inside. Names that are not found are searched outside
    Block,
    Struct,
    Union,
    Enum,
    Variant,
    Trait,
    TraitAlias,
    TypeAlias,
    ForeignType,
    Function,
    Constant,
    Static,
    // The value of a struct or of a variant with ( ) or without fields. parent is
    // the type or the variant
    Constructor,
    // In a trait
    TraitType,
    TraitFunction,
    TraitConstant,
    Macro,
    // u8, str...
    Primitive,
}

struct Definition {
    kind: Def,
    name: u32,
    parent: u32,
    owner: u32,
    tree: u32,
    // Number in MACROS
    code: u32,
    // For a module: folder of its modules that are in other files
    folder: u32,
    // For a block: the closest impl or trait around it, or 0
    impl_around: u32,
}

static mut DEFINITIONS: *mut Definition = 0 as *mut Definition;
static mut DEFINITIONS_COUNT: u32 = 0;

// A name can mean three things at the same time
const TYPES: u32 = 0;
const VALUES: u32 = 1;
const MACROS: u32 = 2;

// A name that can be used in a module
struct Binding {
    module: u32,
    name: u32,
    space: u32,
    definition: u32,
    // Module where it can be used, 0 for everywhere
    visibility: u32,
    // Import that made it, 0 for an item
    import: u32,
    is_star: bool,
    next: u32,
    // Next name of the same module
    after: u32,
}

const BINDING_LISTS: usize = 0x100000;

static mut BINDINGS: *mut Binding = 0 as *mut Binding;
static mut BINDINGS_COUNT: u32 = 0;
static mut BINDING_FIRST: *mut u32 = 0 as *mut u32;
// First name of each definition
static mut INSIDE: *mut u32 = 0 as *mut u32;

unsafe fn first_binding_inside(definition_id: u32) -> u32 {
    return *INSIDE.add(definition_id as usize);
}

unsafe fn set_first_binding_inside(definition_id: u32, value: u32) {
    *INSIDE.add(definition_id as usize) = value;
}

unsafe fn binding_with_number<'a>(number: u32) -> &'a mut Binding {
    return &mut *BINDINGS.add(number as usize);
}

unsafe fn definition<'a>(meaning: u32) -> &'a mut Definition {
    return &mut *DEFINITIONS.add(meaning as usize);
}

unsafe fn define(kind: Def, name: u32, parent: u32, tree: u32) -> u32 {
    DEFINITIONS_COUNT += 1;
    *definition(DEFINITIONS_COUNT) = Definition {
        kind,
        name,
        parent,
        owner: definition(parent).owner,
        tree,
        code: 0,
        folder: 0,
        impl_around: 0,
    };
    return DEFINITIONS_COUNT;
}

fn binding_list(module: u32, space: u32, name: u32) -> usize {
    let hash =
        (module as u64 * 4 + space as u64) * 0x9E3779B97F4A7C15 ^ name as u64 * 0xC2B2AE3D27D4EB4F;
    return (hash >> 32) as usize % BINDING_LISTS;
}

// 0 if there is none
unsafe fn find_binding(module: u32, space: u32, name: u32) -> u32 {
    let mut binding = *BINDING_FIRST.add(binding_list(module, space, name));
    while binding != 0 {
        let binding_info = binding_with_number(binding);
        let is_wanted = binding_info.module == module
            && binding_info.name == name
            && binding_info.space == space;
        if is_wanted {
            return binding;
        }
        binding = binding_info.next;
    }
    return 0;
}

unsafe fn is_inside(module: u32, outside: u32) -> bool {
    let mut around = module;
    while around != 0 {
        if around == outside {
            return true;
        }
        around = definition(around).parent;
    }
    return false;
}

unsafe fn is_visible(visibility: u32, from: u32) -> bool {
    return visibility == 0 || is_inside(from, visibility);
}

// The one that is visible in fewer places
unsafe fn smallest(left: u32, second: u32) -> u32 {
    if left == 0 {
        return second;
    }
    let is_first_smaller = second == 0 || is_inside(left, second);
    if is_first_smaller {
        return left;
    }
    return second;
}

// True if something changed. A name from * never replaces another one
// The name of an item, which is not from an import
unsafe fn bind_item(module: u32, space: u32, name: u32, meaning: u32, visibility: u32) {
    bind(module, space, name, meaning, visibility, 0, false);
}

unsafe fn bind(
    module: u32,
    space: u32,
    name: u32,
    meaning: u32,
    visibility: u32,
    import: u32,
    is_star: bool,
) -> bool {
    let old = find_binding(module, space, name);
    if old != 0 {
        let binding_info = binding_with_number(old);
        let is_hidden = is_star && !binding_info.is_star;
        if is_hidden {
            return false;
        }
        let is_hidden_by_other =
            is_star && binding_info.definition != meaning && binding_info.import != import;
        if is_hidden_by_other {
            return false;
        }
        let is_same_meaning = binding_info.definition == meaning && binding_info.is_star == is_star;
        if is_same_meaning {
            // The same thing by two ways: the largest visibility
            let is_large_enough = binding_info.visibility == visibility
                || smallest(binding_info.visibility, visibility) == visibility;
            if is_large_enough {
                return false;
            }
            binding_info.visibility = visibility;
            return true;
        }
        binding_info.definition = meaning;
        binding_info.visibility = visibility;
        binding_info.import = import;
        binding_info.is_star = is_star;
        return true;
    }
    BINDINGS_COUNT += 1;
    let first = BINDING_FIRST.add(binding_list(module, space, name));
    *binding_with_number(BINDINGS_COUNT) = Binding {
        module,
        name,
        space,
        definition: meaning,
        visibility,
        import,
        is_star,
        next: *first,
        after: first_binding_inside(module),
    };
    *first = BINDINGS_COUNT;
    set_first_binding_inside(module, BINDINGS_COUNT);
    return true;
}

// The module around, without blocks, enums and traits
unsafe fn real_module(meaning: u32) -> u32 {
    let mut module = meaning;
    while definition(module).kind != Def::Module {
        module = definition(module).parent;
    }
    return module;
}

// Paths

// One name of a path. In a use, the name 0 is the :: at the start
struct Step {
    name: u32,
    token: u32,
}

static mut STEPS: *mut Step = 0 as *mut Step;
static mut STEPS_COUNT: usize = 0;

unsafe fn step_with_number<'a>(number: usize) -> &'a mut Step {
    return &mut *STEPS.add(number);
}

unsafe fn add_step(name: u32, token_id: u32) {
    *step_with_number(STEPS_COUNT) = Step {
        name,
        token: token_id,
    };
    STEPS_COUNT += 1;
}

// The segments of a Path are put in STEPS. The result is the first one
unsafe fn path_steps(path: u32) -> usize {
    let first = STEPS_COUNT;
    if tree(path).flags & FLAG_GLOBAL != 0 {
        add_step(0, tree(path).token);
    }
    let mut segment = tree(path).first;
    while segment != 0 {
        add_step(tree(segment).value, tree(segment).token);
        segment = tree(segment).next;
    }
    return first;
}

unsafe fn extern_crate(owner: u32, name: u32) -> u32 {
    let step = find_setting(Subject::Use, owner, name);
    if step == 0 {
        return 0;
    }
    let other = setting_with_number(step - 1).value;
    return crate_(find_crate(if other == 0 { name } else { other })).root;
}

// Macros made by macro_rules, by the order in the source
struct Scope {
    name: u32,
    code: u32,
    before: u32,
}

static mut SCOPES: *mut Scope = 0 as *mut Scope;
static mut SCOPES_COUNT: u32 = 0;

unsafe fn find_scope(scope: u32, name: u32) -> u32 {
    let mut step = scope;
    while step != 0 {
        let scope_info = &*SCOPES.add(step as usize);
        if scope_info.name == name {
            return scope_info.code;
        }
        step = scope_info.before;
    }
    return 0;
}

static mut PRIMITIVES: [u32; 32] = [0; 32];

// In a module, and before in the blocks that are around the use
unsafe fn find_around(name: u32, module: u32, space: u32) -> u32 {
    let mut around = module;
    loop {
        let binding = find_binding(around, space, name);
        let is_finished = binding != 0 || definition(around).kind == Def::Module;
        if is_finished {
            return binding;
        }
        around = definition(around).parent;
    }
}

// Find one of the macros with macro_export of core and std
unsafe fn find_exported_macro(name: u32, owner: u32) -> u32 {
    let mut crate_number: u32 = 1;
    while crate_number < owner {
        let word = crate_(crate_number).name;
        let is_macro_of_core =
            (word == K_CORE || word == K_STD) && find_setting(Subject::Use, owner, word) != 0;
        if is_macro_of_core {
            let binding = find_binding(crate_(crate_number).root, MACROS, name);
            let is_exported = binding != 0 && binding_with_number(binding).visibility == 0;
            if is_exported {
                return binding;
            }
        }
        crate_number += 1;
    }
    return 0;
}

// A name alone, or the first one of a path
unsafe fn find_name(name: u32, module: u32, space: u32, scope: u32) -> u32 {
    if space == MACROS {
        let code = find_scope(scope, name);
        if code != 0 {
            return code;
        }
    }
    let near = find_around(name, module, space);
    if near != 0 {
        return bound_definition(near);
    }
    let owner = definition(module).owner;
    if space == TYPES {
        let root = extern_crate(owner, name);
        if root != 0 {
            return root;
        }
    }
    if space == MACROS {
        let binding = find_exported_macro(name, owner);
        if binding != 0 {
            return bound_definition(binding);
        }
    }
    let prelude = crate_(owner).prelude;
    if prelude != 0 {
        let binding = find_binding(prelude, space, name);
        if binding != 0 {
            return bound_definition(binding);
        }
    }
    let is_primitive_name = space == TYPES && name >= K_BOOL && name <= K_F128;
    if is_primitive_name {
        return PRIMITIVES[(name - K_BOOL) as usize];
    }
    return 0;
}

// The names in the body of a macro 2.0 have their meaning in the module of the
// macro. This is not true for macro_rules
unsafe fn macro_module(token_id: u32) -> u32 {
    let mut context = token(token_id as usize).context;
    while context != 0 {
        let context_info = context_with_number(context);
        let macro_info = macro_with_number(context_info.code);
        let is_new_macro = macro_info.tree != 0 && tree(macro_info.tree).kind == Node::Macro;
        if is_new_macro {
            return macro_info.module;
        }
        context = context_info.parent;
    }
    return 0;
}

// ::name, or use name before 2018: a name of the first module, or a crate
unsafe fn outside_name(owner: u32, name: u32, is_last: bool, space: u32) -> u32 {
    if crate_(owner).edition < 2018 {
        let name_space = if is_last { space } else { TYPES };
        let binding = find_binding(crate_(owner).root, name_space, name);
        let meaning = if binding != 0 {
            bound_definition(binding)
        } else {
            0
        };
        if meaning != 0 {
            return meaning;
        }
    }
    let can_be_crate = !is_last || space == TYPES;
    return if can_be_crate {
        extern_crate(owner, name)
    } else {
        0
    };
}

// A name of a macro is first a name of the module of this macro
unsafe fn name_from_here(step: &Step, module: u32, space: u32, scope: u32) -> u32 {
    let place = macro_module(step.token);
    if place != 0 {
        let meaning = find_name(step.name, place, space, 0);
        if meaning != 0 {
            return meaning;
        }
    }
    return find_name(step.name, module, space, scope);
}

// Steps from first to end, 0 if it is not found
unsafe fn find_path(
    first: usize,
    end: usize,
    module: u32,
    space: u32,
    scope: u32,
    is_use: bool,
) -> u32 {
    let step = step_with_number(first);
    let owner = definition(module).owner;
    let mut i = first + 1;
    let mut meaning: u32 = 0;
    let first_space = if i == end { space } else { TYPES };
    // ::name is a crate, or before 2018, a name of the first module
    let is_old_use = is_use && crate_(owner).edition < 2018;
    let starts_outside = step.name == 0 || is_old_use;
    if step.name == K_CRATE {
        meaning = crate_(owner).root;
    } else if step.name == K_DOLLAR_CRATE {
        meaning = crate_(token(step.token as usize).end).root;
    } else if step.name == K_SELF {
        meaning = real_module(module);
    } else if step.name == K_SUPER {
        let parent = definition(real_module(module)).parent;
        meaning = real_module(parent);
    } else if starts_outside {
        if step.name != 0 {
            i = first;
        }
        let name = step_with_number(i).name;
        let starts_at_crate = name == K_CRATE || name == K_DOLLAR_CRATE || name == K_SELF;
        if starts_at_crate {
            return find_path(i, end, module, space, scope, false);
        }
        if i == end {
            return crate_(owner).root;
        }
        meaning = outside_name(owner, name, i + 1 == end, space);
        i += 1;
    } else {
        meaning = name_from_here(step, module, first_space, scope);
    }
    while i < end && meaning != 0 {
        let name = step_with_number(i).name;
        if name == K_SUPER {
            meaning = definition(meaning).parent;
        } else if name != K_SELF {
            let is_last = i + 1 == end;
            let binding = find_binding(meaning, if is_last { space } else { TYPES }, name);
            // use a::b only takes what it can see: b can be a public function and also a
            // private module
            let is_hidden_import = binding != 0
                && is_use
                && is_last
                && !is_visible(binding_with_number(binding).visibility, module);
            let is_found = binding != 0 && !is_hidden_import;
            meaning = if is_found {
                bound_definition(binding)
            } else {
                0
            };
        }
        i += 1;
    }
    return meaning;
}

// Imports

struct Import {
    module: u32,
    // Steps of its path
    first: usize,
    end: usize,
    name: u32,
    scope: u32,
    visibility: u32,
    is_star: bool,
    // For use a::b as _: what it is, and the next one of the module
    definition: u32,
    after: u32,
}

// First import with the name _ of each module
static mut UNNAMED: *mut u32 = 0 as *mut u32;

unsafe fn first_unnamed_import_of(module: u32) -> u32 {
    return *UNNAMED.add(module as usize);
}

unsafe fn set_first_unnamed_import_of(module: u32, value: u32) {
    *UNNAMED.add(module as usize) = value;
}

static mut IMPORTS: *mut Import = 0 as *mut Import;
static mut IMPORTS_COUNT: u32 = 0;
// The ones before are finished, for a block
static mut IMPORTS_DONE: u32 = 0;

unsafe fn import_with_number<'a>(number: u32) -> &'a mut Import {
    return &mut *IMPORTS.add(number as usize);
}

// use a::*: take the names of a that this module can see. The result is true if there is a
// new one
unsafe fn resolve_star(import: u32, import_info: &Import) -> bool {
    let meaning = find_path(
        import_info.first,
        import_info.end,
        import_info.module,
        TYPES,
        import_info.scope,
        true,
    );
    let has_nothing_new = meaning == 0 || meaning == import_info.module;
    if has_nothing_new {
        return false;
    }
    let mut changed = false;
    let mut binding = first_binding_inside(meaning);
    while binding != 0 {
        let binding_info = binding_with_number(binding);
        let can_be_imported =
            binding_info.name != K__ && is_visible(binding_info.visibility, import_info.module);
        if can_be_imported {
            if bind(
                import_info.module,
                binding_info.space,
                binding_info.name,
                binding_info.definition,
                smallest(import_info.visibility, binding_info.visibility),
                import,
                true,
            ) {
                changed = true;
            }
        }
        binding = binding_info.after;
    }
    return changed;
}

// Try one import again. The result is true if it gives a new name, then the other imports
// can change too
unsafe fn resolve_import(import: u32) -> bool {
    let import_info = import_with_number(import);
    if import_info.is_star {
        return resolve_star(import, import_info);
    }
    if import_info.name == K__ {
        if import_info.definition != 0 {
            return false;
        }
        import_info.definition = find_path(
            import_info.first,
            import_info.end,
            import_info.module,
            TYPES,
            import_info.scope,
            true,
        );
        if import_info.definition == 0 {
            return false;
        }
        import_info.after = first_unnamed_import_of(import_info.module);
        set_first_unnamed_import_of(import_info.module, import);
        return true;
    }
    let mut changed = false;
    // use a::{self} takes the module a, but not a function or a macro with the same name
    let is_module_only = step_with_number(import_info.end - 1).name == K_SELF;
    let spaces_end = if is_module_only { TYPES + 1 } else { 3 };
    let mut space: u32 = if is_module_only { TYPES } else { 0 };
    while space < spaces_end {
        let meaning = find_path(
            import_info.first,
            import_info.end,
            import_info.module,
            space,
            import_info.scope,
            true,
        );
        if meaning != 0 {
            let old = find_binding(import_info.module, space, import_info.name);
            // use a::b in a module that has its own b: the import found itself
            let is_other = old != 0
                && !binding_with_number(old).is_star
                && binding_with_number(old).import != import;
            let is_new = !is_other
                && bind(
                    import_info.module,
                    space,
                    import_info.name,
                    meaning,
                    import_info.visibility,
                    import,
                    false,
                );
            if is_new {
                changed = true;
            }
        }
        space += 1;
    }
    return changed;
}

// The order of the imports does not matter: again until nothing changes
unsafe fn resolve_imports() {
    loop {
        let mut changed = false;
        let mut number = IMPORTS_DONE + 1;
        while number <= IMPORTS_COUNT {
            if resolve_import(number) {
                changed = true;
            }
            number += 1;
        }
        if !changed {
            return;
        }
    }
}

unsafe fn definition_name<'a>(meaning: u32) -> &'a [u8] {
    return name_text(definition(meaning).name);
}

// Crate of a definition
unsafe fn crate_of<'a>(meaning: u32) -> &'a mut Crate {
    return crate_(definition(meaning).owner);
}

unsafe fn bound_definition(binding: u32) -> u32 {
    return binding_with_number(binding).definition;
}

// Fields of a struct or of a variant
unsafe fn fields_of(meaning: u32) -> u32 {
    return variant_fields(definition(meaning).tree);
}
