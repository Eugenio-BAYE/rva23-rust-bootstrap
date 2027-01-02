// Copyright (C) 2026 Eugenio BAYE

// The constants in types, like 3 in [u8; 3]: a number, a parameter, or a value that is not
// computed yet

// Part of a wide number
const UPPER_NUMBER: u32 = 0;
const LARGEST_I8: u64 = 127;
// Type of a constant when the source does not say it
const NOT_WRITTEN: u32 = 0;
// The sum and the product of two numbers up to this one have at most 63 bits
const SMALL_NUMBER: u64 = 0x7fffffff;

// A number has no sign here: -1_i8 is 255
unsafe fn number_type(low: u64) -> u32 {
    return simple_type(TypeKind::Number, low as u32, (low >> 32) as u32);
}

// If the upper 64 bits of a u128 or of an i128 are not 0, they are a part of the type
unsafe fn wide_number(low: u64, high: u64) -> u32 {
    if high == 0 {
        return number_type(low);
    }
    let start = STACK_COUNT;
    push_type(number_type(high));
    return new_type(TypeKind::Number, low as u32, (low >> 32) as u32, start);
}

// -value in a type that has size bytes
unsafe fn negative_number(value: u64, size: u64) -> u32 {
    let low = 0 - value;
    if size < 8 {
        return number_type(low & largest_number(size));
    }
    let has_upper_bits = size == 16 && value != 0;
    if has_upper_bits {
        return wide_number(low, ALL_BITS);
    }
    return number_type(low);
}

fn is_signed_name(name: u32) -> bool {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE => true,
        _ => false,
    };
}

unsafe fn is_integer_type(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Primitive && is_integer_name(type_(type_id).subject);
}

unsafe fn is_negative_number(constant: u32, type_id: u32) -> bool {
    if !is_integer_type(type_id) {
        return false;
    }
    let name = type_(type_id).subject;
    let signed_number = with_sign(number_value(constant), primitive_size(name)) as i64;
    return is_signed_name(name) && signed_number < 0;
}

// The type that the source gives to a value, NOT_WRITTEN if only its use says it
unsafe fn written_type_of_constant(value_tree: u32, item: u32) -> u32 {
    let node = tree(value_tree);
    if node.kind == Node::Paren || node.kind == Node::Unary {
        return written_type_of_constant(node.first, item);
    }
    if node.kind == Node::Cast {
        return type_from(child(value_tree, CAST_TYPE), item);
    }
    if node.kind == Node::Binary {
        let left_type = written_type_of_constant(node.first, item);
        if left_type != NOT_WRITTEN {
            return left_type;
        }
        return written_type_of_constant(child(value_tree, RIGHT_VALUE), item);
    }
    let is_constant = node.kind == Node::ValuePath && is_path_to(tree(node.first), Def::Constant);
    if is_constant {
        let constant = definition(tree(node.first).other).tree;
        return type_from(written_type(constant), constant);
    }
    return NOT_WRITTEN;
}

// constant as new_type: -1_i8 as i64 gets the upper bits of a negative number, and 257 as u8 is 1
unsafe fn number_after_cast(constant: u32, old_type: u32, new_type: u32) -> u32 {
    let new_size = primitive_size(type_(new_type).subject);
    if is_negative_number(constant, old_type) {
        let old_size = primitive_size(type_(old_type).subject);
        let opposite = 0 - with_sign(number_value(constant), old_size);
        return negative_number(opposite, new_size);
    }
    return number_type(number_value(constant) & largest_number(new_size));
}

// 0 if this operator is not done here, or if the result depends on the size of the numbers
unsafe fn computed_number(operator: u32, left: u64, right: u64) -> u32 {
    let is_small = left <= SMALL_NUMBER && right <= SMALL_NUMBER;
    if !is_small {
        return 0;
    }
    if operator == operator_made_of(b'+', 0, 0) {
        return number_type(left + right);
    }
    if operator == operator_made_of(b'*', 0, 0) {
        return number_type(left * right);
    }
    let is_positive_difference = operator == operator_made_of(b'-', 0, 0) && left >= right;
    if is_positive_difference {
        return number_type(left - right);
    }
    let is_possible_division = operator == operator_made_of(b'/', 0, 0) && right != 0;
    if is_possible_division {
        return number_type(left / right);
    }
    let is_short_shift = operator == operator_made_of(b'<', b'<', 0) && right < 32;
    if is_short_shift {
        return number_type(left << right);
    }
    return 0;
}

// The size in size_of::<u32>(), 0 if it is another call or a type with fields
unsafe fn size_of_call(call: u32, item: u32) -> u64 {
    let function = tree(tree(call).first);
    if function.kind != Node::ValuePath {
        return 0;
    }
    let path = tree(function.first);
    if !is_path_to(path, Def::Function) {
        return 0;
    }
    let is_size_of =
        is_core_trait(path.other) && same_text(definition_name(path.other), b"size_of");
    let arguments = tree(path.last).first;
    let has_type = is_size_of && tree(arguments).kind == Node::GenericArguments;
    if !has_type {
        return 0;
    }
    let type_id = type_from(tree(arguments).first, item);
    if type_(type_id).kind == TypeKind::Primitive {
        return primitive_size(type_(type_id).subject);
    }
    return 0;
}

