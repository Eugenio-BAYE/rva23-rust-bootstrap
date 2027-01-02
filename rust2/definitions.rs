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
    // For a macro: its number in MACROS_
    macro_number: u32,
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
        macro_number: 0,
        folder: 0,
        impl_around: 0,
    };
    return DEFINITIONS_COUNT;
}

// The list where a name is. The large numbers mix the bits, to fill all the lists
fn binding_list(module: u32, space: u32, name: u32) -> usize {
    let place = module as u64 * 4 + space as u64;
    let hash = (place * 0x9E3779B97F4A7C15) ^ (name as u64 * 0xC2B2AE3D27D4EB4F);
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
unsafe fn smallest_visibility(first: u32, second: u32) -> u32 {
    if first == 0 {
        return second;
    }
    let is_first_smaller = second == 0 || is_inside(first, second);
    if is_first_smaller {
        return first;
    }
    return second;
}

// The name of an item, which is not from an import
unsafe fn bind_item(module: u32, space: u32, name: u32, meaning: u32, visibility: u32) {
    bind(module, space, name, meaning, visibility, 0, false);
}

// The name has a meaning already. True if this changes it. A name from * never replaces another one
unsafe fn replace_binding(
    old: u32,
    meaning: u32,
    visibility: u32,
    import: u32,
    is_star: bool,
) -> bool {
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
            || smallest_visibility(binding_info.visibility, visibility) == visibility;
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

// Give a meaning to a name in a module. True if something changed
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
        return replace_binding(old, meaning, visibility, import, is_star);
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
