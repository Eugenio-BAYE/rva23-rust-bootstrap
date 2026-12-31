// Copyright (C) 2026 Eugenio BAYE

// Functions of core that the compiler makes

const SWAP: u8 = 0;
const FETCH_ADD: u8 = 1;
const FETCH_AND: u8 = 2;
const FETCH_OR: u8 = 3;
const FETCH_XOR: u8 = 4;
const FETCH_MAX: u8 = 5;
const FETCH_MIN: u8 = 6;
const FETCH_UMAX: u8 = 7;
const FETCH_UMIN: u8 = 8;
const FETCH_NAND: u8 = 9;

unsafe fn starts_with(text: &[u8], start: &[u8]) -> bool {
    return text.len() >= start.len() && same_text(&text[..start.len()], start);
}

const LONGEST_NAME: usize = 0x1000;

// Address of the path of each file in the memory of the program, 0 if it is not there
static mut FILE_NAMES: *mut u64 = 0 as *mut u64;

unsafe fn new_text(text: &[u8]) -> u64 {
    let memory = new_memory(text.len() as u64 + 1, 1);
    copy_bytes(memory, text.as_ptr() as *mut u8, text.len() as u64);
    return memory as u64;
}

impl Builder {
    unsafe fn memory_address(&mut self, target_place: u32, address: u64) {
        self.emit_instruction(
            Op::Memory,
            8,
            0,
            target_place,
            address as u32,
            (address >> 32) as u32,
        );
    }

    // to = from op n, on 8 bytes
    unsafe fn with_number(
        &mut self,
        op: Op,
        flag: u8,
        target_place: u32,
        source_place: u32,
        number: u64,
    ) {
        let frame_place = self.new_number(number);
        self.emit_instruction(op, 8, flag, target_place, source_place, frame_place);
    }

    // catch_unwind(function, data, _): a panic stops the program, so there is nothing to catch
    unsafe fn call_without_catch(&mut self, start: usize, target_place: u32) {
        let function = argument_at(start);
        let data = argument_at(start + 1);
        let callee = new_place(false, function.place, function.type_id);
        forget_arguments(start);
        push_argument(data.place, data.type_id);
        let nothing = self.reserve_in_frame(0, 1);
        self.call_place(&callee, start, nothing, UNIT);
        self.write_number_at(target_place, 0, 1);
    }

    // An intrinsic is a function of core without a body, that the compiler makes itself
    unsafe fn intrinsic(
        &mut self,
        function: u32,
        arguments: u32,
        start: usize,
        target_place: u32,
        result: u32,
    ) {
        let name = tree_name(function);
        let end = ARGUMENTS_COUNT;
        let first = place_of_argument(start);
        let second = place_of_argument(start + 1);
        let third = place_of_argument(start + 2);
        let type_id = if type_(arguments).count > 0 {
            type_part(arguments, FIRST_ARGUMENT)
        } else {
            UNIT
        };
        if same_text(name, b"const_eval_select") {
            self.select_code(start, target_place, result);
            return;
        }
        if same_text(name, b"catch_unwind") {
            self.call_without_catch(start, target_place);
            return;
        }
        forget_arguments(start);
        let operation = operation_of(name);
        if operation != NO_OPERATION {
            self.integer_operation(operation, type_id, first, second, target_place);
            return;
        }
        let unary = unary_of(name);
        if unary != NO_OPERATION {
            self.emit_instruction(unary, layout_of(type_id).size, 0, target_place, first, 0);
            return;
        }
        if starts_with(name, b"atomic_") {
            self.atomic(
                &name[7..],
                type_id,
                first,
                second,
                third,
                target_place,
                result,
            );
            return;
        }
        if starts_with(name, b"fmaf") {
            self.multiply_then_add(first, second, third, target_place, layout_of(result).size);
            return;
        }
        let is_done =
            self.memory_intrinsic(name, type_id, first, second, third, target_place, result)
                || self.type_intrinsic(name, type_id, first, second, target_place, result)
                || self.number_intrinsic(name, type_id, first, second, target_place, result);
        if is_done {
            return;
        }
        let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
        if has_body {
            // The arguments are still there
            ARGUMENTS_COUNT = end;
            self.call_instance(
                instance(PLAIN, function, arguments),
                start,
                target_place,
                result,
            );
            return;
        }
        self.stop_here(name);
    }