// If a number that is not negative stays the same after "as" with this type
unsafe fn fits_everywhere(constant: u32, cast_type: u32, item: u32) -> bool {
    let to_type = type_from(cast_type, item);
    let is_large_type =
        type_(to_type).kind == TypeKind::Primitive && primitive_size(type_(to_type).subject) >= 8;
    let is_small_number = is_short_number(constant) && number_value(constant) <= LARGEST_I8;
    return is_small_number || is_large_type;
}

// The result of an operator between two constants, 0 if it is not known now
unsafe fn constant_operation(value_tree: u32, item: u32, wanted_type: u32) -> u32 {
    let node = tree(value_tree);
    let left_value = constant_from(node.first, item, wanted_type);
    let right_value = constant_from(child(value_tree, RIGHT_VALUE), item, wanted_type);
    let are_numbers = is_short_number(left_value) && is_short_number(right_value);
    if !are_numbers {
        return 0;
    }
    let has_negative_number =
        is_negative_number(left_value, wanted_type) || is_negative_number(right_value, wanted_type);
    if has_negative_number {
        return 0;
    }
    let left = number_value(left_value);
    let right = number_value(right_value);
    return computed_number(node.value, left, right);
}

// A constant in a type. wanted_type is its type, 0 if nothing says it
unsafe fn constant_from(value_tree: u32, item: u32, wanted_type: u32) -> u32 {
    let node = tree(value_tree);
    match node.kind {
        Node::Paren => return constant_from(node.first, item, wanted_type),
        Node::Literal => {
            let token_info = token(node.value as usize);
            if token_info.kind == TokenKind::Integer {
                let value = integer_value(token_text(token_info));
                return wide_number(value.low, value.high);
            }
            if token_info.kind == TokenKind::Name {
                return number_type((token_info.value == K_TRUE) as u64);
            }
        }
        Node::BlockValue | Node::ConstBlock | Node::Block => {
            let inside = node.first;
            let is_only_value = inside != 0 && tree(inside).next == 0 && node.other == 0;
            if is_only_value {
                return constant_from(inside, item, wanted_type);
            }
        }
        Node::StatementValue => return constant_from(node.first, item, wanted_type),
        Node::Cast => {
            let inside_type = written_type_of_constant(node.first, item);
            let new_type = type_from(child(value_tree, CAST_TYPE), item);
            let inside_value = constant_from(node.first, item, inside_type);
            let has_known_types = is_integer_type(inside_type) && is_integer_type(new_type);
            let can_cast = has_known_types && is_short_number(inside_value);
            if can_cast {
                return number_after_cast(inside_value, inside_type, new_type);
            }
            let is_number = type_(inside_value).kind == TypeKind::Number;
            let is_the_same_after =
                is_number && fits_everywhere(inside_value, child(value_tree, CAST_TYPE), item);
            if is_the_same_after {
                return inside_value;
            }
        }
        Node::Unary => {
            let inside_value = constant_from(node.first, item, wanted_type);
            let is_negative_number = node.value == operator_made_of(b'-', 0, 0)
                && is_short_number(inside_value)
                && type_(wanted_type).kind == TypeKind::Primitive;
            if is_negative_number {
                let size = primitive_size(type_(wanted_type).subject);
                return negative_number(number_value(inside_value), size);
            }
        }
        Node::Binary => {
            let result = constant_operation(value_tree, item, wanted_type);
            if result != 0 {
                return result;
            }
        }
        Node::ValuePath => {
            let path = tree(node.first);
            if is_parameter_path(path) {
                return parameter_as_type(path.other);
            }
            if is_path_to(path, Def::Constant) {
                let constant = definition(path.other).tree;
                let constant_type = type_from(written_type(constant), constant);
                return constant_from(child(constant, CONSTANT_VALUE), constant, constant_type);
            }
        }
        Node::Call => {
            let size = size_of_call(value_tree, item);
            if size != 0 {
                return number_type(size);
            }
        }
        // Two::<_> and [u8; _]
        Node::TypeInfer | Node::AnyPlace => return UNKNOWN,
        _ => {}
    }
    // It is computed later
    let start = STACK_COUNT;
    push_own_parameters(item);
    set_item_of_value(value_tree, item);
    *VALUE_WANTS.add(value_tree as usize) = wanted_type;
    return new_type(TypeKind::Computation, value_tree, 0, start);
}

unsafe fn number_value(type_id: u32) -> u64 {
    let low_half = type_(type_id).subject as u64;
    let high_half = type_(type_id).detail as u64;
    return low_half | (high_half << 32);
}

// A number whose upper 64 bits are 0
unsafe fn is_short_number(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Number && type_(type_id).count == 0;
}

// The upper 64 bits of a number
unsafe fn upper_value(type_id: u32) -> u64 {
    if type_(type_id).count == 0 {
        return 0;
    }
    return number_value(type_part(type_id, UPPER_NUMBER));
}
