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

// Operation of unchecked_add, wrapping_add, exact_div, NO_OPERATION if there is none
const NO_OPERATION: Op = Op::Return;

// Intrinsics that are one instruction of the intermediate code
unsafe fn operation_of(name: &[u8]) -> Op {
    let mut i: usize = 0;
    while name[i] != b'_' {
        i += 1;
        if i == name.len() {
            return NO_OPERATION;
        }
    }
    let first = &name[..i];
    let is_unknown = !same_text(first, b"unchecked")
        && !same_text(first, b"wrapping")
        && !same_text(first, b"exact");
    if is_unknown {
        return NO_OPERATION;
    }
    let last = &name[i + 1..];
    if same_text(last, b"add") {
        return Op::Add;
    }
    if same_text(last, b"sub") {
        return Op::Sub;
    }
    if same_text(last, b"mul") {
        return Op::Mul;
    }
    if same_text(last, b"div") {
        return Op::Div;
    }
    if same_text(last, b"rem") {
        return Op::Rem;
    }
    if same_text(last, b"shl") {
        return Op::ShiftLeft;
    }
    if same_text(last, b"shr") {
        return Op::ShiftRight;
    }
    return NO_OPERATION;
}

const NO_ROUNDING: u32 = 5;

unsafe fn rounding_of(name: &[u8]) -> u32 {
    if starts_with(name, b"floorf") {
        return TO_FLOOR;
    }
    if starts_with(name, b"ceilf") {
        return TO_CEILING;
    }
    if starts_with(name, b"truncf") {
        return TO_ZERO;
    }
    if starts_with(name, b"round_ties_even_f") {
        return TO_EVEN;
    }
    if starts_with(name, b"roundf") {
        return TO_NEAREST;
    }
    return NO_ROUNDING;
}

// Operation of fadd_fast, fsub_algebraic, NO_OPERATION if there is none
unsafe fn float_operation_of(name: &[u8]) -> Op {
    if starts_with(name, b"fadd_") {
        return Op::Add;
    }
    if starts_with(name, b"fsub_") {
        return Op::Sub;
    }
    if starts_with(name, b"fmul_") {
        return Op::Mul;
    }
    if starts_with(name, b"fdiv_") {
        return Op::Div;
    }
    if starts_with(name, b"frem_") {
        return Op::Rem;
    }
    return NO_OPERATION;
}

unsafe fn unary_of(name: &[u8]) -> Op {
    if same_text(name, b"ctpop") {
        return Op::CountOnes;
    }
    if starts_with(name, b"ctlz") {
        return Op::LeadingZeros;
    }
    if starts_with(name, b"cttz") {
        return Op::TrailingZeros;
    }
    if same_text(name, b"bswap") {
        return Op::SwapBytes;
    }
    if same_text(name, b"bitreverse") {
        return Op::ReverseBits;
    }
    return NO_OPERATION;
}

