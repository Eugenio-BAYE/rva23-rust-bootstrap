// Copyright (C) 2026 Eugenio BAYE

// Code for the places: where a variable, a field or an item is, and how to read or write it

impl Builder {
    // Address of a place, and what is after it for a slice or a dyn Trait
    unsafe fn write_address(&mut self, slot: &Slot, target_place: u32) {
        let has_address_in_frame = slot.is_address && slot.offset == 0;
        if has_address_in_frame {
            self.write_copy(target_place, slot.frame_place, 8);
        } else if slot.is_address {
            self.emit_instruction(Op::Move, 8, 0, target_place, slot.frame_place, slot.offset);
        } else {
            let size = layout_of(slot.type_id).size as u32;
            let place = slot.frame_place + slot.offset;
            self.emit_instruction(Op::Address, 8, 0, target_place, place, size);
        }
        let has_extra = slot.extra != NO_PLACE && extra_of(slot.type_id) != THIN;
        if has_extra {
            self.write_copy(target_place + 8, slot.extra, 8);
        }
    }

    // Where the frame has the address of a value that is not in the frame
    unsafe fn place_of_address(&mut self, slot: &Slot) -> u32 {
        if slot.offset == 0 {
            return slot.frame_place;
        }
        let address_place = self.reserve_in_frame(8, 8);
        self.emit_instruction(Op::Move, 8, 0, address_place, slot.frame_place, slot.offset);
        return address_place;
    }

    unsafe fn write_load(&mut self, slot: &Slot, target_place: u32) {
        let size = layout_of(slot.type_id).size;
        if size == 0 {
            return;
        }
        if slot.is_virtual {
            self.load_virtual(slot, target_place);
            return;
        }
        if !slot.is_address {
            self.write_copy(target_place, slot.frame_place + slot.offset, size);
            return;
        }
        let address_place = self.place_of_address(slot);
        self.emit_instruction(Op::Load, 0, 0, target_place, address_place, size as u32);
    }

    // A closure that uses a reference r has only the address of *r, which is the value of r
    unsafe fn load_virtual(&mut self, slot: &Slot, target_place: u32) {
        if type_(slot.type_id).kind != TypeKind::Reference {
            stop_with_message(b"a closure uses a value that it does not have");
        }
        let inside = self.pointed_place(slot, false);
        self.write_address(&inside, target_place);
    }

    unsafe fn write_store(&mut self, slot: &Slot, source_place: u32) {
        let size = layout_of(slot.type_id).size;
        if size == 0 {
            return;
        }
        if !slot.is_address {
            self.write_copy(slot.frame_place + slot.offset, source_place, size);
            return;
        }
        let address_place = self.place_of_address(slot);
        self.emit_instruction(Op::Store, 0, 0, address_place, source_place, size as u32);
    }

    unsafe fn field_place(&mut self, slot: &Slot, variant: u32, number: u32) -> Slot {
        let type_id = type_of_variant_field(slot.type_id, variant, number);
        let step = (variant << 16) | number;
        if slot.is_virtual {
            return self.virtual_place(slot, step, type_id);
        }
        let mut path: u32 = 0;
        if needs_drop(type_id) {
            path = self.child_path(slot.path, step);
        }
        if extra_of(type_id) == TABLE {
            return self.last_field(slot, type_id);
        }
        let offset = field_offset(slot.type_id, variant, number) as u32;
        let mut field = slot_at(slot, offset, type_id);
        field.extra = slot.extra;
        field.path = path;
        return field;
    }

    // Field whose place depends on the alignment that its table says
    unsafe fn last_field(&mut self, slot: &Slot, type_id: u32) -> Slot {
        let size = self.reserve_in_frame(8, 8);
        let align = self.reserve_in_frame(8, 8);
        self.value_size(type_id, slot.extra, size, align);
        self.limit_to_packing(slot.type_id, align);
        let offset = self.new_number(self.end_before_last(slot.type_id));
        self.round_to(offset, align);
        let start = self.reserve_in_frame(16, 8);
        self.write_address(slot, start);
        let frame_place = self.reserve_in_frame(8, 8);
        self.emit_instruction(Op::Add, 8, 0, frame_place, start, offset);
        let mut field = new_place(true, frame_place, type_id);
        field.extra = slot.extra;
        return field;
    }

