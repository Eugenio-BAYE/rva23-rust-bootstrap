// Copyright (C) 2026 Eugenio BAYE

// Types of the values that are not calls: operators, literals, blocks, if, loops, fields

unsafe fn without_reference(type_id: u32) -> u32 {
    return if type_(type_id).kind == TypeKind::Reference {
        known_after_work(type_part(type_id, INSIDE_TYPE))
    } else {
        type_id
    };
}

// The type that the right value of an operator must have, 0 if the trait does not say it.
// String + &String: there is only one impl, so the right value becomes &str. In the same way,
// Some(b"") becomes an Option<&[u8]> when it is compared with one, and a &&T becomes a &T
unsafe fn wanted_right_type(operator_trait: u32, left: u32, is_compare: bool) -> u32 {
    let variable = new_variable(ANY);
    let before = TRAIL_COUNT;
    let has_no_operator = solve(use_of(operator_trait, left, variable)) == NO;
    if has_no_operator {
        go_back(before);
    }
    let wanted = resolve_all_variables(variable);
    let is_reference = type_(wanted).kind == TypeKind::Reference;
    let is_known_name =
        type_(wanted).kind == TypeKind::Named && type_(wanted).has & HAS_VARIABLE == 0;
    let is_known_reference = is_reference && type_(wanted).has & HAS_VARIABLE == 0;
    let is_useful = if is_compare {
        is_known_name || is_known_reference
    } else {
        is_reference
    };
    return if is_useful { wanted } else { 0 };
}

