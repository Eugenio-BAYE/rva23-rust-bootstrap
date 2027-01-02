// Copyright (C) 2026 Eugenio BAYE

// From the types that are written in the source to the numbers of types: the tree of `&mut [u8]`
// becomes the type &mut [u8]

// In a value, Vec::new() does not use the default types, but Vec::<u8>::new() does
static mut IN_VALUE: bool = false;
// By tree of an impl: its type, 0 if it is not known now
static mut IMPL_TYPES: *mut u32 = 0 as *mut u32;

// The type that is written in a tree. item is the item where the tree is
unsafe fn type_from(tree_id: u32, item: u32) -> u32 {
    let node = tree(tree_id);
    let start = STACK_COUNT;
    match node.kind {
        Node::TypePath => return path_type(node.first, item),
        Node::TypeReference => {
            let target_type = type_from(child(tree_id, REFERENCE_TARGET), item);
            return type_of(TypeKind::Reference, node.flags & FLAG_MUT, target_type);
        }
        Node::TypePointer => {
            let target_type = type_from(node.first, item);
            return type_of(TypeKind::Pointer, node.flags & FLAG_MUT, target_type);
        }
        Node::TypeSlice => return type_of(TypeKind::Slice, 0, type_from(node.first, item)),
        Node::TypeArray => {
            push_type(type_from(node.first, item));
            let length = child(tree_id, ARRAY_LENGTH);
            let length_type = constant_from(length, item, primitive_type(K_USIZE));
            push_type(length_type);
            return new_type(TypeKind::Array, 0, 0, start);
        }
        Node::TypeTuple => {
            push_types(node.first, item);
            return new_type(TypeKind::Tuple, 0, 0, start);
        }
        Node::TypeParen => return type_from(node.first, item),
        Node::TypeBinder => return type_from(child(tree_id, BINDER_TYPE), item),
        Node::TypeFunction => {
            let parameters = child(tree_id, POINTER_PARAMETERS);
            let mut parameter = tree(parameters).first;
            while parameter != 0 {
                let parameter_type = type_from(child(parameter, PARAMETER_TYPE), item);
                push_type(parameter_type);
                parameter = tree(parameter).next;
            }
            push_type(result_from(tree(parameters).next, item));
            let is_unsafe = node.flags & FLAG_UNSAFE;
            let abi = abi_name(tree_id);
            return new_type(TypeKind::FunctionPointer, is_unsafe, abi, start);
        }
        Node::TypeNever => return NEVER,
        Node::TypeImpl => {
            // In the parameters of a function, it is one more parameter
            let is_parameter = node.value != 0;
            if is_parameter {
                return simple_type(TypeKind::Parameter, node.value - 1, K_IMPL);
            }
            node.other = item;
            push_own_parameters(item);
            return new_type(TypeKind::Opaque, tree_id, 0, start);
        }
        Node::TypeDyn => return dyn_type(node.first, item),
        Node::TypePattern => {
            return type_of(TypeKind::Pattern, tree_id, type_from(node.first, item))
        }
        _ => return UNKNOWN,
    }
}

unsafe fn push_types(first: u32, item: u32) {
    let mut current = first;
    while current != 0 {
        push_type(type_from(current, item));
        current = tree(current).next;
    }
}

unsafe fn result_from(tree_id: u32, item: u32) -> u32 {
    if tree(tree_id).kind == Node::Nothing {
        return UNIT;
    }
    return type_from(tree_id, item);
}

// Name of the text after extern, 0 for Rust
unsafe fn abi_name(tree_id: u32) -> u32 {
    let node = tree(tree_id);
    if node.flags & FLAG_EXTERN == 0 {
        return 0;
    }
    if node.other == 0 {
        return name_number(b"C");
    }
    let text = token_text(token(node.other as usize));
    let name = name_number(&text[1..text.len() - 1]);
    if name == name_number(b"Rust") {
        return 0;
    }
    return name;
}

fn is_type(kind: Node) -> bool {
    return kind as u32 >= Node::TypePath as u32 && kind as u32 <= Node::TypePattern as u32;
}

// wanted_type is the type of the parameter, if it is a constant and if it is known
unsafe fn argument_from(tree_id: u32, item: u32, wanted_type: u32) -> u32 {
    if is_type(tree(tree_id).kind) {
        return type_from(tree_id, item);
    }
    return constant_from(tree_id, item, wanted_type);
}

