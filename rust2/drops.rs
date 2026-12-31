// Copyright (C) 2026 Eugenio BAYE

// End of the values: which types need a drop, and the code of the drops
//
// A value like a Box or a Vec owns memory. At the end of the block of its variable, its drop gives
// the memory back. But if the value moved to another place, like in "let b = a;", the new owner
// drops it, and a must not be dropped a second time. See moved_values.rs.

static mut DROP_TRAIT: u32 = 0;
// By type: 0 not known, 1 no, 2 yes
static mut NEEDS: *mut u8 = 0 as *mut u8;

unsafe fn init_drops() {
    DROP_TRAIT = core_item(b"ops", b"Drop");
    NEEDS = reserve_memory();
    IS_EXTENDED = reserve_memory();
    CAN_LEAVE = reserve_memory();
}

unsafe fn has_drop(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Named && is_true(use_of(DROP_TRAIT, type_id, 0));
}

unsafe fn needs_drop(type_id: u32) -> bool {
    let answer = NEEDS.add(type_id as usize);
    if *answer == 0 {
        *answer = 1;
        if search_drop(type_id) {
            *answer = 2;
        }
    }
    return *answer == 2;
}

// If the end of a value of this type has something to do: a Drop impl, or a part that
// needs one
unsafe fn search_drop(type_id: u32) -> bool {
    let type_info = type_(type_id);
    match type_info.kind {
        TypeKind::Dyn => return true,
        TypeKind::Slice => return needs_drop(type_part(type_id, INSIDE_TYPE)),
        TypeKind::Array => {
            return needs_drop(type_part(type_id, INSIDE_TYPE))
                && constant_number(type_part(type_id, ARRAY_COUNT)) != 0
        }
        TypeKind::Named => {
            if is_core_type(type_info.subject, b"ManuallyDrop") {
                return false;
            }
            if has_drop(type_id) {
                return true;
            }
            if definition(type_info.subject).kind == Def::Union {
                return false;
            }
        }
        TypeKind::Tuple | TypeKind::Closure => {}
        _ => return false,
    }
    let count = layout_of(type_id).count;
    let mut variant_number: u32 = 0;
    while variant_number < count {
        let fields = shape_of(type_id, variant_number).count;
        let mut i: u32 = 0;
        while i < fields {
            if needs_drop(type_of_variant_field(type_id, variant_number, i)) {
                return true;
            }
            i += 1;
        }
        variant_number += 1;
    }
    return false;
}

impl Builder {
    // Drop a place, but not its parts that are moved
    unsafe fn drop_tracked(&mut self, slot: &Slot) {
        if !needs_drop(slot.type_id) {
            return;
        }
        if slot.path == 0 {
            self.drop_place(slot);
            return;
        }
        let top = self.top;
        let flag = (*self.paths.add(slot.path as usize)).flag;
        let end = self.new_label();
        if flag != 0 {
            let there_label = self.new_label();
            self.jump_if_zero(flag, there_label);
            self.write_jump(end);
            self.place_label(there_label);
        }
        if self.has_flags_inside(slot.path) {
            self.drop_parts(slot);
        } else {
            self.drop_place(slot);
        }
        self.place_label(end);
        self.top = top;
    }

    // Drop the content of a value: what a Box contains, the items of an array, or the
    // fields. For an enum, the code tests which variant is there
    unsafe fn drop_parts(&mut self, slot: &Slot) {
        let type_info = type_(slot.type_id);
        if is_box(type_info) {
            let inside = self.pointed_place(slot, true);
            self.drop_tracked(&inside);
            self.free_box(slot);
            return;
        }
        if type_info.kind == TypeKind::Array {
            self.drop_items(slot);
            return;
        }
        let end = self.new_label();
        let count = if is_named(type_info, Def::Enum) {
            layout_of(slot.type_id).count
        } else {
            1
        };
        let mut variant_number: u32 = 0;
        while variant_number < count {
            let next = self.new_label();
            if count > 1 {
                self.test_variant(slot, variant_number, next);
            }
            let fields = shape_of(slot.type_id, variant_number).count;
            let mut i: u32 = 0;
            while i < fields {
                if needs_drop(type_of_variant_field(slot.type_id, variant_number, i)) {
                    let one = self.field_place(slot, variant_number, i);
                    self.drop_tracked(&one);
                }
                i += 1;
            }
            self.write_jump(end);
            self.place_label(next);
            variant_number += 1;
        }
        self.place_label(end);
    }

    // Drop an array that has items that can move alone. This is the order of rustc: from
    // the last item to the first one, but the items between two that can move are a group,
    // and the first one of the group is dropped first
    unsafe fn drop_items(&mut self, slot: &Slot) {
        let mut end = constant_number(type_part(slot.type_id, ARRAY_COUNT)) as u32;
        while end > 0 {
            let mut start = end - 1;
            while start > 0
                && !self.can_move_alone(slot, start)
                && !self.can_move_alone(slot, start - 1)
            {
                start -= 1;
            }
            let mut i = start;
            while i < end {
                let one = self.array_part(slot, i);
                self.drop_tracked(&one);
                i += 1;
            }
            end = start;
        }
    }

