// Copyright (C) 2026 Eugenio BAYE

// Size of a value whose type does not say it: a slice, a dyn, or a struct that ends with one

impl Builder {
    // Write the size and the alignment of a value at two places. extra is the place of its length
    // or of its table
    unsafe fn value_size(&mut self, type_id: u32, extra: u32, size: u32, align: u32) {
        let own_layout = layout_of(type_id);
        let type_info = type_(type_id);
        self.write_number_at(align, own_layout.align, 8);
        if extra_of(type_id) == THIN {
            self.write_number_at(size, own_layout.size, 8);
            return;
        }
        if type_info.kind == TypeKind::Dyn {
            self.read_table_word(extra, TABLE_SIZE_WORD, size);
            self.read_table_word(extra, TABLE_ALIGN_WORD, align);
            return;
        }
        let is_list = type_info.kind == TypeKind::Slice || is_primitive(type_id, K_STR);
        if is_list {
            let mut item_size: u64 = 1;
            if type_info.kind == TypeKind::Slice {
                item_size = layout_of(type_part(type_id, INSIDE_TYPE)).size;
            }
            self.with_number(Op::Mul, 0, size, extra, item_size);
            return;
        }
        // Struct: the last field starts after the others, with its own alignment
        let count = shape_of(type_id, 0).count;
        let last = type_of_variant_field(type_id, 0, count - 1);
        let last_size = self.reserve_in_frame(8, 8);
        let last_align = self.reserve_in_frame(8, 8);
        self.value_size(last, extra, last_size, last_align);
        self.limit_to_packing(type_id, last_align);
        let is_less = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.emit_instruction(Op::Less, 8, 0, is_less, align, last_align);
        self.jump_if_zero(is_less, end);
        self.write_copy(align, last_align, 8);
        self.place_label(end);
        self.write_number_at(size, self.end_before_last(type_id), 8);
        self.round_to(size, last_align);
        self.emit_instruction(Op::Add, 8, 0, size, size, last_size);
        self.round_to(size, align);
    }

    // In a struct with #[repr(packed(2))], no field has an alignment above 2
    unsafe fn limit_to_packing(&mut self, struct_type: u32, align: u32) {
        if type_(struct_type).kind != TypeKind::Named {
            return;
        }
        let packing = repr_of(type_tree(struct_type)).packed;
        if packing == 0 {
            return;
        }
        let largest_align = self.new_number(packing);
        let is_larger = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.emit_instruction(Op::Less, 8, 0, is_larger, largest_align, align);
        self.jump_if_zero(is_larger, end);
        self.write_copy(align, largest_align, 8);
        self.place_label(end);
    }

    // First byte that is free for the last field of a struct
    unsafe fn end_before_last(&self, type_id: u32) -> u64 {
        let count = shape_of(type_id, 0).count;
        let mut end: u64 = 0;
        let mut i: u32 = 0;
        while i + 1 < count {
            let field_size = layout_of(type_of_variant_field(type_id, 0, i)).size;
            let end_of_field = field_offset(type_id, 0, i) + field_size;
            end = higher_of(end, end_of_field);
            i += 1;
        }
        return end;
    }

    // Change a number to the next multiple of align: (number + align - 1) & !(align - 1)
    unsafe fn round_to(&mut self, frame_place: u32, align: u32) {
        let mask = self.reserve_in_frame(8, 8);
        self.with_number(Op::Sub, 0, mask, align, 1);
        self.emit_instruction(Op::Add, 8, 0, frame_place, frame_place, mask);
        self.emit_instruction(Op::Not, 8, 0, mask, mask, 0);
        self.emit_instruction(Op::And, 8, 0, frame_place, frame_place, mask);
    }
}
