// Copyright (C) 2026 Eugenio BAYE

// Code for the values: operators, literals, blocks, if, loops, casts and automatic changes of
// type

const NO_PART: u32 = 0xffffffff;

unsafe fn parts_count(kind: u32) -> u32 {
    return if type_(kind).is == Is::Array {
        constant_number(part(kind, ARRAY_COUNT)) as u32
    } else {
        shape_of(kind, 0).count
    };
}

unsafe fn first_place(list: u32) -> u32 {
    let has_name = tree(list).kind == Node::Call || tree(list).kind == Node::StructValue;
    return if has_name {
        tree(tree(list).first).next
    } else {
        tree(list).first
    };
}

// The place in x: place, or the place itself
unsafe fn written_place(value_tree: u32) -> u32 {
    return if tree(value_tree).kind == Node::StructField {
        tree(value_tree).first
    } else {
        value_tree
    };
}

// Number of the part that goes to this place of a list. In (a, .., b), b has the last one
unsafe fn part_of_place(list: u32, place: u32, total: u32) -> u32 {
    if tree(place).kind == Node::StructField {
        return field_place_number(*CALLS.add(list as usize), tree(place).value);
    }
    let is_no_part = is_rest_place(place) || tree(place).kind == Node::Nothing;
    if is_no_part {
        return NO_PART;
    }
    let mut number: u32 = 0;
    let mut current = first_place(list);
    while current != place {
        if is_rest_place(current) {
            return total - places_count(place);
        }
        number += 1;
        current = tree(current).next;
    }
    return number;
}

// The place for a part, 0 if .. skips it
unsafe fn place_of_part(list: u32, number: u32, total: u32) -> u32 {
    let mut current = first_place(list);
    while current != 0 {
        if part_of_place(list, current, total) == number {
            return written_place(current);
        }
        current = tree(current).next;
    }
    return 0;
}

// (a, b), [a, b], Name(a, b) or Name { x: a } at the left of =
unsafe fn is_place_list(value_tree: u32) -> bool {
    return match tree(value_tree).kind {
        Node::Paren => is_place_list(tree(value_tree).first),
        Node::Tuple | Node::Array | Node::Call | Node::StructValue => true,
        _ => false,
    };
}

// The statement that gives the value of a block, or 0
unsafe fn last_value(block_tree: u32) -> u32 {
    let mut last: u32 = 0;
    let mut statement = tree(block_tree).first;
    while statement != 0 {
        let kind = tree(statement).kind;
        let has_no_code =
            kind == Node::StatementItem || kind == Node::Items || kind == Node::Nothing;
        if kind == Node::StatementValue {
            last = statement;
        } else if !has_no_code {
            last = 0;
        }
        statement = tree(statement).next;
    }
    return last;
}

unsafe fn is_super_let(statement: u32) -> bool {
    return tree(statement).kind == Node::Let && tree(statement).flags & FLAG_SUPER != 0;
}

// asm!("pause"), with lines that start with .option before and after
unsafe fn is_pause(assembly: u32) -> bool {
    let mut has_pause = false;
    let mut line = tree(assembly).first;
    while line != 0 {
        let is_settings = tree(line).value == K_OPTIONS;
        if !is_settings {
            let first = tree(line).first;
            let text = token_text(token(tree(first).token as usize));
            let is_this_line = same_text(text, b"\"pause\"");
            let is_allowed = is_this_line || starts_with(text, b"\".option ");
            if !is_allowed {
                return false;
            }
            has_pause |= is_this_line;
        }
        line = tree(line).next;
    }
    return has_pause;
}

// The instruction for an operator between two numbers. a > b is b < a
unsafe fn operator_code(operator: u32) -> Op {
    if operator == op(b'+', 0, 0) {
        return Op::Add;
    }
    if operator == op(b'-', 0, 0) {
        return Op::Sub;
    }
    if operator == op(b'*', 0, 0) {
        return Op::Mul;
    }
    if operator == op(b'/', 0, 0) {
        return Op::Div;
    }
    if operator == op(b'%', 0, 0) {
        return Op::Rem;
    }
    if operator == op(b'&', 0, 0) {
        return Op::And;
    }
    if operator == op(b'|', 0, 0) {
        return Op::Or;
    }
    if operator == op(b'^', 0, 0) {
        return Op::Xor;
    }
    if operator == op(b'<', b'<', 0) {
        return Op::ShiftLeft;
    }
    if operator == op(b'>', b'>', 0) {
        return Op::ShiftRight;
    }
    if operator == op(b'!', b'=', 0) {
        return Op::NotEqual;
    }
    let is_less = operator == op(b'<', 0, 0) || operator == op(b'>', 0, 0);
    if is_less {
        return Op::Less;
    }
    let is_less_or_equal = operator == op(b'<', b'=', 0) || operator == op(b'>', b'=', 0);
    if is_less_or_equal {
        return Op::LessEqual;
    }
    return Op::Equal;
}

impl Builder {
    // Write the value in the frame, with its last type
    unsafe fn value(&mut self, value_tree: u32, to: u32) {
        MAKING_TREE = value_tree;
        let borrow = *BORROW.add(value_tree as usize);
        let change = *CHANGE.add(value_tree as usize);
        let is_as_written = borrow == 0 && *DEREFS.add(value_tree as usize) == 0;
        if is_as_written {
            if change == 0 {
                self.plain_value(value_tree, to);
                return;
            }
            let kind = self.kind(value_tree);
            let from = self.temporary(kind);
            self.plain_value(value_tree, from);
            self.change(from, kind, to, self.concrete_type(change));
            return;
        }
        if borrow == 0 {
            let slot = self.place_behind(value_tree, false);
            self.load(&slot, to);
            self.move_out(&slot);
            return;
        }
        let kind = self.concrete_type(borrow);
        let slot = self.place_behind(
            value_tree,
            type_(kind).subject != 0 && type_(kind).is != Is::Pointer || type_(kind).subject != 0,
        );
        if change == 0 {
            self.address(&slot, to);
            return;
        }
        let from = self.temporary(kind);
        self.address(&slot, from);
        self.change(from, kind, to, self.concrete_type(change));
    }

    unsafe fn new_value(&mut self, value_tree: u32) -> u32 {
        let kind = self.final_kind(value_tree);
        let to = self.temporary(kind);
        self.value(value_tree, to);
        return to;
    }

    unsafe fn plain_value(&mut self, value_tree: u32, to: u32) {
        let outside = self.site;
        self.site = value_tree;
        self.site_value(value_tree, to);
        self.site = outside;
    }

