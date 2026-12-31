// Copyright (C) 2026 Eugenio BAYE

// Types of the literals, of the tuples, of the arrays and of the ranges

unsafe fn float_suffix(text: &[u8]) -> u32 {
    let mut i: usize = 1;
    while i < text.len() {
        if text[i] == b'f' {
            let mut start = i;
            while text[start - 1] == b'_' {
                start -= 1;
            }
            return name_number(&text[i..]);
        }
        i += 1;
    }
    return 0;
}

impl Body {
    unsafe fn literal_type(&self, place: u32, wanted_type: u32) -> u32 {
        let token_info = token(place as usize);
        let text = token_text(token_info);
        let wanted = if wanted_type == 0 {
            0
        } else {
            resolve_variable(wanted_type)
        };
        match token_info.kind {
            TokenKind::Integer => {
                let suffix = integer_value(text).suffix;
                if suffix < text.len() {
                    return primitive_type(name_number(&text[suffix..]));
                }
                let wants_other_number = wanted != 0
                    && is_numeric(wanted)
                    && !(type_(wanted).kind == TypeKind::Primitive
                        && is_float_name(type_(wanted).subject))
                    && type_(wanted).detail != FLOAT;
                if wants_other_number {
                    return wanted;
                }
                // 0 as *const T, 65 as char
                let is_address = wanted != 0 && type_(wanted).kind == TypeKind::Pointer;
                if is_address {
                    return primitive_type(K_USIZE);
                }
                let is_character = wanted != 0 && is_primitive(wanted, K_CHAR);
                if is_character {
                    return primitive_type(K_U8);
                }
                return new_variable(INTEGER);
            }
            TokenKind::Float => {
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
            TokenKind::Character => return primitive_type(K_CHAR),
            TokenKind::Byte => return primitive_type(K_U8),
            TokenKind::Text => return type_of(TypeKind::Reference, 0, primitive_type(K_STR)),
            TokenKind::ByteText => {
                let size = TEXTS_SIZE;
                let count = text_value(token_info.kind, text).len();
                TEXTS_SIZE = size;
                let start = STACK_COUNT;
                push_type(primitive_type(K_U8));
                push_type(number_type(count as u64));
                return type_of(
                    TypeKind::Reference,
                    0,
                    new_type(TypeKind::Array, 0, 0, start),
                );
            }
            TokenKind::CText => {
                return type_of(TypeKind::Reference, 0, named_type(CORE[C_CSTR], 0))
            }
            _ => return primitive_type(K_BOOL),
        }
    }

    unsafe fn tuple_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let start = STACK_COUNT;
        let wanted = if wanted_type == 0 {
            0
        } else {
            resolve_variable(wanted_type)
        };
        let mut index: u32 = 0;
        let mut current = node.first;
        while current != 0 {
            let has_want =
                wanted != 0 && type_(wanted).kind == TypeKind::Tuple && index < type_(wanted).count;
            let one = if has_want {
                type_part(wanted, index)
            } else {
                0
            };
            let mut type_id = self.infer_value(current, one);
            if has_want {
                let before = TRAIL_COUNT;
                if can_become(type_id, one) {
                    note_wanted_type(current, type_id, one);
                    type_id = one;
                } else {
                    go_back(before);
                }
            }
            push_type(type_id);
            index += 1;
            current = tree(current).next;
        }
        return new_type(TypeKind::Tuple, 0, 0, start);
    }

    unsafe fn array_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let start = STACK_COUNT;
        let one = self.element_wanted(wanted_type);
        let mut branches = Branches {
            result: one,
            cell: new_variable(ANY),
        };
        let mut index: u64 = 0;
        let mut current = node.first;
        while current != 0 {
            let hope = branches.result;
            let type_id = self.infer_value(current, hope);
            branches.add(current, type_id);
            index += 1;
            current = tree(current).next;
        }
        if branches.result == 0 {
            branches.result = new_variable(ANY);
        }
        push_type(branches.end());
        push_type(number_type(index));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    unsafe fn repeat_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let start = STACK_COUNT;
        let one = self.element_wanted(wanted_type);
        let mut type_id = self.infer_value(node.first, one);
        let has_wanted_type = one != 0 && can_become(type_id, one);
        if has_wanted_type {
            note_wanted_type(node.first, type_id, one);
            type_id = one;
        }
        push_type(type_id);
        let count = constant_from(
            child(value_tree, REPEAT_COUNT),
            self.item,
            primitive_type(K_USIZE),
        );
        push_type(with_new_variables(count));
        return new_type(TypeKind::Array, 0, 0, start);
    }

    unsafe fn element_wanted(&self, wanted_type: u32) -> u32 {
        if wanted_type == 0 {
            return 0;
        }
        let wanted = resolve_variable(wanted_type);
        let has_no_element =
            type_(wanted).kind != TypeKind::Array && type_(wanted).kind != TypeKind::Slice;
        if has_no_element {
            return 0;
        }
        let one = resolve_variable(type_part(wanted, INSIDE_TYPE));
        return if is_unknown(one) { 0 } else { one };
    }

    unsafe fn infer_range(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let first = tree(value_tree).first;
        let last = child(value_tree, RANGE_LAST);
        let has_first = tree(first).kind != Node::Nothing;
        let has_last = tree(last).kind != Node::Nothing;
        let is_inclusive = tree(value_tree).value != TWO_DOTS;
        let wanted = if wanted_type == 0 {
            0
        } else {
            resolve_variable(wanted_type)
        };
        let has_wanted_range =
            wanted != 0 && type_(wanted).kind == TypeKind::Named && type_(wanted).count == 1;
        let mut type_id = if has_wanted_range {
            type_part(wanted, FIRST_ARGUMENT)
        } else {
            0
        };
        if has_first {
            let one = self.infer_value(first, type_id);
            type_id = one;
        }
        if has_last {
            let two = self.infer_value(last, type_id);
            if has_first {
                let mut branches = Branches {
                    result: type_id,
                    cell: new_variable(ANY),
                };
                note_wanted_type(first, type_id, branches.cell);
                branches.add(last, two);
                type_id = branches.end();
            } else {
                type_id = two;
            }
        }
        let range_kind = if !has_last {
            if has_first {
                C_RANGE_FROM
            } else {
                C_RANGE_FULL
            }
        } else if has_first {
            if is_inclusive {
                C_RANGE_INCLUSIVE
            } else {
                C_RANGE
            }
        } else if is_inclusive {
            C_RANGE_TO_INCLUSIVE
        } else {
            C_RANGE_TO
        };
        return named_type(
            CORE[range_kind],
            if has_first || has_last { type_id } else { 0 },
        );
    }
}
