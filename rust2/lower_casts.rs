// Copyright (C) 2026 Eugenio BAYE

// Code for the changes of type: "a as u8", and the automatic ones, like from &[u8; 3] to &[u8]

impl Builder {
    // Write a value as another type, for a change that the source does not write, like
    // &[T; 3] to &[T]
    unsafe fn write_changed_value(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let old_info = type_(old_type);
        let new_info = type_(new_type);
        let is_same_type = old_type == new_type || old_type == NEVER;
        if is_same_type {
            self.write_copy(target_place, source_place, layout_of(old_type).size);
            return;
        }
        if new_info.kind == TypeKind::FunctionPointer {
            if old_info.kind == TypeKind::FunctionPointer {
                self.write_copy(target_place, source_place, 8);
            } else {
                self.function_address(old_type, target_place);
            }
            return;
        }
        let are_addresses = is_address(old_info) && is_address(new_info);
        if are_addresses {
            self.write_copy(target_place, source_place, 8);
            self.change_extra(
                source_place,
                type_part(old_type, INSIDE_TYPE),
                target_place,
                type_part(new_type, INSIDE_TYPE),
            );
            return;
        }
        let is_same_struct = old_info.kind == TypeKind::Named
            && new_info.kind == TypeKind::Named
            && old_info.subject == new_info.subject;
        if is_same_struct {
            // Box<T> to Box<dyn Trait>: one of the fields is the address, and it changes
            let count = shape_of(old_type, 0).count;
            let mut i: u32 = 0;
            while i < count {
                self.write_changed_value(
                    place_of_field(source_place, old_type, 0, i),
                    type_of_variant_field(old_type, 0, i),
                    place_of_field(target_place, new_type, 0, i),
                    type_of_variant_field(new_type, 0, i),
                );
                i += 1;
            }
            return;
        }
        let are_patterns = old_info.kind == TypeKind::Pattern && new_info.kind == TypeKind::Pattern;
        if are_patterns {
            self.write_changed_value(
                source_place,
                type_part(old_type, INSIDE_TYPE),
                target_place,
                type_part(new_type, INSIDE_TYPE),
            );
            return;
        }
        fail_type(b"change of type that is not done: ", new_type);
    }

    // The second half of an address: the length of a slice, or the table of a dyn
    unsafe fn change_extra(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        if extra_of(new_type) == THIN {
            return;
        }
        // Rc has a pointer to a struct whose last field is the value: this field changes
        let mut old_end = old_type;
        let mut new_end = new_type;
        while type_(old_end).kind == TypeKind::Named
            && type_(new_end).kind == TypeKind::Named
            && old_end != new_end
        {
            let last = shape_of(old_end, 0).count - 1;
            old_end = type_of_variant_field(old_end, 0, last);
            new_end = type_of_variant_field(new_end, 0, last);
        }
        let old_kind = type_(old_end).kind;
        let new_kind = type_(new_end).kind;
        let has_same_kind = old_kind == new_kind && old_kind != TypeKind::Dyn;
        let has_same_extra = old_end == new_end || has_same_kind;
        if has_same_extra {
            self.write_copy(target_place + 8, source_place + 8, 8);
            return;
        }
        if new_kind == TypeKind::Slice {
            self.write_number_at(target_place + 8, array_length(old_end), 8);
            return;
        }
        let wanted = main_trait(new_end, old_end);
        if old_kind != TypeKind::Dyn {
            self.memory_address(target_place + 8, table(wanted));
            return;
        }
        // From dyn A to dyn B, where A needs B: the table of A has the one of B
        let old_trait = main_trait(old_end, old_end);
        let mut table_place = source_place + 8;
        if type_(wanted).subject != 0 {
            table_place = self.find_table(table_place, old_trait, wanted);
        }
        self.write_copy(target_place + 8, table_place, 8);
    }

    // The address of the code of a function or of a closure
    unsafe fn function_address(&mut self, type_id: u32, target_place: u32) {
        let type_info = type_(type_id);
        let mut code: u32 = 0;
        if type_info.kind == TypeKind::Closure {
            let captures = closure_arguments(type_id);
            code = instance(CLOSURE_POINTER, type_info.subject, captures);
        } else if is_constructor(type_info) {
            code = instance(SHIM, type_id, UNIT);
        } else {
            choose_function(type_id);
            code = found_instance(type_id);
        }
        self.emit_instruction(Op::Function, 8, 0, target_place, code, 0);
    }

    // The number of the variant, as a number of another type
    unsafe fn cast_enum(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let slot = new_place(false, source_place, old_type);
        let frame_place = self.reserve_in_frame(8, 8);
        self.read_discriminant(&slot, frame_place);
        let repr = repr_of(type_tree(old_type));
        let sign = if is_unsigned_repr(&repr) {
            0
        } else {
            WITH_SIGN
        };
        let new_size = layout_of(new_type).size as u32;
        self.emit_instruction(Op::Convert, 8, sign, target_place, frame_place, new_size);
    }

