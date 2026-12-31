// Copyright (C) 2026 Eugenio BAYE

// The parameters and the result of a type that can be called

// Tuple of (tuple of the parameters, result) for a type that can be called, or 0. For
// fn(u8, u16) -> u32, it is ((u8, u16), u32)
unsafe fn function_signature(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let start = STACK_COUNT;
    if type_info.kind == TypeKind::FunctionPointer {
        // The parts of the type are the parameters, then the result
        let result_number = type_info.count - 1;
        let mut i: u32 = 0;
        while i < result_number {
            push_type(type_part(type_id, i));
            i += 1;
        }
        return new_signature(start, type_part(type_id, result_number));
    }
    if type_info.kind == TypeKind::Closure {
        push_type(type_part(type_id, SIGNATURE_PARAMETERS));
        push_type(type_part(type_id, SIGNATURE_RESULT));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    if type_info.kind != TypeKind::FunctionItem {
        return 0;
    }
    if is_constructor(type_info) {
        let result = constructor_type(type_info.subject, type_id);
        push_constructor_parameters(type_id);
        return new_signature(start, result);
    }
    push_function_parameters(type_id);
    let result = replace_parameters(written_result(type_info.subject), type_id);
    return new_signature(start, result);
}

// The types of the parameters are on STACK from start
unsafe fn new_signature(start: usize, result: u32) -> u32 {
    let parameters = new_type(TypeKind::Tuple, 0, 0, start);
    push_type(parameters);
    push_type(result);
    return new_type(TypeKind::Tuple, 0, 0, start);
}

// Some is a function whose parameters are the fields of the variant
unsafe fn push_constructor_parameters(type_id: u32) {
    let constructor = type_(type_id).subject;
    let mut field = tree(fields_of(constructor)).first;
    while field != 0 {
        let written_type = type_from(child(field, FIELD_TYPE), constructor_item(constructor));
        push_type(replace_parameters(written_type, type_id));
        field = tree(field).next;
    }
}

unsafe fn push_function_parameters(type_id: u32) {
    let function = type_(type_id).subject;
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let written_type = parameter_type(parameter, function);
        push_type(replace_parameters(written_type, type_id));
        parameter = tree(parameter).next;
    }
}

// 0 if the type cannot be called
unsafe fn result_of_call(type_id: u32) -> u32 {
    let signature = function_signature(type_id);
    if signature == 0 {
        return 0;
    }
    return type_part(signature, SIGNATURE_RESULT);
}

// Tree of the struct or enum of a Constructor
unsafe fn constructor_item(meaning: u32) -> u32 {
    let parent = definition(definition(meaning).parent);
    if parent.kind == Def::Variant {
        return definition(parent.parent).tree;
    }
    return parent.tree;
}

unsafe fn constructor_type(meaning: u32, arguments: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(arguments);
    let struct_number = tree(constructor_item(meaning)).other;
    return new_type(TypeKind::Named, struct_number, 0, start);
}