    // const_eval_select((a, b), in_constant, in_program)
    unsafe fn select_code(&mut self, start: usize, target_place: u32, result: u32) {
        let tuple = argument_at(start);
        let in_constant = argument_at(start + 1);
        let in_program = argument_at(start + 2);
        let constant = new_place(false, in_constant.place, in_constant.type_id);
        let normal_one = new_place(false, in_program.place, in_program.type_id);
        forget_arguments(start);
        let constant_answer_place = self.reserve_in_frame(1, 1);
        let other = self.new_label();
        let end = self.new_label();
        self.emit_instruction(Op::IsConstant, 1, 0, constant_answer_place, 0, 0);
        self.jump_if_zero(constant_answer_place, other);
        self.push_tuple(tuple.place, tuple.type_id);
        self.call_place(&constant, start, target_place, result);
        self.write_jump(end);
        self.place_label(other);
        self.push_tuple(tuple.place, tuple.type_id);
        self.call_place(&normal_one, start, target_place, result);
        self.place_label(end);
    }

    // Size or alignment of a type or of a value
    unsafe fn size_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        value_place: u32,
        target_place: u32,
    ) -> bool {
        let is_size_or_align = same_text(name, b"size_of") || same_text(name, b"align_of");
        if is_size_or_align {
            let own_layout = layout_of(type_id);
            let number = if same_text(name, b"size_of") {
                own_layout.size
            } else {
                own_layout.align
            };
            self.write_number_at(target_place, number, 8);
            return true;
        }
        if same_text(name, b"size_of_val") {
            let other = self.reserve_in_frame(8, 8);
            self.value_size(type_id, value_place + 8, target_place, other);
            return true;
        }
        if same_text(name, b"align_of_val") {
            let other = self.reserve_in_frame(8, 8);
            self.value_size(type_id, value_place + 8, other, target_place);
            return true;
        }
        let is_from_table = same_text(name, b"vtable_size") || same_text(name, b"vtable_align");
        if is_from_table {
            let word = if same_text(name, b"vtable_size") {
                TABLE_SIZE_WORD
            } else {
                TABLE_ALIGN_WORD
            };
            self.read_table_word(value_place, word, target_place);
            return true;
        }
        return false;
    }

    unsafe fn type_name(&mut self, type_id: u32, target_place: u32) {
        // put_type writes at the end of the output. The name is copied, then removed from there
        if OUTPUT_SIZE + LONGEST_NAME > OUTPUT.len() {
            flush();
        }
        let start = OUTPUT_SIZE;
        put_type(type_id);
        let text = &OUTPUT[start..OUTPUT_SIZE];
        self.memory_address(target_place, new_text(text));
        self.write_number_at(target_place + 8, text.len() as u64, 8);
        OUTPUT_SIZE = start;
    }

    unsafe fn caller_location(&mut self, target_place: u32) {
        if self.own_site != NO_PLACE {
            self.write_copy(target_place, self.own_site, 8);
            return;
        }
        let site = if self.site == 0 { self.item } else { self.site };
        self.memory_address(target_place, call_location(site));
    }

    // Intrinsics about a type. Most of them are numbers that are known here
    unsafe fn type_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        value_place: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        if self.size_intrinsic(name, type_id, value_place, target_place) {
            return true;
        }
        if same_text(name, b"needs_drop") {
            self.write_number_at(target_place, needs_drop(type_id) as u64, 1);
            return true;
        }
        if same_text(name, b"variant_count") {
            self.write_number_at(target_place, layout_of(type_id).count as u64, 8);
            return true;
        }
        if same_text(name, b"discriminant_value") {
            let slot = new_place(true, value_place, type_id);
            let frame_place = self.reserve_in_frame(8, 8);
            self.read_discriminant(&slot, frame_place);
            self.write_copy(target_place, frame_place, layout_of(result).size);
            return true;
        }
        if same_text(name, b"offset_of") {
            // The numbers are values, but the types are known
            self.stop_here(name);
            return true;
        }
        if same_text(name, b"type_id") {
            self.write_number_at(target_place, type_id as u64 * 0x9E3779B97F4A7C15, 8);
            self.write_number_at(target_place + 8, type_id as u64, 8);
            return true;
        }
        if same_text(name, b"type_name") {
            self.type_name(type_id, target_place);
            return true;
        }
        if same_text(name, b"caller_location") {
            self.caller_location(target_place);
            return true;
        }
        return false;
    }
}
