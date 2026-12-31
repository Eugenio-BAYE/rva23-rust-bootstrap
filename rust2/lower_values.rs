// Copyright (C) 2026 Eugenio BAYE

// Code for the values: it chooses the function for each kind of value, and makes the literals, the
// constants, the tuples, the arrays, the structs and the closures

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

impl Builder {
    /// Writes the code that computes a value and puts it at `target_place` in the frame.
    ///
    /// The type checker can add changes that the source does not write. When `f` takes a slice and
    /// `v` is a Vec, `f(&v)` becomes `f(&**&v)`. In `f(&[1, 2])`, the type `&[i32; 2]` changes to
    /// `&[i32]`.
    unsafe fn write_value(&mut self, value_tree: u32, target_place: u32) {
        MAKING_TREE = value_tree;
        let borrow = borrow_type_of(value_tree);
        let change = changed_type_of(value_tree);
        let is_as_written = borrow == 0 && derefs_count_of(value_tree) == 0;
        if is_as_written {
            if change == 0 {
                self.write_plain_value(value_tree, target_place);
                return;
            }
            let old_type = self.type_before_changes(value_tree);
            let source_place = self.reserve_for_type(old_type);
            self.write_plain_value(value_tree, source_place);
            let new_type = self.concrete_type(change);
            self.write_changed_value(source_place, old_type, target_place, new_type);
            return;
        }
        if borrow == 0 {
            let slot = self.place_behind(value_tree, false);
            self.write_load(&slot, target_place);
            self.move_out(&slot);
            return;
        }
        let address_type = self.concrete_type(borrow);
        let is_mut = type_(address_type).subject != 0;
        let slot = self.place_behind(value_tree, is_mut);
        if change == 0 {
            self.write_address(&slot, target_place);
            return;
        }
        let source_place = self.reserve_for_type(address_type);
        self.write_address(&slot, source_place);
        let new_type = self.concrete_type(change);
        self.write_changed_value(source_place, address_type, target_place, new_type);
    }

    unsafe fn new_value(&mut self, value_tree: u32) -> u32 {
        let type_id = self.type_after_changes(value_tree);
        let target_place = self.reserve_for_type(type_id);
        self.write_value(value_tree, target_place);
        return target_place;
    }

    unsafe fn write_plain_value(&mut self, value_tree: u32, target_place: u32) {
        let outside = self.site;
        self.site = value_tree;
        self.write_value_of_any_kind(value_tree, target_place);
        self.site = outside;
    }

    // Choose the function for each kind of value
    unsafe fn write_value_of_any_kind(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        match node.kind {
            Node::Paren => self.write_value(node.first, target_place),
            Node::Literal => self.write_literal(value_tree, target_place),
            Node::ValuePath => self.write_path(value_tree, target_place),
            Node::FieldValue | Node::TupleField | Node::Index => {
                self.write_value_of_place(value_tree, target_place);
            }
            Node::Unary => self.write_unary(value_tree, target_place),
            Node::Binary => self.write_binary(value_tree, target_place),
            Node::Assign => {
                if tree(node.first).kind == Node::AnyPlace {
                    self.changed_place(child(value_tree, RIGHT_VALUE), false);
                    return;
                }
                self.write_assign(node.first, child(value_tree, RIGHT_VALUE));
            }
            Node::AssignOperator => self.write_assign_operator(value_tree),
            Node::Reference => {
                let slot = self.changed_place(node.first, node.flags & FLAG_MUT != 0);
                self.write_address(&slot, target_place);
            }
            Node::Cast => {
                let source_place = self.new_value(node.first);
                let old_type = self.type_after_changes(node.first);
                let new_type = self.type_before_changes(value_tree);
                self.write_cast(source_place, old_type, target_place, new_type);
            }
            Node::Range => self.write_range(value_tree, target_place),
            Node::Call => self.write_call(value_tree, target_place),
            Node::MethodCall => self.write_method_call(value_tree, target_place),
            Node::Tuple | Node::Array => self.write_list_value(value_tree, target_place),
            Node::Repeat => self.write_repeat(value_tree, target_place),
            Node::StructValue => self.write_struct_value(value_tree, target_place),
            Node::BlockValue => self.write_block_as_value(value_tree, target_place),
            Node::ConstBlock => self.write_block_value(node.first, target_place),
            Node::If => self.write_if(value_tree, target_place),
            Node::LetCondition => {
                self.write_condition_value(value_tree, target_place);
            }
            Node::While => self.write_while(value_tree, target_place),
            Node::Loop => self.write_loop(value_tree, target_place),
            Node::For => self.write_for(value_tree),
            Node::Match => self.write_match(value_tree, target_place),
            Node::Closure => self.write_closure_value(value_tree, target_place),
            Node::Return => {
                if tree(node.first).kind != Node::Nothing {
                    self.write_value(node.first, self.result);
                }
                self.write_return();
            }
            Node::Break => self.write_break(value_tree),
            Node::Continue => {
                let exit = self.find_exit(node.value);
                self.leave_scopes(exit.mark);
                self.write_jump(exit.next);
            }
            Node::Try => self.try_code(value_tree, target_place),
            Node::Yeet => self.write_yeet(value_tree),
            Node::TryBlock => self.write_try_block(value_tree, target_place),
            Node::FormatArguments => self.write_format(value_tree, target_place),
            Node::BuiltinValue => self.write_builtin(value_tree, target_place),
            // The processor can ignore pause: it only says that a loop waits
            Node::Assembly if is_pause(value_tree) => {}
            Node::Assembly => self.stop_here(b"asm is not done"),
            Node::AnyPlace => {}
            _ => self.fail(value_tree, b"this value is not done"),
        }
    }