    // Choose the function for each kind of value
    unsafe fn site_value(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        match node.kind {
            Node::Paren => self.value(node.first, to),
            Node::Literal => self.literal(value_tree, to),
            Node::ValuePath => self.path(value_tree, to),
            Node::FieldValue | Node::TupleField | Node::Index => {
                let slot = self.place(value_tree, false);
                self.load(&slot, to);
                self.move_out(&slot);
            }
            Node::Unary => self.unary(value_tree, to),
            Node::Binary => self.binary(value_tree, to),
            Node::Assign => {
                if tree(node.first).kind == Node::AnyPlace {
                    self.changed_place(child(value_tree, RIGHT_VALUE), false);
                    return;
                }
                self.assign_code(node.first, child(value_tree, RIGHT_VALUE));
            }
            Node::AssignOperator => self.assign_operator(value_tree),
            Node::Reference => {
                let slot = self.changed_place(node.first, node.flags & FLAG_MUT != 0);
                self.address(&slot, to);
            }
            Node::Cast => {
                let from = self.new_value(node.first);
                self.cast(from, self.final_kind(node.first), to, self.kind(value_tree));
            }
            Node::Range => self.range(value_tree, to),
            Node::Call => self.call(value_tree, to),
            Node::MethodCall => self.method_call(value_tree, to),
            Node::Tuple | Node::Array => self.list_value(value_tree, to),
            Node::Repeat => self.repeat(value_tree, to),
            Node::StructValue => self.struct_value_code(value_tree, to),
            Node::BlockValue => self.block_code(value_tree, to),
            Node::ConstBlock => self.block_value(node.first, to),
            Node::If => self.if_code(value_tree, to),
            Node::LetCondition => {
                self.condition_value(value_tree, to);
            }
            Node::While => self.while_code(value_tree, to),
            Node::Loop => self.loop_code(value_tree, to),
            Node::For => self.for_loop(value_tree),
            Node::Match => self.match_code(value_tree, to),
            Node::Closure => self.closure_value(value_tree, to),
            Node::Return => {
                if tree(node.first).kind != Node::Nothing {
                    self.value(node.first, self.result);
                }
                self.leave_scopes(0);
                self.emit(Op::Return, 0, 0, 0, 0, 0);
            }
            Node::Break => self.break_code(value_tree),
            Node::Continue => {
                let exit = self.find_exit(node.value);
                self.leave_scopes((*self.exits.add(exit)).mark);
                self.jump((*self.exits.add(exit)).next);
            }
            Node::Try => self.try_code(value_tree, to),
            Node::Yeet => self.yeet_code(value_tree),
            Node::TryBlock => self.try_block(value_tree, to),
            Node::FormatArguments => self.format_code(value_tree, to),
            Node::BuiltinValue => self.builtin(value_tree, to),
            // The processor can ignore pause: it only says that a loop waits
            Node::Assembly if is_pause(value_tree) => {}
            Node::Assembly => self.stop_here(b"asm is not done"),
            Node::AnyPlace => {}
            _ => self.fail(value_tree, b"this value is not done"),
        }
    }

    unsafe fn list_value(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        let kind = self.kind(value_tree);
        let mut current = node.first;
        let mut index: u32 = 0;
        let mark = self.owned_count;
        let step = if node.kind == Node::Array {
            layout(part(kind, INSIDE_TYPE)).size as u32
        } else {
            0
        };
        while current != 0 {
            let offset = if node.kind == Node::Array {
                index * step
            } else {
                field_offset(kind, 0, index) as u32
            };
            self.value(current, to + offset);
            index += 1;
            let next = tree(current).next;
            self.own_part(current, to + offset, next);
            current = next;
        }
        self.forget_parts(mark);
    }

    unsafe fn block_code(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        if node.value == 0 {
            self.keep_block(node.first, to);
            return;
        }
        let mark = self.owned_count;
        let mut end = self.new_label();
        self.open_exit(value_tree, 0, end, to);
        self.keep_block(node.first, to);
        self.exits_count -= 1;
        end = self.join_branches(mark, end);
        self.label(end);
    }

    unsafe fn if_code(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        let condition = node.first;
        let other = self.new_label();
        let mut end = self.new_label();
        // With the old editions, the value of if let lives until the end of the statement
        let keeps_value = tree(condition).kind == Node::LetCondition && keeps_temporary(value_tree);
        let mut top = self.top;
        let mut mark = self.owned_count;
        let mut outside = self.depths;
        if keeps_value {
            let pattern = tree(condition).first;
            let value = child(condition, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(pattern));
            top = self.top;
            mark = self.owned_count;
            outside = self.enter_scope();
            self.pattern_code(pattern, &slot, other);
            self.bind(pattern, &slot);
        } else {
            outside = self.enter_scope();
            self.condition(condition, other);
        }
        self.keep_block(child(value_tree, IF_BLOCK), to);
        end = self.end_branch(mark, end);
        self.depths = outside;
        self.label(other);
        self.mark_as_absent(mark);
        self.release(top);
        let other_mark = self.owned_count;
        let has_else = tree(child(value_tree, IF_ELSE)).kind != Node::Nothing;
        self.enter_scope();
        if has_else {
            self.value(child(value_tree, IF_ELSE), to);
        }
        end = self.end_branch(other_mark, end);
        self.depths = outside;
        self.label(end);
        self.release(top);
    }