// Push the arguments of a segment for the parameters of an item, without the ones
// of the item around. The arguments that are not written have a default type, that
// can use the arguments from start. without_self is for dyn Trait: there is no Self
unsafe fn push_arguments(target: u32, segment: u32, start: usize, without_self: bool, item: u32) {
    let generics = item_generics(target);
    if generics == 0 {
        return;
    }
    let list = tree(segment).first;
    if tree(list).kind == Node::ParenArguments {
        // Fn(A, B) has one argument, the tuple (A, B)
        let tuple_start = STACK_COUNT;
        if tree(list).flags & FLAG_REST == 0 {
            let first_type = tree(tree(list).first).first;
            push_types(first_type, item);
        }
        push_type(new_type(TypeKind::Tuple, 0, 0, tuple_start));
        return;
    }
    let is_written = tree(list).kind == Node::GenericArguments;
    // The arguments are types, also in a value
    let was_in_value = IN_VALUE;
    IN_VALUE = was_in_value && !is_written;
    let mut argument: u32 = 0;
    if is_written {
        argument = tree(list).first;
    }
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind != Node::LifetimeParameter {
            while argument != 0 && tree(argument).kind == Node::Lifetime {
                argument = tree(argument).next;
            }
            let is_argument = argument != 0 && tree(argument).kind != Node::Constraint;
            if is_argument {
                let wanted_type = constant_parameter_type(parameter, target);
                push_type(argument_from(argument, item, wanted_type));
                argument = tree(argument).next;
            } else {
                push_type(default_argument(target, parameter, start, without_self));
            }
        }
        parameter = tree(parameter).next;
    }
    IN_VALUE = was_in_value;
}

// The type usize of const N: usize, 0 for a parameter that is a type
unsafe fn constant_parameter_type(parameter: u32, item: u32) -> u32 {
    if tree(parameter).kind != Node::ConstParameter {
        return 0;
    }
    return type_from(tree(parameter).first, item);
}

unsafe fn default_argument(target: u32, parameter: u32, start: usize, without_self: bool) -> u32 {
    let tree_id = child(parameter, PARAMETER_DEFAULT);
    let must_be_inferred = IN_VALUE || tree(tree_id).kind == Node::Nothing;
    if must_be_inferred {
        return UNKNOWN;
    }
    let end = STACK_COUNT;
    let default_type = if tree(parameter).kind == Node::ConstParameter {
        constant_from(tree_id, target, constant_parameter_type(parameter, target))
    } else {
        type_from(tree_id, target)
    };
    if type_(default_type).has & HAS_PARAMETER == 0 {
        return default_type;
    }
    // It uses the arguments before it, like in struct S<A, B = Vec<A>>
    if without_self {
        push_type(UNKNOWN);
    }
    let mut i = start;
    while i < end {
        push_type(*STACK.add(i));
        i += 1;
    }
    let arguments = new_type(TypeKind::Tuple, 0, 0, end);
    return replace_parameters(default_type, arguments);
}

// <T as Trait>::Name
unsafe fn qualified_type(path_tree: u32, item: u32) -> u32 {
    let base = type_from(tree(path_tree).first, item);
    let last = tree(path_tree).last;
    let mut segment = tree(last).first;
    // Count of the segments of the trait, 0 for <T>::Name
    let mut left = tree(path_tree).value;
    if left == 0 {
        return named_types(base, segment, item);
    }
    while left > 1 {
        segment = tree(segment).next;
        left -= 1;
    }
    // The last segment of the trait has its arguments
    let start = STACK_COUNT;
    let name = tree(segment).next;
    let meaning = tree(last).other;
    let trait_tree = definition(definition(meaning).parent).tree;
    push_type(base);
    push_arguments(trait_tree, segment, start, false, item);
    push_arguments(definition(meaning).tree, name, start, false, item);
    let type_id = new_type(TypeKind::Projection, meaning, 0, start);
    return named_types(type_id, tree(name).next, item);
}

// The last step that belongs to the item of the path. The steps after it are names inside a type
unsafe fn last_type_step(path_tree: u32) -> u32 {
    let mut count = children_count(path_tree);
    let mut last = tree(path_tree).first;
    while count > tree(path_tree).rest + 1 {
        last = tree(last).next;
        count -= 1;
    }
    return last;
}

// The type of a path, like Vec<u8>, Self::Item or <T as Trait>::Name
unsafe fn path_type(path_tree: u32, item: u32) -> u32 {
    if tree(path_tree).kind == Node::QualifiedPath {
        return qualified_type(path_tree, item);
    }
    let node = tree(path_tree);
    let last = last_type_step(path_tree);
    let name = tree(last).next;
    if node.value == MEANS_PARAMETER {
        return named_types(parameter_as_type(node.other), name, item);
    }
    if node.value == MEANS_SELF {
        let base = self_type(node.other);
        let is_name_in_impl = name != 0 && tree(node.other).kind == Node::Impl;
        if is_name_in_impl {
            let type_id = name_in_impl(node.other, name, item);
            if type_id != 0 {
                return named_types(type_id, tree(name).next, item);
            }
        }
        return named_types(base, name, item);
    }
    if node.value == MEANS_DEFINITION {
        return named_types(definition_type(node.other, last, item), name, item);
    }
    return UNKNOWN;
}

