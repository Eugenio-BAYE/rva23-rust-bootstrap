// Copyright (C) 2026 Eugenio BAYE

// Code for the places: where a variable, a field or an item is, and how to read or write it

impl Builder {
    // Address of a place, and what is after it for a slice or a dyn Trait
    unsafe fn address(&mut self, slot: &Slot, to: u32) {
        if slot.is_address {
            if slot.offset == 0 {
                self.copy(to, slot.at, 8);
            } else {
                self.emit(Op::Move, 8, 0, to, slot.at, slot.offset);
            }
        } else {
            let size = layout(slot.kind).size as u32;
            self.emit(Op::Address, 8, 0, to, slot.at + slot.offset, size);
        }
        let has_extra = slot.extra != NO_PLACE && extra_of(slot.kind) != THIN;
        if has_extra {
            self.copy(to + 8, slot.extra, 8);
        }
    }

    unsafe fn load(&mut self, slot: &Slot, to: u32) {
        let size = layout(slot.kind).size;
        if size == 0 {
            return;
        }
        if slot.is_virtual {
            self.load_virtual(slot, to);
            return;
        }
        if !slot.is_address {
            self.copy(to, slot.at + slot.offset, size);
            return;
        }
        let mut at = slot.at;
        if slot.offset != 0 {
            at = self.space(8, 8);
            self.emit(Op::Move, 8, 0, at, slot.at, slot.offset);
        }
        self.emit(Op::Load, 0, 0, to, at, size as u32);
    }

    // A closure that uses a reference r has only the address of *r, which is the value of r
    unsafe fn load_virtual(&mut self, slot: &Slot, to: u32) {
        if type_(slot.kind).is != Is::Reference {
            stop(b"a closure uses a value that it does not have");
        }
        let inside = self.behind(slot, false);
        self.address(&inside, to);
    }

    unsafe fn store(&mut self, slot: &Slot, from: u32) {
        let size = layout(slot.kind).size;
        if size == 0 {
            return;
        }
        if !slot.is_address {
            self.copy(slot.at + slot.offset, from, size);
            return;
        }
        let mut at = slot.at;
        if slot.offset != 0 {
            at = self.space(8, 8);
            self.emit(Op::Move, 8, 0, at, slot.at, slot.offset);
        }
        self.emit(Op::Store, 0, 0, at, from, size as u32);
    }

    unsafe fn field_place(&mut self, slot: &Slot, variant: u32, number: u32) -> Slot {
        let kind = field_kind(slot.kind, variant, number);
        if slot.is_virtual {
            return self.virtual_place(slot, variant << 16 | number, kind);
        }
        let path = if needs_drop(kind) {
            self.child_path(slot.path, variant << 16 | number)
        } else {
            0
        };
        if extra_of(kind) == TABLE {
            return self.last_field(slot, kind);
        }
        return Slot {
            is_address: slot.is_address,
            at: slot.at,
            offset: slot.offset + field_offset(slot.kind, variant, number) as u32,
            extra: slot.extra,
            kind,
            path,
            is_virtual: false,
        };
    }

    // Field whose place depends on the alignment that its table says
    unsafe fn last_field(&mut self, slot: &Slot, kind: u32) -> Slot {
        let size = self.space(8, 8);
        let align = self.space(8, 8);
        self.value_size(kind, slot.extra, size, align);
        let offset = self.new_number(self.end_before_last(slot.kind));
        self.round_to(offset, align);
        let start = self.space(16, 8);
        self.address(slot, start);
        let at = self.space(8, 8);
        self.emit(Op::Add, 8, 0, at, start, offset);
        return Slot {
            is_address: true,
            at,
            offset: 0,
            extra: slot.extra,
            kind,
            path: 0,
            is_virtual: false,
        };
    }

    // The address is in the slot itself
    unsafe fn behind_address(&mut self, slot: &Slot, is_box: bool) -> Slot {
        let inside = part(slot.kind, INSIDE_TYPE);
        if slot.is_virtual {
            return self.virtual_place(slot, BOX_INSIDE, inside);
        }
        let mut at = slot.at + slot.offset;
        let has_extra = extra_of(inside) != THIN;
        if slot.is_address {
            at = self.space(if has_extra { 16 } else { 8 }, 8);
            let pointer = Slot {
                is_address: true,
                at: slot.at,
                offset: slot.offset,
                extra: NO_PLACE,
                kind: type_of(Is::Pointer, 0, inside),
                path: 0,
                is_virtual: false,
            };
            self.load(&pointer, at);
        }
        let has_inside_to_drop = is_box && needs_drop(inside);
        let path = if has_inside_to_drop {
            self.child_path(slot.path, BOX_INSIDE)
        } else {
            0
        };
        return Slot {
            is_address: true,
            at,
            offset: 0,
            extra: if has_extra { at + 8 } else { NO_PLACE },
            kind: inside,
            path,
            is_virtual: false,
        };
    }

