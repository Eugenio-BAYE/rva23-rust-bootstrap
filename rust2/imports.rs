// Copyright (C) 2026 Eugenio BAYE

// The names that use gives to a module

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
static mut IMPORTS: *mut Import = 0 as *mut Import;
static mut IMPORTS_COUNT: u32 = 0;
// The ones before are finished, for a block
static mut IMPORTS_DONE: u32 = 0;

unsafe fn first_unnamed_import_of(module: u32) -> u32 {
    return *UNNAMED.add(module as usize);
}

unsafe fn set_first_unnamed_import_of(module: u32, value: u32) {
    *UNNAMED.add(module as usize) = value;
}

unsafe fn import_with_number<'a>(number: u32) -> &'a mut Import {
    return &mut *IMPORTS.add(number as usize);
}

// What the path of an import means, 0 if it is not found
unsafe fn find_import(import_info: &Import, space: u32) -> u32 {
    let first = import_info.first;
    let end = import_info.end;
    return find_path(
        first,
        end,
        import_info.module,
        space,
        import_info.scope,
        true,
    );
}

// use a::*: take the names of a that this module can see. The result is true if there is a
// new one
unsafe fn resolve_star(import: u32, import_info: &Import) -> bool {
    let meaning = find_import(import_info, TYPES);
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
            let visibility = smallest_visibility(import_info.visibility, binding_info.visibility);
            changed |= bind(
                import_info.module,
                binding_info.space,
                binding_info.name,
                binding_info.definition,
                visibility,
                import,
                true,
            );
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
        return resolve_unnamed_import(import, import_info);
    }
    // use a::{self} takes the module a, but not a function or a macro with the same name
    let is_module_only = step_with_number(import_info.end - 1).name == K_SELF;
    if is_module_only {
        return resolve_import_in(TYPES, import, import_info);
    }
    let has_new_type = resolve_import_in(TYPES, import, import_info);
    let has_new_value = resolve_import_in(VALUES, import, import_info);
    let has_new_macro = resolve_import_in(MACROS, import, import_info);
    return has_new_type || has_new_value || has_new_macro;
}

// use a::b as _: a trait whose methods can be called, but which has no name here
unsafe fn resolve_unnamed_import(import: u32, import_info: &mut Import) -> bool {
    if import_info.definition != 0 {
        return false;
    }
    import_info.definition = find_import(import_info, TYPES);
    if import_info.definition == 0 {
        return false;
    }
    import_info.after = first_unnamed_import_of(import_info.module);
    set_first_unnamed_import_of(import_info.module, import);
    return true;
}

// use a::b, for the type b, the value b or the macro b
unsafe fn resolve_import_in(space: u32, import: u32, import_info: &Import) -> bool {
    let meaning = find_import(import_info, space);
    if meaning == 0 {
        return false;
    }
    let module = import_info.module;
    let name = import_info.name;
    let old = find_binding(module, space, name);
    // use a::b in a module that has its own b: the import found itself
    let has_own_name =
        old != 0 && !binding_with_number(old).is_star && binding_with_number(old).import != import;
    if has_own_name {
        return false;
    }
    return bind(
        module,
        space,
        name,
        meaning,
        import_info.visibility,
        import,
        false,
    );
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
