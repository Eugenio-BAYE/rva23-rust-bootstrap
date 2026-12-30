// Copyright (C) 2026 Eugenio BAYE

// Code for the places: where a variable, a field or an item is, and how to read or write it

impl Builder {
    // Address of a place, and what is after it for a slice or a dyn Trait
    unsafe fn write_address(&mut self, slot: &Slot, target_place: u32) {
        if slot.is_address {
            if slot.offset == 0 {
                self.write_copy(target_place, slot.frame_place, 8);
            } else {
                self.emit_instruction(Op::Move, 8, 0, target_place, slot.frame_place, slot.offset);
            }
        } else {
            let size = layout_of(slot.type_id).size as u32;
            self.emit_instruction(
                Op::Address,
                8,
                0,
                target_place,
                slot.frame_place + slot.offset,
                size,
            );
        }
        let has_extra = slot.extra != NO_PLACE && extra_of(slot.type_id) != THIN;
        if has_extra {
            self.write_copy(target_place + 8, slot.extra, 8);
        }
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
        let mut frame_place = slot.frame_place;
        if slot.offset != 0 {
            frame_place = self.reserve_in_frame(8, 8);
            self.emit_instruction(Op::Move, 8, 0, frame_place, slot.frame_place, slot.offset);
        }
        self.emit_instruction(Op::Load, 0, 0, target_place, frame_place, size as u32);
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
        let mut frame_place = slot.frame_place;
        if slot.offset != 0 {
            frame_place = self.reserve_in_frame(8, 8);
            self.emit_instruction(Op::Move, 8, 0, frame_place, slot.frame_place, slot.offset);
        }
        self.emit_instruction(Op::Store, 0, 0, frame_place, source_place, size as u32);
    }

    unsafe fn field_place(&mut self, slot: &Slot, variant: u32, number: u32) -> Slot {
        let type_id = type_of_variant_field(slot.type_id, variant, number);
        if slot.is_virtual {
            return self.virtual_place(slot, variant << 16 | number, type_id);
        }
        let path = if needs_drop(type_id) {
            self.child_path(slot.path, variant << 16 | number)
        } else {
            0
        };
        if extra_of(type_id) == TABLE {
            return self.last_field(slot, type_id);
        }
        return Slot {
            is_address: slot.is_address,
            frame_place: slot.frame_place,
            offset: slot.offset + field_offset(slot.type_id, variant, number) as u32,
            extra: slot.extra,
            type_id: type_id,
            path,
            is_virtual: false,
        };
    }

    // Field whose place depends on the alignment that its table says
    unsafe fn last_field(&mut self, slot: &Slot, type_id: u32) -> Slot {
        let size = self.reserve_in_frame(8, 8);
        let align = self.reserve_in_frame(8, 8);
        self.value_size(type_id, slot.extra, size, align);
        let offset = self.new_number(self.end_before_last(slot.type_id));
        self.round_to(offset, align);
        let start = self.reserve_in_frame(16, 8);
        self.write_address(slot, start);
        let frame_place = self.reserve_in_frame(8, 8);
        self.emit_instruction(Op::Add, 8, 0, frame_place, start, offset);
        return Slot {
            is_address: true,
            frame_place: frame_place,
            offset: 0,
            extra: slot.extra,
            type_id: type_id,
            path: 0,
            is_virtual: false,
        };
    }

    // The address is in the slot itself
    unsafe fn behind_address(&mut self, slot: &Slot, is_box: bool) -> Slot {
        let inside = type_part(slot.type_id, INSIDE_TYPE);
        if slot.is_virtual {
            return self.virtual_place(slot, BOX_INSIDE, inside);
        }
        let mut frame_place = slot.frame_place + slot.offset;
        let has_extra = extra_of(inside) != THIN;
        if slot.is_address {
            frame_place = self.reserve_in_frame(if has_extra { 16 } else { 8 }, 8);
            let pointer = Slot {
                is_address: true,
                frame_place: slot.frame_place,
                offset: slot.offset,
                extra: NO_PLACE,
                type_id: type_of(TypeKind::Pointer, 0, inside),
                path: 0,
                is_virtual: false,
            };
            self.write_load(&pointer, frame_place);
        }
        let has_inside_to_drop = is_box && needs_drop(inside);
        let path = if has_inside_to_drop {
            self.child_path(slot.path, BOX_INSIDE)
        } else {
            0
        };
        return Slot {
            is_address: true,
            frame_place: frame_place,
            offset: 0,
            extra: if has_extra { frame_place + 8 } else { NO_PLACE },
            type_id: inside,
            path,
            is_virtual: false,
        };
    }

