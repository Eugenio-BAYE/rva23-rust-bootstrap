// Copyright (C) 2026 Eugenio BAYE

// Which trait gives the name in T::Name. In `fn f<T: Iterator>(a: T::Item)`, Item comes from the
// bound T: Iterator

unsafe fn is_trait(meaning: u32) -> bool {
    return definition(meaning).kind == Def::Trait || definition(meaning).kind == Def::TraitAlias;
}

// The Path of a bound, or 0 for a lifetime. A path can have the kind QualifiedPath,
// but not in a bound
unsafe fn bound_path(bound: u32) -> u32 {
    let is_not_required =
        tree(bound).kind != Node::TraitBound || tree(bound).flags & (FLAG_MAYBE | FLAG_NOT) != 0;
    if is_not_required {
        return 0;
    }
    return child(bound, BOUND_PATH);
}

// Like Send, a trait that the compiler gives to a type when all its parts have it
unsafe fn is_auto_trait(meaning: u32) -> bool {
    let trait_tree = definition(meaning).tree;
    return tree(trait_tree).flags & FLAG_AUTO != 0;
}

unsafe fn is_self_path(tree_id: u32) -> bool {
    let is_other_type =
        tree(tree_id).kind != Node::TypePath || tree(tree(tree_id).first).kind != Node::Path;
    if is_other_type {
        return false;
    }
    let path = tree(tree(tree_id).first);
    return path.value == MEANS_SELF && path.rest == 0;
}

// The type Name of a trait or of the traits that it needs, or 0
unsafe fn trait_name(meaning: u32, name: u32) -> u32 {
    let binding = find_binding(meaning, TYPES, name);
    if binding != 0 {
        return bound_definition(binding);
    }
    let tree_id = definition(meaning).tree;
    let found = bounds_name(child(tree_id, TRAIT_BOUNDS), name);
    if found != 0 {
        return found;
    }
    let mut predicate = tree(child(tree_id, TRAIT_WHERE)).first;
    while predicate != 0 {
        let is_about_self = is_self_path(child(predicate, PREDICATE_TYPE));
        if is_about_self {
            let found = bounds_name(child(predicate, PREDICATE_BOUNDS), name);
            if found != 0 {
                return found;
            }
        }
        predicate = tree(predicate).next;
    }
    return 0;
}

// The same for the traits in Bounds
unsafe fn bounds_name(bounds: u32, name: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        if path != 0 {
            let found = trait_name(tree(path).other, name);
            if found != 0 {
                return found;
            }
        }
        bound = tree(bound).next;
    }
    return 0;
}

// The trait of a path with its arguments. self_type is 0 in dyn Trait
unsafe fn trait_use(path: u32, self_type: u32, item: u32) -> u32 {
    let start = STACK_COUNT;
    let meaning = tree(path).other;
    if self_type != 0 {
        push_type(self_type);
    }
    push_arguments(
        definition(meaning).tree,
        tree(path).last,
        start,
        self_type == 0,
        item,
    );
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// The trait, with the first ones of these arguments
unsafe fn use_of_trait(trait_tree: u32, arguments: u32) -> u32 {
    let start = STACK_COUNT;
    let count = parameters_count(trait_tree);
    let mut i: u32 = 0;
    while i < count {
        push_type(type_part(arguments, i));
        i += 1;
    }
    return new_type(TypeKind::TraitUse, tree(trait_tree).other, 0, start);
}

// From the use of a trait, find the one that defines a name: from T: Ord, a name of Eq is in T: Eq
unsafe fn climb(trait_use_id: u32, meaning: u32) -> u32 {
    let wanted = definition(meaning).parent;
    if type_(trait_use_id).subject == wanted {
        return trait_use_id;
    }
    let tree_id = definition(type_(trait_use_id).subject).tree;
    let mut found = climb_bounds(child(tree_id, TRAIT_BOUNDS), trait_use_id, meaning);
    let mut predicate = tree(child(tree_id, TRAIT_WHERE)).first;
    while predicate != 0 && found == 0 {
        let is_about_self = is_self_path(child(predicate, PREDICATE_TYPE));
        if is_about_self {
            found = climb_bounds(child(predicate, PREDICATE_BOUNDS), trait_use_id, meaning);
        }
        predicate = tree(predicate).next;
    }
    return found;
}

unsafe fn climb_bounds(bounds: u32, trait_use_id: u32, meaning: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        let is_bound_of_trait =
            path != 0 && trait_name(tree(path).other, definition(meaning).name) == meaning;
        if is_bound_of_trait {
            let tree_id = definition(type_(trait_use_id).subject).tree;
            let self_type = simple_type(TypeKind::Parameter, 0, K_SELF_TYPE);
            let bound_use = trait_use(path, self_type, tree_id);
            return climb(replace_parameters(bound_use, trait_use_id), meaning);
        }
        bound = tree(bound).next;
    }
    return 0;
}