    // v as T
    unsafe fn write_cast(
        &mut self,
        source_place: u32,
        old_type: u32,
        target_place: u32,
        new_type: u32,
    ) {
        let old_info = type_(old_type);
        let new_info = type_(new_type);
        if old_type == NEVER {
            return;
        }
        let is_function =
            old_info.kind == TypeKind::FunctionItem || old_info.kind == TypeKind::Closure;
        if is_function {
            self.function_address(old_type, target_place);
            return;
        }
        let are_structs = old_info.kind == TypeKind::Named && new_info.kind == TypeKind::Named;
        if are_structs {
            // Box<[T; 3]> to Box<[T]>
            self.write_changed_value(source_place, old_type, target_place, new_type);
            return;
        }
        if old_info.kind == TypeKind::Named {
            self.cast_enum(source_place, old_type, target_place, new_type);
            return;
        }
        let size = layout_of(old_type).size;
        let new_size = layout_of(new_type).size;
        let is_pointer = is_address(old_info);
        let is_pointer_change = is_pointer && is_address(new_info);
        if is_pointer_change {
            let kept_size = if size < new_size { size } else { new_size };
            self.write_copy(target_place, source_place, kept_size);
            return;
        }
        let is_same_number = flag_of(old_type) == flag_of(new_type) && size == new_size;
        let is_pointer_to_number = is_pointer && new_size == 8;
        let is_number_to_pointer = new_info.kind == TypeKind::Pointer && size == 8;
        let has_same_bits = is_same_number || is_pointer_to_number || is_number_to_pointer;
        if has_same_bits {
            self.write_copy(target_place, source_place, new_size);
            return;
        }
        let mut result = new_size as u32;
        if flag_of(new_type) == WITH_SIGN {
            result |= TO_SIGNED;
        }
        if flag_of(new_type) == WITH_FLOAT {
            result |= TO_FLOAT;
        }
        let used_size = if is_pointer { 8 } else { size };
        let flag = flag_of(old_type);
        self.emit_instruction(
            Op::Convert,
            used_size,
            flag,
            target_place,
            source_place,
            result,
        );
    }

    // Number of the variant in the source, on 8 bytes
    unsafe fn read_discriminant(&mut self, slot: &Slot, target_place: u32) {
        let own_layout = layout_of(slot.type_id);
        let size = own_layout.tag_size;
        let has_no_discriminant = type_(slot.type_id).kind != TypeKind::Named
            || own_layout.count == 0
            || definition(type_(slot.type_id).subject).kind != Def::Enum;
        if has_no_discriminant {
            self.write_number_at(target_place, 0, 8);
            return;
        }
        if size == 0 {
            // Only one variant can exist
            let has_data = own_layout.data_variant != NO_VARIANT;
            let variant = if has_data { own_layout.data_variant } else { 0 };
            let discriminant = shape_of(slot.type_id, variant).discriminant;
            self.write_number_at(target_place, discriminant, 8);
            return;
        }
        let tag = slot_at(slot, own_layout.tag_offset as u32, size_type(size));
        let tag_place = self.reserve_for_type(tag.type_id);
        self.write_load(&tag, tag_place);
        if own_layout.data_variant == NO_VARIANT {
            let repr = repr_of(type_tree(slot.type_id));
            // repr(u8), and not repr(i8)
            let has_unsigned_repr = repr.integer != 0 && name_text(repr.integer)[0] == b'u';
            let is_unsigned = has_unsigned_repr || !has_negative(slot.type_id);
            let sign = if is_unsigned { 0 } else { WITH_SIGN };
            self.emit_instruction(Op::Convert, size, sign, target_place, tag_place, 8);
            return;
        }
        self.discriminant_from_free_tag(slot.type_id, tag_place, target_place);
    }

    // The free values of the tag give the variants without data, in their order. All the other
    // values mean the variant with data
    unsafe fn discriminant_from_free_tag(
        &mut self,
        type_id: u32,
        tag_place: u32,
        target_place: u32,
    ) {
        let own_layout = layout_of(type_id);
        let size = own_layout.tag_size;
        let end = self.new_label();
        let data_discriminant = shape_of(type_id, own_layout.data_variant).discriminant;
        self.write_number_at(target_place, data_discriminant, 8);
        let mut variant: u32 = 0;
        while variant < own_layout.count {
            let has_tag = variant != own_layout.data_variant
                && variant - own_layout.tag_variant < own_layout.tag_count;
            if has_tag {
                let next = self.new_label();
                let expected = self.reserve_in_frame(size, size);
                let is_this_variant = self.reserve_in_frame(1, 1);
                self.write_number_at(expected, tag_of(type_id, variant), size);
                self.emit_instruction(Op::Equal, size, 0, is_this_variant, tag_place, expected);
                self.jump_if_zero(is_this_variant, next);
                self.write_number_at(target_place, shape_of(type_id, variant).discriminant, 8);
                self.write_jump(end);
                self.place_label(next);
            }
            variant += 1;
        }
        self.place_label(end);
    }
}
