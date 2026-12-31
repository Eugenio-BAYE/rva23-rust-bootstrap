// Copyright (C) 2026 Eugenio BAYE

// Code for the operator ? and for the try blocks
//
// "v?" in a function that gives a Result becomes:
//
//     match v.branch() {
//         Continue(x) => x,
//         Break(r) => return from_residual(r),
//     }
//
// For Err(e), r is Err(e) too, and from_residual changes the type of the error.

// The try block around the code, that ? leaves in place of the function
#[derive(Clone, Copy)]
struct TryBlock {
    // Label of its end, 0 if there is no try block
    end: u32,
    target_place: u32,
    type_id: u32,
    // Count of the owned values outside
    mark: usize,
}

const NO_TRY_BLOCK: TryBlock = TryBlock {
    end: 0,
    target_place: 0,
    type_id: 0,
    mark: 0,
};

impl Builder {
    unsafe fn try_code(&mut self, value_tree: u32, target_place: u32) {
        let value = tree(value_tree).first;
        let type_id = self.type_after_changes(value);
        let value_place = self.new_value(value);
        let output = finish_type(name_type(C_TRY, b"Output", type_id, 0));
        let residual = finish_type(name_type(C_TRY, b"Residual", type_id, 0));
        let start = STACK_COUNT;
        push_type(residual);
        push_type(output);
        let flow_type = new_type(TypeKind::Named, core_item(b"ops", b"ControlFlow"), 0, start);
        let flow_place = self.reserve_for_type(flow_type);
        let arguments = begin_arguments();
        push_argument(value_place, type_id);
        let trait_use_id = trait_use_of(CORE[C_TRY], type_id, 0);
        self.call_method(trait_use_id, b"branch", arguments, flow_place, flow_type);

        let flow = new_place(false, flow_place, flow_type);
        let is_break = self.new_label();
        let end = self.new_label();
        let continue_variant = variant_by_name(flow_type, b"Continue");
        let break_variant = 1 - continue_variant;
        self.test_variant(&flow, continue_variant, is_break);
        let inside = self.field_place(&flow, continue_variant, 0);
        self.write_load(&inside, target_place);
        self.write_jump(end);
        self.place_label(is_break);
        let left = self.field_place(&flow, break_variant, 0);
        self.leave_with_residual(left.frame_place + left.offset, residual);
        self.place_label(end);
    }

    // do yeet e: like Err(e)?
    unsafe fn write_yeet(&mut self, value_tree: u32) {
        let inside = tree(value_tree).first;
        let has_value = tree(inside).kind != Node::Nothing;
        let mut type_id = UNIT;
        if has_value {
            type_id = self.type_after_changes(inside);
        }
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        // The only field of Yeet is at its start
        let residual_place = self.reserve_for_type(residual);
        if has_value {
            self.write_value(inside, residual_place);
        }
        self.leave_with_residual(residual_place, residual);
    }

    // The end of the function, or of the try block around
    unsafe fn leave_with_residual(&mut self, residual_place: u32, residual: u32) {
        let try_block = self.try_around;
        let is_in_try_block = try_block.end != 0;
        if is_in_try_block {
            let target_place = try_block.target_place;
            self.call_from_residual(residual_place, residual, target_place, try_block.type_id);
            self.leave_scopes(try_block.mark);
            self.write_jump(try_block.end);
            return;
        }
        self.call_from_residual(residual_place, residual, self.result, self.result_type());
        self.write_return();
    }

    unsafe fn call_from_residual(
        &mut self,
        residual_place: u32,
        residual: u32,
        target_place: u32,
        result: u32,
    ) {
        let start = begin_arguments();
        push_argument(residual_place, residual);
        let trait_use_id = trait_use_of(CORE[C_FROM_RESIDUAL], result, residual);
        self.call_method(trait_use_id, b"from_residual", start, target_place, result);
    }

    // The result is already at its place
    unsafe fn write_return(&mut self) {
        self.leave_scopes(0);
        self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
    }

    // try { v } is from_output(v), if no ? leaves the block
    unsafe fn write_try_block(&mut self, value_tree: u32, target_place: u32) {
        let outside = self.try_around;
        let type_id = self.type_before_changes(value_tree);
        let end = self.new_label();
        self.try_around = TryBlock {
            end,
            target_place,
            type_id,
            mark: self.owned_count,
        };
        let output = finish_type(name_type(C_TRY, b"Output", type_id, 0));
        let output_place = self.reserve_for_type(output);
        self.write_block_value(tree(value_tree).first, output_place);
        let start = begin_arguments();
        push_argument(output_place, output);
        let trait_use_id = trait_use_of(CORE[C_TRY], type_id, 0);
        self.call_method(trait_use_id, b"from_output", start, target_place, type_id);
        self.place_label(end);
        self.try_around = outside;
    }
}