// The trait that gives the name in T::Name, from the bounds that are true in an item
unsafe fn find_bound(type_id: u32, name: u32, item: u32) -> u32 {
    let type_kind = type_(type_id).kind;
    let mut owner = item;
    while owner != 0 {
        let trait_use_id = item_bound(type_id, name, owner);
        if trait_use_id != 0 {
            return trait_use_id;
        }
        owner = outside_item(owner);
    }
    if type_kind == TypeKind::Projection {
        // type Name: Trait
        let info = definition(type_(type_id).subject);
        let own = own_projection(type_(type_id).subject);
        let trait_use_id = bounds_with(child(info.tree, ALIAS_BOUNDS), own, name, info.tree);
        if trait_use_id != 0 {
            return replace_parameters(trait_use_id, type_id);
        }
    }
    if type_kind == TypeKind::Opaque {
        let bounds = tree(type_(type_id).subject).first;
        return bounds_with(bounds, type_id, name, item);
    }
    return 0;
}

unsafe fn own_projection(meaning: u32) -> u32 {
    let start = STACK_COUNT;
    push_own_parameters(definition(meaning).tree);
    return new_type(TypeKind::Projection, meaning, 0, start);
}

unsafe fn bounds_with(bounds: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let path = bound_path(bound);
        if path != 0 {
            let meaning = trait_name(tree(path).other, name);
            if meaning != 0 {
                return climb(trait_use(path, type_id, item), meaning);
            }
        }
        bound = tree(bound).next;
    }
    return 0;
}

// In <T: Bounds>
unsafe fn generics_bound(generics: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        let is_bound_of_name = tree(parameter).kind == Node::TypeParameter
            && tree(parameter).other == type_(type_id).subject;
        if is_bound_of_name {
            let trait_use_id = bounds_with(tree(parameter).first, type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        parameter = tree(parameter).next;
    }
    return 0;
}

// In where T: Bounds
unsafe fn where_bound(clause: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let mut predicate = tree(clause).first;
    while predicate != 0 {
        let is_bound_of_type = can_be(child(predicate, PREDICATE_TYPE), type_id)
            && type_from(child(predicate, PREDICATE_TYPE), item) == type_id;
        if is_bound_of_type {
            let trait_use_id = bounds_with(child(predicate, PREDICATE_BOUNDS), type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        predicate = tree(predicate).next;
    }
    return 0;
}

// The same, only from the bounds that are written in this item
unsafe fn item_bound(type_id: u32, name: u32, item: u32) -> u32 {
    let generics = item_generics(item);
    if generics == 0 {
        return 0;
    }
    if type_(type_id).kind == TypeKind::Parameter {
        let trait_use_id = parameter_bound(generics, type_id, name, item);
        if trait_use_id != 0 {
            return trait_use_id;
        }
    }
    let mut clause = tree(item).first;
    while clause != 0 {
        if tree(clause).kind == Node::Where {
            let trait_use_id = where_bound(clause, type_id, name, item);
            if trait_use_id != 0 {
                return trait_use_id;
            }
        }
        clause = tree(clause).next;
    }
    return 0;
}

unsafe fn parameter_bound(generics: u32, type_id: u32, name: u32, item: u32) -> u32 {
    let kind = tree(item).kind;
    let is_self_in_trait = kind == Node::Trait && type_(type_id).subject == 0;
    if is_self_in_trait {
        let own_trait = tree(item).other;
        let meaning = trait_name(own_trait, name);
        if meaning != 0 {
            let start = STACK_COUNT;
            push_own_parameters(item);
            let own_use = new_type(TypeKind::TraitUse, own_trait, 0, start);
            return climb(own_use, meaning);
        }
    }
    let trait_use_id = generics_bound(generics, type_id, name, item);
    if trait_use_id != 0 {
        return trait_use_id;
    }
    let is_impl_parameter = kind == Node::Function && type_(type_id).detail == K_IMPL;
    if is_impl_parameter {
        return impl_bound(child(item, FUNCTION_PARAMETERS), type_id, name, item);
    }
    return 0;
}

// In f(a: impl Bounds)
unsafe fn impl_bound(tree_id: u32, wanted: u32, name: u32, item: u32) -> u32 {
    let is_wanted =
        tree(tree_id).kind == Node::TypeImpl && tree(tree_id).value == type_(wanted).subject + 1;
    if is_wanted {
        return bounds_with(tree(tree_id).first, wanted, name, item);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        let trait_use_id = impl_bound(current, wanted, name, item);
        if trait_use_id != 0 {
            return trait_use_id;
        }
        current = tree(current).next;
    }
    return 0;
}

// If the type in "where Type: Bounds" can be this one, only from its tree. To know T::A, the
// bounds of T are needed, and the search must not start again with T::A
unsafe fn can_be(bounded_tree: u32, type_id: u32) -> bool {
    let type_info = type_(type_id);
    let is_parameter = type_info.kind == TypeKind::Parameter;
    let is_projection = type_info.kind == TypeKind::Projection;
    if tree(bounded_tree).kind != Node::TypePath {
        return !is_parameter && !is_projection && is_type(tree(bounded_tree).kind);
    }
    let path = tree(tree(bounded_tree).first);
    let is_qualified = path.kind == Node::QualifiedPath;
    // T::A, not T
    let is_long = is_qualified || path.rest > 0;
    let is_named_type = !is_long
        && (is_path_to(path, Def::Struct)
            || is_path_to(path, Def::Enum)
            || is_path_to(path, Def::Union));
    if is_named_type {
        return type_info.kind == TypeKind::Named && type_info.subject == path.other;
    }
    let are_both_names = is_projection && is_long;
    if are_both_names {
        return is_qualified || tree(path.last).value == definition(type_info.subject).name;
    }
    return !is_long;
}
