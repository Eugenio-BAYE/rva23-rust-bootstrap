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
    return type_(type_id).kind == TypeKind::Named && is_true(trait_use_of(DROP_TRAIT, type_id, 0));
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
            return needs_drop(type_part(type_id, INSIDE_TYPE)) && array_length(type_id) != 0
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
        let flag = self.path_with_number(slot.path).flag;
        let end = self.new_label();
        if flag != 0 {
            let still_here = self.new_label();
            self.jump_if_zero(flag, still_here);
            self.write_jump(end);
            self.place_label(still_here);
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
        let mut count: u32 = 1;
        if is_named(type_info, Def::Enum) {
            count = layout_of(slot.type_id).count;
        }
        let mut variant_number: u32 = 0;
        while variant_number < count {
            let next = self.new_label();
            if count > 1 {
                self.test_variant(slot, variant_number, next);
            }
            self.drop_fields(slot, variant_number);
            self.write_jump(end);
            self.place_label(next);
            variant_number += 1;
        }
        self.place_label(end);
    }

    unsafe fn drop_fields(&mut self, slot: &Slot, variant: u32) {
        let count = shape_of(slot.type_id, variant).count;
        let mut i: u32 = 0;
        while i < count {
            if needs_drop(type_of_variant_field(slot.type_id, variant, i)) {
                let field = self.field_place(slot, variant, i);
                self.drop_tracked(&field);
            }
            i += 1;
        }
    }

    // Drop an array that has items that can move alone. This is the order of rustc: from
    // the last item to the first one, but the items between two that can move are a group,
    // and the first one of the group is dropped first
    unsafe fn drop_items(&mut self, slot: &Slot) {
        let mut end = array_length(slot.type_id) as u32;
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
                let item = self.array_part(slot, i);
                self.drop_tracked(&item);
                i += 1;
            }
            end = start;
        }
    }

    unsafe fn can_move_alone(&mut self, slot: &Slot, number: u32) -> bool {
        let item = self.array_part(slot, number);
        return self.has_flags(item.path);
    }

    unsafe fn array_part(&mut self, slot: &Slot, number: u32) -> Slot {
        let item_type = type_part(slot.type_id, INSIDE_TYPE);
        let size = layout_of(item_type).size as u32;
        let mut item = slot_at(slot, number * size, item_type);
        item.path = self.child_path(slot.path, number);
        return item;
    }

    // Drop a whole value
    unsafe fn drop_place(&mut self, slot: &Slot) {
        if !needs_drop(slot.type_id) {
            return;
        }
        let top = self.top;
        let address_place = self.reserve_in_frame(16, 8);
        self.write_address(slot, address_place);
        let start = begin_arguments();
        let nothing = self.reserve_in_frame(0, 1);
        if type_(slot.type_id).kind == TypeKind::Dyn {
            self.drop_dyn(address_place, start, nothing);
        } else {
            push_argument(address_place, type_of(TypeKind::Pointer, 1, slot.type_id));
            let drop_instance = instance(DROP, slot.type_id, UNIT);
            self.call_instance(drop_instance, start, nothing, UNIT);
        }
        self.top = top;
    }

    // The table of a dyn has the function that drops the value, or 0 if there is nothing to do
    unsafe fn drop_dyn(&mut self, address_place: u32, start: usize, nothing: u32) {
        let function = self.reserve_in_frame(8, 8);
        let zero = self.new_number(0);
        let has_function = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.read_table_word(address_place + 8, TABLE_DROP_WORD, function);
        self.emit_instruction(Op::NotEqual, 8, 0, has_function, function, zero);
        self.jump_if_zero(has_function, end);
        push_argument(address_place, primitive_type(K_USIZE));
        let passed = pass(start, nothing, UNIT);
        self.emit_instruction(Op::CallPointer, 0, 0, function, passed, 0);
        self.place_label(end);
    }

    // Call the function drop that the program wrote for this type
    unsafe fn call_drop(&mut self, slot: &Slot) {
        let own = type_of(TypeKind::Reference, 1, slot.type_id);
        let frame_place = self.reserve_for_type(own);
        self.write_address(slot, frame_place);
        let start = begin_arguments();
        push_argument(frame_place, own);
        let nothing = self.reserve_in_frame(0, 1);
        let trait_use_id = trait_use_of(DROP_TRAIT, slot.type_id, 0);
        self.call_method(trait_use_id, b"drop", start, nothing, UNIT);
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
        let slot = place_behind_pointer(frame_place, type_id);
        let type_info = type_(type_id);
        let is_list = type_info.kind == TypeKind::Array || type_info.kind == TypeKind::Slice;
        if is_list {
            self.drop_list(&slot);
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

    // Drop the items of an array or of a slice, from the first one
    unsafe fn drop_list(&mut self, list: &Slot) {
        let item_type = type_part(list.type_id, INSIDE_TYPE);
        let length = self.place_of_length(list);
        let index = self.new_number(0);
        let has_item = self.reserve_in_frame(1, 1);
        let next = self.new_label();
        let end = self.new_label();
        self.place_label(next);
        self.emit_instruction(Op::Less, 8, 0, has_item, index, length);
        self.jump_if_zero(has_item, end);
        let item = self.element(list, item_type, index);
        self.drop_place(&item);
        self.with_number(Op::Add, 0, index, index, 1);
        self.write_jump(next);
        self.place_label(end);
    }
}
