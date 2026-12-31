// Copyright (C) 2026 Eugenio BAYE

// Traits that the compiler gives itself, like Sized, or Copy for a tuple

// The trait of the types without UnsafeCell
static mut FREEZE_TRAIT: u32 = 0;
// Turn of the facts when there are no parameters
static mut CONCRETE_TURN: u32 = 0;

unsafe fn is_core_trait(meaning: u32) -> bool {
    return crate_of(meaning).name == K_CORE;
}

// If each part of a tuple, the items of an array, or the u32 of u32 is 0..=9, have the trait
unsafe fn solve_parts(wanted_trait: u32, type_id: u32) -> u32 {
    let mut count: u32 = 1;
    if type_(type_id).kind == TypeKind::Tuple {
        count = type_(type_id).count;
    }
    let mut answer = YES;
    let mut i: u32 = 0;
    while i < count {
        let part_use = type_of(TypeKind::TraitUse, wanted_trait, type_part(type_id, i));
        let part_answer = solve(part_use);
        if part_answer == NO {
            return NO;
        }
        if part_answer == MAYBE {
            answer = MAYBE;
        }
        i += 1;
    }
    return answer;
}

fn yes_or_no(is_true: bool) -> u32 {
    if is_true {
        return YES;
    }
    return NO;
}

// A trait that only one kind of type has
unsafe fn solve_kind(type_kind: TypeKind, wanted: TypeKind) -> u32 {
    if type_kind == TypeKind::Variable {
        return MAYBE;
    }
    return yes_or_no(type_kind == wanted);
}

// name is Copy or Clone. core has the impls for the other types
unsafe fn solve_copy(trait_use_id: u32, type_id: u32, name: u32) -> u32 {
    let type_kind = type_(type_id).kind;
    let depends_on_parts = type_kind == TypeKind::Tuple
        || type_kind == TypeKind::Pattern
        || type_kind == TypeKind::Array && name == K_DERIVE_COPY;
    if depends_on_parts {
        return solve_parts(type_(trait_use_id).subject, type_id);
    }
    let is_copied_as_is = type_kind == TypeKind::FunctionItem
        || type_kind == TypeKind::FunctionPointer
        || type_kind == TypeKind::Closure
        || type_kind == TypeKind::Never;
    if is_copied_as_is {
        return YES;
    }
    return NO_ANSWER;
}

// A slice, a dyn or a str
unsafe fn is_never_sized(type_id: u32) -> bool {
    let type_kind = type_(type_id).kind;
    return type_kind == TypeKind::Slice
        || type_kind == TypeKind::Dyn
        || is_primitive(type_id, K_STR);
}

// The answer for Send, Sync, Freeze and the others that all the types have
unsafe fn solve_auto_trait(auto_trait: u32, type_id: u32) -> u32 {
    // A parameter has only what the conditions say
    if type_(type_id).kind == TypeKind::Parameter {
        return NO;
    }
    let is_layout_known = FACTS_TURN == CONCRETE_TURN;
    let has_cell_inside =
        auto_trait == FREEZE_TRAIT && is_layout_known && layout_of(type_id).has_cell;
    return yes_or_no(!has_cell_inside);
}

// Fn(u8) -> u16, for a type that can be called
unsafe fn solve_call_trait(trait_use_id: u32, type_id: u32) -> u32 {
    let signature = function_signature(type_id);
    if signature == 0 {
        return NO_ANSWER;
    }
    let wanted_parameters = type_part(trait_use_id, USE_ARGUMENT);
    let own_parameters = type_part(signature, SIGNATURE_PARAMETERS);
    return compare_parameters(wanted_parameters, own_parameters);
}

// The traits that the compiler gives itself. NO_ANSWER if only the impls can say it
unsafe fn solve_compiler_trait(trait_use_id: u32, type_id: u32) -> u32 {
    let wanted_trait = type_(trait_use_id).subject;
    if is_auto_trait(wanted_trait) {
        return solve_auto_trait(wanted_trait, type_id);
    }
    // trait Name = A + B is true for all the types that have A and B
    if definition(wanted_trait).kind == Def::TraitAlias {
        return solve_conditions(trait_conditions(wanted_trait), trait_use_id);
    }
    if !is_core_trait(wanted_trait) {
        return NO_ANSWER;
    }
    let name = definition(wanted_trait).name;
    let type_kind = type_(type_id).kind;
    return match name {
        K_METASIZED | K_POINTEESIZED | K_DESTRUCT | K_POINTEE | K_DISCRIMINANTKIND => YES,
        K_SIZED => yes_or_no(!is_never_sized(type_id)),
        K_FNPTR => solve_kind(type_kind, TypeKind::FunctionPointer),
        K_TUPLE => solve_kind(type_kind, TypeKind::Tuple),
        K_DERIVE_COPY | K_DERIVE_CLONE => solve_copy(trait_use_id, type_id, name),
        K_FNONCE | K_FNMUT | K_FN_TRAIT => solve_call_trait(trait_use_id, type_id),
        _ => NO_ANSWER,
    };
}

// What a pointer to this type has more than its address
unsafe fn metadata_type(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let has_length = type_info.kind == TypeKind::Slice || is_primitive(type_id, K_STR);
    if has_length {
        return primitive_type(K_USIZE);
    }
    if type_info.kind == TypeKind::Dyn {
        return named_type(core_item(b"ptr", b"DynMetadata"), type_id);
    }
    let is_not_known = type_info.kind == TypeKind::Variable || has_only_bounds(type_id);
    if is_not_known {
        return 0;
    }
    if type_info.kind == TypeKind::Parameter {
        if is_sized(type_id) {
            return UNIT;
        }
        return 0;
    }
    if is_named(type_info, Def::Struct) {
        // The last field is the only one that can lack a size
        let struct_tree = definition(type_info.subject).tree;
        let last = tree(child(struct_tree, STRUCT_FIELDS)).last;
        if last != 0 {
            let written_type = type_from(child(last, FIELD_TYPE), struct_tree);
            let last_type = replace_parameters(written_type, type_id);
            return metadata_type(without_projections(last_type));
        }
    }
    return UNIT;
}

// The type of the number that says which variant a value is
unsafe fn discriminant_type(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    if is_named(type_info, Def::Enum) {
        // #[repr(i8)] gives the type
        let mut name = repr_of(type_tree(type_id)).integer;
        if name == 0 {
            name = K_ISIZE;
        }
        return primitive_type(name);
    }
    let is_not_concrete = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Parameter
        || type_info.kind == TypeKind::Projection;
    if is_not_concrete {
        return 0;
    }
    return primitive_type(K_U8);
}
