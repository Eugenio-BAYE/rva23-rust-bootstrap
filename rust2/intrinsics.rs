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
    unsafe fn memory_address(&mut self, to: u32, address: u64) {
        self.emit(Op::Memory, 8, 0, to, address as u32, (address >> 32) as u32);
    }

    // to = from op n, on 8 bytes
    unsafe fn with_number(&mut self, op: Op, flag: u8, to: u32, from: u32, number: u64) {
        let at = self.new_number(number);
        self.emit(op, 8, flag, to, from, at);
    }

    // Size and alignment of a value. extra is the length or the table
    unsafe fn value_size(&mut self, kind: u32, extra: u32, size: u32, align: u32) {
        let own_layout = layout(kind);
        let fixed = own_layout.size;
        let own_align = own_layout.align;
        self.number(align, own_align, 8);
        let what = extra_of(kind);
        let type_info = type_(kind);
        if what == THIN {
            self.number(size, fixed, 8);
            return;
        }
        if type_info.is == Is::Dyn {
            self.table_word(extra, TABLE_SIZE_WORD, size);
            self.table_word(extra, TABLE_ALIGN_WORD, align);
            return;
        }
        let is_list = type_info.is == Is::Slice || is_primitive(kind, K_STR);
        if is_list {
            let one = if type_info.is == Is::Slice {
                layout(part(kind, INSIDE_TYPE)).size
            } else {
                1
            };
            self.with_number(Op::Mul, 0, size, extra, one);
            return;
        }
        // Struct: the last field starts after the others, with its own alignment
        let count = shape_of(kind, 0).count;
        let last = field_kind(kind, 0, count - 1);
        let last_size = self.space(8, 8);
        let last_align = self.space(8, 8);
        self.value_size(last, extra, last_size, last_align);
        let is_less = self.space(1, 1);
        let end = self.new_label();
        self.emit(Op::Less, 8, 0, is_less, align, last_align);
        self.jump_if_zero(is_less, end);
        self.copy(align, last_align, 8);
        self.label(end);
        self.number(size, self.end_before_last(kind), 8);
        self.round_to(size, last_align);
        self.emit(Op::Add, 8, 0, size, size, last_size);
        self.round_to(size, align);
    }

    // First byte that is free for the last field of a struct
    unsafe fn end_before_last(&self, kind: u32) -> u64 {
        let count = shape_of(kind, 0).count;
        let mut end: u64 = 0;
        let mut i: u32 = 0;
        while i + 1 < count {
            let one = field_offset(kind, 0, i) + layout(field_kind(kind, 0, i)).size;
            if one > end {
                end = one;
            }
            i += 1;
        }
        return end;
    }

    // at = the next multiple of the number in align
    unsafe fn round_to(&mut self, at: u32, align: u32) {
        let mask = self.space(8, 8);
        self.with_number(Op::Sub, 0, mask, align, 1);
        self.emit(Op::Add, 8, 0, at, at, mask);
        self.emit(Op::Not, 8, 0, mask, mask, 0);
        self.emit(Op::And, 8, 0, at, at, mask);
    }

    // The largest number of a type, or the smallest one if the sign bit of from is set
    unsafe fn limit(&mut self, to: u32, from: u32, size: u64) {
        let count = self.space(16, 16);
        let largest = self.space(16, 16);
        self.number(count, size * 8 - 1, 16);
        self.emit(Op::ShiftRight, size, WITH_SIGN, to, from, count);
        self.number(largest, 0, 16);
        self.emit(Op::Not, size, 0, largest, largest, 0);
        let one = self.space(16, 16);
        self.number(one, 1, 16);
        self.emit(Op::ShiftRight, size, 0, largest, largest, one);
        self.emit(Op::Xor, size, 0, to, to, largest);
    }

    // catch_unwind(function, data, _): a panic stops the program, so there is nothing to catch
    unsafe fn call_without_catch(&mut self, start: usize, to: u32) {
        let callee = new_place(false, ARGUMENTS[start], ARGUMENTS[start + 1]);
        let data = ARGUMENTS[start + 2];
        let data_kind = ARGUMENTS[start + 3];
        ARGUMENTS_COUNT = start;
        push_argument(data, data_kind);
        let nothing = self.space(0, 1);
        self.call_place(&callee, start, nothing, UNIT);
        self.number(to, 0, 1);
    }

    unsafe fn integer_operation(
        &mut self,
        operation: Op,
        type_id: u32,
        first: u32,
        second: u32,
        to: u32,
    ) {
        let mut second_at = second;
        let is_shift = operation == Op::ShiftLeft || operation == Op::ShiftRight;
        if is_shift {
            // The count can have another type. Its first byte is enough
            second_at = self.space(16, 16);
            self.number(second_at, 0, 16);
            self.copy(second_at, second, 1);
        }
        self.emit(
            operation,
            layout(type_id).size,
            flag_of(type_id),
            to,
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
        to: u32,
        size: u64,
    ) {
        let all = self.space(size * 3, size);
        self.copy(all, first, size);
        self.copy(all + size as u32, second, size);
        self.copy(all + size as u32 * 2, third, size);
        self.emit(Op::MulAdd, size, WITH_FLOAT, to, all, 0);
    }

    // An intrinsic is a function of core without a body, that the compiler makes itself
    unsafe fn intrinsic(
        &mut self,
        function: u32,
        arguments: u32,
        start: usize,
        to: u32,
        result: u32,
    ) {
        let name = tree_name(function);
        let count = (ARGUMENTS_COUNT - start) / 2;
        let first = if count > 0 { ARGUMENTS[start] } else { 0 };
        let second = if count > 1 { ARGUMENTS[start + 2] } else { 0 };
        let third = if count > 2 { ARGUMENTS[start + 4] } else { 0 };
        let type_id = if type_(arguments).count > 0 {
            part(arguments, FIRST_ARGUMENT)
        } else {
            UNIT
        };
        if same_text(name, b"const_eval_select") {
            self.select_code(start, to, result);
            return;
        }
        if same_text(name, b"catch_unwind") {
            self.call_without_catch(start, to);
            return;
        }
        ARGUMENTS_COUNT = start;
        let operation = operation_of(name);
        if operation != NO_OPERATION {
            self.integer_operation(operation, type_id, first, second, to);
            return;
        }
        let unary = unary_of(name);
        if unary != NO_OPERATION {
            self.emit(unary, layout(type_id).size, 0, to, first, 0);
            return;
        }
        if starts_with(name, b"atomic_") {
            self.atomic(&name[7..], type_id, first, second, third, to, result);
            return;
        }
        if starts_with(name, b"fmaf") {
            self.multiply_then_add(first, second, third, to, layout(result).size);
            return;
        }
        let is_done = self.memory_intrinsic(name, type_id, first, second, third, to, result)
            || self.type_intrinsic(name, type_id, first, second, to, result)
            || self.number_intrinsic(name, type_id, first, second, to, result);
        if is_done {
            return;
        }
        let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
        if has_body {
            // The arguments are still there
            ARGUMENTS_COUNT = start + count * 2;
            self.call_instance(instance(PLAIN, function, arguments), start, to, result);
            return;
        }
        self.stop_here(name);
    }

    // const_eval_select((a, b), in_constant, in_program)
    unsafe fn select_code(&mut self, start: usize, to: u32, result: u32) {
        let tuple = ARGUMENTS[start];
        let tuple_kind = ARGUMENTS[start + 1];
        let constant = new_place(false, ARGUMENTS[start + 2], ARGUMENTS[start + 3]);
        let normal_one = new_place(false, ARGUMENTS[start + 4], ARGUMENTS[start + 5]);
        ARGUMENTS_COUNT = start;
        let is_constant = self.space(1, 1);
        let other = self.new_label();
        let end = self.new_label();
        self.emit(Op::IsConstant, 1, 0, is_constant, 0, 0);
        self.jump_if_zero(is_constant, other);
        self.push_tuple(tuple, tuple_kind);
        self.call_place(&constant, start, to, result);
        self.jump(end);
        self.label(other);
        self.push_tuple(tuple, tuple_kind);
        self.call_place(&normal_one, start, to, result);
        self.label(end);
    }

    unsafe fn atomic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        third: u32,
        to: u32,
        result: u32,
    ) {
        // The fences only have an order
        let is_fence = same_text(name, b"fence") || same_text(name, b"singlethreadfence");
        if is_fence {
            self.emit(Op::Fence, 0, 0, 0, 0, 0);
            return;
        }
        let size = layout(type_id).size;
        if same_text(name, b"load") {
            self.emit(Op::Fence, 0, 0, 0, 0, 0);
            self.emit(Op::Load, 0, 0, to, first, size as u32);
            self.emit(Op::Fence, 0, 0, 0, 0, 0);
        } else if same_text(name, b"store") {
            self.emit(Op::Fence, 0, 0, 0, 0, 0);
            self.emit(Op::Store, 0, 0, first, second, size as u32);
            self.emit(Op::Fence, 0, 0, 0, 0, 0);
        } else if starts_with(name, b"cxchg") {
            // The old value and the new one, side by side
            let both = self.space(size * 2, size);
            self.copy(both, second, size);
            self.copy(both + size as u32, third, size);
            let old = to + field_offset(result, 0, 0) as u32;
            self.emit(Op::CompareExchange, size, 0, old, first, both);
            self.emit(
                Op::Equal,
                size,
                0,
                to + field_offset(result, 0, 1) as u32,
                old,
                both,
            );
        } else if same_text(name, b"xsub") {
            let value = self.space(size, size);
            self.emit(Op::Negate, size, 0, value, second, 0);
            self.emit(Op::Atomic, size, FETCH_ADD, to, first, value);
        } else {
            self.emit(Op::Atomic, size, atomic_of(name), to, first, second);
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
        to: u32,
        result: u32,
    ) -> bool {
        return self.access_intrinsic(name, type_id, first, second, to, result)
            || self.bytes_intrinsic(name, type_id, first, second, third, to)
            || self.address_intrinsic(name, type_id, first, second, to, result)
            || self.value_intrinsic(name, type_id, first, to, result);
    }

    // Read or write one value
    unsafe fn access_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        to: u32,
        result: u32,
    ) -> bool {
        let is_load = same_text(name, b"read_via_copy")
            || same_text(name, b"volatile_load")
            || same_text(name, b"unaligned_volatile_load");
        if is_load {
            let slot = new_place(true, first, type_id);
            self.load(&slot, to);
            return true;
        }
        let is_store = same_text(name, b"write_via_move")
            || same_text(name, b"volatile_store")
            || same_text(name, b"unaligned_volatile_store")
            || same_text(name, b"nontemporal_store");
        if is_store {
            let slot = new_place(true, first, type_id);
            self.store(&slot, second);
            return true;
        }
        if same_text(name, b"write_box_via_move") {
            // The first word of a Box is the address
            let slot = new_place(true, first, type_id);
            self.store(&slot, second);
            self.copy(to, first, layout(result).size);
            return true;
        }
        return false;
    }

    // Size of count values, in a new place
    unsafe fn bytes_of(&mut self, count: u32, value_size: u64) -> u32 {
        let bytes = self.space(8, 8);
        self.with_number(Op::Mul, 0, bytes, count, value_size);
        return bytes;
    }

    // CompareMemory reads its two addresses side by side
    unsafe fn two_addresses(&mut self, first: u32, second: u32) -> u32 {
        let both = self.space(16, 8);
        self.copy(both, first, 8);
        self.copy(both + 8, second, 8);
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
        to: u32,
    ) -> bool {
        let is_copy_call = same_text(name, b"copy") || same_text(name, b"copy_nonoverlapping");
        if is_copy_call {
            let bytes = self.bytes_of(third, layout(type_id).size);
            self.emit(Op::CopyMemory, 0, 0, second, first, bytes);
            return true;
        }
        let is_volatile_copy = same_text(name, b"volatile_copy_memory")
            || same_text(name, b"volatile_copy_nonoverlapping_memory");
        if is_volatile_copy {
            let bytes = self.bytes_of(third, layout(type_id).size);
            self.emit(Op::CopyMemory, 0, 0, first, second, bytes);
            return true;
        }
        let is_fill = same_text(name, b"write_bytes") || same_text(name, b"volatile_set_memory");
        if is_fill {
            let bytes = self.bytes_of(third, layout(type_id).size);
            self.emit(Op::SetMemory, 0, 0, first, second, bytes);
            return true;
        }
        if same_text(name, b"compare_bytes") {
            let both = self.two_addresses(first, second);
            self.emit(Op::CompareMemory, 0, 0, to, both, third);
            return true;
        }
        if same_text(name, b"raw_eq") {
            let both = self.two_addresses(first, second);
            let size = self.new_number(layout(type_id).size);
            let answer = self.space(4, 4);
            let zero = self.space(4, 4);
            self.emit(Op::CompareMemory, 0, 0, answer, both, size);
            self.number(zero, 0, 4);
            self.emit(Op::Equal, 4, 0, to, answer, zero);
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
        to: u32,
        result: u32,
    ) -> bool {
        let is_offset = same_text(name, b"offset") || same_text(name, b"arith_offset");
        if is_offset {
            let one = if same_text(name, b"offset") {
                part(type_id, INSIDE_TYPE)
            } else {
                type_id
            };
            let bytes = self.bytes_of(second, layout(one).size);
            self.emit(Op::Add, 8, 0, to, first, bytes);
            return true;
        }
        if same_text(name, b"slice_get_unchecked") {
            let item_size = layout(part(result, INSIDE_TYPE)).size;
            let bytes = self.bytes_of(second, item_size);
            self.emit(Op::Add, 8, 0, to, first, bytes);
            return true;
        }
        let is_distance =
            same_text(name, b"ptr_offset_from") || same_text(name, b"ptr_offset_from_unsigned");
        if is_distance {
            self.emit(Op::Sub, 8, 0, to, first, second);
            self.with_number(Op::Div, WITH_SIGN, to, to, layout(type_id).size);
            return true;
        }
        if same_text(name, b"ptr_mask") {
            self.emit(Op::And, 8, 0, to, first, second);
            return true;
        }
        if same_text(name, b"aggregate_raw_ptr") {
            self.copy(to, first, 8);
            let has_extra = extra_of(part(result, INSIDE_TYPE)) != THIN;
            if has_extra {
                self.copy(to + 8, second, 8);
            }
            return true;
        }
        if same_text(name, b"ptr_metadata") {
            if extra_of(type_id) != THIN {
                self.copy(to, first + 8, 8);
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
        to: u32,
        result: u32,
    ) -> bool {
        let is_same_bytes = same_text(name, b"transmute")
            || same_text(name, b"transmute_unchecked")
            || same_text(name, b"black_box");
        if is_same_bytes {
            let size = layout(result).size;
            if layout(type_id).size != size {
                self.stop_here(b"transmute with two sizes");
            } else {
                self.copy(to, first, size);
            }
            return true;
        }
        if same_text(name, b"drop_glue") {
            let slot = Slot {
                is_address: true,
                at: first,
                offset: 0,
                extra: first + 8,
                kind: type_id,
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
        to: u32,
    ) -> bool {
        let is_size_or_align = same_text(name, b"size_of") || same_text(name, b"align_of");
        if is_size_or_align {
            let own_layout = layout(type_id);
            let number = if same_text(name, b"size_of") {
                own_layout.size
            } else {
                own_layout.align
            };
            self.number(to, number, 8);
            return true;
        }
        if same_text(name, b"size_of_val") {
            let other = self.space(8, 8);
            self.value_size(type_id, value_place + 8, to, other);
            return true;
        }
        if same_text(name, b"align_of_val") {
            let other = self.space(8, 8);
            self.value_size(type_id, value_place + 8, other, to);
            return true;
        }
        let is_from_table = same_text(name, b"vtable_size") || same_text(name, b"vtable_align");
        if is_from_table {
            let word = if same_text(name, b"vtable_size") {
                TABLE_SIZE_WORD
            } else {
                TABLE_ALIGN_WORD
            };
            self.table_word(value_place, word, to);
            return true;
        }
        return false;
    }

    unsafe fn type_name(&mut self, type_id: u32, to: u32) {
        // put_type writes at the end of the output. The name is copied, then removed from there
        if OUTPUT_SIZE + LONGEST_NAME > OUTPUT.len() {
            flush();
        }
        let start = OUTPUT_SIZE;
        put_type(type_id);
        let text = &OUTPUT[start..OUTPUT_SIZE];
        self.memory_address(to, new_text(text));
        self.number(to + 8, text.len() as u64, 8);
        OUTPUT_SIZE = start;
    }

    unsafe fn caller_location(&mut self, to: u32) {
        if self.own_site != NO_PLACE {
            self.copy(to, self.own_site, 8);
            return;
        }
        let site = if self.site == 0 { self.item } else { self.site };
        self.memory_address(to, call_location(site));
    }

    // Intrinsics about a type. Most of them are numbers that are known here
    unsafe fn type_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        value_place: u32,
        second: u32,
        to: u32,
        result: u32,
    ) -> bool {
        if self.size_intrinsic(name, type_id, value_place, to) {
            return true;
        }
        if same_text(name, b"needs_drop") {
            self.number(to, needs_drop(type_id) as u64, 1);
            return true;
        }
        if same_text(name, b"variant_count") {
            self.number(to, layout(type_id).count as u64, 8);
            return true;
        }
        if same_text(name, b"discriminant_value") {
            let slot = new_place(true, value_place, type_id);
            let at = self.space(8, 8);
            self.read_discriminant(&slot, at);
            self.copy(to, at, layout(result).size);
            return true;
        }
        if same_text(name, b"offset_of") {
            // The numbers are values, but the types are known
            self.stop_here(name);
            return true;
        }
        if same_text(name, b"type_id") {
            self.number(to, type_id as u64 * 0x9E3779B97F4A7C15, 8);
            self.number(to + 8, type_id as u64, 8);
            return true;
        }
        if same_text(name, b"type_name") {
            self.type_name(type_id, to);
            return true;
        }
        if same_text(name, b"caller_location") {
            self.caller_location(to);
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
        to: u32,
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
        let size = layout(type_id).size;
        let flag = flag_of(type_id);
        let number = to + field_offset(result, 0, 0) as u32;
        let is_over = to + field_offset(result, 0, 1) as u32;
        self.emit(operation, size, flag, number, first, second);
        self.emit(overflow, size, flag, is_over, first, second);
    }

    // saturating_add and saturating_sub: the limit of the type if the result is too large
    unsafe fn saturating(&mut self, is_add: bool, type_id: u32, first: u32, second: u32, to: u32) {
        let size = layout(type_id).size;
        let flag = flag_of(type_id);
        let is_over = self.space(1, 1);
        let end = self.new_label();
        let operation = if is_add { Op::Add } else { Op::Sub };
        let overflow = if is_add {
            Op::AddOverflow
        } else {
            Op::SubOverflow
        };
        self.emit(operation, size, flag, to, first, second);
        self.emit(overflow, size, flag, is_over, first, second);
        self.jump_if_zero(is_over, end);
        if flag == WITH_SIGN {
            self.limit(to, first, size);
        } else {
            self.number(to, 0, size);
            if is_add {
                self.emit(Op::Not, size, 0, to, to, 0);
            }
        }
        self.label(end);
    }

    unsafe fn float_intrinsic(
        &mut self,
        name: &[u8],
        type_id: u32,
        first: u32,
        second: u32,
        to: u32,
        result: u32,
    ) -> bool {
        if starts_with(name, b"sqrtf") {
            self.emit(Op::Root, layout(result).size, WITH_FLOAT, to, first, 0);
            return true;
        }
        let how = rounding_of(name);
        if how != NO_ROUNDING {
            self.emit(Op::Round, layout(result).size, WITH_FLOAT, to, first, how);
            return true;
        }
        let code = float_operation_of(name);
        if code != NO_OPERATION {
            self.emit(code, layout(type_id).size, WITH_FLOAT, to, first, second);
            return true;
        }
        if same_text(name, b"float_to_int_unchecked") {
            let sign = if flag_of(result) == WITH_SIGN {
                TO_SIGNED
            } else {
                0
            };
            let how = layout(result).size as u32 | sign;
            self.emit(
                Op::Convert,
                layout(type_id).size,
                WITH_FLOAT,
                to,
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
        to: u32,
        result: u32,
    ) -> bool {
        let can_overflow = same_text(name, b"add_with_overflow")
            || same_text(name, b"sub_with_overflow")
            || same_text(name, b"mul_with_overflow");
        if can_overflow {
            self.with_overflow(name, type_id, first, second, to, result);
            return true;
        }
        if starts_with(name, b"saturating_") {
            let is_add = same_text(name, b"saturating_add");
            self.saturating(is_add, type_id, first, second, to);
            return true;
        }
        if same_text(name, b"three_way_compare") {
            let is_less = self.space(1, 1);
            let is_more = self.space(1, 1);
            self.emit(
                Op::Less,
                layout(type_id).size,
                flag_of(type_id),
                is_less,
                first,
                second,
            );
            self.emit(
                Op::Less,
                layout(type_id).size,
                flag_of(type_id),
                is_more,
                second,
                first,
            );
            self.emit(Op::Sub, 1, 0, to, is_more, is_less);
            return true;
        }
        return self.float_intrinsic(name, type_id, first, second, to, result);
    }
}