// Self::Name in the impl of a trait, 0 if the trait does not have this name
unsafe fn name_in_impl(impl_tree: u32, name: u32, item: u32) -> u32 {
    let trait_use_id = impl_trait(impl_tree);
    if trait_use_id == 0 {
        return 0;
    }
    let meaning = trait_name(type_(trait_use_id).subject, tree(name).value);
    if meaning == 0 {
        return 0;
    }
    return projection(climb(trait_use_id, meaning), meaning, name, item);
}

unsafe fn impl_type(tree_id: u32) -> u32 {
    let known_type = &mut *IMPL_TYPES.add(tree_id as usize);
    if *known_type == 0 {
        *known_type = type_from(child(tree_id, IMPL_TYPE), tree_id);
    }
    return *known_type;
}

// The type Self inside an item
unsafe fn self_type(tree_id: u32) -> u32 {
    let kind = tree(tree_id).kind;
    if kind == Node::Impl {
        return impl_type(tree_id);
    }
    if has_self_parameter(tree_id) {
        return simple_type(TypeKind::Parameter, 0, K_SELF_TYPE);
    }
    return own_type(tree(tree_id).other);
}

// The trait of an impl with its arguments, or 0
unsafe fn impl_trait(tree_id: u32) -> u32 {
    let name = child(tree_id, IMPL_TRAIT);
    if tree(name).kind == Node::Nothing {
        return 0;
    }
    return trait_use(tree(name).first, impl_type(tree_id), tree_id);
}

// The type that a name means, with the arguments of its segment
unsafe fn definition_type(meaning: u32, segment: u32, item: u32) -> u32 {
    let info = definition(meaning);
    let start = STACK_COUNT;
    match info.kind {
        Def::Primitive => return primitive_type(info.name),
        Def::ForeignType => return simple_type(TypeKind::Named, meaning, 0),
        Def::Struct | Def::Union | Def::Enum => {
            push_arguments(info.tree, segment, start, false, item);
            return new_type(TypeKind::Named, meaning, 0, start);
        }
        Def::TypeAlias => {
            push_arguments(info.tree, segment, start, false, item);
            let arguments = new_type(TypeKind::Tuple, 0, 0, start);
            return replace_parameters(aliased_type(info.tree), arguments);
        }
        // Also a trait without dyn
        _ => return UNKNOWN,
    }
}

// base::A::B, where A is the type of a trait
unsafe fn named_types(base: u32, first: u32, item: u32) -> u32 {
    let mut type_id = base;
    let mut step = first;
    while step != 0 {
        let trait_use_id = find_bound(type_id, tree(step).value, item);
        if trait_use_id == 0 {
            return UNKNOWN;
        }
        let name = trait_name(type_(trait_use_id).subject, tree(step).value);
        type_id = projection(trait_use_id, name, step, item);
        step = tree(step).next;
    }
    return type_id;
}

// <Self as Trait>::Name from the use of the trait
unsafe fn projection(trait_use_id: u32, meaning: u32, segment: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(trait_use_id);
    push_arguments(definition(meaning).tree, segment, start, false, item);
    return new_type(TypeKind::Projection, meaning, 0, start);
}

unsafe fn self_parameter_type(parameter: u32, item: u32) -> u32 {
    let node = tree(parameter);
    let written = child(parameter, PARAMETER_TYPE);
    if tree(written).kind != Node::Nothing {
        return type_from(written, item);
    }
    let type_id = self_type(outside_item(item));
    if node.flags & FLAG_REF != 0 {
        return type_of(TypeKind::Reference, node.flags & FLAG_MUT, type_id);
    }
    return type_id;
}

unsafe fn parameter_type(parameter: u32, item: u32) -> u32 {
    if tree(parameter).kind == Node::SelfParameter {
        return self_parameter_type(parameter, item);
    }
    return type_from(child(parameter, PARAMETER_TYPE), item);
}

// A in const NAME: A, in static NAME: A, or in the field name: A
unsafe fn written_type(item: u32) -> u32 {
    let place = match tree(item).kind {
        Node::Constant => CONSTANT_TYPE,
        Node::Static => STATIC_TYPE,
        _ => FIELD_TYPE,
    };
    return child(item, place);
}

// Type of the result, as the source of the function gives it
unsafe fn written_result(function: u32) -> u32 {
    return result_from(child(function, FUNCTION_RESULT), function);
}

// Type of a field of the struct type_id
unsafe fn type_of_field(field: u32, type_id: u32) -> u32 {
    let written = type_from(child(field, FIELD_TYPE), type_tree(type_id));
    return replace_parameters(written, type_id);
}

// B in type A = B
unsafe fn aliased_type(alias: u32) -> u32 {
    return type_from(child(alias, ALIAS_TYPE), alias);
}

unsafe fn first_parameter(function: u32) -> u32 {
    let parameters = child(function, FUNCTION_PARAMETERS);
    return tree(parameters).first;
}