    unsafe fn while_code(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.label(next);
        self.open_exit(value_tree, next, end, to);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.condition(node.first, end);
        let nothing = self.space(0, 1);
        self.keep_block(child(value_tree, WHILE_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
        self.top = top;
    }

    unsafe fn loop_code(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.label(next);
        self.open_exit(value_tree, next, end, to);
        let nothing = self.space(0, 1);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.keep_block(node.first, nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
        self.top = top;
    }

    unsafe fn break_code(&mut self, value_tree: u32) {
        let node = tree(value_tree);
        let exit = self.find_exit(node.value);
        let place = (*self.exits.add(exit)).to;
        let end = (*self.exits.add(exit)).end;
        if tree(node.first).kind != Node::Nothing {
            self.value(node.first, place);
        }
        self.leave_scopes((*self.exits.add(exit)).mark);
        self.jump(end);
    }

    // left = right. In (a, _) = right, the parts without a place are dropped first
    unsafe fn assign_code(&mut self, left: u32, right: u32) {
        let mark = self.owned_count;
        let from = self.new_value(right);
        let kind = self.final_kind(right);
        let is_one_place = !is_place_list(left);
        if is_one_place {
            let parts = self.owned_count;
            self.own_part(right, from, left);
            self.assign_place(left, from, kind);
            self.forget_parts(parts);
            return;
        }
        self.drop_unused_parts(left, from, kind);
        self.end_temporary(mark);
        self.assign_parts(left, from, kind);
    }

    unsafe fn assign_place(&mut self, value_tree: u32, from: u32, kind: u32) {
        let slot = self.changed_place(value_tree, true);
        self.drop_tracked(&slot);
        self.store(&slot, from);
        if slot.path != 0 {
            self.reset_flags(slot.path);
        }
    }

    // Field or item of the value at from
    unsafe fn value_part(&self, number: u32, from: u32, kind: u32) -> Slot {
        if type_(kind).is == Is::Array {
            let item = part(kind, INSIDE_TYPE);
            let offset = number as u64 * layout(item).size;
            return new_place(false, from + offset as u32, item);
        }
        let offset = field_offset(kind, 0, number);
        return new_place(false, from + offset as u32, field_kind(kind, 0, number));
    }

    // For (a, _) = value: drop the parts for _ and .. because they have no new owner
    unsafe fn drop_unused_parts(&mut self, value_tree: u32, from: u32, kind: u32) {
        if tree(value_tree).kind == Node::Paren {
            self.drop_unused_parts(tree(value_tree).first, from, kind);
            return;
        }
        let is_unused = value_tree == 0 || tree(value_tree).kind == Node::AnyPlace;
        if is_unused {
            self.drop_place(&new_place(false, from, kind));
            return;
        }
        if !is_place_list(value_tree) {
            return;
        }
        let total = parts_count(kind);
        let mut number: u32 = 0;
        while number < total {
            let one = self.value_part(number, from, kind);
            let place = place_of_part(value_tree, number, total);
            self.drop_unused_parts(place, one.at, one.kind);
            number += 1;
        }
    }

    // Give each part of the value at from to its place at the left of =
    unsafe fn assign_parts(&mut self, value_tree: u32, from: u32, kind: u32) {
        if tree(value_tree).kind == Node::AnyPlace {
            return;
        }
        if tree(value_tree).kind == Node::Paren {
            self.assign_parts(tree(value_tree).first, from, kind);
            return;
        }
        if !is_place_list(value_tree) {
            self.assign_place(value_tree, from, kind);
            return;
        }
        let total = parts_count(kind);
        let mut current = first_place(value_tree);
        while current != 0 {
            let number = part_of_place(value_tree, current, total);
            if number != NO_PART {
                let one = self.value_part(number, from, kind);
                self.assign_parts(written_place(current), one.at, one.kind);
            }
            current = tree(current).next;
        }
    }

    unsafe fn literal(&mut self, value_tree: u32, to: u32) {
        let token_info = token(tree(value_tree).value as usize);
        let text = token_text(token_info);
        let kind = self.kind(value_tree);
        let size = layout(kind).size;
        match token_info.kind {
            Kind::Integer => {
                if flag_of(kind) == WITH_FLOAT {
                    self.float_literal(text, size, to);
                    return;
                }
                let number_info = integer_value(text);
                self.number(to, number_info.low, size);
                if size == 16 {
                    self.number(to + 8, number_info.high, 8);
                }
            }
            Kind::Float => self.float_literal(text, size, to),
            Kind::Character => self.number(to, character_value(text, 1).value as u64, 4),
            Kind::Byte => self.number(to, character_value(text, 2).value as u64, 1),
            Kind::Text | Kind::ByteText | Kind::CText => {
                let value = text_value(token_info.kind, text);
                let memory = new_memory(value.len() as u64 + 1, 1);
                copy_bytes(memory, value.as_ptr() as *mut u8, value.len() as u64);
                self.emit(
                    Op::Memory,
                    8,
                    0,
                    to,
                    memory as u64 as u32,
                    (memory as u64 >> 32) as u32,
                );
                if size == 16 {
                    self.number(
                        to + 8,
                        value.len() as u64 + (token_info.kind == Kind::CText) as u64,
                        8,
                    );
                }
            }
            _ => self.number(to, (token_info.value == K_TRUE) as u64, 1),
        }
    }

    unsafe fn float_literal(&mut self, text: &[u8], size: u64, to: u32) {
        let wide = real_bits(&float_value(text), size);
        self.number(to, wide.low, size);
        if size == 16 {
            self.number(to + 8, wide.high, 8);
        }
    }

    unsafe fn path(&mut self, value_tree: u32, to: u32) {
        let path_tree = tree(tree(value_tree).first);
        let has_a_place = is_variable_path(path_tree) || is_path_to(path_tree, Def::Static);
        if has_a_place {
            let from = self.place(value_tree, false);
            self.load(&from, to);
            self.move_out(&from);
            return;
        }
        if is_parameter_path(path_tree) {
            // Constant that is a parameter
            let constant = self.concrete_type(parameter_as_type(path_tree.other));
            let size = layout(self.kind(value_tree)).size;
            self.number(to, constant_number(constant), size);
            if size == 16 {
                self.number(to + 8, upper_value(finish(constant)), 8);
            }
            return;
        }
        let used = *CALLS.add(value_tree as usize);
        if used == 0 {
            return;
        }
        self.use_item(self.concrete_type(used), to, self.kind(value_tree));
    }

    // Value of a constant, or of a struct or variant without fields
    unsafe fn use_item(&mut self, used: u32, to: u32, kind: u32) {
        if type_(used).detail == 1 {
            if type_(kind).is == Is::Named {
                let variant = variant_number(kind, fields_of(type_(used).subject));
                self.set_variant(to, kind, variant);
            }
            return;
        }
        let is_not_constant = tree(type_(used).subject).kind != Node::Constant;
        if is_not_constant {
            return;
        }
        choose_function(used);
        self.load_constant(RESOLVED_ITEM, RESOLVED_ARGUMENTS, to, kind);
    }

    unsafe fn load_constant(&mut self, item: u32, arguments: u32, to: u32, kind: u32) {
        let size = layout(kind).size;
        let memory = value_address(instance(VALUE, item, arguments));
        if size == 0 {
            return;
        }
        let at = self.space(8, 8);
        self.emit(Op::Memory, 8, 0, at, memory as u32, (memory >> 32) as u32);
        self.emit(Op::Load, 0, 0, to, at, size as u32);
    }

    // Write the tag of a variant, after its fields
    unsafe fn set_variant(&mut self, to: u32, kind: u32, variant: u32) {
        let own_layout = layout(kind);
        let has_no_tag = !is_named(type_(kind), Def::Enum)
            || own_layout.tag_size == 0
            || own_layout.data_variant == variant;
        if has_no_tag {
            return;
        }
        self.number(
            to + own_layout.tag_offset as u32,
            tag_of(kind, variant),
            own_layout.tag_size,
        );
    }

    // Operators

    unsafe fn unary(&mut self, value_tree: u32, to: u32) {
        let character = tree(value_tree).value as u8;
        let first = tree(value_tree).first;
        if character == b'*' {
            let slot = self.place(value_tree, false);
            self.load(&slot, to);
            self.move_out(&slot);
            return;
        }
        let kind = self.final_kind(first);
        let from = self.new_value(first);
        if type_(kind).is == Is::Primitive {
            if character == b'-' {
                self.emit(Op::Negate, layout(kind).size, flag_of(kind), to, from, 0);
            } else if is_primitive(kind, K_BOOL) {
                let one = self.space(1, 1);
                self.number(one, 1, 1);
                self.emit(Op::Xor, 1, 0, to, from, one);
            } else {
                self.emit(Op::Not, layout(kind).size, 0, to, from, 0);
            }
            return;
        }
        if kind == NEVER {
            return;
        }
        let start = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[if character == b'-' { C_NEG } else { C_NOT }], kind, 0),
            if character == b'-' { b"neg" } else { b"not" },
            start,
            to,
            self.kind(value_tree),
        );
    }

    unsafe fn binary(&mut self, value_tree: u32, to: u32) {
        let operator = tree(value_tree).value;
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let is_and_or_or = operator == op(b'&', b'&', 0) || operator == op(b'|', b'|', 0);
        if is_and_or_or {
            self.condition_value(value_tree, to);
            return;
        }
        let left_type = self.final_kind(left);
        let right_type = self.final_kind(right);
        let trait_name = operator_trait(operator);
        let is_on_numbers = is_simple_number(left_type)
            && is_simple_number(right_type)
            && layout(left_type).size != 0;
        if is_on_numbers {
            let left_slot = self.new_value(left);
            let right_slot = self.new_value(right);
            self.simple_binary(value_tree, left_type, left_slot, right_slot, to);
            return;
        }
        if trait_name < C_PARTIAL_EQ {
            let mark = self.owned_count;
            let left_slot = self.new_value(left);
            self.own_part(left, left_slot, right);
            let right_slot = self.new_value(right);
            self.forget_parts(mark);
            let start = begin_arguments();
            push_argument(left_slot, left_type);
            push_argument(right_slot, right_type);
            self.call_method(
                trait_use_of(CORE[trait_name], left_type, right_type),
                operator_name(trait_name),
                start,
                to,
                self.kind(value_tree),
            );
            return;
        }
        // == and < take references
        let left_slot = self.changed_place(left, false);
        let right_slot = self.changed_place(right, false);
        self.compare(operator, &left_slot, &right_slot, to);
    }

    unsafe fn compare(&mut self, operator: u32, left: &Slot, right: &Slot, to: u32) {
        let first = type_of(Is::Reference, 0, left.kind);
        let second = type_of(Is::Reference, 0, right.kind);
        let left_place = self.temporary(first);
        let right_place = self.temporary(second);
        self.address(left, left_place);
        self.address(right, right_place);
        let start = begin_arguments();
        push_argument(left_place, first);
        push_argument(right_place, second);
        let name: &[u8] = if operator == op(b'=', b'=', 0) {
            b"eq"
        } else if operator == op(b'!', b'=', 0) {
            b"ne"
        } else if operator == op(b'<', 0, 0) {
            b"lt"
        } else if operator == op(b'>', 0, 0) {
            b"gt"
        } else if operator == op(b'<', b'=', 0) {
            b"le"
        } else {
            b"ge"
        };
        let of = trait_use_of(CORE[operator_trait(operator)], left.kind, right.kind);
        self.call_method(of, name, start, to, primitive(K_BOOL));
    }

    // Both sides are numbers
    unsafe fn simple_binary(
        &mut self,
        value_tree: u32,
        kind: u32,
        first: u32,
        second: u32,
        to: u32,
    ) {
        let mut operator = tree(value_tree).value;
        if tree(value_tree).kind == Node::AssignOperator {
            operator = without_equal(operator);
        }
        let size = layout(kind).size;
        let flag = flag_of(kind);
        let mut left_place = first;
        let mut right_place = second;
        let code = operator_code(operator);
        let is_swapped = operator == op(b'>', 0, 0) || operator == op(b'>', b'=', 0);
        if is_swapped {
            left_place = second;
            right_place = first;
        }
        let is_shift = code == Op::ShiftLeft || code == Op::ShiftRight;
        if is_shift {
            // The count can have another size: only its low bits are used
            let count = self.space(16, 16);
            self.number(count, 0, 16);
            self.copy(count, right_place, 1);
            right_place = count;
        }
        let can_fail = (code == Op::Div || code == Op::Rem) && flag != WITH_FLOAT;
        if can_fail {
            self.check_division(right_place, size, code == Op::Div);
            if flag & WITH_SIGN != 0 {
                self.check_lowest(left_place, right_place, size, code == Op::Div);
            }
        }
        self.emit(code, size, flag, to, left_place, right_place);
    }

    // The lowest number divided by -1 is too large for its type: Rust always stops there
    unsafe fn check_lowest(&mut self, left: u32, right: u32, size: u64, is_division: bool) {
        let lowest = self.space(size, size);
        let minus_one = self.space(size, size);
        // A number of 128 bits is written in two halves
        let half = if size == 16 { 8 } else { size };
        if size == 16 {
            self.number(lowest, 0, 8);
            self.number(minus_one, !0, 8);
        }
        let high = (size - half) as u32;
        self.number(lowest + high, 1 << half * 8 - 1, half);
        self.number(minus_one + high, !0, half);
        let is_same = self.space(1, 1);
        let end = self.new_label();
        self.emit(Op::Equal, size, 0, is_same, left, lowest);
        self.jump_if_zero(is_same, end);
        self.emit(Op::Equal, size, 0, is_same, right, minus_one);
        self.jump_if_zero(is_same, end);
        self.call_panic(if is_division {
            b"panic_const_div_overflow"
        } else {
            b"panic_const_rem_overflow"
        });
        self.label(end);
    }

    unsafe fn check_division(&mut self, divisor: u32, size: u64, is_division: bool) {
        let zero = self.space(size, size);
        let is_right = self.space(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.number(zero, 0, size);
        self.emit(Op::NotEqual, size, 0, is_right, divisor, zero);
        self.jump_if_zero(is_right, wrong);
        self.jump(end);
        self.label(wrong);
        self.call_panic(if is_division {
            b"panic_const_div_by_zero"
        } else {
            b"panic_const_rem_by_zero"
        });
        self.label(end);
    }

    // a += b. The two values are not read in the same order for numbers and for the trait:
    // this is a rule of Rust
    unsafe fn assign_operator(&mut self, value_tree: u32) {
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let left_type = self.final_kind(left);
        let right_type = self.final_kind(right);
        let is_on_numbers = is_simple_number(left_type) && is_simple_number(right_type);
        if is_on_numbers {
            let right_slot = self.new_value(right);
            let slot = self.changed_place(left, true);
            let left_slot = self.temporary(left_type);
            self.load(&slot, left_slot);
            self.simple_binary(value_tree, left_type, left_slot, right_slot, left_slot);
            self.store(&slot, left_slot);
            return;
        }
        let slot = self.changed_place(left, true);
        let own = type_of(Is::Reference, 1, slot.kind);
        let left_slot = self.temporary(own);
        self.address(&slot, left_slot);
        let right_slot = self.new_value(right);
        let start = begin_arguments();
        push_argument(left_slot, own);
        push_argument(right_slot, right_type);
        let operator = without_equal(tree(value_tree).value);
        let trait_name = operator_trait(operator);
        let nothing = self.space(0, 1);
        self.call_method(
            trait_use_of(CORE[trait_name + C_ADD_ASSIGN], slot.kind, right_type),
            assign_name(trait_name),
            start,
            nothing,
            UNIT,
        );
    }

    // Jump to other if the condition is false
    unsafe fn condition(&mut self, value_tree: u32, other: u32) {
        let outside = self.condition_mark;
        self.condition_mark = self.owned_count;
        self.condition_part(value_tree, other);
        self.condition_mark = outside;
    }

    // The code goes on if the condition is true, and jumps to other if not. && and || need
    // no value: they are only jumps
    unsafe fn condition_part(&mut self, value_tree: u32, other: u32) {
        let node = tree(value_tree);
        if node.kind == Node::Paren {
            self.condition_part(node.first, other);
            return;
        }
        let is_and = node.kind == Node::Binary && node.value == op(b'&', b'&', 0);
        if is_and {
            self.condition_part(node.first, other);
            self.condition_part(child(value_tree, RIGHT_VALUE), other);
            return;
        }
        let is_or = node.kind == Node::Binary && node.value == op(b'|', b'|', 0);
        if is_or {
            let second = self.new_label();
            let is_true = self.new_label();
            self.condition(node.first, second);
            self.jump(is_true);
            self.label(second);
            self.condition_part(child(value_tree, RIGHT_VALUE), other);
            self.label(is_true);
            return;
        }
        let mark = self.owned_count;
        if node.kind == Node::LetCondition {
            let value = child(value_tree, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(node.first));
            if self.owned_count == self.condition_mark {
                self.pattern_code(node.first, &slot, other);
            } else {
                let wrong = self.new_label();
                let good = self.new_label();
                self.pattern_code(node.first, &slot, wrong);
                self.jump(good);
                self.label(wrong);
                self.drop_from(self.condition_mark);
                self.jump(other);
                self.label(good);
            }
            self.bind(node.first, &slot);
            return;
        }
        let at = self.space(1, 1);
        self.value(value_tree, at);
        self.end_scope(mark);
        if self.owned_count == self.condition_mark {
            self.jump_if_zero(at, other);
            return;
        }
        // Values of the let before are dropped too
        let good = self.new_label();
        let wrong = self.new_label();
        self.jump_if_zero(at, wrong);
        self.jump(good);
        self.label(wrong);
        self.drop_from(self.condition_mark);
        self.jump(other);
        self.label(good);
    }

    unsafe fn condition_value(&mut self, value_tree: u32, to: u32) {
        let other = self.new_label();
        let end = self.new_label();
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.condition(value_tree, other);
        self.end_scope(mark);
        self.depths = outside;
        self.number(to, 1, 1);
        self.jump(end);
        self.label(other);
        self.number(to, 0, 1);
        self.label(end);
    }

    unsafe fn range(&mut self, value_tree: u32, to: u32) {
        let first = tree(value_tree).first;
        let last = child(value_tree, RANGE_LAST);
        let kind = self.kind(value_tree);
        let has_first = tree(first).kind != Node::Nothing;
        let mark = self.owned_count;
        if has_first {
            let at = to + field_offset(kind, 0, 0) as u32;
            self.value(first, at);
            self.own_part(first, at, last);
        }
        if tree(last).kind != Node::Nothing {
            self.value(last, to + field_offset(kind, 0, has_first as u32) as u32);
        }
        self.forget_parts(mark);
        // RangeInclusive also says if it is finished
        if shape_of(kind, 0).count == 3 {
            self.number(to + field_offset(kind, 0, 2) as u32, 0, 1);
        }
    }

    unsafe fn repeat(&mut self, value_tree: u32, to: u32) {
        let kind = self.kind(value_tree);
        let one = part(kind, INSIDE_TYPE);
        let count = constant_number(part(kind, ARRAY_COUNT));
        let size = layout(one).size;
        if count == 0 {
            let unused = new_place(false, self.new_value(tree(value_tree).first), one);
            self.drop_place(&unused);
            return;
        }
        self.value(tree(value_tree).first, to);
        let has_nothing_to_repeat = size == 0 || count == 1;
        if has_nothing_to_repeat {
            return;
        }
        // Copy the first value to the others, with more and more bytes
        let mut done = size;
        while done < size * count {
            let mut index = done;
            if done + index > size * count {
                index = size * count - done;
            }
            self.copy(to + done as u32, to, index);
            done += index;
        }
    }

    // ..v in a struct value. done has one bit for each field that is already written
    // a, .. or a, ..base: the fields that are not written come from the base, or from their
    // default values
    unsafe fn load_other_fields(&mut self, value_tree: u32, to: u32, kind: u32, variant: u32) {
        let fields = *CALLS.add(value_tree as usize);
        let base = tree(value_tree).last;
        let has_base = tree(base).kind != Node::Nothing;
        let base_place = if has_base {
            self.changed_place(base, false)
        } else {
            new_place(false, to, kind)
        };
        let mut field = tree(fields).first;
        let mut number: u32 = 0;
        while field != 0 {
            let at = to + field_offset(kind, variant, number) as u32;
            let is_missing = !has_field_value(value_tree, fields, field);
            let comes_from_base = is_missing && has_base;
            if comes_from_base {
                let one = self.field_place(&base_place, variant, number);
                self.load(&one, at);
                self.move_out(&one);
            } else if is_missing {
                self.default_field(value_tree, field, at, kind);
            }
            field = tree(field).next;
            number += 1;
        }
    }

    unsafe fn default_field(&mut self, value_tree: u32, field: u32, to: u32, kind: u32) {
        if constant_value(field) == 0 {
            fail_at(
                tree_file(value_tree),
                tree(value_tree).start as usize,
                b"a field has no value",
            );
        }
        let field_type = finish(type_of_field(field, kind));
        self.load_constant(field, kind, to, field_type);
    }

    unsafe fn struct_value_code(&mut self, value_tree: u32, to: u32) {
        let kind = self.kind(value_tree);
        let fields = *CALLS.add(value_tree as usize);
        let variant = variant_number(kind, fields);
        let mut field = tree(tree(value_tree).first).next;
        let mark = self.owned_count;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let number = field_place_number(fields, tree(field).value);
                let at = to + field_offset(kind, variant, number) as u32;
                self.value(tree(field).first, at);
                self.own_part(tree(field).first, at, tree(field).next);
            }
            field = tree(field).next;
        }
        if tree(value_tree).flags & FLAG_REST != 0 {
            self.load_other_fields(value_tree, to, kind, variant);
        }
        self.forget_parts(mark);
        self.set_variant(to, kind, variant);
    }

