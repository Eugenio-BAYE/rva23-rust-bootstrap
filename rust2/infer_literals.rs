// Copyright (C) 2026 Eugenio BAYE

// Types of the literals, of the tuples, of the arrays and of the ranges

// The name of the type at the end of 1.5f32 or 1_f32, 0 if there is none
unsafe fn float_suffix(text: &[u8]) -> u32 {
    let mut i: usize = 1;
    while i < text.len() {
        if text[i] == b'f' {
            return name_number(&text[i..]);
        }
        i += 1;
    }
    return 0;
}

// Number in CORE of the struct for a range with one end or two
fn range_struct(has_first: bool, has_last: bool, is_inclusive: bool) -> usize {
    if !has_last {
        return C_RANGE_FROM;
    }
    if has_first {
        return if is_inclusive {
            C_RANGE_INCLUSIVE
        } else {
            C_RANGE
        };
    }
    return if is_inclusive {
        C_RANGE_TO_INCLUSIVE
    } else {
        C_RANGE_TO
    };
}

impl Body {
    unsafe fn literal_type(&self, place: u32, wanted_type: u32) -> u32 {
        let token_info = token(place as usize);
        let text = token_text(token_info);
        let wanted = resolve_wanted(wanted_type);
        match token_info.kind {
            TokenKind::Integer => return self.integer_type(text, wanted),
            TokenKind::Float => return self.float_type(text, wanted),
            TokenKind::Character => return primitive_type(K_CHAR),
            TokenKind::Byte => return primitive_type(K_U8),
            TokenKind::Text => return type_of(TypeKind::Reference, 0, primitive_type(K_STR)),
            TokenKind::ByteText => {
                let text_size = TEXTS_SIZE;
                let count = text_value(token_info.kind, text).len();
                // Only the length is needed, not the bytes
                TEXTS_SIZE = text_size;
                let start = STACK_COUNT;
                push_type(primitive_type(K_U8));
                push_type(number_type(count as u64));
                let array_type = new_type(TypeKind::Array, 0, 0, start);
                return type_of(TypeKind::Reference, 0, array_type);
            }
            TokenKind::CText => {
                return type_of(TypeKind::Reference, 0, named_type(CORE[C_CSTR], 0))
            }
            _ => return primitive_type(K_BOOL),
        }
    }

    // 1u8 has a written type. The other ones take the wanted type if it is a number
    unsafe fn integer_type(&self, text: &[u8], wanted: u32) -> u32 {
        let suffix = integer_value(text).suffix;
        if suffix < text.len() {
            return primitive_type(name_number(&text[suffix..]));
        }
        if wanted == 0 {
            return new_variable(INTEGER);
        }
        let wanted_info = type_(wanted);
        let wants_float = wanted_info.kind == TypeKind::Primitive
            && is_float_name(wanted_info.subject)
            || wanted_info.detail == FLOAT;
        let wants_integer = is_numeric(wanted) && !wants_float;
        if wants_integer {
            return wanted;
        }
        // 0 as *const T
        if wanted_info.kind == TypeKind::Pointer {
            return primitive_type(K_USIZE);
        }
        // 65 as char
        if is_primitive(wanted, K_CHAR) {
            return primitive_type(K_U8);
        }
        return new_variable(INTEGER);
    }

    unsafe fn float_type(&self, text: &[u8], wanted: u32) -> u32 {
        let suffix = float_suffix(text);
        if suffix != 0 {
            return primitive_type(suffix);
        }
        let wants_float = wanted != 0
            && type_(wanted).kind == TypeKind::Primitive
            && is_float_name(type_(wanted).subject);
        if wants_float {
            return wanted;
        }
        return new_variable(FLOAT);
    }

    unsafe fn tuple_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let start = STACK_COUNT;
        let wanted = resolve_wanted(wanted_type);
        let wants_tuple = wanted != 0 && type_(wanted).kind == TypeKind::Tuple;
        let mut index: u32 = 0;
        let mut current = tree(value_tree).first;
        while current != 0 {
            let mut wanted_part: u32 = 0;
            let has_wanted_part = wants_tuple && index < type_(wanted).count;
            if has_wanted_part {
                wanted_part = type_part(wanted, index);
            }
            let type_id = self.infer_value(current, wanted_part);
            push_type(self.wanted_if_possible(current, type_id, wanted_part));
            index += 1;
            current = tree(current).next;
        }
        return new_type(TypeKind::Tuple, 0, 0, start);
    }

    // The wanted type if the value can become it, or its own type. wanted can be 0
    unsafe fn wanted_if_possible(&self, value_tree: u32, type_id: u32, wanted: u32) -> u32 {
        if wanted == 0 {
            return type_id;
        }
        let before = TRAIL_COUNT;
        if !can_become(type_id, wanted) {
            go_back(before);
            return type_id;
        }
        note_wanted_type(value_tree, type_id, wanted);
        return wanted;
    }

    unsafe fn array_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let start = STACK_COUNT;
        let mut branches = new_branches(self.wanted_element(wanted_type));
        let mut count: u64 = 0;
        let mut current = tree(value_tree).first;
        while current != 0 {
            let type_id = self.infer_value(current, branches.result);
            branches.add(current, type_id);
            count += 1;
            current = tree(current).next;
        }
        if branches.result == 0 {
            branches.result = new_variable(ANY);
        }
        push_type(branches.end());
        push_type(number_type(count));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    // [value; count]
    unsafe fn repeat_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let start = STACK_COUNT;
        let repeated = tree(value_tree).first;
        let wanted = self.wanted_element(wanted_type);
        let type_id = self.infer_value(repeated, wanted);
        push_type(self.wanted_if_possible(repeated, type_id, wanted));
        let count_tree = child(value_tree, REPEAT_COUNT);
        let count = constant_from(count_tree, self.item, primitive_type(K_USIZE));
        push_type(with_new_variables(count));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    // Type of the elements of the wanted array or slice, or 0
    unsafe fn wanted_element(&self, wanted_type: u32) -> u32 {
        let wanted = resolve_wanted(wanted_type);
        let is_list = wanted != 0
            && (type_(wanted).kind == TypeKind::Array || type_(wanted).kind == TypeKind::Slice);
        if !is_list {
            return 0;
        }
        return self.solid_want(type_part(wanted, INSIDE_TYPE));
    }

    // a..b makes a Range, and ..=b a RangeToInclusive
    unsafe fn infer_range(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let first = tree(value_tree).first;
        let last = child(value_tree, RANGE_LAST);
        let has_first = is_written(first);
        let has_last = is_written(last);
        let is_inclusive = tree(value_tree).value != TWO_DOTS;
        let wanted = resolve_wanted(wanted_type);
        let wants_range =
            wanted != 0 && type_(wanted).kind == TypeKind::Named && type_(wanted).count == 1;
        let mut type_id: u32 = 0;
        if wants_range {
            type_id = type_part(wanted, FIRST_ARGUMENT);
        }
        if has_first {
            type_id = self.infer_value(first, type_id);
        }
        if has_last {
            let last_type = self.infer_value(last, type_id);
            if has_first {
                let mut branches = new_branches(type_id);
                note_wanted_type(first, type_id, branches.cell);
                branches.add(last, last_type);
                type_id = branches.end();
            } else {
                type_id = last_type;
            }
        }
        let has_no_end = !has_first && !has_last;
        if has_no_end {
            return named_type(CORE[C_RANGE_FULL], 0);
        }
        let range_struct = range_struct(has_first, has_last, is_inclusive);
        return named_type(CORE[range_struct], type_id);
    }
}
