// Copyright (C) 2026 Eugenio BAYE

// Intrinsics of core that read, write or compare memory, and the atomic ones

impl Builder {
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
            let old = place_of_field(target_place, result, 0, 0);
            self.emit_instruction(Op::CompareExchange, size, 0, old, first, both);
            self.emit_instruction(
                Op::Equal,
                size,
                0,
                place_of_field(target_place, result, 0, 1),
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
}