    unsafe fn capture_source(&mut self, capture: &Capture) -> Slot {
        let mut slot = self.variable_place(capture.variable);
        let mut step: u32 = 0;
        while step < capture.steps_count {
            let one = *STEPS_TO.add((capture.steps + step) as usize);
            slot = if one == STEP_DEREF {
                self.behind(&slot, capture.mode == BY_MUT)
            } else {
                self.field_place(&slot, 0, one)
            };
            step += 1;
        }
        return slot;
    }

    unsafe fn closure_value(&mut self, value_tree: u32, to: u32) {
        let kind = self.kind(value_tree);
        let mut capture_number = *CAPTURE_FIRST.add(value_tree as usize);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = &*CAPTURES.add(capture_number as usize);
            let source = self.capture_source(capture);
            let at = to + field_offset(kind, 0, i) as u32;
            if capture.mode == BY_COPY {
                self.load(&source, at);
                self.move_out(&source);
            } else {
                self.address(&source, at);
            }
            i += 1;
            capture_number = capture.next;
        }
    }

    // Blocks

    unsafe fn block_value(&mut self, block: u32, to: u32) {
        self.any_block(block, to, false);
    }

    // With the old editions, the temporary values at the end of a block that is only a
    // value live as long as the ones around
    unsafe fn keep_block(&mut self, block: u32, to: u32) {
        self.any_block(block, to, keeps_temporary(block));
    }

    unsafe fn any_block(&mut self, block: u32, to: u32, keeps: bool) {
        let is_plain_block = *CHANGE.add(block as usize) == 0 && *BORROW.add(block as usize) == 0;
        if is_plain_block {
            self.block(block, to, keeps);
            return;
        }
        let kind = self.kind(block);
        let from = self.temporary(kind);
        self.block(block, from, keeps);
        let mut last = kind;
        let mut at = from;
        if *BORROW.add(block as usize) != 0 {
            let mut inside = new_place(false, from, kind);
            let mut derefs = *DEREFS.add(block as usize);
            while derefs > 0 {
                inside = self.behind(&inside, false);
                derefs -= 1;
            }
            last = self.concrete_type(*BORROW.add(block as usize));
            at = self.temporary(last);
            self.address(&inside, at);
        }
        if *CHANGE.add(block as usize) != 0 {
            let new_kind = self.concrete_type(*CHANGE.add(block as usize));
            self.change(at, last, to, new_kind);
        } else {
            self.copy(to, at, layout(last).size);
        }
    }

    // With keeps, the temporaries of the last value live as long as the ones around the block
    unsafe fn block(&mut self, block_tree: u32, to: u32, keeps: bool) {
        // They live longer than the block, so they are before its scope
        let first = self.super_lets(block_tree);
        let top = self.top;
        let mark = self.owned_count;
        let outside = self.enter_scope();
        let last = last_value(block_tree);
        let mut last_mark = NO_MARK;
        let mut statement = first;
        while statement != 0 {
            if statement != last {
                self.statement(statement);
                statement = tree(statement).next;
                continue;
            }
            last_mark = self.owned_count;
            if keeps {
                self.depths.temporaries = outside.temporaries;
            }
            self.value(tree(statement).first, to);
            statement = tree(statement).next;
        }
        self.depths = outside;
        if last_mark == NO_MARK {
            self.end_scope(mark);
            self.release(top);
            return;
        }
        if !keeps {
            self.end_inside_let(last_mark);
        }
        self.drop_range(mark, last_mark);
        self.forget_owned(mark, last_mark);
        if !keeps {
            self.release(top);
        }
    }

    // The super let at the start of a block: pin!(v) is { super let p = v; &mut p }, and p
    // lives as long as the value of the block. Returns the next statement
    unsafe fn super_lets(&mut self, block_tree: u32) -> u32 {
        let mut statement = tree(block_tree).first;
        while is_super_let(statement) {
            let path = tree(statement).first;
            let value_tree = child(statement, LET_VALUE);
            let is_only_a_name = tree(path).kind == Node::PatternName
                && tree(tree(path).first).kind == Node::Nothing
                && tree(value_tree).kind != Node::Nothing;
            if !is_only_a_name {
                self.stop_here(b"super let with a pattern is not done");
                return 0;
            }
            let mark = self.owned_count;
            extend(value_tree);
            let kind = self.final_kind(value_tree);
            let at = self.temporary(kind);
            self.value(value_tree, at);
            let is_in_let = *IS_EXTENDED.add(block_tree as usize) != 0;
            *IS_EXTENDED.add(path as usize) = is_in_let as u8;
            if !is_in_let {
                self.end_with_statement(mark);
            }
            self.set_variable_place(path, at);
            self.temporary_place(path, at, kind);
            statement = tree(statement).next;
        }
        return statement;
    }

    // A let, or a value that is not used
    unsafe fn statement(&mut self, statement: u32) {
        let kind = tree(statement).kind;
        if is_super_let(statement) {
            self.stop_here(b"super let after another statement is not done");
            return;
        }
        if kind == Node::Let {
            let kept = self.kept_top;
            let extended = self.depths.extended;
            self.depths.extended = self.depths.variables;
            self.let_code(statement);
            self.depths.extended = extended;
            self.kept_top = kept;
            return;
        }
        let has_value = kind == Node::StatementSemicolon || kind == Node::StatementValue;
        if !has_value {
            return;
        }
        let top = self.top;
        let mark = self.owned_count;
        let value_tree = tree(statement).first;
        let result = self.final_kind(value_tree);
        let slot = new_place(false, self.temporary(result), result);
        self.value(value_tree, slot.at);
        self.drop_place(&slot);
        self.end_scope(mark);
        self.top = top;
    }

    unsafe fn let_code(&mut self, statement: u32) {
        let path = tree(statement).first;
        let value_tree = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mark = self.owned_count;
        if tree(value_tree).kind == Node::Nothing {
            self.make_variables(path, true);
            return;
        }
        extend(value_tree);
        let is_only_a_name = tree(path).kind == Node::PatternName
            && *BORROW.add(path as usize) == 0
            && tree(tree(path).first).kind == Node::Nothing;
        if is_only_a_name {
            let kind = self.final_kind(value_tree);
            let at = self.temporary(kind);
            self.value(value_tree, at);
            self.set_variable_place(path, at);
            let place = new_place(false, at, kind);
            self.own(path, &place, Role::Variable);
            self.end_temporary(mark);
            return;
        }
        if has_reference(path) {
            extend_place(value_tree);
        }
        let place = self.changed_place(value_tree, pattern_changes(path));
        if tree(other).kind == Node::Nothing {
            self.pattern_code(path, &place, 0);
        } else {
            let wrong = self.new_label();
            let good = self.new_label();
            self.pattern_code(path, &place, wrong);
            self.jump(good);
            self.label(wrong);
            self.drop_from(mark);
            self.mark_as_absent(mark);
            let nothing = self.space(0, 1);
            self.block_value(other, nothing);
            self.label(good);
        }
        self.bind(path, &place);
        self.end_temporary(mark);
    }

    // Give a place to the variables of a pattern
    unsafe fn make_variables(&mut self, pattern: u32, is_empty: bool) {
        let is_first_use =
            tree(pattern).kind == Node::PatternName && tree(pattern).other == pattern;
        if is_first_use {
            let kind = self.concrete_type(*VARIABLE_TYPES.add(pattern as usize));
            let at = self.temporary(kind);
            self.set_variable_place(pattern, at);
            let needs_a_flag = is_empty && needs_drop(kind);
            if needs_a_flag {
                // Like a value that is moved
                let place = new_place(false, at, kind);
                let path = self.own(pattern, &place, Role::Variable);
                let flag = (*self.paths.add(path as usize)).flag;
                self.number(flag, 1, 1);
            }
        }
        if tree(pattern).kind == Node::PatternOr {
            // or_pattern_code gives a new place to the number of the side that matched
            *self.variables.add(pattern as usize) = 0;
        }
        let mut current = tree(pattern).first;
        while current != 0 {
            if is_pattern(tree(current).kind) {
                self.make_variables(current, is_empty);
            }
            current = tree(current).next;
        }
    }

    unsafe fn open_exit(&mut self, value_tree: u32, next: u32, end: u32, to: u32) {
        *self.exits.add(self.exits_count) = Exit {
            tree: value_tree,
            label: tree(value_tree).value,
            next,
            end,
            to,
            mark: self.owned_count,
        };
        self.exits_count += 1;
    }

    unsafe fn find_exit(&self, label: u32) -> usize {
        let mut i = self.exits_count;
        while i > 0 {
            i -= 1;
            let exit = &*self.exits.add(i);
            let is_wanted_exit = label == 0 && tree(exit.tree).kind != Node::BlockValue
                || label != 0 && exit.label == label;
            if is_wanted_exit {
                return i;
            }
        }
        stop(b"break without a loop");
        return 0;
    }

    // for x in v { } becomes loop { match iterator.next() { Some(x) => { }, None => break
    // } }
    unsafe fn for_loop(&mut self, value_tree: u32) {
        let value = child(value_tree, FOR_VALUE);
        let kind = self.final_kind(value);
        let from = self.new_value(value);
        let iterator = finish(name_type(C_INTO_ITERATOR, b"IntoIter", kind, 0));
        let at = self.temporary(iterator);
        let whole = new_place(false, at, iterator);
        let start = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[C_INTO_ITERATOR], kind, 0),
            b"into_iter",
            start,
            at,
            iterator,
        );
        self.own(value_tree, &whole, Role::Temporary);
        let own = type_of(Is::Reference, 1, iterator);
        let address = self.temporary(own);
        let size = layout(iterator).size as u32;
        self.emit(Op::Address, 8, 0, address, at, size);
        let item = finish(name_type(C_ITERATOR, b"Item", iterator, 0));
        let option = named(core_item(b"option", b"Option"), item);
        let one = self.temporary(option);
        let next = self.new_label();
        let end = self.new_label();
        self.label(next);
        push_argument(address, own);
        self.call_method(
            trait_use_of(CORE[C_ITERATOR], iterator, 0),
            b"next",
            start,
            one,
            option,
        );
        let slot = new_place(false, one, option);
        self.test_variant(&slot, 1, end);
        let mut inside = self.field_place(&slot, 1, 0);
        let nothing = self.space(0, 1);
        self.open_exit(value_tree, next, end, nothing);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        inside.path = self.own(child(value_tree, FOR_BLOCK), &inside, Role::Variable);
        self.pattern_code(tree(value_tree).first, &inside, 0);
        self.bind(tree(value_tree).first, &inside);
        self.keep_block(child(value_tree, FOR_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
    }

    // v? calls v.branch(). For Continue(x) the value is x. For Break(r) the function, or
    // the try block around, ends with from_residual(r)
    unsafe fn try_code(&mut self, value_tree: u32, to: u32) {
        let first = tree(value_tree).first;
        let kind = self.final_kind(first);
        let from = self.new_value(first);
        let output = finish(name_type(C_TRY, b"Output", kind, 0));
        let residual = finish(name_type(C_TRY, b"Residual", kind, 0));
        let start = STACK_COUNT;
        push(residual);
        push(output);
        let flow = new_type(Is::Named, core_item(b"ops", b"ControlFlow"), 0, start);
        let at = self.temporary(flow);
        let arguments = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[C_TRY], kind, 0),
            b"branch",
            arguments,
            at,
            flow,
        );
        let slot = new_place(false, at, flow);
        let other = self.new_label();
        let end = self.new_label();
        let going = variant_by_name(flow, b"Continue");
        self.test_variant(&slot, going, other);
        let inside = self.field_place(&slot, going, 0);
        self.load(&inside, to);
        self.jump(end);
        self.label(other);
        let left = self.field_place(&slot, 1 - going, 0);
        self.leave_with_residual(left.at + left.offset, residual);
        self.label(end);
    }

    unsafe fn yeet_code(&mut self, value_tree: u32) {
        let inside = tree(value_tree).first;
        let has_value = tree(inside).kind != Node::Nothing;
        let type_id = if has_value {
            self.final_kind(inside)
        } else {
            UNIT
        };
        let residual = type_of(Is::Named, CORE[C_YEET], type_id);
        // The only field of Yeet is at its start
        let at = self.temporary(residual);
        if has_value {
            self.value(inside, at);
        }
        self.leave_with_residual(at, residual);
    }

    // The end of the function, or of the try block around, with from_residual
    unsafe fn leave_with_residual(&mut self, at: u32, residual: u32) {
        let arguments = begin_arguments();
        push_argument(at, residual);
        let result = if self.try_label != 0 {
            self.try_type
        } else {
            self.result_type()
        };
        let place = if self.try_label != 0 {
            self.try_place
        } else {
            self.result
        };
        self.call_method(
            trait_use_of(CORE[C_FROM_RESIDUAL], result, residual),
            b"from_residual",
            arguments,
            place,
            result,
        );
        if self.try_label != 0 {
            self.leave_scopes(self.try_mark);
            self.jump(self.try_label);
        } else {
            self.leave_scopes(0);
            self.emit(Op::Return, 0, 0, 0, 0, 0);
        }
    }

    unsafe fn try_block(&mut self, value_tree: u32, to: u32) {
        let label = self.try_label;
        let place = self.try_place;
        let kind = self.try_type;
        let mark = self.try_mark;
        self.try_mark = self.owned_count;
        self.try_label = self.new_label();
        self.try_place = to;
        self.try_type = self.kind(value_tree);
        let output = finish(name_type(C_TRY, b"Output", self.try_type, 0));
        let from = self.temporary(output);
        self.block_value(tree(value_tree).first, from);
        let start = begin_arguments();
        push_argument(from, output);
        self.call_method(
            trait_use_of(CORE[C_TRY], self.try_type, 0),
            b"from_output",
            start,
            to,
            self.try_type,
        );
        self.label(self.try_label);
        self.try_label = label;
        self.try_mark = mark;
        self.try_place = place;
        self.try_type = kind;
    }

    unsafe fn result_type(&self) -> u32 {
        if self.closure != 0 {
            return part(self.closure_type(), SIGNATURE_RESULT);
        }
        return concrete(written_result(self.item), self.arguments);
    }

    // (Type, a.b), or (Enum, Variant.a)
    unsafe fn offset_of(&self, value_tree: u32) -> u64 {
        let node = tree(value_tree);
        let mut type_id = concrete(type_from(node.first, self.item), self.arguments);
        let end = token(node.other as usize).value as usize;
        let mut i = tree(node.first).token_end as usize;
        let mut offset: u64 = 0;
        // The variant that the name before this one gives, and its fields
        let mut variant: u32 = 0;
        let mut variant_fields: u32 = 0;
        while i < end {
            let kind = token(i).kind;
            let has_text = kind == Kind::Integer || kind == Kind::Name || kind == Kind::RawName;
            if kind == Kind::Float {
                self.fail(value_tree, b"0.1 in offset_of is not done");
            }
            let is_variant = has_text && variant_fields == 0 && is_named(type_(type_id), Def::Enum);
            if is_variant {
                variant_fields = fields_of_variant(type_id, token(i).value);
                variant = variant_number(type_id, variant_fields);
            } else if has_text {
                let number_info = if kind == Kind::Integer {
                    integer_value(token_text(token(i))).low as u32
                } else if variant_fields != 0 {
                    field_place_number(variant_fields, token(i).value)
                } else {
                    field_number(type_id, token(i).value)
                };
                offset += field_offset(type_id, variant, number_info);
                type_id = field_kind(type_id, variant, number_info);
                variant = 0;
                variant_fields = 0;
            }
            i += 1;
        }
        return offset;
    }

    unsafe fn builtin(&mut self, value_tree: u32, to: u32) {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            self.value(node.first, to);
            return;
        }
        if node.value == K_OFFSET_OF {
            let offset = self.offset_of(value_tree);
            self.number(to, offset, 8);
            return;
        }
        self.fail(value_tree, b"this builtin is not done");
    }

    // Change of type

    // Write a value as another type, for a change that the source does not write, like
    // &[T; 3] to &[T]
    unsafe fn change(&mut self, from: u32, old_kind: u32, to: u32, new_kind: u32) {
        let type_info = type_(old_kind);
        let other_info = type_(new_kind);
        let is_same_type = old_kind == new_kind || old_kind == NEVER;
        if is_same_type {
            self.copy(to, from, layout(old_kind).size);
            return;
        }
        if other_info.is == Is::FunctionPointer {
            if type_info.is == Is::FunctionPointer {
                self.copy(to, from, 8);
            } else {
                self.function_address(old_kind, to);
            }
            return;
        }
        let are_addresses = (type_info.is == Is::Reference || type_info.is == Is::Pointer)
            && (other_info.is == Is::Reference || other_info.is == Is::Pointer);
        if are_addresses {
            self.copy(to, from, 8);
            self.change_extra(
                from,
                part(old_kind, INSIDE_TYPE),
                to,
                part(new_kind, INSIDE_TYPE),
            );
            return;
        }
        let is_same_struct = type_info.is == Is::Named
            && other_info.is == Is::Named
            && type_info.subject == other_info.subject;
        if is_same_struct {
            // Box<T> to Box<dyn Trait>
            let count = shape_of(old_kind, 0).count;
            let mut i: u32 = 0;
            while i < count {
                self.change(
                    from + field_offset(old_kind, 0, i) as u32,
                    field_kind(old_kind, 0, i),
                    to + field_offset(new_kind, 0, i) as u32,
                    field_kind(new_kind, 0, i),
                );
                i += 1;
            }
            return;
        }
        let are_patterns = type_info.is == Is::Pattern && other_info.is == Is::Pattern;
        if are_patterns {
            self.change(
                from,
                part(old_kind, INSIDE_TYPE),
                to,
                part(new_kind, INSIDE_TYPE),
            );
            return;
        }
        fail_type(b"change of type that is not done: ", new_kind);
    }

    // The second half of a pointer, when a becomes b
    unsafe fn change_extra(&mut self, from: u32, left: u32, to: u32, to_type: u32) {
        if extra_of(to_type) == THIN {
            return;
        }
        let mut from_info = left;
        let mut to_info = to_type;
        while type_(from_info).is == Is::Named
            && type_(to_info).is == Is::Named
            && from_info != to_info
        {
            let last = shape_of(from_info, 0).count - 1;
            from_info = field_kind(from_info, 0, last);
            to_info = field_kind(to_info, 0, last);
        }
        let has_same_extra = from_info == to_info
            || type_(from_info).is == type_(to_info).is && type_(from_info).is != Is::Dyn;
        if has_same_extra {
            self.copy(to + 8, from + 8, 8);
            return;
        }
        if type_(to_info).is == Is::Slice {
            let count = constant_number(part(from_info, ARRAY_COUNT));
            self.number(to + 8, count, 8);
            return;
        }
        let wanted = main_trait(to_info, from_info);
        if type_(from_info).is != Is::Dyn {
            self.memory_address(to + 8, table(wanted));
            return;
        }
        let of = main_trait(from_info, from_info);
        let at = if type_(wanted).subject == 0 {
            from + 8
        } else {
            self.find_table(from + 8, of, wanted)
        };
        self.copy(to + 8, at, 8);
    }

    unsafe fn function_address(&mut self, type_id: u32, to: u32) {
        let type_info = type_(type_id);
        let mut index: u32 = 0;
        if type_info.is == Is::Closure {
            index = instance(
                CLOSURE_POINTER,
                type_info.subject,
                closure_arguments(type_id),
            );
        } else if type_info.detail == 1 {
            index = instance(SHIM, type_id, UNIT);
        } else {
            choose_function(type_id);
            index = found_instance(type_id);
        }
        self.emit(Op::Function, 8, 0, to, index, 0);
    }

    // as

    // The number of the variant, as a number of another type
    unsafe fn cast_enum(&mut self, from: u32, old_kind: u32, to: u32, new_kind: u32) {
        let slot = new_place(false, from, old_kind);
        let at = self.space(8, 8);
        self.read_discriminant(&slot, at);
        let repr = repr_of(type_tree(old_kind));
        let sign = if is_unsigned_repr(&repr) {
            0
        } else {
            WITH_SIGN
        };
        let new_size = layout(new_kind).size as u32;
        self.emit(Op::Convert, 8, sign, to, at, new_size);
    }

    // v as T
    unsafe fn cast(&mut self, from: u32, old_kind: u32, to: u32, new_kind: u32) {
        let type_info = type_(old_kind);
        let other_info = type_(new_kind);
        if old_kind == NEVER {
            return;
        }
        let is_function = type_info.is == Is::FunctionItem || type_info.is == Is::Closure;
        if is_function {
            self.function_address(old_kind, to);
            return;
        }
        let are_structs = type_info.is == Is::Named && other_info.is == Is::Named;
        if are_structs {
            // Box<[T; 3]> to Box<[T]>
            self.change(from, old_kind, to, new_kind);
            return;
        }
        if type_info.is == Is::Named {
            self.cast_enum(from, old_kind, to, new_kind);
            return;
        }
        let size = layout(old_kind).size;
        let new_size = layout(new_kind).size;
        let is_pointer = type_info.is == Is::Reference || type_info.is == Is::Pointer;
        let is_pointer_change =
            is_pointer && (other_info.is == Is::Reference || other_info.is == Is::Pointer);
        if is_pointer_change {
            self.copy(to, from, if size < new_size { size } else { new_size });
            return;
        }
        let has_same_bits = flag_of(old_kind) == flag_of(new_kind) && size == new_size
            || is_pointer && new_size == 8
            || other_info.is == Is::Pointer && size == 8;
        if has_same_bits {
            self.copy(to, from, new_size);
            return;
        }
        let sign = if flag_of(new_kind) == WITH_SIGN {
            TO_SIGNED
        } else {
            0
        };
        let float = if flag_of(new_kind) == WITH_FLOAT {
            TO_FLOAT
        } else {
            0
        };
        let used_size = if is_pointer { 8 } else { size };
        self.emit(
            Op::Convert,
            used_size,
            flag_of(old_kind),
            to,
            from,
            new_size as u32 | sign | float,
        );
    }

    // Number of the variant in the source, on 8 bytes
    unsafe fn read_discriminant(&mut self, slot: &Slot, to: u32) {
        let own_layout = layout(slot.kind);
        let size = own_layout.tag_size;
        let has_no_discriminant = type_(slot.kind).is != Is::Named
            || own_layout.count == 0
            || definition(type_(slot.kind).subject).kind != Def::Enum;
        if has_no_discriminant {
            self.number(to, 0, 8);
            return;
        }
        if size == 0 {
            let has_data = own_layout.data_variant != NO_VARIANT;
            let variant = if has_data { own_layout.data_variant } else { 0 };
            self.number(to, shape_of(slot.kind, variant).discriminant, 8);
            return;
        }
        let tag = slot_at(slot, own_layout.tag_offset as u32, size_type(size));
        let at = self.temporary(tag.kind);
        self.load(&tag, at);
        if own_layout.data_variant == NO_VARIANT {
            let repr = repr_of(type_tree(slot.kind));
            let is_unsigned =
                repr.integer != 0 && name_text(repr.integer)[0] == b'u' || !has_negative(slot.kind);
            let sign = if is_unsigned { 0 } else { WITH_SIGN };
            self.emit(Op::Convert, size, sign, to, at, 8);
            return;
        }
        self.discriminant_from_free_tag(slot.kind, at, to);
    }

    // The free values of the tag give the variants without data, in their order. All the other
    // values mean the variant with data
    unsafe fn discriminant_from_free_tag(&mut self, kind: u32, at: u32, to: u32) {
        let own_layout = layout(kind);
        let size = own_layout.tag_size;
        let mut i: u32 = 0;
        let end = self.new_label();
        self.number(to, shape_of(kind, own_layout.data_variant).discriminant, 8);
        while i < own_layout.count {
            let is_tag_of_other =
                i != own_layout.data_variant && i - own_layout.tag_variant < own_layout.tag_count;
            if is_tag_of_other {
                let next = self.new_label();
                let expected = self.space(size, size);
                let is_right = self.space(1, 1);
                self.number(expected, tag_of(kind, i), size);
                self.emit(Op::Equal, size, 0, is_right, at, expected);
                self.jump_if_zero(is_right, next);
                self.number(to, shape_of(kind, i).discriminant, 8);
                self.jump(end);
                self.label(next);
            }
            i += 1;
        }
        self.label(end);
    }
}

// If a struct value gives this field
unsafe fn has_field_value(value_tree: u32, fields: u32, field: u32) -> bool {
    let mut written = tree(tree(value_tree).first).next;
    while written != 0 {
        let is_given = tree(written).kind == Node::StructField
            && named_field(fields, tree(written).value, 0) == field;
        if is_given {
            return true;
        }
        written = tree(written).next;
    }
    return false;
}