impl Body {
    // wanted_type is only what we hope, or 0
    unsafe fn infer_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let type_id = self.value_type(value_tree, wanted_type);
        if resolve_variable(type_id) == NEVER {
            IS_LOST = true;
        }
        return self.save(value_tree, type_id);
    }

    // Choose the function for each kind of value
    unsafe fn value_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let start = STACK_COUNT;
        match node.kind {
            Node::Paren => return self.infer_value(node.first, wanted_type),
            Node::Literal => return self.literal_type(node.value, wanted_type),
            Node::ValuePath => return self.path_use(value_tree, value_tree),
            Node::Binary => return self.infer_binary(value_tree, wanted_type),
            Node::Assign => return self.assign_type(value_tree),
            Node::AnyPlace => return new_variable(ANY),
            Node::AssignOperator => {
                let left = self.infer_value(node.first, 0);
                self.infer_operator(
                    value_tree,
                    left,
                    child(value_tree, RIGHT_VALUE),
                    C_ADD_ASSIGN,
                );
                return UNIT;
            }
            Node::Unary => return self.infer_unary(value_tree, wanted_type),
            Node::Reference => return self.reference_type(value_tree, wanted_type),
            Node::Cast => return self.cast_type(value_tree),
            Node::Range => return self.infer_range(value_tree, wanted_type),
            Node::Call => return self.infer_call(value_tree, wanted_type),
            Node::MethodCall => return self.infer_method_call(value_tree, wanted_type),
            Node::FieldValue => {
                let type_id = self.infer_value(node.first, 0);
                return self.infer_field(node.first, type_id, node.value, 0);
            }
            Node::TupleField => return self.infer_tuple_field(value_tree),
            Node::Index => return self.infer_index(value_tree),
            Node::Try => return self.try_type(value_tree),
            Node::Await => {
                let type_id = self.infer_value(node.first, 0);
                return name_type(C_INTO_FUTURE, b"Output", type_id, 0);
            }
            Node::Tuple => return self.tuple_type(value_tree, wanted_type),
            Node::Array => return self.array_type(value_tree, wanted_type),
            Node::Repeat => return self.repeat_type(value_tree, wanted_type),
            Node::StructValue => return self.infer_struct_value(value_tree, wanted_type),
            Node::BlockValue => return self.block_type(value_tree, wanted_type),
            Node::ConstBlock => return self.infer_block(node.first, wanted_type),
            Node::TryBlock => return self.try_block_type(value_tree, wanted_type),
            Node::If => return self.infer_if_value(value_tree, wanted_type),
            Node::LetCondition => {
                let type_id = self.infer_value(child(value_tree, LET_CONDITION_VALUE), 0);
                self.infer_pattern(node.first, type_id, BY_VALUE);
                return primitive_type(K_BOOL);
            }
            Node::While => return self.while_type(value_tree),
            Node::For => return self.for_type(value_tree),
            Node::Loop => return self.loop_type(value_tree, wanted_type),
            Node::Match => return self.infer_match_value(value_tree, wanted_type),
            Node::Closure => return self.infer_closure(value_tree, wanted_type),
            Node::Return => return self.return_type(value_tree),
            Node::Yeet => return self.yeet_type(value_tree),
            Node::Break => return self.break_type(value_tree),
            Node::Continue => return NEVER,
            Node::Become => {
                self.infer_value_as(node.first, self.result);
                return NEVER;
            }
            Node::FormatArguments => return self.format_type(value_tree, wanted_type),
            Node::Assembly => return self.assembly_type(value_tree),
            Node::BuiltinValue => return self.builtin_type(value_tree),
            _ => return new_variable(ANY),
        }
    }

    unsafe fn assign_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if tree(node.first).kind == Node::AnyPlace {
            self.infer_value(child(value_tree, RIGHT_VALUE), 0);
            return UNIT;
        }
        if self.has_rest_place(node.first) {
            let whole = self.infer_value(child(value_tree, RIGHT_VALUE), 0);
            self.places_type(node.first, whole);
            return UNIT;
        }
        let type_id = self.infer_value(node.first, 0);
        self.infer_value_as(child(value_tree, RIGHT_VALUE), type_id);
        return UNIT;
    }

    // If .. is in the places at the left of =, like in (a, .., b) = t
    unsafe fn has_rest_place(&self, value_tree: u32) -> bool {
        let node = tree(value_tree);
        let is_list = node.kind == Node::Tuple
            || node.kind == Node::Array
            || node.kind == Node::Call
            || node.kind == Node::Paren;
        if !is_list {
            return false;
        }
        let mut current = node.first;
        while current != 0 {
            let has_rest = is_rest_place(current) || self.has_rest_place(current);
            if has_rest {
                return true;
            }
            current = tree(current).next;
        }
        return false;
    }

    // Give the type to the places at the left of =
    unsafe fn places_type(&mut self, value_tree: u32, type_id: u32) {
        let node = tree(value_tree);
        match node.kind {
            Node::AnyPlace => {}
            Node::Paren => self.places_type(node.first, type_id),
            Node::Tuple => {
                let whole = known_after_work(type_id);
                if type_(whole).kind != TypeKind::Tuple {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                self.parts_type(node.first, whole, 0, type_(whole).count);
            }
            Node::Array => {
                let whole = known_after_work(type_id);
                if type_(whole).kind != TypeKind::Array {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                self.items_type(node.first, type_part(whole, INSIDE_TYPE));
            }
            Node::Call => {
                let constructor = self.infer_value(node.first, 0);
                let is_constructor = type_(constructor).kind == TypeKind::FunctionItem
                    && type_(constructor).detail == 1;
                if !is_constructor {
                    wrong_type(value_tree, type_id, 0);
                    return;
                }
                let fields = fields_of(type_(constructor).subject);
                let own = constructor_type(type_(constructor).subject, constructor);
                make_types_equal(own, type_id);
                self.parts_type(tree(node.first).next, own, fields, fields_count(fields));
            }
            _ => {
                let own = self.infer_value(value_tree, 0);
                make_types_equal(own, type_id);
            }
        }
    }

    unsafe fn items_type(&mut self, first: u32, item: u32) {
        let mut current = first;
        while current != 0 {
            if !is_rest_place(current) {
                self.places_type(current, item);
            }
            current = tree(current).next;
        }
    }

    // The same for the places of a tuple, or of the fields of a struct if fields is not 0
    unsafe fn parts_type(&mut self, first: u32, whole: u32, fields: u32, total: u32) {
        let count = places_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest_place(current) {
                index = total - (count - index);
            } else {
                let type_id = if fields == 0 {
                    type_part(whole, index)
                } else {
                    without_trait_names(type_of_field(named_field(fields, 0, index), whole))
                };
                self.places_type(current, type_id);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn reference_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let wanted = if wanted_type == 0 {
            0
        } else {
            resolve_variable(wanted_type)
        };
        let mut inside: u32 = 0;
        let wants_address = wanted != 0
            && (type_(wanted).kind == TypeKind::Reference
                || type_(wanted).kind == TypeKind::Pointer);
        if wants_address {
            inside = resolve_variable(type_part(wanted, INSIDE_TYPE));
            // &[1, 2] can become a slice
            let is_block = tree(node.first).kind == Node::If
                || tree(node.first).kind == Node::Match
                || tree(node.first).kind == Node::Block;
            let will_change_later = type_(inside).kind == TypeKind::Slice && is_block
                || type_(inside).kind == TypeKind::Dyn && tree(node.first).kind != Node::Closure
                || type_(inside).kind == TypeKind::Named && !has_size(last_part(inside))
                || is_primitive(inside, K_STR);
            if will_change_later {
                inside = 0;
            }
        }
        let type_id = self.infer_value(node.first, inside);
        let type_kind = if node.flags & FLAG_RAW != 0 {
            TypeKind::Pointer
        } else {
            TypeKind::Reference
        };
        return type_of(type_kind, node.flags & FLAG_MUT, type_id);
    }

    unsafe fn cast_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = self.type_in(child(value_tree, CAST_TYPE));
        let known_type = resolve_variable(type_id);
        let from = self.infer_value(node.first, if is_soft(node.first) { type_id } else { 0 });
        *cast_with_number(CASTS_COUNT) = Wait {
            left: from,
            right: type_id,
            tree: node.first,
            is_done: false,
        };
        CASTS_COUNT += 1;
        return type_id;
    }

    unsafe fn try_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = known_after_work(self.infer_value(node.first, 0));
        let residual = name_type(C_TRY, b"Residual", type_id, 0);
        if self.try_output != 0 {
            let block_type = name_type(C_RESIDUAL, b"TryType", residual, self.try_output);
            make_types_equal(self.result, block_type);
        }
        if self.result != 0 {
            wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        }
        return name_type(C_TRY, b"Output", type_id, 0);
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

    unsafe fn block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        if node.value == 0 {
            return self.infer_block(node.first, wanted_type);
        }
        self.open_loop(value_tree, wanted_type);
        let type_id = self.infer_block(node.first, wanted_type);
        let own_loop = self.close_loop();
        if !own_loop.has_break {
            return type_id;
        }
        let mut branches = Branches {
            result: own_loop.result,
            cell: own_loop.cell,
        };
        branches.add(node.first, type_id);
        return branches.end();
    }

    // Without a written type, each a? says it: in try { a?; 1 }, if a is an Option<u8>, the
    // block is an Option<i32>
    unsafe fn try_block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let written = tree(node.first).next;
        let has_type = tree(written).kind != Node::Nothing;
        let result = self.result;
        let try_output = self.try_output;
        self.result = if has_type {
            self.type_in(written)
        } else if wanted_type == 0 {
            new_variable(ANY)
        } else {
            wanted_type
        };
        self.try_output = if has_type { 0 } else { new_variable(ANY) };
        let output = self.try_output;
        let type_id = self.infer_block(node.first, 0);
        if output != 0 {
            make_types_equal(output, type_id);
        }
        make_types_equal(name_type(C_TRY, b"Output", self.result, 0), type_id);
        let answer = self.result;
        self.result = result;
        self.try_output = try_output;
        return answer;
    }

    unsafe fn while_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        self.infer_value_as(node.first, primitive_type(K_BOOL));
        self.open_loop(value_tree, 0);
        let was_lost = IS_LOST;
        self.infer_block_as(child(value_tree, WHILE_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn for_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = self.infer_value(child(value_tree, FOR_VALUE), 0);
        let iterator = name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0);
        let item = name_type(C_ITERATOR, b"Item", iterator, 0);
        self.infer_pattern(node.first, item, BY_VALUE);
        self.open_loop(value_tree, 0);
        let was_lost = IS_LOST;
        self.infer_block_as(child(value_tree, FOR_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn loop_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        self.open_loop(value_tree, wanted_type);
        self.infer_block_as(node.first, UNIT);
        let own_loop = self.close_loop();
        IS_LOST = !own_loop.has_break;
        if !own_loop.has_break {
            return NEVER;
        }
        let branches = Branches {
            result: if own_loop.result == 0 {
                UNIT
            } else {
                own_loop.result
            },
            cell: own_loop.cell,
        };
        return branches.end();
    }

    // do yeet a: the function, or the try block around, ends with from_residual(Yeet(a))
    unsafe fn yeet_type(&mut self, value_tree: u32) -> u32 {
        let inside = tree(value_tree).first;
        let type_id = if tree(inside).kind == Node::Nothing {
            UNIT
        } else {
            self.infer_value(inside, 0)
        };
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        return NEVER;
    }

    unsafe fn return_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if tree(node.first).kind == Node::Nothing {
            if self.result != 0 {
                make_types_equal(self.result, UNIT);
            }
        } else {
            self.infer_value_as(node.first, self.result);
        }
        return NEVER;
    }

    unsafe fn break_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let own_loop = self.find_loop(node.value);
        let has_value = tree(node.first).kind != Node::Nothing;
        let hope = loop_with_number(own_loop).result;
        let type_id = if has_value {
            self.infer_value(node.first, hope)
        } else {
            UNIT
        };
        loop_with_number(own_loop).has_break = true;
        let mut branches = Branches {
            result: loop_with_number(own_loop).result,
            cell: loop_with_number(own_loop).cell,
        };
        branches.add(node.first, type_id);
        loop_with_number(own_loop).result = branches.result;
        return NEVER;
    }

    unsafe fn format_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let mut format = new_format(value_tree);
        let mut index: u32 = 0;
        let mut current = tree(node.first).next;
        while current != 0 {
            // A width or a precision
            let wanted_type = if format.is_count(index) {
                primitive_type(K_USIZE)
            } else {
                0
            };
            let type_id = self.infer_value(format_value(current), wanted_type);
            if wanted_type != 0 {
                make_types_equal(type_id, wanted_type);
            }
            index += 1;
            current = tree(current).next;
        }
        return named_type(CORE[C_ARGUMENTS], 0);
    }

    unsafe fn assembly_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let mut operator = node.first;
        while operator != 0 {
            let mut current = tree(operator).first;
            while current != 0 {
                if tree(operator).value != 0 {
                    self.infer_value(current, 0);
                }
                current = tree(current).next;
            }
            operator = tree(operator).next;
        }
        return UNIT;
    }

    unsafe fn builtin_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            let type_id = self.type_in(child(value_tree, ASCRIBED_TYPE));
            self.infer_value_as(node.first, type_id);
            return type_id;
        }
        return if node.value == K_OFFSET_OF {
            primitive_type(K_USIZE)
        } else {
            new_variable(ANY)
        };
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

    // Blocks

    // The value at the end of a block
    unsafe fn last_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let mut result = self.infer_value(value_tree, wanted_type);
        let hope = self.solid_want(wanted_type);
        let before = TRAIL_COUNT;
        if hope != 0 {
            if can_become(result, hope) {
                note_wanted_type(value_tree, result, hope);
                result = hope;
            } else {
                go_back(before);
            }
        }
        if resolve_variable(result) == NEVER {
            result = self.lost_type();
        }
        return result;
    }

    unsafe fn infer_statement(&mut self, statement: u32) {
        match tree(statement).kind {
            Node::Let => self.infer_let(statement),
            Node::StatementSemicolon => {
                self.infer_value(tree(statement).first, 0);
            }
            Node::StatementValue => self.infer_value_as(tree(statement).first, UNIT),
            _ => {}
        }
    }

    unsafe fn infer_block(&mut self, block_tree: u32, wanted_type: u32) -> u32 {
        let module = self.module;
        if tree(block_tree).other != 0 {
            self.module = tree(block_tree).other;
        }
        let was_lost = IS_LOST;
        IS_LOST = false;
        let mut result = UNIT;
        let mut has_value = false;
        let mut statement = tree(block_tree).first;
        while statement != 0 {
            result = UNIT;
            has_value = tree(statement).kind == Node::StatementValue && self.is_last(statement);
            if has_value {
                result = self.last_value(tree(statement).first, wanted_type);
            } else {
                self.infer_statement(statement);
            }
            statement = tree(statement).next;
        }
        let never_ends = !has_value && IS_LOST;
        if never_ends {
            result = NEVER;
        }
        IS_LOST = IS_LOST || was_lost;
        self.module = module;
        return self.save(block_tree, result);
    }

    // Type of { return }: the one that the code around needs
    unsafe fn lost_type(&self) -> u32 {
        let variable = new_variable(ANY);
        set_number_kind_of_variable(type_(variable).subject, LOST);
        return variable;
    }

    // An item or a ; after a value does not change it
    unsafe fn is_last(&self, statement: u32) -> bool {
        let mut next = tree(statement).next;
        while next != 0 {
            let kind = tree(next).kind;
            let is_value =
                kind != Node::StatementItem && kind != Node::Items && kind != Node::Nothing;
            if is_value {
                return false;
            }
            next = tree(next).next;
        }
        return true;
    }

    unsafe fn infer_block_as(&mut self, block: u32, wanted_type: u32) {
        let type_id = self.infer_block(block, wanted_type);
        self.become_type(block, type_id, wanted_type);
    }

    unsafe fn infer_let(&mut self, statement: u32) {
        let written = child(statement, LET_TYPE);
        let value_tree = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mut type_id: u32 = 0;
        if tree(written).kind != Node::Nothing {
            type_id = self.type_in(written);
            if tree(value_tree).kind != Node::Nothing {
                self.infer_value_as(value_tree, type_id);
            }
        } else if tree(value_tree).kind != Node::Nothing {
            type_id = self.infer_value(value_tree, 0);
        } else {
            type_id = new_variable(ANY);
        }
        let was_lost = IS_LOST;
        if tree(other).kind != Node::Nothing {
            self.infer_block(other, NEVER);
        }
        IS_LOST = was_lost;
        self.infer_pattern(
            tree(statement).first,
            if resolve_variable(type_id) == NEVER {
                NEVER
            } else {
                type_id
            },
            BY_VALUE,
        );
    }

    unsafe fn infer_if_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let other = child(value_tree, IF_ELSE);
        self.infer_value_as(tree(value_tree).first, primitive_type(K_BOOL));
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
        };
        IS_LOST = false;
        if tree(other).kind == Node::Nothing {
            let type_id = self.infer_block(child(value_tree, IF_BLOCK), UNIT);
            self.become_type(child(value_tree, IF_BLOCK), type_id, UNIT);
            IS_LOST = before;
            return UNIT;
        }
        let one = self.infer_block(child(value_tree, IF_BLOCK), wanted_type);
        branches.add(child(value_tree, IF_BLOCK), one);
        let first = IS_LOST;
        IS_LOST = false;
        let two = self.infer_value(other, wanted_type);
        branches.add(other, two);
        IS_LOST = before || IS_LOST && first;
        return branches.end();
    }

    unsafe fn solid_want(&self, wanted_type: u32) -> u32 {
        if wanted_type == 0 {
            return 0;
        }
        let wanted = resolve_variable(wanted_type);
        let has_no_wish = is_unknown(wanted) || wanted == NEVER;
        return if has_no_wish { 0 } else { wanted };
    }

    unsafe fn infer_match_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let first = tree(value_tree).first;
        let type_id = self.infer_value(first, 0);
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
        };
        let mut all_lost = true;
        let mut arm = tree(first).next;
        // The patterns can give the type
        while arm != 0 {
            self.infer_pattern(tree(arm).first, type_id, BY_VALUE);
            arm = tree(arm).next;
        }
        arm = tree(first).next;
        while arm != 0 {
            let condition = child(arm, ARM_CONDITION);
            if tree(condition).kind != Node::Nothing {
                self.infer_value_as(condition, primitive_type(K_BOOL));
            }
            let body = child(arm, ARM_VALUE);
            if tree(body).kind != Node::Nothing {
                IS_LOST = false;
                let one = self.infer_value(
                    body,
                    if wanted_type == 0 {
                        branches.result
                    } else {
                        wanted_type
                    },
                );
                branches.add(body, one);
                if !IS_LOST {
                    all_lost = false;
                }
            }
            arm = tree(arm).next;
        }
        IS_LOST = before || all_lost;
        return branches.end();
    }

    // Loops

    unsafe fn open_loop(&self, value_tree: u32, wanted_type: u32) {
        *loop_with_number(LOOPS_COUNT) = AnyLoop {
            tree: value_tree,
            label: tree(value_tree).value,
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
            has_break: false,
        };
        LOOPS_COUNT += 1;
    }

    unsafe fn close_loop(&self) -> AnyLoop {
        LOOPS_COUNT -= 1;
        let own_loop = loop_with_number(LOOPS_COUNT);
        return AnyLoop {
            tree: own_loop.tree,
            label: own_loop.label,
            result: own_loop.result,
            cell: own_loop.cell,
            has_break: own_loop.has_break,
        };
    }

    unsafe fn find_loop(&self, label: u32) -> usize {
        let mut i = LOOPS_COUNT;
        while i > 0 {
            i -= 1;
            let is_wanted_loop = label == 0
                && tree(loop_with_number(i).tree).kind != Node::BlockValue
                || label != 0 && loop_with_number(i).label == label;
            if is_wanted_loop {
                return i;
            }
        }
        return 0;
    }

    // Operators

    unsafe fn infer_binary(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let operator = tree(value_tree).value;
        let boolean = primitive_type(K_BOOL);
        let is_and_or_or = operator == operator_made_of(b'&', b'&', 0)
            || operator == operator_made_of(b'|', b'|', 0);
        if is_and_or_or {
            self.infer_value_as(tree(value_tree).first, boolean);
            let was_lost = IS_LOST;
            self.infer_value_as(child(value_tree, RIGHT_VALUE), boolean);
            IS_LOST = was_lost;
            return boolean;
        }
        let left = self.infer_value(tree(value_tree).first, 0);
        return self.infer_operator(value_tree, left, child(value_tree, RIGHT_VALUE), C_ADD);
    }

    // a == b or a < b, when they are not two simple values
    unsafe fn infer_comparison(
        &mut self,
        right: u32,
        left: u32,
        right_type: u32,
        trait_number: usize,
    ) {
        // A pointer is only compared with the same type, that &value can become
        let has_two_addresses = type_(left).kind == TypeKind::Pointer
            && (type_(right_type).kind == TypeKind::Pointer
                || type_(right_type).kind == TypeKind::Reference);
        if has_two_addresses {
            self.become_type(right, right_type, left);
            return;
        }
        let is_same_type =
            type_(left).kind == TypeKind::Variable && make_types_equal(left, right_type);
        if is_same_type {
            return;
        }
        wait(use_of(CORE[trait_number], left, right_type), 0);
    }

    // first is C_ADD or C_ADD_ASSIGN
    unsafe fn infer_operator(
        &mut self,
        value_tree: u32,
        left_type: u32,
        right: u32,
        first: usize,
    ) -> u32 {
        let left = known_after_work(left_type);
        let symbol = tree(value_tree).value;
        let is_assign = first != C_ADD;
        let trait_number = operator_trait(if is_assign {
            without_equal(symbol)
        } else {
            symbol
        });
        let is_shift = trait_number == C_SHL || trait_number == C_SHR;
        let is_compare = trait_number == C_PARTIAL_EQ || trait_number == C_PARTIAL_ORD;
        let is_simple =
            is_numeric(left) || is_primitive(left, K_BOOL) || is_primitive(left, K_CHAR);
        let mut wanted = 0;
        let is_right_free = !is_simple && type_(left).kind != TypeKind::Variable;
        if is_right_free {
            wanted = wanted_right_type(CORE[trait_number + first], left, is_compare);
        }
        let mut right_type = known_after_work(
            self.infer_value(right, if is_simple && !is_shift { left } else { wanted }),
        );
        if wanted != 0 {
            self.become_type(right, right_type, wanted);
            right_type = resolve_variable(wanted);
        }
        let answer = if is_compare {
            primitive_type(K_BOOL)
        } else {
            left
        };
        let is_plain_operation = is_simple
            && (is_numeric(right_type)
                || is_primitive(right_type, K_BOOL)
                || is_primitive(right_type, K_CHAR));
        if is_plain_operation {
            let is_right_accepted = is_shift || make_types_equal(left, right_type);
            if is_right_accepted {
                return answer;
            }
        }
        if is_compare {
            self.infer_comparison(right, left, right_type, trait_number);
            return answer;
        }
        // 1 << &x and &x + 1 have the type of the number: core has these operators for one &
        let left_number = without_reference(left);
        let right_number = without_reference(right_type);
        let is_with_numbers = is_numeric(left_number) && is_numeric(right_number);
        if is_with_numbers {
            let is_right_accepted = is_shift || make_types_equal(left_number, right_number);
            let has_result = is_right_accepted && !is_assign;
            if has_result {
                return left_number;
            }
        }
        // Also 1 + x.into(): the impls say later what x becomes
        let trait_use_id = use_of(CORE[trait_number + first], left, right_type);
        if is_assign {
            wait(trait_use_id, 0);
            return UNIT;
        }
        return name_type(trait_number, b"Output", left, right_type);
    }

    unsafe fn infer_unary(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let character = tree(value_tree).value as u8;
        if character == b'*' {
            let type_id = known_after_work(self.infer_value(tree(value_tree).first, 0));
            let has_target = type_(type_id).kind == TypeKind::Pointer
                || type_(type_id).kind == TypeKind::Reference;
            if has_target {
                return type_part(type_id, INSIDE_TYPE);
            }
            return name_type(C_DEREF, b"Target", type_id, 0);
        }
        let type_id = known_after_work(self.infer_value(tree(value_tree).first, wanted_type));
        let is_own_result =
            is_numeric(type_id) || is_primitive(type_id, K_BOOL) || type_id == NEVER;
        if is_own_result {
            return type_id;
        }
        let trait_name = if character == b'!' { C_NOT } else { C_NEG };
        return name_type(trait_name, b"Output", type_id, 0);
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

    // In map[&key], key can be a reference too: &&K becomes the &K that the only impl of Index
    // for the type wants. Type of the index after this change, or 0
    unsafe fn index_by_reference(
        &mut self,
        value_tree: u32,
        type_id: u32,
        known_index_type: u32,
    ) -> u32 {
        let is_reference = type_(known_index_type).kind == TypeKind::Reference;
        if !is_reference {
            return 0;
        }
        let before = TRAIL_COUNT;
        let wanted = new_variable(ANY);
        let answer = solve(use_of(CORE[C_INDEX], type_id, wanted));
        let can_change = answer != NO
            && !is_unknown(resolve_variable(wanted))
            && can_become(known_index_type, wanted);
        go_back(before);
        if !can_change {
            return 0;
        }
        solve(use_of(CORE[C_INDEX], type_id, wanted));
        self.become_type(child(value_tree, INDEX_NUMBER), known_index_type, wanted);
        return resolve_all_variables(wanted);
    }

    // a[i]. An array or a slice with a number is done here, the other ones use the trait
    // Index. If a has no such impl, try *a
    unsafe fn infer_index(&mut self, value_tree: u32) -> u32 {
        let base = self.infer_value(tree(value_tree).first, 0);
        let index_type = self.infer_value(child(value_tree, INDEX_NUMBER), 0);
        let known_index_type = known_after_work(index_type);
        let mut type_id = known_after_work(base);
        let mut steps: u32 = 0;
        while type_id != 0 && steps < 12 {
            let type_info = type_(type_id);
            let is_list = type_info.kind == TypeKind::Array || type_info.kind == TypeKind::Slice;
            let is_position = is_list
                && (is_numeric(known_index_type)
                    || type_(known_index_type).kind == TypeKind::Variable);
            let is_item = is_position && try_unify(known_index_type, primitive_type(K_USIZE));
            if is_item {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return type_part(type_id, INSIDE_TYPE);
            }
            let before = TRAIL_COUNT;
            let trait_use_id = use_of(CORE[C_INDEX], type_id, known_index_type);
            let answer = solve(trait_use_id);
            if answer == NO {
                go_back(before);
            }
            let is_found = answer != NO && type_(type_id).kind != TypeKind::Reference;
            if is_found {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return name_type(C_INDEX, b"Output", type_id, known_index_type);
            }
            go_back(before);
            let changed_index = self.index_by_reference(value_tree, type_id, known_index_type);
            if changed_index != 0 {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return name_type(C_INDEX, b"Output", type_id, changed_index);
            }
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        wrong_type(value_tree, type_id, 0);
        return new_variable(ANY);
    }

    // Fields

    unsafe fn infer_field(&self, value_tree: u32, base: u32, name: u32, place: u32) -> u32 {
        let mut type_id = known_after_work(base);
        let mut steps: u32 = 0;
        while type_id != 0 && steps < 20 {
            let found = field_type(type_id, name, place, self.module);
            if found != 0 {
                set_derefs_count_of(value_tree, steps as u8);
                return without_trait_names(found);
            }
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        // A macro can use private fields
        let found = field_type(resolve_variable(base), name, place, 0);
        if found != 0 {
            return without_trait_names(found);
        }
        wrong_type(value_tree, base, 0);
        return new_variable(ANY);
    }

    unsafe fn infer_tuple_field(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let text = token_text(token(node.value as usize));
        let mut start: usize = 0;
        let mut end = text.len();
        if node.other != 0 {
            let mut dot: usize = 0;
            while text[dot] != b'.' {
                dot += 1;
            }
            if node.other == 1 {
                end = dot;
            } else {
                start = dot + 1;
            }
        }
        let mut index: u32 = 0;
        while start < end {
            index = index * 10 + (text[start] - b'0') as u32;
            start += 1;
        }
        let base = self.infer_value(node.first, 0);
        return self.infer_field(node.first, base, 0, index);
    }

    // Structs

    // Fields of the struct or of the variant of a Path. The type is in STRUCT_TYPE
    unsafe fn struct_path(&mut self, path: u32) -> u32 {
        let node = tree(path);
        let is_enum_variant = is_path_to(node, Def::Variant);
        if is_enum_variant {
            STRUCT_TYPE = self.variant_type(path, definition(node.other).parent);
            return fields_of(node.other);
        }
        IN_VALUE = true;
        // Self::Variant
        let has_one_step = node.kind == Node::Path && node.rest == 1;
        if has_one_step {
            let name = tree(node.last).value;
            let before = tree(path).rest;
            let mut step = node.first;
            while tree(step).next != node.last && step != node.last {
                step = tree(step).next;
            }
            let next = tree(step).next;
            tree(step).next = 0;
            tree(path).rest = 0;
            let written = path_type(path, self.item);
            let type_id = without_trait_names(with_new_variables(written));
            tree(step).next = next;
            tree(path).rest = before;
            if is_named(type_(type_id), Def::Enum) {
                let binding = find_binding(type_(type_id).subject, TYPES, name);
                if binding != 0 {
                    IN_VALUE = false;
                    STRUCT_TYPE = type_id;
                    return fields_of(bound_definition(binding));
                }
            }
        }
        let type_id = without_trait_names(with_new_variables(path_type(path, self.item)));
        IN_VALUE = false;
        STRUCT_TYPE = type_id;
        if type_(type_id).kind != TypeKind::Named {
            return 0;
        }
        return fields_of(type_(type_id).subject);
    }

    // Enum of a path to a variant: the arguments are before or after the name
    unsafe fn variant_type(&mut self, path: u32, meaning: u32) -> u32 {
        let last = tree(path).last;
        let mut segment = last;
        let has_no_arguments = tree(tree(last).first).kind != Node::GenericArguments;
        if has_no_arguments {
            let mut step = tree(path).first;
            while step != last {
                segment = step;
                step = tree(step).next;
            }
            let are_arguments_missing = tree(tree(segment).first).kind != Node::GenericArguments;
            if are_arguments_missing {
                segment = last;
            }
        }
        let start = STACK_COUNT;
        IN_VALUE = true;
        push_arguments(definition(meaning).tree, segment, start, false, self.item);
        IN_VALUE = false;
        let named = new_type(TypeKind::Named, meaning, 0, start);
        return without_trait_names(with_new_variables(named));
    }

    // Name { a: 1, ..other }
    unsafe fn infer_struct_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let path = tree(value_tree).first;
        let fields = self.struct_path(path);
        set_used_by_tree(value_tree, fields);
        let type_id = STRUCT_TYPE;
        if type_(type_id).kind == TypeKind::Named {
            self.add_waits(definition(type_(type_id).subject).tree, type_id);
        }
        if wanted_type != 0 {
            let before = TRAIL_COUNT;
            if !make_types_equal(type_id, wanted_type) {
                go_back(before);
            }
        }
        let mut field = tree(path).next;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let one = if fields == 0 {
                    0
                } else {
                    named_field(fields, tree(field).value, 0)
                };
                if one == 0 {
                    wrong_type(field, type_id, 0);
                    self.infer_value(tree(field).first, 0);
                } else {
                    let field_type = without_trait_names(type_of_field(one, type_id));
                    self.infer_value_as(tree(field).first, field_type);
                }
            } else if tree(field).kind != Node::Nothing {
                self.infer_value_as(field, type_id);
            }
            field = tree(field).next;
        }
        return type_id;
    }
}