    // The place that a reference, a pointer or a Box shows
    unsafe fn pointed_place(&mut self, slot: &Slot, is_mut: bool) -> Slot {
        let type_info = type_(slot.type_id);
        let is_box = is_box(type_info);
        let has_address =
            type_info.kind == TypeKind::Reference || type_info.kind == TypeKind::Pointer || is_box;
        if has_address {
            return self.behind_address(slot, is_box);
        }
        // Deref and DerefMut
        let own = type_of(TypeKind::Reference, is_mut as u32, slot.type_id);
        let argument = self.reserve_for_type(own);
        self.write_address(slot, argument);
        let target = finish_type(type_after_deref(slot.type_id));
        let result = type_of(TypeKind::Reference, is_mut as u32, target);
        let target_place = self.reserve_for_type(result);
        let start = begin_arguments();
        push_argument(argument, own);
        let trait_use_id = if is_mut {
            trait_use_of(core_item(b"ops", b"DerefMut"), slot.type_id, 0)
        } else {
            trait_use_of(CORE[C_DEREF], slot.type_id, 0)
        };
        self.call_method(
            trait_use_id,
            if is_mut { b"deref_mut" } else { b"deref" },
            start,
            target_place,
            result,
        );
        return Slot {
            is_address: true,
            frame_place: target_place,
            offset: 0,
            extra: if extra_of(target) != THIN {
                target_place + 8
            } else {
                NO_PLACE
            },
            type_id: target,
            path: 0,
            is_virtual: false,
        };
    }

    unsafe fn forget_variables(&mut self) {
        while self.used_count > 0 {
            self.used_count -= 1;
            *self.variables.add(*self.used.add(self.used_count) as usize) = 0;
        }
    }

    unsafe fn set_variable_place(&mut self, variable: u32, frame_place: u32) {
        *self.variables.add(variable as usize) = frame_place + 1;
        *self.used.add(self.used_count) = variable;
        self.used_count += 1;
    }

    unsafe fn variable_place(&mut self, variable: u32) -> Slot {
        let frame_place = *self.variables.add(variable as usize);
        let type_id = self.concrete_type(type_of_variable(variable));
        let root = if needs_drop(type_id) {
            *self.roots.add(variable as usize)
        } else {
            0
        };
        if frame_place != 0 {
            return Slot {
                is_address: false,
                frame_place: frame_place - 1,
                offset: 0,
                extra: NO_PLACE,
                type_id: type_id,
                path: root,
                is_virtual: false,
            };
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
        let number = (*self.paths.add(path as usize)).capture;
        if number == 0 {
            return Slot {
                is_address: false,
                frame_place: 0,
                offset: 0,
                extra: NO_PLACE,
                type_id: type_id,
                path,
                is_virtual: true,
            };
        }
        let mut first_capture = first_capture_of(self.closure);
        let mut i: u32 = 1;
        while i < number {
            first_capture = capture_with_number(first_capture).next;
            i += 1;
        }
        let env = new_place(true, self.captured, self.closure_type());
        let mut slot = self.field_place(&env, 0, number - 1);
        let is_reference_captured = capture_with_number(first_capture).mode != BY_COPY;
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
        let mut capture_number = first_capture_of(self.closure);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = capture_with_number(capture_number);
            let mut path = self.root_path(capture.variable);
            let mut step: u32 = 0;
            while step < capture.steps_count {
                let one = capture_step(capture.steps + step);
                path = self.child_path(path, if one == STEP_DEREF { BOX_INSIDE } else { one });
                step += 1;
            }
            i += 1;
            (*self.paths.add(path as usize)).capture = i;
            capture_number = capture.next;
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

    // Slot of a value before its changes. A value that is not in a variable gets a
    // temporary place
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
                    let frame_place = self.reserve_in_frame(8, 8);
                    let item = defined_static(definition(path.other).tree);
                    let static_instance = instance(VALUE, item, UNIT);
                    let memory = value_address(static_instance);
                    self.emit_instruction(
                        Op::Memory,
                        8,
                        0,
                        frame_place,
                        memory as u32,
                        (memory >> 32) as u32,
                    );
                    return new_place(true, frame_place, self.type_before_changes(value_tree));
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
            let frame_place = self.reserve_in_frame(8, 8);
            let constant_instance = instance(VALUE, value_tree, self.arguments);
            self.memory_address(frame_place, value_address(constant_instance));
            return new_place(true, frame_place, type_id);
        }
        let target_place = self.reserve_for_type(type_id);
        self.write_plain_value(value_tree, target_place);
        return self.temporary_place(value_tree, target_place, type_id);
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
        let mut slot = self.place(value_tree, is_mut);
        let mut derefs = derefs_count_of(value_tree);
        while derefs > 0 {
            slot = self.pointed_place(&slot, is_mut);
            derefs -= 1;
        }
        return slot;
    }

