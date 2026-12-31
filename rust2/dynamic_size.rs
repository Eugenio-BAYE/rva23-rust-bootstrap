// Copyright (C) 2026 Eugenio BAYE

// Size of a value whose type does not say it: a slice, a dyn, or a struct that ends with one

impl Builder {
    // Size and alignment of a value. extra is the length or the table
    unsafe fn value_size(&mut self, type_id: u32, extra: u32, size: u32, align: u32) {
        let own_layout = layout_of(type_id);
        let fixed = own_layout.size;
        let own_align = own_layout.align;
        self.write_number_at(align, own_align, 8);
        let what = extra_of(type_id);
        let type_info = type_(type_id);
        if what == THIN {
            self.write_number_at(size, fixed, 8);
            return;
        }
        if type_info.kind == TypeKind::Dyn {
            self.read_table_word(extra, TABLE_SIZE_WORD, size);
            self.read_table_word(extra, TABLE_ALIGN_WORD, align);
            return;
        }
        let is_list = type_info.kind == TypeKind::Slice || is_primitive(type_id, K_STR);
        if is_list {
            let one = if type_info.kind == TypeKind::Slice {
                layout_of(type_part(type_id, INSIDE_TYPE)).size
            } else {
                1
            };
            self.with_number(Op::Mul, 0, size, extra, one);
            return;
        }
        // Struct: the last field starts after the others, with its own alignment
        let count = shape_of(type_id, 0).count;
        let last = type_of_variant_field(type_id, 0, count - 1);
        let last_size = self.reserve_in_frame(8, 8);
        let last_align = self.reserve_in_frame(8, 8);
        self.value_size(last, extra, last_size, last_align);
        let less_answer_place = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        self.emit_instruction(Op::Less, 8, 0, less_answer_place, align, last_align);
        self.jump_if_zero(less_answer_place, end);
        self.write_copy(align, last_align, 8);
        self.place_label(end);
        self.write_number_at(size, self.end_before_last(type_id), 8);
        self.round_to(size, last_align);
        self.emit_instruction(Op::Add, 8, 0, size, size, last_size);
        self.round_to(size, align);
    }

    // First byte that is free for the last field of a struct
    unsafe fn end_before_last(&self, type_id: u32) -> u64 {
        let count = shape_of(type_id, 0).count;
        let mut end: u64 = 0;
        let mut i: u32 = 0;
        while i + 1 < count {
            let one =
                field_offset(type_id, 0, i) + layout_of(type_of_variant_field(type_id, 0, i)).size;
            if one > end {
                end = one;
            }
            i += 1;
        }
        return end;
    }

    // at = the next multiple of the number in align
    unsafe fn round_to(&mut self, frame_place: u32, align: u32) {
        let mask = self.reserve_in_frame(8, 8);
        self.with_number(Op::Sub, 0, mask, align, 1);
        self.emit_instruction(Op::Add, 8, 0, frame_place, frame_place, mask);
        self.emit_instruction(Op::Not, 8, 0, mask, mask, 0);
        self.emit_instruction(Op::And, 8, 0, frame_place, frame_place, mask);
    }
}
