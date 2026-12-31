// Copyright (C) 2026 Eugenio BAYE

// Code for the operator ? and for the try blocks

impl Builder {
    // v? calls v.branch(). For Continue(x) the value is x. For Break(r) the function, or
    // the try block around, ends with from_residual(r)
    unsafe fn try_code(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let type_id = self.type_after_changes(first);
        let source_place = self.new_value(first);
        let output = finish_type(name_type(C_TRY, b"Output", type_id, 0));
        let residual = finish_type(name_type(C_TRY, b"Residual", type_id, 0));
        let start = STACK_COUNT;
        push_type(residual);
        push_type(output);
        let flow = new_type(TypeKind::Named, core_item(b"ops", b"ControlFlow"), 0, start);
        let frame_place = self.reserve_for_type(flow);
        let arguments = begin_arguments();
        push_argument(source_place, type_id);
        self.call_method(
            trait_use_of(CORE[C_TRY], type_id, 0),
            b"branch",
            arguments,
            frame_place,
            flow,
        );
        let slot = new_place(false, frame_place, flow);
        let other = self.new_label();
        let end = self.new_label();
        let going = variant_by_name(flow, b"Continue");
        self.test_variant(&slot, going, other);
        let inside = self.field_place(&slot, going, 0);
        self.write_load(&inside, target_place);
        self.write_jump(end);
        self.place_label(other);
        let left = self.field_place(&slot, 1 - going, 0);
        self.leave_with_residual(left.frame_place + left.offset, residual);
        self.place_label(end);
    }

    unsafe fn write_yeet(&mut self, value_tree: u32) {
        let inside = tree(value_tree).first;
        let has_value = tree(inside).kind != Node::Nothing;
        let type_id = if has_value {
            self.type_after_changes(inside)
        } else {
            UNIT
        };
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        // The only field of Yeet is at its start
        let frame_place = self.reserve_for_type(residual);
        if has_value {
            self.write_value(inside, frame_place);
        }
        self.leave_with_residual(frame_place, residual);
    }

    // The end of the function, or of the try block around, with from_residual
    unsafe fn leave_with_residual(&mut self, frame_place: u32, residual: u32) {
        let arguments = begin_arguments();
        push_argument(frame_place, residual);
        let result = if self.try_label != 0 {
            self.try_type
        } else {
            self.result_type()
        };
        let place = if self.try_label != 0 {
            self.try_place
        } else {
            self.result
        };
        self.call_method(
            trait_use_of(CORE[C_FROM_RESIDUAL], result, residual),
            b"from_residual",
            arguments,
            place,
            result,
        );
        if self.try_label != 0 {
            self.leave_scopes(self.try_mark);
            self.write_jump(self.try_label);
        } else {
            self.leave_scopes(0);
            self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
        }
    }

    unsafe fn try_block(&mut self, value_tree: u32, target_place: u32) {
        let label = self.try_label;
        let place = self.try_place;
        let type_id = self.try_type;
        let mark = self.try_mark;
        self.try_mark = self.owned_count;
        self.try_label = self.new_label();
        self.try_place = target_place;
        self.try_type = self.type_before_changes(value_tree);
        let output = finish_type(name_type(C_TRY, b"Output", self.try_type, 0));
        let source_place = self.reserve_for_type(output);
        self.write_block_value(tree(value_tree).first, source_place);
        let start = begin_arguments();
        push_argument(source_place, output);
        self.call_method(
            trait_use_of(CORE[C_TRY], self.try_type, 0),
            b"from_output",
            start,
            target_place,
            self.try_type,
        );
        self.place_label(self.try_label);
        self.try_label = label;
        self.try_mark = mark;
        self.try_place = place;
        self.try_type = type_id;
    }
}