    // The place that a reference, a pointer or a Box shows
    unsafe fn behind(&mut self, slot: &Slot, is_mut: bool) -> Slot {
        let type_info = type_(slot.kind);
        let is_box = is_box(type_info);
        let has_address = type_info.is == Is::Reference || type_info.is == Is::Pointer || is_box;
        if has_address {
            return self.behind_address(slot, is_box);
        }
        // Deref and DerefMut
        let own = type_of(Is::Reference, is_mut as u32, slot.kind);
        let argument = self.temporary(own);
        self.address(slot, argument);
        let target = finish(deref(slot.kind));
        let result = type_of(Is::Reference, is_mut as u32, target);
        let to = self.temporary(result);
        let start = begin_arguments();
        push_argument(argument, own);
        let of = if is_mut {
            trait_use_of(core_item(b"ops", b"DerefMut"), slot.kind, 0)
        } else {
            trait_use_of(CORE[C_DEREF], slot.kind, 0)
        };
        self.call_method(
            of,
            if is_mut { b"deref_mut" } else { b"deref" },
            start,
            to,
            result,
        );
        return Slot {
            is_address: true,
            at: to,
            offset: 0,
            extra: if extra_of(target) != THIN {
                to + 8
            } else {
                NO_PLACE
            },
            kind: target,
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

    unsafe fn set_variable_place(&mut self, variable: u32, at: u32) {
        *self.variables.add(variable as usize) = at + 1;
        *self.used.add(self.used_count) = variable;
        self.used_count += 1;
    }

    unsafe fn variable_place(&mut self, variable: u32) -> Slot {
        let at = *self.variables.add(variable as usize);
        let kind = self.concrete_type(*VARIABLE_TYPES.add(variable as usize));
        let root = if needs_drop(kind) {
            *self.roots.add(variable as usize)
        } else {
            0
        };
        if at != 0 {
            return Slot {
                is_address: false,
                at: at - 1,
                offset: 0,
                extra: NO_PLACE,
                kind,
                path: root,
                is_virtual: false,
            };
        }
        if self.closure == 0 {
            self.fail(variable, b"variable without a place");
        }
        // Variable of the function around
        let path = self.root_path(variable);
        return self.captured_place(path, kind);
    }

    unsafe fn virtual_place(&mut self, slot: &Slot, key: u32, kind: u32) -> Slot {
        let path = self.child_path(slot.path, key);
        return self.captured_place(path, kind);
    }

    // The place that the closure has for a part of a variable, or a virtual one
    unsafe fn captured_place(&mut self, path: u32, kind: u32) -> Slot {
        let number = (*self.paths.add(path as usize)).capture;
        if number == 0 {
            return Slot {
                is_address: false,
                at: 0,
                offset: 0,
                extra: NO_PLACE,
                kind,
                path,
                is_virtual: true,
            };
        }
        let mut first_capture = *CAPTURE_FIRST.add(self.closure as usize);
        let mut i: u32 = 1;
        while i < number {
            first_capture = (*CAPTURES.add(first_capture as usize)).next;
            i += 1;
        }
        let env = new_place(true, self.captured, self.closure_type());
        let mut slot = self.field_place(&env, 0, number - 1);
        let is_reference_captured = (*CAPTURES.add(first_capture as usize)).mode != BY_COPY;
        if is_reference_captured {
            return self.behind(&slot, false);
        }
        // Only a closure that is called once can give it away
        let is_dropped_here = needs_drop(kind) && *IS_ONCE.add(self.closure as usize) != 0;
        slot.path = if is_dropped_here { path } else { 0 };
        return slot;
    }

    // Give their number to the parts of variables that the closure has
    unsafe fn note_captures(&mut self) {
        let mut capture_number = *CAPTURE_FIRST.add(self.closure as usize);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = &*CAPTURES.add(capture_number as usize);
            let mut path = self.root_path(capture.variable);
            let mut step: u32 = 0;
            while step < capture.steps_count {
                let one = *STEPS_TO.add((capture.steps + step) as usize);
                path = self.child_path(path, if one == STEP_DEREF { BOX_INSIDE } else { one });
                step += 1;
            }
            i += 1;
            (*self.paths.add(path as usize)).capture = i;
            capture_number = capture.next;
        }
    }

    unsafe fn closure_type(&self) -> u32 {
        return self.concrete_type(*TREE_TYPES.add(self.closure as usize));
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
                    let at = self.space(8, 8);
                    let item = defined_static(definition(path.other).tree);
                    let static_instance = instance(VALUE, item, UNIT);
                    let memory = value_address(static_instance);
                    self.emit(Op::Memory, 8, 0, at, memory as u32, (memory >> 32) as u32);
                    return new_place(true, at, self.kind(value_tree));
                }
            }
            Node::FieldValue => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, field_number(base.kind, node.value));
            }
            Node::TupleField => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, tuple_field_number(value_tree));
            }
            Node::Unary => {
                if node.value as u8 == b'*' {
                    let base = self.changed_place(node.first, is_mut);
                    return self.behind(&base, is_mut);
                }
            }
            Node::Index => return self.index_place(value_tree, is_mut),
            _ => {}
        }
        let kind = self.kind(value_tree);
        let can_be_static =
            !is_mut && is_fixed(value_tree) && is_shared_value(value_tree, self.arguments);
        if can_be_static {
            // The value lives as long as the program
            *IS_PROMOTED.add(value_tree as usize) = 1;
            *VALUE_ITEMS.add(value_tree as usize) = self.item;
            let at = self.space(8, 8);
            let constant_instance = instance(VALUE, value_tree, self.arguments);
            self.memory_address(at, value_address(constant_instance));
            return new_place(true, at, kind);
        }
        let to = self.temporary(kind);
        self.plain_value(value_tree, to);
        return self.temporary_place(value_tree, to, kind);
    }

    unsafe fn temporary_place(&mut self, value_tree: u32, at: u32, kind: u32) -> Slot {
        let mut slot = new_place(false, at, kind);
        let is_extended = *IS_EXTENDED.add(value_tree as usize) != 0;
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
            slot.path = self.own(value_tree, &slot, role);
        }
        return slot;
    }

    unsafe fn changed_place(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let is_other_type =
            *BORROW.add(value_tree as usize) != 0 || *CHANGE.add(value_tree as usize) != 0;
        if is_other_type {
            let kind = self.final_kind(value_tree);
            let to = self.temporary(kind);
            self.value(value_tree, to);
            return self.temporary_place(value_tree, to, kind);
        }
        return self.place_behind(value_tree, is_mut);
    }

    unsafe fn place_behind(&mut self, value_tree: u32, is_mut: bool) -> Slot {
        let mut slot = self.place(value_tree, is_mut);
        let mut derefs = *DEREFS.add(value_tree as usize);
        while derefs > 0 {
            slot = self.behind(&slot, is_mut);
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
        let i = child(value_tree, INDEX_NUMBER);
        let index_kind = self.final_kind(i);
        let is = type_(base.kind).is;
        let index = self.temporary(index_kind);
        self.value(i, index);
        let is_plain_index =
            (is == Is::Array || is == Is::Slice) && is_primitive(index_kind, K_USIZE);
        if is_plain_index {
            let one = part(base.kind, INSIDE_TYPE);
            let length = if is == Is::Array {
                self.new_number(constant_number(part(base.kind, ARRAY_COUNT)))
            } else {
                base.extra
            };
            self.check_index(index, length);
            return self.element(&base, one, index);
        }
        let own = type_of(Is::Reference, is_mut as u32, base.kind);
        let argument = self.temporary(own);
        self.address(&base, argument);
        let kind = self.kind(value_tree);
        let result = type_of(Is::Reference, is_mut as u32, kind);
        let to = self.temporary(result);
        let start = begin_arguments();
        push_argument(argument, own);
        push_argument(index, index_kind);
        let index_trait = if is_mut {
            core_item(b"ops", b"IndexMut")
        } else {
            CORE[C_INDEX]
        };
        let of = trait_use_of(index_trait, base.kind, index_kind);
        IS_INDEX_CALL = true;
        self.call_method(
            of,
            if is_mut { b"index_mut" } else { b"index" },
            start,
            to,
            result,
        );
        IS_INDEX_CALL = false;
        return Slot {
            is_address: true,
            at: to,
            offset: 0,
            extra: if extra_of(kind) != THIN {
                to + 8
            } else {
                NO_PLACE
            },
            kind,
            path: 0,
            is_virtual: false,
        };
    }

    unsafe fn check_index(&mut self, index: u32, length: u32) {
        let is_right = self.space(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.emit(Op::Less, 8, 0, is_right, index, length);
        self.jump_if_zero(is_right, wrong);
        self.jump(end);
        self.label(wrong);
        let start = begin_arguments();
        push_argument(index, primitive(K_USIZE));
        push_argument(length, primitive(K_USIZE));
        self.call_core(b"panicking", b"panic_bounds_check", start);
        self.label(end);
    }

    // The value number index, of the type one, from the start of a slice
    unsafe fn element(&mut self, base: &Slot, one: u32, index: u32) -> Slot {
        let own_layout = layout(one);
        let size = own_layout.size;
        let at = self.space(8, 8);
        let first = self.space(16, 8);
        self.address(base, first);
        let step = self.new_number(size);
        self.emit(Op::Mul, 8, 0, at, index, step);
        self.emit(Op::Add, 8, 0, at, first, at);
        return new_place(true, at, one);
    }
}
