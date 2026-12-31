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
