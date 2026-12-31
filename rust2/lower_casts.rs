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
        let type_info = type_(old_type);
        let other_info = type_(new_type);
        let is_same_type = old_type == new_type || old_type == NEVER;
        if is_same_type {
            self.write_copy(target_place, source_place, layout_of(old_type).size);
            return;
        }
        if other_info.kind == TypeKind::FunctionPointer {
            if type_info.kind == TypeKind::FunctionPointer {
                self.write_copy(target_place, source_place, 8);
            } else {
                self.function_address(old_type, target_place);
            }
            return;
        }
        let are_addresses = (type_info.kind == TypeKind::Reference
            || type_info.kind == TypeKind::Pointer)
            && (other_info.kind == TypeKind::Reference || other_info.kind == TypeKind::Pointer);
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
        let is_same_struct = type_info.kind == TypeKind::Named
            && other_info.kind == TypeKind::Named
            && type_info.subject == other_info.subject;
        if is_same_struct {
            // Box<T> to Box<dyn Trait>
            let count = shape_of(old_type, 0).count;
            let mut i: u32 = 0;
            while i < count {
                self.write_changed_value(
                    source_place + field_offset(old_type, 0, i) as u32,
                    type_of_variant_field(old_type, 0, i),
                    target_place + field_offset(new_type, 0, i) as u32,
                    type_of_variant_field(new_type, 0, i),
                );
                i += 1;
            }
            return;
        }
        let are_patterns =
            type_info.kind == TypeKind::Pattern && other_info.kind == TypeKind::Pattern;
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

    // The second half of a pointer, when a becomes b
    unsafe fn change_extra(
        &mut self,
        source_place: u32,
        left: u32,
        target_place: u32,
        to_type: u32,
    ) {
        if extra_of(to_type) == THIN {
            return;
        }
        let mut from_info = left;
        let mut to_info = to_type;
        while type_(from_info).kind == TypeKind::Named
            && type_(to_info).kind == TypeKind::Named
            && from_info != to_info
        {
            let last = shape_of(from_info, 0).count - 1;
            from_info = type_of_variant_field(from_info, 0, last);
            to_info = type_of_variant_field(to_info, 0, last);
        }
        let has_same_extra = from_info == to_info
            || type_(from_info).kind == type_(to_info).kind
                && type_(from_info).kind != TypeKind::Dyn;
        if has_same_extra {
            self.write_copy(target_place + 8, source_place + 8, 8);
            return;
        }
        if type_(to_info).kind == TypeKind::Slice {
            let count = array_length(from_info);
            self.write_number_at(target_place + 8, count, 8);
            return;
        }
        let wanted = main_trait(to_info, from_info);
        if type_(from_info).kind != TypeKind::Dyn {
            self.memory_address(target_place + 8, table(wanted));
            return;
        }
        let trait_use_id = main_trait(from_info, from_info);
        let frame_place = if type_(wanted).subject == 0 {
            source_place + 8
        } else {
            self.find_table(source_place + 8, trait_use_id, wanted)
        };
        self.write_copy(target_place + 8, frame_place, 8);
    }

    unsafe fn function_address(&mut self, type_id: u32, target_place: u32) {
        let type_info = type_(type_id);
        let mut index: u32 = 0;
        if type_info.kind == TypeKind::Closure {
            index = instance(
                CLOSURE_POINTER,
                type_info.subject,
                closure_arguments(type_id),
            );
        } else if is_constructor(type_info) {
            index = instance(SHIM, type_id, UNIT);
        } else {
            choose_function(type_id);
            index = found_instance(type_id);
        }
        self.emit_instruction(Op::Function, 8, 0, target_place, index, 0);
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
        let type_info = type_(old_type);
        let other_info = type_(new_type);
        if old_type == NEVER {
            return;
        }
        let is_function =
            type_info.kind == TypeKind::FunctionItem || type_info.kind == TypeKind::Closure;
        if is_function {
            self.function_address(old_type, target_place);
            return;
        }
        let are_structs = type_info.kind == TypeKind::Named && other_info.kind == TypeKind::Named;
        if are_structs {
            // Box<[T; 3]> to Box<[T]>
            self.write_changed_value(source_place, old_type, target_place, new_type);
            return;
        }
        if type_info.kind == TypeKind::Named {
            self.cast_enum(source_place, old_type, target_place, new_type);
            return;
        }
        let size = layout_of(old_type).size;
        let new_size = layout_of(new_type).size;
        let is_pointer =
            type_info.kind == TypeKind::Reference || type_info.kind == TypeKind::Pointer;
        let is_pointer_change = is_pointer
            && (other_info.kind == TypeKind::Reference || other_info.kind == TypeKind::Pointer);
        if is_pointer_change {
            self.write_copy(
                target_place,
                source_place,
                if size < new_size { size } else { new_size },
            );
            return;
        }
        let has_same_bits = flag_of(old_type) == flag_of(new_type) && size == new_size
            || is_pointer && new_size == 8
            || other_info.kind == TypeKind::Pointer && size == 8;
        if has_same_bits {
            self.write_copy(target_place, source_place, new_size);
            return;
        }
        let sign = if flag_of(new_type) == WITH_SIGN {
            TO_SIGNED
        } else {
            0
        };
        let float = if flag_of(new_type) == WITH_FLOAT {
            TO_FLOAT
        } else {
            0
        };
        let used_size = if is_pointer { 8 } else { size };
        self.emit_instruction(
            Op::Convert,
            used_size,
            flag_of(old_type),
            target_place,
            source_place,
            new_size as u32 | sign | float,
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
            let has_data = own_layout.data_variant != NO_VARIANT;
            let variant = if has_data { own_layout.data_variant } else { 0 };
            self.write_number_at(
                target_place,
                shape_of(slot.type_id, variant).discriminant,
                8,
            );
            return;
        }
        let tag = slot_at(slot, own_layout.tag_offset as u32, size_type(size));
        let frame_place = self.reserve_for_type(tag.type_id);
        self.write_load(&tag, frame_place);
        if own_layout.data_variant == NO_VARIANT {
            let repr = repr_of(type_tree(slot.type_id));
            let is_unsigned = repr.integer != 0 && name_text(repr.integer)[0] == b'u'
                || !has_negative(slot.type_id);
            let sign = if is_unsigned { 0 } else { WITH_SIGN };
            self.emit_instruction(Op::Convert, size, sign, target_place, frame_place, 8);
            return;
        }
        self.discriminant_from_free_tag(slot.type_id, frame_place, target_place);
    }

    // The free values of the tag give the variants without data, in their order. All the other
    // values mean the variant with data
    unsafe fn discriminant_from_free_tag(
        &mut self,
        type_id: u32,
        frame_place: u32,
        target_place: u32,
    ) {
        let own_layout = layout_of(type_id);
        let size = own_layout.tag_size;
        let mut i: u32 = 0;
        let end = self.new_label();
        self.write_number_at(
            target_place,
            shape_of(type_id, own_layout.data_variant).discriminant,
            8,
        );
        while i < own_layout.count {
            let is_tag_of_other =
                i != own_layout.data_variant && i - own_layout.tag_variant < own_layout.tag_count;
            if is_tag_of_other {
                let next = self.new_label();
                let expected = self.reserve_in_frame(size, size);
                let answer_place = self.reserve_in_frame(1, 1);
                self.write_number_at(expected, tag_of(type_id, i), size);
                self.emit_instruction(Op::Equal, size, 0, answer_place, frame_place, expected);
                self.jump_if_zero(answer_place, next);
                self.write_number_at(target_place, shape_of(type_id, i).discriminant, 8);
                self.write_jump(end);
                self.place_label(next);
            }
            i += 1;
        }
        self.place_label(end);
    }
}
