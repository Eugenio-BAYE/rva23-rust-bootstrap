// Copyright (C) 2026 Eugenio BAYE

// The parameters of the items: T in struct Vec<T>. An item is known by its tree. In its Generics,
// other is the impl or trait around, value is the place of the first parameter and rest is the
// count of parameters with the ones around

unsafe fn has_generics(kind: Node) -> bool {
    return match kind {
        Node::Function
        | Node::Constant
        | Node::TypeAlias
        | Node::Struct
        | Node::Union
        | Node::Enum
        | Node::Trait
        | Node::TraitAlias
        | Node::Impl => true,
        _ => false,
    };
}

// Generics of an item, or 0
unsafe fn item_generics(item: u32) -> u32 {
    let is_field = item != 0 && tree(item).kind == Node::Field;
    if is_field {
        return item_generics(tree(item).rest);
    }
    let can_have_generics = item != 0 && has_generics(tree(item).kind);
    return if can_have_generics {
        child(item, ITEM_GENERICS)
    } else {
        0
    };
}

unsafe fn outside_item(item: u32) -> u32 {
    let generics = item_generics(item);
    return if generics == 0 {
        0
    } else {
        tree(generics).other
    };
}

unsafe fn parameters_count(item: u32) -> u32 {
    let generics = item_generics(item);
    return if generics == 0 {
        0
    } else {
        tree(generics).rest
    };
}

// Value of a constant or of a static, default value of a field, or 0
unsafe fn constant_value(tree_id: u32) -> u32 {
    let place = match tree(tree_id).kind {
        Node::Constant => CONSTANT_VALUE,
        Node::Static => STATIC_VALUE,
        Node::Field => FIELD_DEFAULT,
        _ => return 0,
    };
    let value_tree = child(tree_id, place);
    return if tree(value_tree).kind == Node::Nothing {
        0
    } else {
        value_tree
    };
}

// Write in each field of a type which type has it
unsafe fn link_fields(tree_id: u32, item: u32) {
    let mut current = tree(tree_id).first;
    while current != 0 {
        let kind = tree(current).kind;
        if kind == Node::Field {
            tree(current).rest = item;
        }
        let has_fields = kind == Node::Fields || kind == Node::Variant;
        if has_fields {
            link_fields(current, item);
        }
        current = tree(current).next;
    }
}

// owner is the impl or the trait of the item t, or 0. impl_around is the closest one,
// also when t is inside a function
unsafe fn number_items(tree_id: u32, owner: u32, impl_around: u32) {
    let kind = tree(tree_id).kind;
    let mut inside: u32 = 0;
    let mut closest = impl_around;
    if has_generics(kind) {
        number_parameters(tree_id, owner);
        let has_own_items = kind == Node::Impl || kind == Node::Trait;
        if has_own_items {
            inside = tree_id;
            closest = tree_id;
        }
        if kind == Node::Trait {
            add_members(tree_id, tree_id);
        }
        let is_type = kind == Node::Struct || kind == Node::Union || kind == Node::Enum;
        if is_type {
            link_fields(tree_id, tree_id);
        }
        if kind == Node::Impl {
            *IMPL_TREES.add(IMPL_TREES_COUNT as usize) = tree_id;
            IMPL_TREES_COUNT += 1;
        }
        let has_body =
            kind == Node::Function && tree(child(tree_id, FUNCTION_BODY)).kind == Node::Block;
        if has_body {
            *FUNCTIONS.add(FUNCTIONS_COUNT as usize) = tree_id;
            FUNCTIONS_COUNT += 1;
        }
    }
    if constant_value(tree_id) != 0 {
        *CONSTANTS.add(CONSTANTS_COUNT as usize) = tree_id;
        CONSTANTS_COUNT += 1;
    }
    if kind == Node::Items {
        inside = owner;
    }
    let block_module = if kind == Node::Block {
        tree(tree_id).other
    } else {
        0
    };
    if block_module != 0 {
        definition(block_module).impl_around = impl_around;
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        number_items(current, inside, closest);
        current = tree(current).next;
    }
}

unsafe fn number_parameters(item: u32, owner: u32) {
    let generics = child(item, ITEM_GENERICS);
    let mut number = parameters_count(owner);
    // Self
    let has_self = tree(item).kind == Node::Trait || tree(item).kind == Node::TraitAlias;
    if has_self {
        number += 1;
    }
    tree(generics).other = owner;
    tree(generics).value = number;
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            tree(parameter).other = number;
            number += 1;
        }
        parameter = tree(parameter).next;
    }
    if tree(item).kind == Node::Function {
        number = number_impl(child(item, FUNCTION_PARAMETERS), number);
    }
    tree(generics).rest = number;
}

// impl Trait in the parameters of a function is one more parameter. The value of
// the TypeImpl is its place + 1
unsafe fn number_impl(tree_id: u32, first: u32) -> u32 {
    let mut number = first;
    if tree(tree_id).kind == Node::TypeImpl {
        number += 1;
        tree(tree_id).value = number;
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        number = number_impl(current, number);
        current = tree(current).next;
    }
    return number;
}

// The type T, for the parameter T in the source
unsafe fn parameter_as_type(parameter: u32) -> u32 {
    return simple_type(
        TypeKind::Parameter,
        tree(parameter).other,
        tree(parameter).value,
    );
}

// The parameters themselves, as arguments
unsafe fn push_own_parameters(item: u32) {
    let generics = item_generics(item);
    if generics == 0 {
        return;
    }
    push_own_parameters(tree(generics).other);
    let kind = tree(item).kind;
    let has_self = kind == Node::Trait || kind == Node::TraitAlias;
    if has_self {
        push_type(simple_type(TypeKind::Parameter, 0, K_SELF_TYPE));
    }
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            push_type(parameter_as_type(parameter));
        }
        parameter = tree(parameter).next;
    }
    if kind == Node::Function {
        push_impl_parameters(child(item, FUNCTION_PARAMETERS));
    }
}

unsafe fn push_impl_parameters(tree_id: u32) {
    if tree(tree_id).kind == Node::TypeImpl {
        let hidden_parameter = simple_type(TypeKind::Parameter, tree(tree_id).value - 1, K_IMPL);
        push_type(hidden_parameter);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        push_impl_parameters(current);
        current = tree(current).next;
    }
}

// A Tuple with the parameters of an item
unsafe fn own_parameters(item: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(item);
    return new_type(TypeKind::Tuple, 0, 0, start);
}

// Type of a struct, union or enum in its own code
unsafe fn own_type(meaning: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(definition(meaning).tree);
    return new_type(TypeKind::Named, meaning, 0, start);
}

// If a type has the parameter with this number, that replace would change
unsafe fn uses_parameter(type_id: u32, number: u32) -> bool {
    if type_(type_id).has & HAS_PARAMETER == 0 {
        return false;
    }
    if type_(type_id).kind == TypeKind::Parameter {
        return type_(type_id).subject == number;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if uses_parameter(type_part(type_id, i), number) {
            return true;
        }
        i += 1;
    }
    return false;
}

// Replace the parameters: the one of place n is the part n of arguments
unsafe fn replace_parameters(type_id: u32, arguments: u32) -> u32 {
    if type_(type_id).has & HAS_PARAMETER == 0 {
        return type_id;
    }
    let type_kind = type_(type_id).kind;
    let old = type_(type_id).subject;
    if type_kind == TypeKind::Parameter {
        return if old < type_(arguments).count {
            type_part(arguments, old)
        } else {
            type_id
        };
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(replace_parameters(type_part(type_id, i), arguments));
        i += 1;
    }
    return new_type(type_kind, old, type_(type_id).detail, start);
}
