// Copyright (C) 2026 Eugenio BAYE

// The parameters and the result of a type that can be called

// Tuple of (tuple of the parameters, result) for a type that can be called, or 0
unsafe fn function_signature(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let start = STACK_COUNT;
    if type_info.kind == TypeKind::FunctionPointer {
        let mut i: u32 = 0;
        while i + 1 < type_info.count {
            push_type(type_part(type_id, i));
            i += 1;
        }
        let parameters = new_type(TypeKind::Tuple, 0, 0, start);
        push_type(parameters);
        push_type(type_part(type_id, type_info.count - 1));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    if type_info.kind == TypeKind::Closure {
        push_type(type_part(type_id, SIGNATURE_PARAMETERS));
        push_type(type_part(type_id, SIGNATURE_RESULT));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    if type_info.kind == TypeKind::FunctionItem {
        let mut result = UNKNOWN;
        if is_constructor(type_info) {
            result = constructor_type(type_info.subject, type_id);
            let mut field = tree(fields_of(type_info.subject)).first;
            while field != 0 {
                let written = type_from(
                    child(field, FIELD_TYPE),
                    constructor_item(type_info.subject),
                );
                push_type(replace_parameters(written, type_id));
                field = tree(field).next;
            }
        } else {
            let mut parameter = first_parameter(type_info.subject);
            while parameter != 0 {
                push_type(replace_parameters(
                    parameter_type(parameter, type_info.subject),
                    type_id,
                ));
                parameter = tree(parameter).next;
            }
            result = replace_parameters(written_result(type_info.subject), type_id);
        }
        let parameters = new_type(TypeKind::Tuple, 0, 0, start);
        push_type(parameters);
        push_type(result);
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    return 0;
}

// Tree of the struct or enum of a Constructor
unsafe fn constructor_item(meaning: u32) -> u32 {
    let parent = definition(definition(meaning).parent);
    return if parent.kind == Def::Variant {
        definition(parent.parent).tree
    } else {
        parent.tree
    };
}

unsafe fn constructor_type(meaning: u32, arguments: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(arguments);
    let struct_number = tree(constructor_item(meaning)).other;
    return new_type(TypeKind::Named, struct_number, 0, start);
}
