// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Types of the values that are not calls: operators, literals, blocks, if, loops, fields

unsafe fn without_reference(t: u32) -> u32 {
    return if type_(t).is == Is::Reference {
        solid(part(t, INSIDE_TYPE))
    } else {
        t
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
    let wanted = known_all(variable);
    let is_reference = type_(wanted).is == Is::Reference;
    let is_known_name = type_(wanted).is == Is::Named && type_(wanted).has & HAS_VARIABLE == 0;
    let is_known_reference = is_reference && type_(wanted).has & HAS_VARIABLE == 0;
    let is_useful = if is_compare {
        is_known_name || is_known_reference
    } else {
        is_reference
    };
    return if is_useful { wanted } else { 0 };
}

impl Body {
    // want is only what we hope, or 0
    unsafe fn value(&mut self, v: u32, want: u32) -> u32 {
        let t = self.value_type(v, want);
        if known(t) == NEVER {
            IS_LOST = true;
        }
        return self.save(v, t);
    }

    // Choose the function for each kind of value
    unsafe fn value_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        match node.kind {
            Node::Paren => return self.value(node.first, want),
            Node::Literal => return self.literal_type(node.value, want),
            Node::ValuePath => return self.path_use(v, v),
            Node::Binary => return self.binary(v, want),
            Node::Assign => return self.assign_type(v),
            Node::AnyPlace => return new_variable(ANY),
            Node::AssignOperator => {
                let left = self.value(node.first, 0);
                self.operator(v, left, child(v, RIGHT_VALUE), C_ADD_ASSIGN);
                return UNIT;
            }
            Node::Unary => return self.unary(v, want),
            Node::Reference => return self.reference_type(v, want),
            Node::Cast => return self.cast_type(v),
            Node::Range => return self.range(v, want),
            Node::Call => return self.call(v, want),
            Node::MethodCall => return self.method_call(v, want),
            Node::FieldValue => {
                let t = self.value(node.first, 0);
                return self.field(node.first, t, node.value, 0);
            }
            Node::TupleField => return self.tuple_field(v),
            Node::Index => return self.index(v),
            Node::Try => return self.try_type(v),
            Node::Await => {
                let t = self.value(node.first, 0);
                return name_type(C_INTO_FUTURE, b"Output", t, 0);
            }
            Node::Tuple => return self.tuple_type(v, want),
            Node::Array => return self.array_type(v, want),
            Node::Repeat => return self.repeat_type(v, want),
            Node::StructValue => return self.struct_value(v, want),
            Node::BlockValue => return self.block_type(v, want),
            Node::ConstBlock => return self.block(node.first, want),
            Node::TryBlock => return self.try_block_type(v, want),
            Node::If => return self.if_value(v, want),
            Node::LetCondition => {
                let t = self.value(child(v, LET_CONDITION_VALUE), 0);
                self.pattern(node.first, t, BY_VALUE);
                return primitive(K_BOOL);
            }
            Node::While => return self.while_type(v),
            Node::For => return self.for_type(v),
            Node::Loop => return self.loop_type(v, want),
            Node::Match => return self.match_value(v, want),
            Node::Closure => return self.closure(v, want),
            Node::Return => return self.return_type(v),
            Node::Yeet => return self.yeet_type(v),
            Node::Break => return self.break_type(v),
            Node::Continue => return NEVER,
            Node::Become => {
                self.value_as(node.first, self.result);
                return NEVER;
            }
            Node::FormatArguments => return self.format_type(v, want),
            Node::Assembly => return self.assembly_type(v),
            Node::BuiltinValue => return self.builtin_type(v),
            _ => return new_variable(ANY),
        }
    }

    unsafe fn assign_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if tree(node.first).kind == Node::AnyPlace {
            self.value(child(v, RIGHT_VALUE), 0);
            return UNIT;
        }
        if self.has_rest_place(node.first) {
            let whole = self.value(child(v, RIGHT_VALUE), 0);
            self.places_type(node.first, whole);
            return UNIT;
        }
        let t = self.value(node.first, 0);
        self.value_as(child(v, RIGHT_VALUE), t);
        return UNIT;
    }

    // If .. is in the places at the left of =, like in (a, .., b) = t
    unsafe fn has_rest_place(&self, v: u32) -> bool {
        let node = tree(v);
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

    // Give the type t to the places at the left of =
    unsafe fn places_type(&mut self, v: u32, t: u32) {
        let node = tree(v);
        match node.kind {
            Node::AnyPlace => {}
            Node::Paren => self.places_type(node.first, t),
            Node::Tuple => {
                let whole = solid(t);
                if type_(whole).is != Is::Tuple {
                    wrong_type(v, t, 0);
                    return;
                }
                self.parts_type(node.first, whole, 0, type_(whole).count);
            }
            Node::Array => {
                let whole = solid(t);
                if type_(whole).is != Is::Array {
                    wrong_type(v, t, 0);
                    return;
                }
                self.items_type(node.first, part(whole, INSIDE_TYPE));
            }
            Node::Call => {
                let constructor = self.value(node.first, 0);
                let is_constructor =
                    type_(constructor).is == Is::FunctionItem && type_(constructor).detail == 1;
                if !is_constructor {
                    wrong_type(v, t, 0);
                    return;
                }
                let fields = fields_of(type_(constructor).subject);
                let own = constructor_type(type_(constructor).subject, constructor);
                unify(own, t);
                self.parts_type(tree(node.first).next, own, fields, fields_count(fields));
            }
            _ => {
                let own = self.value(v, 0);
                unify(own, t);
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
                let t = if fields == 0 {
                    part(whole, index)
                } else {
                    settle(type_of_field(named_field(fields, 0, index), whole))
                };
                self.places_type(current, t);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn reference_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let wanted = if want == 0 { 0 } else { known(want) };
        let mut inside: u32 = 0;
        let wants_address =
            wanted != 0 && (type_(wanted).is == Is::Reference || type_(wanted).is == Is::Pointer);
        if wants_address {
            inside = known(part(wanted, INSIDE_TYPE));
            // &[1, 2] can become a slice
            let is_block = tree(node.first).kind == Node::If
                || tree(node.first).kind == Node::Match
                || tree(node.first).kind == Node::Block;
            let will_change_later = type_(inside).is == Is::Slice && is_block
                || type_(inside).is == Is::Dyn && tree(node.first).kind != Node::Closure
                || type_(inside).is == Is::Named && !has_size(last_part(inside))
                || is_primitive(inside, K_STR);
            if will_change_later {
                inside = 0;
            }
        }
        let t = self.value(node.first, inside);
        return type_of(
            if node.flags & FLAG_RAW != 0 {
                Is::Pointer
            } else {
                Is::Reference
            },
            node.flags & FLAG_MUT,
            t,
        );
    }

    unsafe fn cast_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = self.type_in(child(v, CAST_TYPE));
        let known_type = known(t);
        let from = self.value(node.first, if is_soft(node.first) { t } else { 0 });
        *CASTS.add(CASTS_COUNT) = Wait {
            left: from,
            right: t,
            tree: node.first,
            is_done: false,
        };
        CASTS_COUNT += 1;
        return t;
    }

    unsafe fn try_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = solid(self.value(node.first, 0));
        let residual = name_type(C_TRY, b"Residual", t, 0);
        if self.try_output != 0 {
            let block_type = name_type(C_RESIDUAL, b"TryType", residual, self.try_output);
            unify(self.result, block_type);
        }
        if self.result != 0 {
            wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        }
        return name_type(C_TRY, b"Output", t, 0);
    }

    unsafe fn tuple_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let wanted = if want == 0 { 0 } else { known(want) };
        let mut index: u32 = 0;
        let mut current = node.first;
        while current != 0 {
            let has_want =
                wanted != 0 && type_(wanted).is == Is::Tuple && index < type_(wanted).count;
            let one = if has_want { part(wanted, index) } else { 0 };
            let mut t = self.value(current, one);
            if has_want {
                let before = TRAIL_COUNT;
                if can_become(t, one) {
                    aim(current, t, one);
                    t = one;
                } else {
                    go_back(before);
                }
            }
            push(t);
            index += 1;
            current = tree(current).next;
        }
        return new_type(Is::Tuple, 0, 0, start);
    }

    unsafe fn array_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let one = self.element_wanted(want);
        let mut branches = Branches {
            result: one,
            cell: new_variable(ANY),
        };
        let mut index: u64 = 0;
        let mut current = node.first;
        while current != 0 {
            let hope = branches.result;
            let t = self.value(current, hope);
            branches.add(current, t);
            index += 1;
            current = tree(current).next;
        }
        if branches.result == 0 {
            branches.result = new_variable(ANY);
        }
        push(branches.end());
        push(number(index));
        return new_type(Is::Array, 0, 0, start);
    }

    unsafe fn repeat_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let one = self.element_wanted(want);
        let mut t = self.value(node.first, one);
        let has_wanted_type = one != 0 && can_become(t, one);
        if has_wanted_type {
            aim(node.first, t, one);
            t = one;
        }
        push(t);
        let count = constant_from(child(v, REPEAT_COUNT), self.item, primitive(K_USIZE));
        push(fresh(count));
        return new_type(Is::Array, 0, 0, start);
    }

    unsafe fn block_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        if node.value == 0 {
            return self.block(node.first, want);
        }
        self.open_loop(v, want);
        let t = self.block(node.first, want);
        let own_loop = self.close_loop();
        if !own_loop.has_break {
            return t;
        }
        let mut branches = Branches {
            result: own_loop.result,
            cell: own_loop.cell,
        };
        branches.add(node.first, t);
        return branches.end();
    }

    // Without a written type, each a? says it: in try { a?; 1 }, if a is an Option<u8>, the
    // block is an Option<i32>
    unsafe fn try_block_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let written = tree(node.first).next;
        let has_type = tree(written).kind != Node::Nothing;
        let result = self.result;
        let try_output = self.try_output;
        self.result = if has_type {
            self.type_in(written)
        } else if want == 0 {
            new_variable(ANY)
        } else {
            want
        };
        self.try_output = if has_type { 0 } else { new_variable(ANY) };
        let output = self.try_output;
        let t = self.block(node.first, 0);
        if output != 0 {
            unify(output, t);
        }
        unify(name_type(C_TRY, b"Output", self.result, 0), t);
        let answer = self.result;
        self.result = result;
        self.try_output = try_output;
        return answer;
    }

    unsafe fn while_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        self.value_as(node.first, primitive(K_BOOL));
        self.open_loop(v, 0);
        let was_lost = IS_LOST;
        self.block_as(child(v, WHILE_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn for_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = self.value(child(v, FOR_VALUE), 0);
        let iterator = name_type(C_INTO_ITERATOR, b"IntoIter", t, 0);
        let item = name_type(C_ITERATOR, b"Item", iterator, 0);
        self.pattern(node.first, item, BY_VALUE);
        self.open_loop(v, 0);
        let was_lost = IS_LOST;
        self.block_as(child(v, FOR_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn loop_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        self.open_loop(v, want);
        self.block_as(node.first, UNIT);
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
    unsafe fn yeet_type(&mut self, v: u32) -> u32 {
        let inside = tree(v).first;
        let t = if tree(inside).kind == Node::Nothing {
            UNIT
        } else {
            self.value(inside, 0)
        };
        let residual = type_of(Is::Named, CORE[C_YEET], t);
        wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        return NEVER;
    }

    unsafe fn return_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if tree(node.first).kind == Node::Nothing {
            if self.result != 0 {
                unify(self.result, UNIT);
            }
        } else {
            self.value_as(node.first, self.result);
        }
        return NEVER;
    }

    unsafe fn break_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let own_loop = self.find_loop(node.value);
        let has_value = tree(node.first).kind != Node::Nothing;
        let hope = (*LOOPS.add(own_loop)).result;
        let t = if has_value {
            self.value(node.first, hope)
        } else {
            UNIT
        };
        (*LOOPS.add(own_loop)).has_break = true;
        let mut branches = Branches {
            result: (*LOOPS.add(own_loop)).result,
            cell: (*LOOPS.add(own_loop)).cell,
        };
        branches.add(node.first, t);
        (*LOOPS.add(own_loop)).result = branches.result;
        return NEVER;
    }

    unsafe fn format_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let mut format = new_format(v);
        let mut index: u32 = 0;
        let mut current = tree(node.first).next;
        while current != 0 {
            // A width or a precision
            let want = if format.is_count(index) {
                primitive(K_USIZE)
            } else {
                0
            };
            let t = self.value(format_value(current), want);
            if want != 0 {
                unify(t, want);
            }
            index += 1;
            current = tree(current).next;
        }
        return named(CORE[C_ARGUMENTS], 0);
    }

    unsafe fn assembly_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let mut operator = node.first;
        while operator != 0 {
            let mut current = tree(operator).first;
            while current != 0 {
                if tree(operator).value != 0 {
                    self.value(current, 0);
                }
                current = tree(current).next;
            }
            operator = tree(operator).next;
        }
        return UNIT;
    }

    unsafe fn builtin_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if node.value == K_TYPE_ASCRIBE {
            let t = self.type_in(child(v, ASCRIBED_TYPE));
            self.value_as(node.first, t);
            return t;
        }
        return if node.value == K_OFFSET_OF {
            primitive(K_USIZE)
        } else {
            new_variable(ANY)
        };
    }

    unsafe fn element_wanted(&self, want: u32) -> u32 {
        if want == 0 {
            return 0;
        }
        let wanted = known(want);
        let has_no_element = type_(wanted).is != Is::Array && type_(wanted).is != Is::Slice;
        if has_no_element {
            return 0;
        }
        let one = known(part(wanted, INSIDE_TYPE));
        return if is_unknown(one) { 0 } else { one };
    }

    unsafe fn literal_type(&self, place: u32, want: u32) -> u32 {
        let t = token(place as usize);
        let text = token_text(t);
        let wanted = if want == 0 { 0 } else { known(want) };
        match t.kind {
            Kind::Integer => {
                let suffix = integer_value(text).suffix;
                if suffix < text.len() {
                    return primitive(name_number(&text[suffix..]));
                }
                let wants_other_number = wanted != 0
                    && is_numeric(wanted)
                    && !(type_(wanted).is == Is::Primitive && is_float_name(type_(wanted).subject))
                    && type_(wanted).detail != FLOAT;
                if wants_other_number {
                    return wanted;
                }
                // 0 as *const T, 65 as char
                let is_address = wanted != 0 && type_(wanted).is == Is::Pointer;
                if is_address {
                    return primitive(K_USIZE);
                }
                let is_character = wanted != 0 && is_primitive(wanted, K_CHAR);
                if is_character {
                    return primitive(K_U8);
                }
                return new_variable(INTEGER);
            }
            Kind::Float => {
                let suffix = float_suffix(text);
                if suffix != 0 {
                    return primitive(suffix);
                }
                let wants_float = wanted != 0
                    && type_(wanted).is == Is::Primitive
                    && is_float_name(type_(wanted).subject);
                if wants_float {
                    return wanted;
                }
                return new_variable(FLOAT);
            }
            Kind::Character => return primitive(K_CHAR),
            Kind::Byte => return primitive(K_U8),
            Kind::Text => return type_of(Is::Reference, 0, primitive(K_STR)),
            Kind::ByteText => {
                let size = TEXTS_SIZE;
                let count = text_value(t.kind, text).len();
                TEXTS_SIZE = size;
                let start = STACK_COUNT;
                push(primitive(K_U8));
                push(number(count as u64));
                return type_of(Is::Reference, 0, new_type(Is::Array, 0, 0, start));
            }
            Kind::CText => return type_of(Is::Reference, 0, named(CORE[C_CSTR], 0)),
            _ => return primitive(K_BOOL),
        }
    }

    // Blocks

    // The value at the end of a block
    unsafe fn last_value(&mut self, v: u32, want: u32) -> u32 {
        let mut result = self.value(v, want);
        let hope = self.solid_want(want);
        let before = TRAIL_COUNT;
        if hope != 0 {
            if can_become(result, hope) {
                aim(v, result, hope);
                result = hope;
            } else {
                go_back(before);
            }
        }
        if known(result) == NEVER {
            result = self.lost_type();
        }
        return result;
    }

    unsafe fn statement(&mut self, statement: u32) {
        match tree(statement).kind {
            Node::Let => self.let_statement(statement),
            Node::StatementSemicolon => {
                self.value(tree(statement).first, 0);
            }
            Node::StatementValue => self.value_as(tree(statement).first, UNIT),
            _ => {}
        }
    }

    unsafe fn block(&mut self, block_tree: u32, want: u32) -> u32 {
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
                result = self.last_value(tree(statement).first, want);
            } else {
                self.statement(statement);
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
        let v = new_variable(ANY);
        *IS_NUMBER.add(type_(v).subject as usize) = LOST;
        return v;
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

    unsafe fn block_as(&mut self, block: u32, want: u32) {
        let t = self.block(block, want);
        self.become_type(block, t, want);
    }

    unsafe fn let_statement(&mut self, statement: u32) {
        let written = child(statement, LET_TYPE);
        let v = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mut t: u32 = 0;
        if tree(written).kind != Node::Nothing {
            t = self.type_in(written);
            if tree(v).kind != Node::Nothing {
                self.value_as(v, t);
            }
        } else if tree(v).kind != Node::Nothing {
            t = self.value(v, 0);
        } else {
            t = new_variable(ANY);
        }
        let was_lost = IS_LOST;
        if tree(other).kind != Node::Nothing {
            self.block(other, NEVER);
        }
        IS_LOST = was_lost;
        self.pattern(
            tree(statement).first,
            if known(t) == NEVER { NEVER } else { t },
            BY_VALUE,
        );
    }

    unsafe fn if_value(&mut self, v: u32, want: u32) -> u32 {
        let other = child(v, IF_ELSE);
        self.value_as(tree(v).first, primitive(K_BOOL));
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(want),
            cell: new_variable(ANY),
        };
        IS_LOST = false;
        if tree(other).kind == Node::Nothing {
            let t = self.block(child(v, IF_BLOCK), UNIT);
            self.become_type(child(v, IF_BLOCK), t, UNIT);
            IS_LOST = before;
            return UNIT;
        }
        let one = self.block(child(v, IF_BLOCK), want);
        branches.add(child(v, IF_BLOCK), one);
        let first = IS_LOST;
        IS_LOST = false;
        let two = self.value(other, want);
        branches.add(other, two);
        IS_LOST = before || IS_LOST && first;
        return branches.end();
    }

    unsafe fn solid_want(&self, want: u32) -> u32 {
        if want == 0 {
            return 0;
        }
        let wanted = known(want);
        let has_no_wish = is_unknown(wanted) || wanted == NEVER;
        return if has_no_wish { 0 } else { wanted };
    }

    unsafe fn match_value(&mut self, v: u32, want: u32) -> u32 {
        let first = tree(v).first;
        let t = self.value(first, 0);
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(want),
            cell: new_variable(ANY),
        };
        let mut all_lost = true;
        let mut arm = tree(first).next;
        // The patterns can give the type
        while arm != 0 {
            self.pattern(tree(arm).first, t, BY_VALUE);
            arm = tree(arm).next;
        }
        arm = tree(first).next;
        while arm != 0 {
            let condition = child(arm, ARM_CONDITION);
            if tree(condition).kind != Node::Nothing {
                self.value_as(condition, primitive(K_BOOL));
            }
            let body = child(arm, ARM_VALUE);
            if tree(body).kind != Node::Nothing {
                IS_LOST = false;
                let one = self.value(body, if want == 0 { branches.result } else { want });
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

    unsafe fn open_loop(&self, v: u32, want: u32) {
        *LOOPS.add(LOOPS_COUNT) = AnyLoop {
            tree: v,
            label: tree(v).value,
            result: self.solid_want(want),
            cell: new_variable(ANY),
            has_break: false,
        };
        LOOPS_COUNT += 1;
    }

    unsafe fn close_loop(&self) -> AnyLoop {
        LOOPS_COUNT -= 1;
        let own_loop = &*LOOPS.add(LOOPS_COUNT);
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
            let is_wanted_loop = label == 0 && tree((*LOOPS.add(i)).tree).kind != Node::BlockValue
                || label != 0 && (*LOOPS.add(i)).label == label;
            if is_wanted_loop {
                return i;
            }
        }
        return 0;
    }

    // Operators

    unsafe fn binary(&mut self, v: u32, want: u32) -> u32 {
        let operator = tree(v).value;
        let boolean = primitive(K_BOOL);
        let is_and_or_or = operator == op(b'&', b'&', 0) || operator == op(b'|', b'|', 0);
        if is_and_or_or {
            self.value_as(tree(v).first, boolean);
            let was_lost = IS_LOST;
            self.value_as(child(v, RIGHT_VALUE), boolean);
            IS_LOST = was_lost;
            return boolean;
        }
        let left = self.value(tree(v).first, 0);
        return self.operator(v, left, child(v, RIGHT_VALUE), C_ADD);
    }

    // first is C_ADD or C_ADD_ASSIGN
    unsafe fn operator(&mut self, v: u32, left_type: u32, right: u32, first: usize) -> u32 {
        let left = solid(left_type);
        let symbol = tree(v).value;
        let trait_number = operator_trait(if first == C_ADD {
            symbol
        } else {
            without_equal(symbol)
        });
        let is_shift = trait_number == C_SHL || trait_number == C_SHR;
        let is_compare = trait_number == C_PARTIAL_EQ || trait_number == C_PARTIAL_ORD;
        let is_simple =
            is_numeric(left) || is_primitive(left, K_BOOL) || is_primitive(left, K_CHAR);
        let mut wanted = 0;
        let is_right_free = !is_simple && type_(left).is != Is::Variable;
        if is_right_free {
            wanted = wanted_right_type(CORE[trait_number + first], left, is_compare);
        }
        let mut right_type =
            solid(self.value(right, if is_simple && !is_shift { left } else { wanted }));
        if wanted != 0 {
            self.become_type(right, right_type, wanted);
            right_type = known(wanted);
        }
        let answer = if is_compare { primitive(K_BOOL) } else { left };
        let is_plain_operation = is_simple
            && (is_numeric(right_type)
                || is_primitive(right_type, K_BOOL)
                || is_primitive(right_type, K_CHAR));
        if is_plain_operation {
            let is_right_accepted = is_shift || unify(left, right_type);
            if is_right_accepted {
                return answer;
            }
        }
        if is_compare {
            // A pointer is only compared with the same type, that &value can become
            let has_two_addresses = type_(left).is == Is::Pointer
                && (type_(right_type).is == Is::Pointer || type_(right_type).is == Is::Reference);
            if has_two_addresses {
                self.become_type(right, right_type, left);
                return answer;
            }
            let is_same_type = type_(left).is == Is::Variable && unify(left, right_type);
            if is_same_type {
                return answer;
            }
            wait(use_of(CORE[trait_number], left, right_type), 0);
            return answer;
        }
        // 1 << &x and &x + 1 have the type of the number: core has these operators for one &
        let left_number = without_reference(left);
        let right_number = without_reference(right_type);
        let is_with_numbers = is_numeric(left_number) && is_numeric(right_number);
        if is_with_numbers {
            let is_right_accepted = is_shift || unify(left_number, right_number);
            if is_right_accepted && first == C_ADD {
                return left_number;
            }
        }
        let is_right_unknown = type_(right_type).is == Is::Variable && is_simple && !is_shift;
        if is_right_unknown {
            // 1 + x.into(): the same type is the usual case
            let of = use_of(CORE[trait_number + first], left, right_type);
            if first == C_ADD {
                return name_type(trait_number, b"Output", left, right_type);
            }
            wait(of, 0);
            return UNIT;
        }
        let of = use_of(CORE[trait_number + first], left, right_type);
        if first != C_ADD {
            wait(of, 0);
            return UNIT;
        }
        return name_type(trait_number, b"Output", left, right_type);
    }

    unsafe fn unary(&mut self, v: u32, want: u32) -> u32 {
        let character = tree(v).value as u8;
        if character == b'*' {
            let t = solid(self.value(tree(v).first, 0));
            let has_target = type_(t).is == Is::Pointer || type_(t).is == Is::Reference;
            if has_target {
                return part(t, INSIDE_TYPE);
            }
            return name_type(C_DEREF, b"Target", t, 0);
        }
        let t = solid(self.value(tree(v).first, want));
        let is_own_result = is_numeric(t) || is_primitive(t, K_BOOL) || t == NEVER;
        if is_own_result {
            return t;
        }
        let trait_name = if character == b'!' { C_NOT } else { C_NEG };
        return name_type(trait_name, b"Output", t, 0);
    }

    unsafe fn range(&mut self, v: u32, want: u32) -> u32 {
        let first = tree(v).first;
        let last = child(v, RANGE_LAST);
        let has_first = tree(first).kind != Node::Nothing;
        let has_last = tree(last).kind != Node::Nothing;
        let is_inclusive = tree(v).value != TWO_DOTS;
        let wanted = if want == 0 { 0 } else { known(want) };
        let has_wanted_range =
            wanted != 0 && type_(wanted).is == Is::Named && type_(wanted).count == 1;
        let mut t = if has_wanted_range {
            part(wanted, FIRST_ARGUMENT)
        } else {
            0
        };
        if has_first {
            let one = self.value(first, t);
            t = one;
        }
        if has_last {
            let two = self.value(last, t);
            if has_first {
                let mut branches = Branches {
                    result: t,
                    cell: new_variable(ANY),
                };
                aim(first, t, branches.cell);
                branches.add(last, two);
                t = branches.end();
            } else {
                t = two;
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
        return named(CORE[range_kind], if has_first || has_last { t } else { 0 });
    }

    // In map[&key], key can be a reference too: &&K becomes the &K that the only impl of Index
    // for the type t wants. Type of the index after this change, or 0
    unsafe fn index_by_reference(&mut self, v: u32, t: u32, i: u32) -> u32 {
        let is_reference = type_(i).is == Is::Reference;
        if !is_reference {
            return 0;
        }
        let before = TRAIL_COUNT;
        let wanted = new_variable(ANY);
        let answer = solve(use_of(CORE[C_INDEX], t, wanted));
        let can_change = answer != NO && !is_unknown(known(wanted)) && can_become(i, wanted);
        go_back(before);
        if !can_change {
            return 0;
        }
        solve(use_of(CORE[C_INDEX], t, wanted));
        self.become_type(child(v, INDEX_NUMBER), i, wanted);
        return known_all(wanted);
    }

    // a[i]. An array or a slice with a number is done here, the other ones use the trait
    // Index. If a has no such impl, try *a
    unsafe fn index(&mut self, v: u32) -> u32 {
        let base = self.value(tree(v).first, 0);
        let index_type = self.value(child(v, INDEX_NUMBER), 0);
        let i = solid(index_type);
        let mut t = solid(base);
        let mut steps: u32 = 0;
        while t != 0 && steps < 12 {
            let type_info = type_(t);
            let is_list = type_info.is == Is::Array || type_info.is == Is::Slice;
            let is_position = is_list && (is_numeric(i) || type_(i).is == Is::Variable);
            let is_item = is_position && try_unify(i, primitive(K_USIZE));
            if is_item {
                *DEREFS.add(tree(v).first as usize) = steps as u8;
                return part(t, INSIDE_TYPE);
            }
            let before = TRAIL_COUNT;
            let of = use_of(CORE[C_INDEX], t, i);
            let answer = solve(of);
            if answer == NO {
                go_back(before);
            }
            let is_found = answer != NO && type_(t).is != Is::Reference;
            if is_found {
                *DEREFS.add(tree(v).first as usize) = steps as u8;
                return name_type(C_INDEX, b"Output", t, i);
            }
            go_back(before);
            let changed_index = self.index_by_reference(v, t, i);
            if changed_index != 0 {
                *DEREFS.add(tree(v).first as usize) = steps as u8;
                return name_type(C_INDEX, b"Output", t, changed_index);
            }
            t = deref(t);
            steps += 1;
        }
        wrong_type(v, t, 0);
        return new_variable(ANY);
    }

    // Fields

    unsafe fn field(&self, v: u32, base: u32, name: u32, place: u32) -> u32 {
        let mut t = solid(base);
        let mut steps: u32 = 0;
        while t != 0 && steps < 20 {
            let found = field_type(t, name, place, self.module);
            if found != 0 {
                *DEREFS.add(v as usize) = steps as u8;
                return settle(found);
            }
            t = deref(t);
            steps += 1;
        }
        // A macro can use private fields
        let found = field_type(known(base), name, place, 0);
        if found != 0 {
            return settle(found);
        }
        wrong_type(v, base, 0);
        return new_variable(ANY);
    }

    unsafe fn tuple_field(&mut self, v: u32) -> u32 {
        let node = tree(v);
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
        let base = self.value(node.first, 0);
        return self.field(node.first, base, 0, index);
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
            let t = settle(fresh(written));
            tree(step).next = next;
            tree(path).rest = before;
            if is_named(type_(t), Def::Enum) {
                let binding = find_binding(type_(t).subject, TYPES, name);
                if binding != 0 {
                    IN_VALUE = false;
                    STRUCT_TYPE = t;
                    return fields_of(bound_definition(binding));
                }
            }
        }
        let t = settle(fresh(path_type(path, self.item)));
        IN_VALUE = false;
        STRUCT_TYPE = t;
        if type_(t).is != Is::Named {
            return 0;
        }
        return fields_of(type_(t).subject);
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
        let named = new_type(Is::Named, meaning, 0, start);
        return settle(fresh(named));
    }

    // Name { a: 1, ..other }
    unsafe fn struct_value(&mut self, v: u32, want: u32) -> u32 {
        let path = tree(v).first;
        let fields = self.struct_path(path);
        *CALLS.add(v as usize) = fields;
        let t = STRUCT_TYPE;
        if type_(t).is == Is::Named {
            self.add_waits(definition(type_(t).subject).tree, t);
        }
        if want != 0 {
            let before = TRAIL_COUNT;
            if !unify(t, want) {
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
                    wrong_type(field, t, 0);
                    self.value(tree(field).first, 0);
                } else {
                    let field_type = settle(type_of_field(one, t));
                    self.value_as(tree(field).first, field_type);
                }
            } else if tree(field).kind != Node::Nothing {
                self.value_as(field, t);
            }
            field = tree(field).next;
        }
        return t;
    }
}
