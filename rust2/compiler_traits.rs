// Copyright (C) 2026 Eugenio BAYE

// Traits that the compiler gives itself, like Sized, or Copy for a tuple

static mut FREEZE_TRAIT: u32 = 0;
// Turn of the facts when there are no parameters
static mut CONCRETE_TURN: u32 = 0;

unsafe fn is_core_trait(meaning: u32) -> bool {
    return crate_of(meaning).name == K_CORE;
}

// If each part of a tuple, the items of an array, or the u32 of u32 is 0..=9, have the trait
unsafe fn solve_parts(meaning: u32, type_id: u32) -> u32 {
    let mut i: u32 = 0;
    let count = if type_(type_id).kind == TypeKind::Tuple {
        type_(type_id).count
    } else {
        1
    };
    let mut answer = YES;
    while i < count {
        let of_part = type_of(TypeKind::TraitUse, meaning, type_part(type_id, i));
        let one = solve(of_part);
        if one == NO {
            return NO;
        }
        if one == MAYBE {
            answer = MAYBE;
        }
        i += 1;
    }
    return answer;
}

// A trait that only one kind of type has
unsafe fn solve_kind(type_kind: TypeKind, wanted: TypeKind) -> u32 {
    if type_kind == TypeKind::Variable {
        return MAYBE;
    }
    return if type_kind == wanted { YES } else { NO };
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

// The traits that the compiler gives itself. NO_ANSWER if only the impls can say it
unsafe fn solve_compiler_trait(trait_use_id: u32, type_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    if is_auto_trait(meaning) {
        // A parameter has only what the conditions say
        if type_(type_id).kind == TypeKind::Parameter {
            return NO;
        }
        let has_cell_inside =
            meaning == FREEZE_TRAIT && FACTS_TURN == CONCRETE_TURN && layout_of(type_id).has_cell;
        return if has_cell_inside { NO } else { YES };
    }
    // trait Name = A + B is true for all the types that have A and B
    if definition(meaning).kind == Def::TraitAlias {
        return solve_conditions(trait_conditions(meaning), trait_use_id);
    }
    if !is_core_trait(meaning) {
        return NO_ANSWER;
    }
    let name = definition(meaning).name;
    let type_kind = type_(type_id).kind;
    let is_always_true = name == K_METASIZED
        || name == K_POINTEESIZED
        || name == K_DESTRUCT
        || name == K_POINTEE
        || name == K_DISCRIMINANTKIND;
    if is_always_true {
        return YES;
    }
    if name == K_SIZED {
        let has_no_size = type_kind == TypeKind::Slice
            || type_kind == TypeKind::Dyn
            || type_kind == TypeKind::Primitive && type_(type_id).subject == K_STR;
        return if has_no_size { NO } else { YES };
    }
    if name == K_FNPTR {
        return solve_kind(type_kind, TypeKind::FunctionPointer);
    }
    if name == K_TUPLE {
        return solve_kind(type_kind, TypeKind::Tuple);
    }
    let is_copy_or_clone = name == K_DERIVE_COPY || name == K_DERIVE_CLONE;
    if is_copy_or_clone {
        return solve_copy(trait_use_id, type_id, name);
    }
    let is_call_trait = name == K_FNONCE || name == K_FNMUT || name == K_FN_TRAIT;
    if is_call_trait {
        let signature = function_signature(type_id);
        if signature == 0 {
            return NO_ANSWER;
        }
        return compare_parameters(
            type_part(trait_use_id, USE_ARGUMENT),
            type_part(signature, SIGNATURE_PARAMETERS),
        );
    }
    return NO_ANSWER;
}

// What a pointer to this type has more than its address
unsafe fn metadata_type(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let has_length = type_info.kind == TypeKind::Slice
        || type_info.kind == TypeKind::Primitive && type_info.subject == K_STR;
    if has_length {
        return primitive_type(K_USIZE);
    }
    if type_info.kind == TypeKind::Dyn {
        return named_type(core_item(b"ptr", b"DynMetadata"), type_id);
    }
    let is_not_known = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Projection
        || type_info.kind == TypeKind::Opaque;
    if is_not_known {
        return 0;
    }
    if type_info.kind == TypeKind::Parameter {
        return if is_sized(type_id) { UNIT } else { 0 };
    }
    if is_named(type_info, Def::Struct) {
        let struct_tree = definition(type_info.subject).tree;
        let last = tree(child(struct_tree, STRUCT_FIELDS)).last;
        if last != 0 {
            let last_type = type_from(child(last, FIELD_TYPE), definition(type_info.subject).tree);
            return metadata_type(without_projections(replace_parameters(last_type, type_id)));
        }
    }
    return UNIT;
}

unsafe fn discriminant_type(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    if is_named(type_info, Def::Enum) {
        // #[repr(i8)] gives the type
        let written = repr_of(type_tree(type_id)).integer;
        return primitive_type(if written == 0 { K_ISIZE } else { written });
    }
    let is_not_concrete = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Parameter
        || type_info.kind == TypeKind::Projection;
    return if is_not_concrete {
        0
    } else {
        primitive_type(K_U8)
    };
}