    // The value of a variable, a field or an item of an array. It moves if its type is not Copy
    unsafe fn write_value_of_place(&mut self, value_tree: u32, target_place: u32) {
        let slot = self.place(value_tree, false);
        self.write_load(&slot, target_place);
        self.move_out(&slot);
    }

    // (a, b) or [a, b]
    unsafe fn write_list_value(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let type_id = self.type_before_changes(value_tree);
        let mark = self.owned_count;
        let mut current = node.first;
        let mut number: u32 = 0;
        while current != 0 {
            let part_place = if node.kind == Node::Array {
                let item_size = layout_of(type_part(type_id, INSIDE_TYPE)).size as u32;
                target_place + number * item_size
            } else {
                place_of_field(target_place, type_id, 0, number)
            };
            self.write_value(current, part_place);
            number += 1;
            let next = tree(current).next;
            self.drop_part_with_scope(current, part_place, next);
            current = next;
        }
        self.forget_parts(mark);
    }

    // A block with a label can end with break 'label value
    unsafe fn write_block_as_value(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let has_label = node.value != 0;
        if !has_label {
            self.keep_block(node.first, target_place);
            return;
        }
        let mark = self.owned_count;
        let mut end = self.new_label();
        self.open_exit(value_tree, 0, end, target_place);
        self.keep_block(node.first, target_place);
        self.exits_count -= 1;
        end = self.join_branches(mark, end);
        self.place_label(end);
    }

    unsafe fn write_literal(&mut self, value_tree: u32, target_place: u32) {
        let token_info = token(tree(value_tree).value as usize);
        let text = token_text(token_info);
        let type_id = self.type_before_changes(value_tree);
        let size = layout_of(type_id).size;
        match token_info.kind {
            TokenKind::Integer => {
                if flag_of(type_id) == WITH_FLOAT {
                    self.write_float_literal(text, size, target_place);
                    return;
                }
                let number_info = integer_value(text);
                self.write_number_at(target_place, number_info.low, size);
                if size == 16 {
                    self.write_number_at(target_place + 8, number_info.high, 8);
                }
            }
            TokenKind::Float => self.write_float_literal(text, size, target_place),
            TokenKind::Character => {
                // The character is after '
                self.write_number_at(target_place, character_value(text, 1).value as u64, 4)
            }
            TokenKind::Byte => {
                // The character is after b'
                self.write_number_at(target_place, character_value(text, 2).value as u64, 1)
            }
            TokenKind::Text | TokenKind::ByteText | TokenKind::CText => {
                self.write_text_literal(token_info, target_place, size);
            }
            // true or false
            _ => self.write_number_at(target_place, (token_info.value == K_TRUE) as u64, 1),
        }
    }

    // The text is in the memory of the program, and the value is its address, then its length
    unsafe fn write_text_literal(&mut self, literal: &Token, target_place: u32, size: u64) {
        let text = text_value(literal.kind, token_text(literal));
        let length = text.len() as u64;
        let memory = new_memory(length + 1, 1);
        copy_bytes(memory, text.as_ptr() as *mut u8, length);
        self.memory_address(target_place, memory as u64);
        let has_length = size == 16;
        if has_length {
            // The 0 at the end is a part of c"text"
            let end_size = (literal.kind == TokenKind::CText) as u64;
            self.write_number_at(target_place + 8, length + end_size, 8);
        }
    }

    unsafe fn write_float_literal(&mut self, text: &[u8], size: u64, target_place: u32) {
        let wide = real_bits(&float_value(text), size);
        self.write_number_at(target_place, wide.low, size);
        if size == 16 {
            self.write_number_at(target_place + 8, wide.high, 8);
        }
    }