unsafe fn atomic_of(name: &[u8]) -> u8 {
    if same_text(name, b"xchg") {
        return SWAP;
    }
    if same_text(name, b"xadd") {
        return FETCH_ADD;
    }
    if same_text(name, b"and") {
        return FETCH_AND;
    }
    if same_text(name, b"or") {
        return FETCH_OR;
    }
    if same_text(name, b"xor") {
        return FETCH_XOR;
    }
    if same_text(name, b"max") {
        return FETCH_MAX;
    }
    if same_text(name, b"min") {
        return FETCH_MIN;
    }
    if same_text(name, b"umax") {
        return FETCH_UMAX;
    }
    if same_text(name, b"umin") {
        return FETCH_UMIN;
    }
    return FETCH_NAND;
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
            self.table_word(extra, TABLE_SIZE_WORD, size);
            self.table_word(extra, TABLE_ALIGN_WORD, align);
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

    // The largest number of a type, or the smallest one if the sign bit of source_place is set
    unsafe fn limit(&mut self, target_place: u32, source_place: u32, size: u64) {
        let count = self.reserve_in_frame(16, 16);
        let largest = self.reserve_in_frame(16, 16);
        self.write_number_at(count, size * 8 - 1, 16);
        self.emit_instruction(
            Op::ShiftRight,
            size,
            WITH_SIGN,
            target_place,
            source_place,
            count,
        );
        self.write_number_at(largest, 0, 16);
        self.emit_instruction(Op::Not, size, 0, largest, largest, 0);
        let one = self.reserve_in_frame(16, 16);
        self.write_number_at(one, 1, 16);
        self.emit_instruction(Op::ShiftRight, size, 0, largest, largest, one);
        self.emit_instruction(Op::Xor, size, 0, target_place, target_place, largest);
    }

    // catch_unwind(function, data, _): a panic stops the program, so there is nothing to catch
    unsafe fn call_without_catch(&mut self, start: usize, target_place: u32) {
        let callee = new_place(false, ARGUMENTS[start], ARGUMENTS[start + 1]);
        let data = ARGUMENTS[start + 2];
        let data_type = ARGUMENTS[start + 3];
        ARGUMENTS_COUNT = start;
        push_argument(data, data_type);
        let nothing = self.reserve_in_frame(0, 1);
        self.call_place(&callee, start, nothing, UNIT);
        self.write_number_at(target_place, 0, 1);
    }

    unsafe fn integer_operation(
        &mut self,
        operation: Op,
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
    ) {
        let mut second_at = second;
        let is_shift = operation == Op::ShiftLeft || operation == Op::ShiftRight;
        if is_shift {
            // The count can have another type. Its first byte is enough
            second_at = self.reserve_in_frame(16, 16);
            self.write_number_at(second_at, 0, 16);
            self.write_copy(second_at, second, 1);
        }
        self.emit_instruction(
            operation,
            layout_of(type_id).size,
            flag_of(type_id),
            target_place,
            first,
            second_at,
        );
    }

    // to = first * second + third, for floats
    unsafe fn multiply_then_add(
        &mut self,
        first: u32,
        second: u32,
        third: u32,
        target_place: u32,
        size: u64,
    ) {
        let all = self.reserve_in_frame(size * 3, size);
        self.write_copy(all, first, size);
        self.write_copy(all + size as u32, second, size);
        self.write_copy(all + size as u32 * 2, third, size);
        self.emit_instruction(Op::MulAdd, size, WITH_FLOAT, target_place, all, 0);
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
        let count = (ARGUMENTS_COUNT - start) / 2;
        let first = if count > 0 { ARGUMENTS[start] } else { 0 };
        let second = if count > 1 { ARGUMENTS[start + 2] } else { 0 };
        let third = if count > 2 { ARGUMENTS[start + 4] } else { 0 };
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
        ARGUMENTS_COUNT = start;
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
            ARGUMENTS_COUNT = start + count * 2;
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
        let tuple = ARGUMENTS[start];
        let tuple_type = ARGUMENTS[start + 1];
        let constant = new_place(false, ARGUMENTS[start + 2], ARGUMENTS[start + 3]);
        let normal_one = new_place(false, ARGUMENTS[start + 4], ARGUMENTS[start + 5]);
        ARGUMENTS_COUNT = start;
        let constant_answer_place = self.reserve_in_frame(1, 1);
        let other = self.new_label();
        let end = self.new_label();
        self.emit_instruction(Op::IsConstant, 1, 0, constant_answer_place, 0, 0);
        self.jump_if_zero(constant_answer_place, other);
        self.push_tuple(tuple, tuple_type);
        self.call_place(&constant, start, target_place, result);
        self.write_jump(end);
        self.place_label(other);
        self.push_tuple(tuple, tuple_type);
        self.call_place(&normal_one, start, target_place, result);
        self.place_label(end);
    }

    unsafe fn atomic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        third: u32,
        target_place: u32,
        result: u32,
    ) {
        // The fences only have an order
        let is_fence = same_text(name, b"fence") || same_text(name, b"singlethreadfence");
        if is_fence {
            self.emit_instruction(Op::Fence, 0, 0, 0, 0, 0);
            return;
        }
        let size = layout_of(type_id).size;
        if same_text(name, b"load") {
            self.emit_instruction(Op::Fence, 0, 0, 0, 0, 0);
            self.emit_instruction(Op::Load, 0, 0, target_place, first, size as u32);
            self.emit_instruction(Op::Fence, 0, 0, 0, 0, 0);
        } else if same_text(name, b"store") {
            self.emit_instruction(Op::Fence, 0, 0, 0, 0, 0);
            self.emit_instruction(Op::Store, 0, 0, first, second, size as u32);
            self.emit_instruction(Op::Fence, 0, 0, 0, 0, 0);
        } else if starts_with(name, b"cxchg") {
            // The old value and the new one, side by side
            let both = self.reserve_in_frame(size * 2, size);
            self.write_copy(both, second, size);
            self.write_copy(both + size as u32, third, size);
            let old = target_place + field_offset(result, 0, 0) as u32;
            self.emit_instruction(Op::CompareExchange, size, 0, old, first, both);
            self.emit_instruction(
                Op::Equal,
                size,
                0,
                target_place + field_offset(result, 0, 1) as u32,
                old,
                both,
            );
        } else if same_text(name, b"xsub") {
            let value = self.reserve_in_frame(size, size);
            self.emit_instruction(Op::Negate, size, 0, value, second, 0);
            self.emit_instruction(Op::Atomic, size, FETCH_ADD, target_place, first, value);
        } else {
            self.emit_instruction(
                Op::Atomic,
                size,
                atomic_of(name),
                target_place,
                first,
                second,
            );
        }
    }

    // Each of the next functions says if it knows the name

    // Intrinsics that work with memory or addresses
    unsafe fn memory_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        third: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        return self.access_intrinsic(name, type_id, first, second, target_place, result)
            || self.bytes_intrinsic(name, type_id, first, second, third, target_place)
            || self.address_intrinsic(name, type_id, first, second, target_place, result)
            || self.value_intrinsic(name, type_id, first, target_place, result);
    }

    // Read or write one value
    unsafe fn access_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        let is_load = same_text(name, b"read_via_copy")
            || same_text(name, b"volatile_load")
            || same_text(name, b"unaligned_volatile_load");
        if is_load {
            let slot = new_place(true, first, type_id);
            self.write_load(&slot, target_place);
            return true;
        }
        let is_store = same_text(name, b"write_via_move")
            || same_text(name, b"volatile_store")
            || same_text(name, b"unaligned_volatile_store")
            || same_text(name, b"nontemporal_store");
        if is_store {
            let slot = new_place(true, first, type_id);
            self.write_store(&slot, second);
            return true;
        }
        if same_text(name, b"write_box_via_move") {
            // The first word of a Box is the address
            let slot = new_place(true, first, type_id);
            self.write_store(&slot, second);
            self.write_copy(target_place, first, layout_of(result).size);
            return true;
        }
        return false;
    }

    // Size of count values, in a new place
    unsafe fn bytes_of(&mut self, count: u32, value_size: u64) -> u32 {
        let bytes = self.reserve_in_frame(8, 8);
        self.with_number(Op::Mul, 0, bytes, count, value_size);
        return bytes;
    }

    // CompareMemory reads its two addresses side by side
    unsafe fn two_addresses(&mut self, first: u32, second: u32) -> u32 {
        let both = self.reserve_in_frame(16, 8);
        self.write_copy(both, first, 8);
        self.write_copy(both + 8, second, 8);
        return both;
    }

    // Copy, fill or compare many bytes
    unsafe fn bytes_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        third: u32,
        target_place: u32,
    ) -> bool {
        let is_copy_call = same_text(name, b"copy") || same_text(name, b"copy_nonoverlapping");
        if is_copy_call {
            let bytes = self.bytes_of(third, layout_of(type_id).size);
            self.emit_instruction(Op::CopyMemory, 0, 0, second, first, bytes);
            return true;
        }
        let is_volatile_copy = same_text(name, b"volatile_copy_memory")
            || same_text(name, b"volatile_copy_nonoverlapping_memory");
        if is_volatile_copy {
            let bytes = self.bytes_of(third, layout_of(type_id).size);
            self.emit_instruction(Op::CopyMemory, 0, 0, first, second, bytes);
            return true;
        }
        let is_fill = same_text(name, b"write_bytes") || same_text(name, b"volatile_set_memory");
        if is_fill {
            let bytes = self.bytes_of(third, layout_of(type_id).size);
            self.emit_instruction(Op::SetMemory, 0, 0, first, second, bytes);
            return true;
        }
        if same_text(name, b"compare_bytes") {
            let both = self.two_addresses(first, second);
            self.emit_instruction(Op::CompareMemory, 0, 0, target_place, both, third);
            return true;
        }
        if same_text(name, b"raw_eq") {
            let both = self.two_addresses(first, second);
            let size = self.new_number(layout_of(type_id).size);
            let answer = self.reserve_in_frame(4, 4);
            let zero = self.reserve_in_frame(4, 4);
            self.emit_instruction(Op::CompareMemory, 0, 0, answer, both, size);
            self.write_number_at(zero, 0, 4);
            self.emit_instruction(Op::Equal, 4, 0, target_place, answer, zero);
            return true;
        }
        return false;
    }

    // Compute an address, or take its parts
    unsafe fn address_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        let is_offset = same_text(name, b"offset") || same_text(name, b"arith_offset");
        if is_offset {
            let one = if same_text(name, b"offset") {
                type_part(type_id, INSIDE_TYPE)
            } else {
                type_id
            };
            let bytes = self.bytes_of(second, layout_of(one).size);
            self.emit_instruction(Op::Add, 8, 0, target_place, first, bytes);
            return true;
        }
        if same_text(name, b"slice_get_unchecked") {
            let item_size = layout_of(type_part(result, INSIDE_TYPE)).size;
            let bytes = self.bytes_of(second, item_size);
            self.emit_instruction(Op::Add, 8, 0, target_place, first, bytes);
            return true;
        }
        let is_distance =
            same_text(name, b"ptr_offset_from") || same_text(name, b"ptr_offset_from_unsigned");
        if is_distance {
            self.emit_instruction(Op::Sub, 8, 0, target_place, first, second);
            self.with_number(
                Op::Div,
                WITH_SIGN,
                target_place,
                target_place,
                layout_of(type_id).size,
            );
            return true;
        }
        if same_text(name, b"ptr_mask") {
            self.emit_instruction(Op::And, 8, 0, target_place, first, second);
            return true;
        }
        if same_text(name, b"aggregate_raw_ptr") {
            self.write_copy(target_place, first, 8);
            let has_extra = extra_of(type_part(result, INSIDE_TYPE)) != THIN;
            if has_extra {
                self.write_copy(target_place + 8, second, 8);
            }
            return true;
        }
        if same_text(name, b"ptr_metadata") {
            if extra_of(type_id) != THIN {
                self.write_copy(target_place, first + 8, 8);
            }
            return true;
        }
        return false;
    }

    // Take a value as it is, end it, or stop the program
    unsafe fn value_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        let is_same_bytes = same_text(name, b"transmute")
            || same_text(name, b"transmute_unchecked")
            || same_text(name, b"black_box");
        if is_same_bytes {
            let size = layout_of(result).size;
            if layout_of(type_id).size != size {
                self.stop_here(b"transmute with two sizes");
            } else {
                self.write_copy(target_place, first, size);
            }
            return true;
        }
        if same_text(name, b"drop_glue") {
            let slot = Slot {
                is_address: true,
                frame_place: first,
                offset: 0,
                extra: first + 8,
                type_id: type_id,
                path: 0,
                is_virtual: false,
            };
            self.drop_place(&slot);
            return true;
        }
        let does_nothing = same_text(name, b"forget")
            || same_text(name, b"assert_inhabited")
            || same_text(name, b"assert_zero_valid")
            || same_text(name, b"assert_mem_uninitialized_valid");
        if does_nothing {
            return true;
        }
        let is_stop = same_text(name, b"abort")
            || same_text(name, b"unreachable")
            || same_text(name, b"breakpoint");
        if is_stop {
            self.stop_here(name);
            return true;
        }
        return false;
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
            self.table_word(value_place, word, target_place);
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

    // add_with_overflow and the others: the result, then a bool
    unsafe fn with_overflow(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) {
        let mut operation = Op::Mul;
        let mut overflow = Op::MulOverflow;
        if starts_with(name, b"add_") {
            operation = Op::Add;
            overflow = Op::AddOverflow;
        }
        if starts_with(name, b"sub_") {
            operation = Op::Sub;
            overflow = Op::SubOverflow;
        }
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        let number = target_place + field_offset(result, 0, 0) as u32;
        let overflow_answer_place = target_place + field_offset(result, 0, 1) as u32;
        self.emit_instruction(operation, size, flag, number, first, second);
        self.emit_instruction(overflow, size, flag, overflow_answer_place, first, second);
    }

    // saturating_add and saturating_sub: the limit of the type if the result is too large
    unsafe fn saturating(
        &mut self,
        is_add: bool,
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
    ) {
        let size = layout_of(type_id).size;
        let flag = flag_of(type_id);
        let overflow_answer_place = self.reserve_in_frame(1, 1);
        let end = self.new_label();
        let operation = if is_add { Op::Add } else { Op::Sub };
        let overflow = if is_add {
            Op::AddOverflow
        } else {
            Op::SubOverflow
        };
        self.emit_instruction(operation, size, flag, target_place, first, second);
        self.emit_instruction(overflow, size, flag, overflow_answer_place, first, second);
        self.jump_if_zero(overflow_answer_place, end);
        if flag == WITH_SIGN {
            self.limit(target_place, first, size);
        } else {
            self.write_number_at(target_place, 0, size);
            if is_add {
                self.emit_instruction(Op::Not, size, 0, target_place, target_place, 0);
            }
        }
        self.place_label(end);
    }

    unsafe fn float_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        if starts_with(name, b"sqrtf") {
            self.emit_instruction(
                Op::Root,
                layout_of(result).size,
                WITH_FLOAT,
                target_place,
                first,
                0,
            );
            return true;
        }
        let how = rounding_of(name);
        if how != NO_ROUNDING {
            self.emit_instruction(
                Op::Round,
                layout_of(result).size,
                WITH_FLOAT,
                target_place,
                first,
                how,
            );
            return true;
        }
        let code = float_operation_of(name);
        if code != NO_OPERATION {
            self.emit_instruction(
                code,
                layout_of(type_id).size,
                WITH_FLOAT,
                target_place,
                first,
                second,
            );
            return true;
        }
        if same_text(name, b"float_to_int_unchecked") {
            let sign = if flag_of(result) == WITH_SIGN {
                TO_SIGNED
            } else {
                0
            };
            let how = layout_of(result).size as u32 | sign;
            self.emit_instruction(
                Op::Convert,
                layout_of(type_id).size,
                WITH_FLOAT,
                target_place,
                first,
                how,
            );
            return true;
        }
        return false;
    }

    // Intrinsics about integers and floats
    unsafe fn number_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        target_place: u32,
        result: u32,
    ) -> bool {
        let can_overflow = same_text(name, b"add_with_overflow")
            || same_text(name, b"sub_with_overflow")
            || same_text(name, b"mul_with_overflow");
        if can_overflow {
            self.with_overflow(name, type_id, first, second, target_place, result);
            return true;
        }
        if starts_with(name, b"saturating_") {
            let is_add = same_text(name, b"saturating_add");
            self.saturating(is_add, type_id, first, second, target_place);
            return true;
        }
        if same_text(name, b"three_way_compare") {
            let less_answer_place = self.reserve_in_frame(1, 1);
            let more_answer_place = self.reserve_in_frame(1, 1);
            self.emit_instruction(
                Op::Less,
                layout_of(type_id).size,
                flag_of(type_id),
                less_answer_place,
                first,
                second,
            );
            self.emit_instruction(
                Op::Less,
                layout_of(type_id).size,
                flag_of(type_id),
                more_answer_place,
                second,
                first,
            );
            self.emit_instruction(
                Op::Sub,
                1,
                0,
                target_place,
                more_answer_place,
                less_answer_place,
            );
            return true;
        }
        return self.float_intrinsic(name, type_id, first, second, target_place, result);
    }
}