    unsafe fn index_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let outside = self.site;
        self.site = value_tree;
        let slot = self.site_index_place(value_tree, is_mut);
        self.site = outside;
        return slot;
    }

    // a[i]. If a is not an array or a slice, the place is what index() or index_mut()
    // gives
    unsafe fn site_index_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let first = tree(value_tree).first;
        let base = self.changed_place(first, is_mut);
        let index_tree = child(value_tree, INDEX_NUMBER);
        let index_type = self.type_after_changes(index_tree);
        let type_kind = type_(base.type_id).kind;
        let index = self.reserve_for_type(index_type);
        self.write_value(index_tree, index);
        let is_plain_index = (type_kind == TypeKind::Array || type_kind == TypeKind::Slice)
            && is_primitive(index_type, K_USIZE);
        if is_plain_index {
            let one = type_part(base.type_id, INSIDE_TYPE);
            let length = if type_kind == TypeKind::Array {
                self.new_number(constant_number(type_part(base.type_id, ARRAY_COUNT)))
            } else {
                base.extra
            };
            self.check_index(index, length);
            return self.element(&base, one, index);
        }
        let own = type_of(TypeKind::Reference, is_mut as u32, base.type_id);
        let argument = self.reserve_for_type(own);
        self.write_address(&base, argument);
        let type_id = self.type_before_changes(value_tree);
        let result = type_of(TypeKind::Reference, is_mut as u32, type_id);
        let target_place = self.reserve_for_type(result);
        let start = begin_arguments();
        push_argument(argument, own);
        push_argument(index, index_type);
        let index_trait = if is_mut {
            core_item(b"ops", b"IndexMut")
        } else {
            CORE[C_INDEX]
        };
        let trait_use_id = trait_use_of(index_trait, base.type_id, index_type);
        IS_INDEX_CALL = true;
        self.call_method(
            trait_use_id,
            if is_mut { b"index_mut" } else { b"index" },
            start,
            target_place,
            result,
        );
        IS_INDEX_CALL = false;
        return Slot {
            is_address: true,
            frame_place: target_place,
            offset: 0,
            extra: if extra_of(type_id) != THIN {
                target_place + 8
            } else {
                NO_PLACE
            },
            type_id: type_id,
            path: 0,
            is_virtual: false,
        };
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

    // The value number index, of the type one, from the start of a slice
    unsafe fn element(&mut self, base: &Slot, one: u32, index: u32) -> Slot {
        let own_layout = layout_of(one);
        let size = own_layout.size;
        let frame_place = self.reserve_in_frame(8, 8);
        let first = self.reserve_in_frame(16, 8);
        self.write_address(base, first);
        let step = self.new_number(size);
        self.emit_instruction(Op::Mul, 8, 0, frame_place, index, step);
        self.emit_instruction(Op::Add, 8, 0, frame_place, first, frame_place);
        return new_place(true, frame_place, one);
    }
}