    unsafe fn write_path(&mut self, value_tree: u32, target_place: u32) {
        let path_tree = tree(tree(value_tree).first);
        let has_a_place = is_variable_path(path_tree) || is_path_to(path_tree, Def::Static);
        if has_a_place {
            self.write_value_of_place(value_tree, target_place);
            return;
        }
        if is_parameter_path(path_tree) {
            // Constant that is a parameter
            let constant = self.concrete_type(parameter_as_type(path_tree.other));
            let size = layout_of(self.type_before_changes(value_tree)).size;
            self.write_number_at(target_place, constant_number(constant), size);
            if size == 16 {
                self.write_number_at(target_place + 8, upper_value(finish_type(constant)), 8);
            }
            return;
        }
        let used = used_by_tree(value_tree);
        if used == 0 {
            return;
        }
        let type_id = self.type_before_changes(value_tree);
        self.use_item(self.concrete_type(used), target_place, type_id);
    }

    // Value of a constant, or of a struct or variant without fields
    unsafe fn use_item(&mut self, used: u32, target_place: u32, type_id: u32) {
        if is_constructor(type_(used)) {
            if type_(type_id).kind == TypeKind::Named {
                let variant = variant_number(type_id, fields_of(type_(used).subject));
                self.set_variant(target_place, type_id, variant);
            }
            return;
        }
        let is_not_constant = tree(type_(used).subject).kind != Node::Constant;
        if is_not_constant {
            return;
        }
        choose_function(used);
        self.load_constant(CALLED_ITEM, CALLED_ARGUMENTS, target_place, type_id);
    }

    unsafe fn load_constant(&mut self, item: u32, arguments: u32, target_place: u32, type_id: u32) {
        let size = layout_of(type_id).size;
        let address = value_address(instance(VALUE, item, arguments));
        if size == 0 {
            return;
        }
        let address_place = self.reserve_in_frame(8, 8);
        self.memory_address(address_place, address);
        self.emit_instruction(Op::Load, 0, 0, target_place, address_place, size as u32);
    }

    // Write the tag of a variant, after its fields
    unsafe fn set_variant(&mut self, target_place: u32, type_id: u32, variant: u32) {
        let own_layout = layout_of(type_id);
        let has_no_tag = !is_named(type_(type_id), Def::Enum)
            || own_layout.tag_size == 0
            || own_layout.data_variant == variant;
        if has_no_tag {
            return;
        }
        let tag_place = target_place + own_layout.tag_offset as u32;
        self.write_number_at(tag_place, tag_of(type_id, variant), own_layout.tag_size);
    }

    unsafe fn write_range(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let last = child(value_tree, RANGE_LAST);
        let type_id = self.type_before_changes(value_tree);
        let has_first = tree(first).kind != Node::Nothing;
        let mark = self.owned_count;
        if has_first {
            let frame_place = place_of_field(target_place, type_id, 0, 0);
            self.write_value(first, frame_place);
            self.drop_part_with_scope(first, frame_place, last);
        }
        if tree(last).kind != Node::Nothing {
            self.write_value(
                last,
                place_of_field(target_place, type_id, 0, has_first as u32),
            );
        }
        self.forget_parts(mark);
        // RangeInclusive also says if it is finished
        if shape_of(type_id, 0).count == 3 {
            self.write_number_at(place_of_field(target_place, type_id, 0, 2), 0, 1);
        }
    }

    // [v; 5]
    unsafe fn write_repeat(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let item_type = type_part(type_id, INSIDE_TYPE);
        let count = array_length(type_id);
        let item_size = layout_of(item_type).size;
        let item = tree(value_tree).first;
        if count == 0 {
            let unused = new_place(false, self.new_value(item), item_type);
            self.drop_place(&unused);
            return;
        }
        self.write_value(item, target_place);
        let has_nothing_to_repeat = item_size == 0 || count == 1;
        if has_nothing_to_repeat {
            return;
        }
        // Each copy takes all that is already written: 1 item, then 2, then 4
        let total = item_size * count;
        let mut done = item_size;
        while done < total {
            let mut copied = done;
            if done + copied > total {
                copied = total - done;
            }
            self.write_copy(target_place + done as u32, target_place, copied);
            done += copied;
        }
    }