    // The value whose address is at this place
    unsafe fn behind_address(&mut self, slot: &Slot, is_box: bool) -> Slot {
        let inside = type_part(slot.type_id, INSIDE_TYPE);
        if slot.is_virtual {
            return self.virtual_place(slot, BOX_INSIDE, inside);
        }
        let mut pointer_place = slot.frame_place + slot.offset;
        if slot.is_address {
            let pointer_size = if extra_of(inside) != THIN { 16 } else { 8 };
            pointer_place = self.reserve_in_frame(pointer_size, 8);
            let mut pointer = *slot;
            pointer.extra = NO_PLACE;
            pointer.type_id = type_of(TypeKind::Pointer, 0, inside);
            pointer.path = 0;
            self.write_load(&pointer, pointer_place);
        }
        let mut place = place_behind_pointer(pointer_place, inside);
        let has_inside_to_drop = is_box && needs_drop(inside);
        if has_inside_to_drop {
            place.path = self.child_path(slot.path, BOX_INSIDE);
        }
        return place;
    }

    // The place that a reference, a pointer or a Box shows
    unsafe fn pointed_place(&mut self, slot: &Slot, is_mut: bool) -> Slot {
        let type_info = type_(slot.type_id);
        let is_box = is_box(type_info);
        let has_address = is_address(type_info) || is_box;
        if has_address {
            return self.behind_address(slot, is_box);
        }
        return self.place_from_deref(slot, is_mut);
    }

    // *x, for a type with its own Deref or DerefMut: call it, and use the reference that it gives
    unsafe fn place_from_deref(&mut self, slot: &Slot, is_mut: bool) -> Slot {
        let own = type_of(TypeKind::Reference, is_mut as u32, slot.type_id);
        let argument = self.reserve_for_type(own);
        self.write_address(slot, argument);
        let target = finish_type(type_after_deref(slot.type_id));
        let result = type_of(TypeKind::Reference, is_mut as u32, target);
        let result_place = self.reserve_for_type(result);
        let start = begin_arguments();
        push_argument(argument, own);
        let used_trait = if is_mut {
            core_item(b"ops", b"DerefMut")
        } else {
            CORE[C_DEREF]
        };
        let name: &[u8] = if is_mut { b"deref_mut" } else { b"deref" };
        let trait_use_id = trait_use_of(used_trait, slot.type_id, 0);
        self.call_method(trait_use_id, name, start, result_place, result);
        return place_behind_pointer(result_place, target);
    }

    unsafe fn forget_variables(&mut self) {
        while self.used_count > 0 {
            self.used_count -= 1;
            let variable = *self.used.add(self.used_count);
            self.forget_place(variable);
        }
    }

    // The table has the place + 1, because 0 is for a variable without a place
    unsafe fn place_of_variable(&self, variable: u32) -> u32 {
        let written_place = *self.variables.add(variable as usize);
        if written_place == 0 {
            return NO_PLACE;
        }
        return written_place - 1;
    }

    unsafe fn forget_place(&self, variable: u32) {
        *self.variables.add(variable as usize) = 0;
    }

    unsafe fn set_variable_place(&mut self, variable: u32, frame_place: u32) {
        *self.variables.add(variable as usize) = frame_place + 1;
        *self.used.add(self.used_count) = variable;
        self.used_count += 1;
    }

    unsafe fn variable_place(&mut self, variable: u32) -> Slot {
        let frame_place = self.place_of_variable(variable);
        let type_id = self.concrete_type(type_of_variable(variable));
        if frame_place != NO_PLACE {
            let mut slot = new_place(false, frame_place, type_id);
            if needs_drop(type_id) {
                slot.path = *self.roots.add(variable as usize);
            }
            return slot;
        }
        if self.closure == 0 {
            self.fail(variable, b"variable without a place");
        }
        // Variable of the function around
        let path = self.root_path(variable);
        return self.captured_place(path, type_id);
    }

    unsafe fn virtual_place(&mut self, slot: &Slot, key: u32, type_id: u32) -> Slot {
        let path = self.child_path(slot.path, key);
        return self.captured_place(path, type_id);
    }

    // The place that the closure has for a part of a variable, or a virtual one
    unsafe fn captured_place(&mut self, path: u32, type_id: u32) -> Slot {
        let number = self.path_with_number(path).capture;
        if number == 0 {
            let mut slot = new_place(false, 0, type_id);
            slot.path = path;
            slot.is_virtual = true;
            return slot;
        }
        let mut capture = first_capture_of(self.closure);
        let mut i: u32 = 1;
        while i < number {
            capture = capture_with_number(capture).next;
            i += 1;
        }
        // A closure is like a struct, with one field for each capture
        let captures = new_place(true, self.captured, self.closure_type());
        let mut slot = self.field_place(&captures, 0, number - 1);
        let is_reference_captured = capture_with_number(capture).mode != BY_COPY;
        if is_reference_captured {
            return self.pointed_place(&slot, false);
        }
        // Only a closure that is called once can give it away
        let is_dropped_here = needs_drop(type_id) && runs_only_once(self.closure);
        slot.path = if is_dropped_here { path } else { 0 };
        return slot;
    }