    unsafe fn can_move_alone(&mut self, slot: &Slot, number: u32) -> bool {
        let one = self.array_part(slot, number);
        return self.has_flags(one.path);
    }

    unsafe fn array_part(&mut self, slot: &Slot, number: u32) -> Slot {
        let one = type_part(slot.type_id, INSIDE_TYPE);
        let size = layout_of(one).size as u32;
        let path = self.child_path(slot.path, number);
        return Slot {
            is_address: slot.is_address,
            frame_place: slot.frame_place,
            offset: slot.offset + number * size,
            extra: NO_PLACE,
            type_id: one,
            path,
            is_virtual: false,
        };
    }

    // Drop a whole value
    unsafe fn drop_place(&mut self, slot: &Slot) {
        if !needs_drop(slot.type_id) {
            return;
        }
        let top = self.top;
        let frame_place = self.reserve_in_frame(16, 8);
        self.write_address(slot, frame_place);
        let start = begin_arguments();
        let nothing = self.reserve_in_frame(0, 1);
        if type_(slot.type_id).kind == TypeKind::Dyn {
            let function = self.reserve_in_frame(8, 8);
            let zero = self.new_number(0);
            let function_answer_place = self.reserve_in_frame(1, 1);
            let end = self.new_label();
            self.table_word(frame_place + 8, 0, function);
            self.emit_instruction(Op::NotEqual, 8, 0, function_answer_place, function, zero);
            self.jump_if_zero(function_answer_place, end);
            push_argument(frame_place, primitive_type(K_USIZE));
            let passed = pass(start, nothing, UNIT);
            self.emit_instruction(Op::CallPointer, 0, 0, function, passed, 0);
            self.place_label(end);
        } else {
            push_argument(frame_place, type_of(TypeKind::Pointer, 1, slot.type_id));
            self.call_instance(instance(DROP, slot.type_id, UNIT), start, nothing, UNIT);
        }
        self.top = top;
    }

    unsafe fn call_drop(&mut self, slot: &Slot) {
        let own = type_of(TypeKind::Reference, 1, slot.type_id);
        let frame_place = self.reserve_for_type(own);
        self.write_address(slot, frame_place);
        let start = begin_arguments();
        push_argument(frame_place, own);
        let nothing = self.reserve_in_frame(0, 1);
        self.call_method(
            use_of(DROP_TRAIT, slot.type_id, 0),
            b"drop",
            start,
            nothing,
            UNIT,
        );
    }

    // The value in the Box is already dropped or moved
    unsafe fn free_box(&mut self, slot: &Slot) {
        self.call_drop(slot);
        let allocator = self.field_place(slot, 0, 1);
        self.drop_place(&allocator);
    }

    // Code of the instance that drops a type
    unsafe fn drop_code(&mut self, type_id: u32) {
        let frame_place = self.reserve_for_type(type_of(TypeKind::Pointer, 1, type_id));
        self.arguments_end = self.top;
        let slot = Slot {
            is_address: true,
            frame_place: frame_place,
            offset: 0,
            extra: if extra_of(type_id) != THIN {
                frame_place + 8
            } else {
                NO_PLACE
            },
            type_id: type_id,
            path: 0,
            is_virtual: false,
        };
        let type_info = type_(type_id);
        let is_list = type_info.kind == TypeKind::Array || type_info.kind == TypeKind::Slice;
        if is_list {
            let one = type_part(type_id, INSIDE_TYPE);
            let length = if type_info.kind == TypeKind::Array {
                self.new_number(constant_number(type_part(type_id, ARRAY_COUNT)))
            } else {
                slot.extra
            };
            let index = self.new_number(0);
            let inside_answer_place = self.reserve_in_frame(1, 1);
            let next = self.new_label();
            let end = self.new_label();
            self.place_label(next);
            self.emit_instruction(Op::Less, 8, 0, inside_answer_place, index, length);
            self.jump_if_zero(inside_answer_place, end);
            let inside = self.element(&slot, one, index);
            self.drop_place(&inside);
            self.with_number(Op::Add, 0, index, index, 1);
            self.write_jump(next);
            self.place_label(end);
            return;
        }
        if is_box(type_info) {
            let inside = self.pointed_place(&slot, true);
            self.drop_place(&inside);
            self.free_box(&slot);
            return;
        }
        if has_drop(type_id) {
            self.call_drop(&slot);
        }
        if is_named(type_info, Def::Union) {
            return;
        }
        self.drop_parts(&slot);
    }
}