    // Name { a, ..base } or Name { a, .. }: the fields that are not written come from the base, or
    // from their default values
    unsafe fn load_other_fields(
        &mut self,
        value_tree: u32,
        target_place: u32,
        type_id: u32,
        variant: u32,
    ) {
        let fields = used_by_tree(value_tree);
        let base = tree(value_tree).last;
        let has_base = tree(base).kind != Node::Nothing;
        let base_place = if has_base {
            self.changed_place(base, false)
        } else {
            new_place(false, target_place, type_id)
        };
        let mut field = tree(fields).first;
        let mut number: u32 = 0;
        while field != 0 {
            let frame_place = place_of_field(target_place, type_id, variant, number);
            let is_missing = !has_field_value(value_tree, fields, field);
            let comes_from_base = is_missing && has_base;
            if comes_from_base {
                let base_field = self.field_place(&base_place, variant, number);
                self.write_load(&base_field, frame_place);
                self.move_out(&base_field);
            } else if is_missing {
                self.default_field(value_tree, field, frame_place, type_id);
            }
            field = tree(field).next;
            number += 1;
        }
    }

    unsafe fn default_field(
        &mut self,
        value_tree: u32,
        field: u32,
        target_place: u32,
        type_id: u32,
    ) {
        if constant_value(field) == 0 {
            let start = tree(value_tree).start as usize;
            fail_at(tree_file(value_tree), start, b"a field has no value");
        }
        let field_type = finish_type(type_of_field(field, type_id));
        self.load_constant(field, type_id, target_place, field_type);
    }

    unsafe fn write_struct_value(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let fields = used_by_tree(value_tree);
        let variant = variant_number(type_id, fields);
        let mut field = tree(tree(value_tree).first).next;
        let mark = self.owned_count;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let number = field_place_number(fields, tree(field).value);
                let frame_place = place_of_field(target_place, type_id, variant, number);
                self.write_value(tree(field).first, frame_place);
                self.drop_part_with_scope(tree(field).first, frame_place, tree(field).next);
            }
            field = tree(field).next;
        }
        if tree(value_tree).flags & FLAG_REST != 0 {
            self.load_other_fields(value_tree, target_place, type_id, variant);
        }
        self.forget_parts(mark);
        self.set_variant(target_place, type_id, variant);
    }

    // The variable that a closure captures, or a part of it, like a.b
    unsafe fn capture_source(&mut self, capture: &Capture) -> Slot {
        let mut slot = self.variable_place(capture.variable);
        let mut step: u32 = 0;
        while step < capture.steps_count {
            let field = capture_step(capture.steps + step);
            slot = if field == STEP_DEREF {
                self.pointed_place(&slot, capture.mode == BY_MUT)
            } else {
                self.field_place(&slot, 0, field)
            };
            step += 1;
        }
        return slot;
    }

    // The value of a closure is its captures, like the fields of a struct
    unsafe fn write_closure_value(&mut self, value_tree: u32, target_place: u32) {
        let type_id = self.type_before_changes(value_tree);
        let mut capture_number = first_capture_of(value_tree);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = capture_with_number(capture_number);
            let source = self.capture_source(capture);
            let frame_place = place_of_field(target_place, type_id, 0, i);
            if capture.mode == BY_COPY {
                self.write_load(&source, frame_place);
                self.move_out(&source);
            } else {
                self.write_address(&source, frame_place);
            }
            i += 1;
            capture_number = capture.next;
        }
    }

    unsafe fn result_type(&self) -> u32 {
        if self.closure != 0 {
            return type_part(self.closure_type(), SIGNATURE_RESULT);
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
            let has_text =
                kind == TokenKind::Integer || kind == TokenKind::Name || kind == TokenKind::RawName;
            if kind == TokenKind::Float {
                self.fail(value_tree, b"0.1 in offset_of is not done");
            }
            let is_variant = has_text && variant_fields == 0 && is_named(type_(type_id), Def::Enum);
            if is_variant {
                variant_fields = fields_of_variant(type_id, token(i).value);
                variant = variant_number(type_id, variant_fields);
            } else if has_text {
                let number_info = if kind == TokenKind::Integer {
                    integer_value(token_text(token(i))).low as u32
                } else if variant_fields != 0 {
                    field_place_number(variant_fields, token(i).value)
                } else {
                    field_number(type_id, token(i).value)
                };
                offset += field_offset(type_id, variant, number_info);
                type_id = type_of_variant_field(type_id, variant, number_info);
                variant = 0;
                variant_fields = 0;
            }
            i += 1;
        }
        return offset;
    }

    unsafe fn write_builtin(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        if node.value == K_TYPE_ASCRIBE {
            self.write_value(node.first, target_place);
            return;
        }
        if node.value == K_OFFSET_OF {
            let offset = self.offset_of(value_tree);
            self.write_number_at(target_place, offset, 8);
            return;
        }
        self.fail(value_tree, b"this builtin is not done");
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