    // Give their number to the parts of variables that the closure has
    unsafe fn note_captures(&mut self) {
        let mut current = first_capture_of(self.closure);
        let mut number: u32 = 0;
        while current != 0 {
            let capture = capture_with_number(current);
            let mut path = self.root_path(capture.variable);
            let mut step: u32 = 0;
            while step < capture.steps_count {
                let mut key = capture_step(capture.steps + step);
                if key == STEP_DEREF {
                    key = BOX_INSIDE;
                }
                path = self.child_path(path, key);
                step += 1;
            }
            number += 1;
            self.path_with_number(path).capture = number;
            current = capture.next;
        }
    }

    unsafe fn closure_type(&self) -> u32 {
        return self.concrete_type(type_of_tree(self.closure));
    }

    unsafe fn fail(&self, tree_id: u32, message: &[u8]) {
        flush();
        write(2, instance_name(self.instance));
        write(2, b": ");
        fail_at(tree_file(tree_id), tree(tree_id).start as usize, message);
    }

    /// Finds where a value is, or computes it in a temporary place.
    ///
    /// For `v.x`, it is the place of the variable `v` and the distance of the field `x`: nothing is
    /// read. For `f(1)`, the function is called and its result gets a place.
    ///
    /// A value can still change after this, for example with a deref: see changed_place.
    unsafe fn place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let node = tree(value_tree);
        match node.kind {
            Node::Paren => return self.changed_place(node.first, is_mut),
            Node::ValuePath => {
                let path = tree(node.first);
                if is_variable_path(path) {
                    return self.variable_place(path.other);
                }
                if is_path_to(path, Def::Static) {
                    let item = defined_static(definition(path.other).tree);
                    let type_id = self.type_before_changes(value_tree);
                    return self.place_of_constant(instance(VALUE, item, UNIT), type_id);
                }
            }
            Node::FieldValue => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, field_number(base.type_id, node.value));
            }
            Node::TupleField => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, tuple_field_number(value_tree));
            }
            Node::Unary => {
                if node.value as u8 == b'*' {
                    let base = self.changed_place(node.first, is_mut);
                    return self.pointed_place(&base, is_mut);
                }
            }
            Node::Index => return self.index_place(value_tree, is_mut),
            _ => {}
        }
        let type_id = self.type_before_changes(value_tree);
        let can_be_static =
            !is_mut && is_fixed(value_tree) && is_shared_value(value_tree, self.arguments);
        if can_be_static {
            // The value lives as long as the program
            set_is_promoted_value(value_tree, true);
            set_item_of_value(value_tree, self.item);
            let constant = instance(VALUE, value_tree, self.arguments);
            return self.place_of_constant(constant, type_id);
        }
        let target_place = self.reserve_for_type(type_id);
        self.write_plain_value(value_tree, target_place);
        return self.temporary_place(value_tree, target_place, type_id);
    }

    // A constant or a static is in the memory of the program
    unsafe fn place_of_constant(&mut self, constant: u32, type_id: u32) -> Slot {
        let frame_place = self.reserve_in_frame(8, 8);
        self.memory_address(frame_place, value_address(constant));
        return new_place(true, frame_place, type_id);
    }

    unsafe fn temporary_place(&mut self, value_tree: u32, frame_place: u32, type_id: u32) -> Slot {
        let mut slot = new_place(false, frame_place, type_id);
        let is_extended = has_extended_life(value_tree);
        // The value of a constant can keep a reference to it
        let is_dropped_here = !is_extended || !self.is_constant;
        if is_extended {
            self.kept_top = self.top;
        }
        if is_dropped_here {
            let role = if is_extended {
                Role::Extended
            } else {
                Role::Temporary
            };
            slot.path = self.drop_with_scope(value_tree, &slot, role);
        }
        return slot;
    }

    unsafe fn changed_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let is_other_type = borrow_type_of(value_tree) != 0 || changed_type_of(value_tree) != 0;
        if is_other_type {
            let type_id = self.type_after_changes(value_tree);
            let target_place = self.reserve_for_type(type_id);
            self.write_value(value_tree, target_place);
            return self.temporary_place(value_tree, target_place, type_id);
        }
        return self.place_behind(value_tree, is_mut);
    }

    unsafe fn place_behind(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let slot = self.place(value_tree, is_mut);
        return self.follow_derefs(&slot, derefs_count_of(value_tree), is_mut);
    }

    // The place of **x is after two derefs of x
    unsafe fn follow_derefs(&mut self, start: &Slot, count: u8, is_mut: bool) -> Slot {
        let mut slot = *start;
        let mut derefs = count;
        while derefs > 0 {
            slot = self.pointed_place(&slot, is_mut);
            derefs -= 1;
        }
        return slot;
    }

    unsafe fn index_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        // A panic of the index shows the place of this value
        let old_site = self.site;
        self.site = value_tree;
        let slot = self.element_place(value_tree, is_mut);
        self.site = old_site;
        return slot;
    }

    // a[i]
    unsafe fn element_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let base = self.changed_place(tree(value_tree).first, is_mut);
        let index_tree = child(value_tree, INDEX_NUMBER);
        let index_type = self.type_after_changes(index_tree);
        let index = self.reserve_for_type(index_type);
        self.write_value(index_tree, index);
        let is_array = type_(base.type_id).kind == TypeKind::Array;
        let is_slice = type_(base.type_id).kind == TypeKind::Slice;
        let has_elements = is_array || is_slice;
        let has_plain_index = has_elements && is_primitive(index_type, K_USIZE);
        if !has_plain_index {
            let type_id = self.type_before_changes(value_tree);
            return self.place_from_index(&base, index, index_type, type_id, is_mut);
        }
        let length = self.place_of_length(&base);
        self.check_index(index, length);
        return self.element(&base, type_part(base.type_id, INSIDE_TYPE), index);
    }

    // a[i], for a type with its own Index or IndexMut, like Vec: call it, and use the reference
    // that it gives
    unsafe fn place_from_index(
        &mut self,
        base: &Slot,
        index: u32,
        index_type: u32,
        type_id: u32,
        is_mut: bool,
    ) -> Slot {
        let own = type_of(TypeKind::Reference, is_mut as u32, base.type_id);
        let argument = self.reserve_for_type(own);
        self.write_address(base, argument);
        let result = type_of(TypeKind::Reference, is_mut as u32, type_id);
        let result_place = self.reserve_for_type(result);
        let start = begin_arguments();
        push_argument(argument, own);
        push_argument(index, index_type);
        let used_trait = if is_mut {
            core_item(b"ops", b"IndexMut")
        } else {
            CORE[C_INDEX]
        };
        let name: &[u8] = if is_mut { b"index_mut" } else { b"index" };
        let trait_use_id = trait_use_of(used_trait, base.type_id, index_type);
        IS_INDEX_CALL = true;
        self.call_method(trait_use_id, name, start, result_place, result);
        IS_INDEX_CALL = false;
        return place_behind_pointer(result_place, type_id);
    }

    // The length of an array is in its type, and the one of a slice is after its address
    unsafe fn place_of_length(&mut self, list: &Slot) -> u32 {
        if type_(list.type_id).kind == TypeKind::Slice {
            return list.extra;
        }
        return self.new_number(array_length(list.type_id));
    }

    unsafe fn check_index(&mut self, index: u32, length: u32) {
        let answer_place = self.reserve_in_frame(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.emit_instruction(Op::Less, 8, 0, answer_place, index, length);
        self.jump_if_zero(answer_place, wrong);
        self.write_jump(end);
        self.place_label(wrong);
        let start = begin_arguments();
        push_argument(index, primitive_type(K_USIZE));
        push_argument(length, primitive_type(K_USIZE));
        self.call_core(b"panicking", b"panic_bounds_check", start);
        self.place_label(end);
    }

    // Its address is the start of the array + index * size
    unsafe fn element(&mut self, base: &Slot, type_id: u32, index: u32) -> Slot {
        let size = layout_of(type_id).size;
        let element_address = self.reserve_in_frame(8, 8);
        let start_address = self.reserve_in_frame(16, 8);
        self.write_address(base, start_address);
        let size_place = self.new_number(size);
        self.emit_instruction(Op::Mul, 8, 0, element_address, index, size_place);
        self.emit_instruction(
            Op::Add,
            8,
            0,
            element_address,
            start_address,
            element_address,
        );
        return new_place(true, element_address, type_id);
    }
}
