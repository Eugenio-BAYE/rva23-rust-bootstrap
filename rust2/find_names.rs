// Copyright (C) 2026 Eugenio BAYE

// Find what a path like a::b::c is, from a module: first the name a, then b inside a...

// One name of a path. In a use, the name 0 is the :: at the start
struct Step {
    name: u32,
    token: u32,
}

static mut STEPS: *mut Step = 0 as *mut Step;
static mut STEPS_COUNT: usize = 0;

// Macros made by macro_rules, by the order in the source
struct Scope {
    name: u32,
    code: u32,
    before: u32,
}

static mut SCOPES: *mut Scope = 0 as *mut Scope;
static mut SCOPES_COUNT: u32 = 0;
static mut PRIMITIVES: [u32; 32] = [0; 32];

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
