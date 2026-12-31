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

// The call of an intrinsic
struct IntrinsicCall<'a> {
    name: &'a [u8],
    // The T of size_of::<T>(), () if there is none
    type_id: u32,
    // Places of the arguments in the frame, 0 for the missing ones
    first: u32,
    second: u32,
    third: u32,
    target_place: u32,
    result: u32,
}

impl Builder {
    // The address of something in the memory of the program, like a text
    unsafe fn memory_address(&mut self, target_place: u32, address: u64) {
        let low_half = address as u32;
        let high_half = (address >> 32) as u32;
        self.emit_instruction(Op::Memory, 8, 0, target_place, low_half, high_half);
    }

    // target = source op number, on 8 bytes
    unsafe fn with_number(
        &mut self,
        op: Op,
        flag: u8,
        target_place: u32,
        source_place: u32,
        number: u64,
    ) {
        let number_place = self.new_number(number);
        self.emit_instruction(op, 8, flag, target_place, source_place, number_place);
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
        let mut type_id = UNIT;
        if type_(arguments).count > 0 {
            type_id = type_part(arguments, FIRST_ARGUMENT);
        }
        let call = &IntrinsicCall {
            name: tree_name(function),
            type_id,
            first: place_of_argument(start),
            second: place_of_argument(start + 1),
            third: place_of_argument(start + 2),
            target_place,
            result,
        };
        if same_text(call.name, b"const_eval_select") {
            self.select_code(start, target_place, result);
            return;
        }
        if same_text(call.name, b"catch_unwind") {
            self.call_without_catch(start, target_place);
            return;
        }
        let end = ARGUMENTS_COUNT;
        forget_arguments(start);
        if self.write_intrinsic(call) {
            return;
        }
        let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
        if has_body {
            // The arguments are still there
            ARGUMENTS_COUNT = end;
            let function_instance = instance(PLAIN, function, arguments);
            self.call_instance(function_instance, start, target_place, result);
            return;
        }
        self.stop_here(call.name);
    }

    // False if the name is not known, and so for each function that has the name intrinsic
    unsafe fn write_intrinsic(&mut self, call: &IntrinsicCall) -> bool {
        let operation = operation_of(call.name);
        if operation != NO_OPERATION {
            self.integer_operation(operation, call);
            return true;
        }
        let unary = unary_of(call.name);
        if unary != NO_OPERATION {
            let size = layout_of(call.type_id).size;
            self.emit_instruction(unary, size, 0, call.target_place, call.first, 0);
            return true;
        }
        if starts_with(call.name, b"atomic_") {
            self.atomic(call);
            return true;
        }
        if starts_with(call.name, b"fmaf") {
            self.multiply_then_add(call);
            return true;
        }
        return self.memory_intrinsic(call)
            || self.type_intrinsic(call)
            || self.number_intrinsic(call);
    }

    // const_eval_select((a, b), in_constant, in_program): the interpreter calls the first function
    // with (a, b), and the program calls the second one
    unsafe fn select_code(&mut self, start: usize, target_place: u32, result: u32) {
        let tuple = argument_at(start);
        let in_constant = argument_at(start + 1);
        let in_program = argument_at(start + 2);
        let constant = new_place(false, in_constant.place, in_constant.type_id);
        let normal = new_place(false, in_program.place, in_program.type_id);
        forget_arguments(start);
        let is_constant = self.reserve_in_frame(1, 1);
        let not_constant = self.new_label();
        let end = self.new_label();
        self.emit_instruction(Op::IsConstant, 1, 0, is_constant, 0, 0);
        self.jump_if_zero(is_constant, not_constant);
        self.push_tuple(tuple.place, tuple.type_id);
        self.call_place(&constant, start, target_place, result);
        self.write_jump(end);
        self.place_label(not_constant);
        self.push_tuple(tuple.place, tuple.type_id);
        self.call_place(&normal, start, target_place, result);
        self.place_label(end);
    }

    // Size or alignment of a type or of a value
    unsafe fn size_intrinsic(&mut self, call: &IntrinsicCall) -> bool {
        let is_size_or_align =
            same_text(call.name, b"size_of") || same_text(call.name, b"align_of");
        if is_size_or_align {
            let own_layout = layout_of(call.type_id);
            let number = if same_text(call.name, b"size_of") {
                own_layout.size
            } else {
                own_layout.align
            };
            self.write_number_at(call.target_place, number, 8);
            return true;
        }
        if same_text(call.name, b"size_of_val") {
            let other = self.reserve_in_frame(8, 8);
            self.value_size(call.type_id, call.first + 8, call.target_place, other);
            return true;
        }
        if same_text(call.name, b"align_of_val") {
            let other = self.reserve_in_frame(8, 8);
            self.value_size(call.type_id, call.first + 8, other, call.target_place);
            return true;
        }
        let is_from_table =
            same_text(call.name, b"vtable_size") || same_text(call.name, b"vtable_align");
        if is_from_table {
            let word = if same_text(call.name, b"vtable_size") {
                TABLE_SIZE_WORD
            } else {
                TABLE_ALIGN_WORD
            };
            self.read_table_word(call.first, word, call.target_place);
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
    unsafe fn type_intrinsic(&mut self, call: &IntrinsicCall) -> bool {
        if self.size_intrinsic(call) {
            return true;
        }
        if same_text(call.name, b"needs_drop") {
            self.write_number_at(call.target_place, needs_drop(call.type_id) as u64, 1);
            return true;
        }
        if same_text(call.name, b"variant_count") {
            self.write_number_at(call.target_place, layout_of(call.type_id).count as u64, 8);
            return true;
        }
        if same_text(call.name, b"discriminant_value") {
            let slot = new_place(true, call.first, call.type_id);
            let frame_place = self.reserve_in_frame(8, 8);
            self.read_discriminant(&slot, frame_place);
            self.write_copy(call.target_place, frame_place, layout_of(call.result).size);
            return true;
        }
        if same_text(call.name, b"offset_of") {
            // The numbers are values, but the types are known
            self.stop_here(call.name);
            return true;
        }
        if same_text(call.name, b"type_id") {
            self.write_number_at(
                call.target_place,
                call.type_id as u64 * 0x9E3779B97F4A7C15,
                8,
            );
            self.write_number_at(call.target_place + 8, call.type_id as u64, 8);
            return true;
        }
        if same_text(call.name, b"type_name") {
            self.type_name(call.type_id, call.target_place);
            return true;
        }
        if same_text(call.name, b"caller_location") {
            self.caller_location(call.target_place);
            return true;
        }
        return false;
    }
}
