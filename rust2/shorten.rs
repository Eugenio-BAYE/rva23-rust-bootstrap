// Copyright (C) 2026 Eugenio BAYE

// Remove the copies that are not useful from the code of inline.rs.
//
// lower.rs gives a new place to each value, so there are many instructions like
// "b = a, c = b". Three steps, on the instructions of INLINED:
// 1. an instruction that reads a copy reads the first value (read_first_values)
// 2. a value that is only made to be copied is made at its last place (move_results)
// 3. a value that nobody reads is not made (remove_unread)
//
// A place is private if no Address gives a pointer to it. Only private places change, because
// the other ones can be read or written by any pointer.
//
// A block is a list of instructions without a jump inside: it starts at the target of a jump
// or after a jump. Steps 1 and 2 look at one block at a time. Step 3 needs to know what the
// blocks after can read

const FRAME_MAX: u32 = 16384;
const BLOCKS_MAX: usize = 4096;
const FRAME_WORDS: usize = 256;
const COPIES_MAX: usize = 32;
// A value further than this from its copy is not looked for
const RESULT_DISTANCE: usize = 64;

#[derive(Clone, Copy)]
struct Bytes {
    start: u32,
    size: u32,
}

// First instruction of each block, then the end of the last one
static mut BLOCKS: *mut u32 = 0 as *mut u32;
static mut BLOCKS_COUNT: usize = 0;
// By instruction: number of the block that starts there + 1, or 0
static mut BLOCK_AT: *mut u32 = 0 as *mut u32;
// A set of bytes of the frame has one bit for each byte.
// By block, FRAME_WORDS numbers: bytes that this block or one after it can read
static mut READ_LATER: *mut u64 = 0 as *mut u64;
// Bytes that have an address
static mut SHARED: *mut u64 = 0 as *mut u64;
// Bytes that can still be read, at one instruction
static mut WANTED: *mut u64 = 0 as *mut u64;
static mut USED_WORDS: usize = 0;
// Bytes of the result and of the arguments
static mut RESULT_END: u32 = 0;
static mut IS_REMOVED: *mut u8 = 0 as *mut u8;

unsafe fn first_instruction_of_block(block: usize) -> u32 {
    return *BLOCKS.add(block);
}

unsafe fn set_first_instruction_of_block(block: usize, value: u32) {
    *BLOCKS.add(block) = value;
}

unsafe fn is_instruction_removed(place: usize) -> bool {
    return *IS_REMOVED.add(place) != 0;
}

unsafe fn set_is_instruction_removed(place: usize, is_true: bool) {
    *IS_REMOVED.add(place) = is_true as u8;
}

unsafe fn block_at_instruction(place: usize) -> u32 {
    return *BLOCK_AT.add(place);
}

unsafe fn set_block_at_instruction(place: usize, value: u32) {
    *BLOCK_AT.add(place) = value;
}

// Copies of the block that are still true
static mut COPY_TARGETS: [u32; 32] = [0; 32];
static mut COPY_SOURCES: [u32; 32] = [0; 32];
static mut COPY_SIZES: [u32; 32] = [0; 32];
static mut COPIES_COUNT: usize = 0;

unsafe fn init_shorten() {
    BLOCKS = reserve_memory() as *mut u32;
    BLOCK_AT = reserve_memory() as *mut u32;
    READ_LATER = reserve_memory() as *mut u64;
    SHARED = reserve_memory() as *mut u64;
    WANTED = reserve_memory() as *mut u64;
    IS_REMOVED = reserve_memory();
    NEW_UNITS = reserve_memory() as *mut u32;
}

fn bytes_at(start: u32, size: u32) -> Bytes {
    return Bytes { start, size };
}

fn do_touch(left: Bytes, right: Bytes) -> bool {
    return left.start < right.start + right.size
        && right.start < left.start + left.size
        && left.size != 0
        && right.size != 0;
}

fn is_in_bytes(part: Bytes, whole: Bytes) -> bool {
    return part.start >= whole.start && part.start + part.size <= whole.start + whole.size;
}

// Sets of bytes

// Bits of the word number index that are in bytes
fn word_mask(bytes: Bytes, index: u32) -> u64 {
    let word_start = index * 64;
    let first = if bytes.start > word_start {
        bytes.start - word_start
    } else {
        0
    };
    let end = bytes.start + bytes.size - word_start;
    let up_to_end = if end >= 64 { !0 } else { (1 << end) - 1 };
    return up_to_end & !0 << first;
}

unsafe fn add_bytes(set: *mut u64, bytes: Bytes) {
    if is_register_place(bytes.start) {
        return;
    }
    let mut i = bytes.start / 64;
    while i * 64 < bytes.start + bytes.size {
        *set.add(i as usize) |= word_mask(bytes, i);
        i += 1;
    }
}

unsafe fn remove_bytes(set: *mut u64, bytes: Bytes) {
    let mut i = bytes.start / 64;
    while i * 64 < bytes.start + bytes.size {
        *set.add(i as usize) &= !word_mask(bytes, i);
        i += 1;
    }
}

unsafe fn has_one_of(set: *mut u64, bytes: Bytes) -> bool {
    let mut i = bytes.start / 64;
    while i * 64 < bytes.start + bytes.size {
        if *set.add(i as usize) & word_mask(bytes, i) != 0 {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_private(bytes: Bytes) -> bool {
    return !has_one_of(SHARED, bytes);
}

// The instructions where a jump arrives, in the last code. It uses the table of the blocks,
// that are not necessary any more
unsafe fn mark_jump_targets() {
    let mut i: usize = 0;
    while i <= INLINED_COUNT {
        set_block_at_instruction(i, 0);
        i += 1;
    }
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        let is_jump = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
        if is_jump {
            set_block_at_instruction(instruction.target as usize, 1);
        }
        i += 1;
    }
}

unsafe fn is_jump_target(place: usize) -> bool {
    return block_at_instruction(place) != 0;
}

// What an instruction reads and writes in the frame. A call also reads its arguments

fn is_wide(instruction: &Code) -> bool {
    return instruction.size == 16
        || instruction.op == Op::Convert && instruction.other & RESULT_SIZE == 16;
}

fn target_read(instruction: &Code) -> Bytes {
    let is_address = instruction.op == Op::Store
        || instruction.op == Op::CopyMemory
        || instruction.op == Op::SetMemory
        || instruction.op == Op::CallPointer;
    return bytes_at(instruction.target, if is_address { 8 } else { 0 });
}

fn source_read(instruction: &Code) -> Bytes {
    if !has_source_place(instruction.op) {
        return bytes_at(0, 0);
    }
    let size = instruction.size as u32;
    let count = match instruction.op {
        Op::Address => 0,
        Op::Copy | Op::Store => instruction.other,
        Op::Load | Op::Move | Op::CopyMemory | Op::Atomic | Op::CompareExchange => 8,
        Op::JumpIfZero | Op::SetMemory => 1,
        Op::CompareMemory => 16,
        Op::MulAdd => size * 3,
        Op::LinuxCall => 7 * 8,
        Op::NewThread => 6 * 8,
        _ => size,
    };
    return bytes_at(instruction.source, count);
}

fn other_read(instruction: &Code) -> Bytes {
    if !has_other_place(instruction.op) {
        return bytes_at(0, 0);
    }
    let size = instruction.size as u32;
    let count = match instruction.op {
        Op::CopyMemory | Op::SetMemory | Op::CompareMemory => 8,
        Op::CompareExchange => size * 2,
        _ => size,
    };
    return bytes_at(instruction.other, count);
}

unsafe fn written(instruction: &Code) -> Bytes {
    let size = instruction.size as u32;
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    if is_call {
        let result = passed_with_number(instruction.source as usize);
        return bytes_at(result.place, result.size);
    }
    let count = match instruction.op {
        Op::Copy | Op::Load => instruction.other,
        Op::Address | Op::Move | Op::Function | Op::Memory => 8,
        Op::LinuxCall | Op::NewThread | Op::ThreadPointer => 8,
        Op::CountOnes | Op::LeadingZeros | Op::TrailingZeros | Op::CompareMemory => 4,
        Op::IsConstant => 1,
        Op::Convert => instruction.other & RESULT_SIZE,
        Op::Jump | Op::JumpIfZero | Op::Fence | Op::Return | Op::Stop => 0,
        Op::Store | Op::CopyMemory | Op::SetMemory => 0,
        _ => {
            if is_test(instruction.op) {
                1
            } else {
                size
            }
        }
    };
    return bytes_at(instruction.target, count);
}

// If the only effect of the instruction is what it writes in the frame
fn is_only_a_value(op: Op) -> bool {
    let has_effect = op == Op::Store
        || op == Op::Jump
        || op == Op::JumpIfZero
        || op == Op::Call
        || op == Op::CallPointer
        || op == Op::CopyMemory
        || op == Op::SetMemory
        || op == Op::LinuxCall
        || op == Op::NewThread
        || op == Op::Atomic
        || op == Op::CompareExchange
        || op == Op::Fence
        || op == Op::Return
        || op == Op::Stop;
    return !has_effect;
}

fn ends_block(op: Op) -> bool {
    return op == Op::Jump || op == Op::JumpIfZero || op == Op::Return || op == Op::Stop;
}

// Blocks

unsafe fn find_blocks() {
    let mut i: usize = 0;
    while i <= INLINED_COUNT {
        set_block_at_instruction(i, 0);
        set_is_instruction_removed(i, false);
        i += 1;
    }
    *BLOCK_AT = 1;
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        let is_jump = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
        if is_jump {
            set_block_at_instruction(instruction.target as usize, 1);
        }
        if ends_block(instruction.op) {
            set_block_at_instruction(i + 1, 1);
        }
        i += 1;
    }
    BLOCKS_COUNT = 0;
    i = 0;
    while i < INLINED_COUNT {
        if block_at_instruction(i) != 0 {
            set_first_instruction_of_block(BLOCKS_COUNT, i as u32);
            BLOCKS_COUNT += 1;
            set_block_at_instruction(i, BLOCKS_COUNT as u32);
        }
        i += 1;
    }
    set_first_instruction_of_block(BLOCKS_COUNT, INLINED_COUNT as u32);
}

unsafe fn find_shared() {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *SHARED.add(i) = 0;
        i += 1;
    }
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        if instruction.op == Op::Address {
            add_bytes(SHARED, bytes_at(instruction.source, instruction.other));
        }
        i += 1;
    }
}

// Step 1

// The place of the first value for these bytes, or their own place
unsafe fn first_value(bytes: Bytes) -> u32 {
    let mut i: usize = 0;
    while i < COPIES_COUNT {
        let target = bytes_at(COPY_TARGETS[i], COPY_SIZES[i]);
        let is_copied = bytes.size != 0 && is_in_bytes(bytes, target);
        if is_copied {
            return COPY_SOURCES[i] + (bytes.start - target.start);
        }
        i += 1;
    }
    return bytes.start;
}

// The copies from or to these bytes are not true any more
unsafe fn forget_copies(bytes: Bytes) {
    let mut kept: usize = 0;
    let mut i: usize = 0;
    while i < COPIES_COUNT {
        let target = bytes_at(COPY_TARGETS[i], COPY_SIZES[i]);
        let source = COPY_SOURCES[i];
        let is_true = !do_touch(target, bytes) && !do_touch(bytes_at(source, target.size), bytes);
        if is_true {
            COPY_TARGETS[kept] = target.start;
            COPY_SIZES[kept] = target.size;
            COPY_SOURCES[kept] = source;
            kept += 1;
        }
        i += 1;
    }
    COPIES_COUNT = kept;
}

unsafe fn remember_copy(instruction: &Code) {
    let target = bytes_at(instruction.target, instruction.other);
    let source = bytes_at(instruction.source, instruction.other);
    let is_useful = COPIES_COUNT < COPIES_MAX
        && !do_touch(target, source)
        && is_private(target)
        && is_private(source);
    if is_useful {
        COPY_TARGETS[COPIES_COUNT] = target.start;
        COPY_SIZES[COPIES_COUNT] = target.size;
        COPY_SOURCES[COPIES_COUNT] = source.start;
        COPIES_COUNT += 1;
    }
}

// An instruction can write a part of its result before it reads the end of its source, so
// they must not touch
unsafe fn can_read_at(instruction: &Code, bytes: Bytes) -> bool {
    let is_done_in_parts = is_wide(instruction) || instruction.op == Op::Copy;
    return !is_done_in_parts || !do_touch(bytes, written(instruction));
}

unsafe fn read_first_value(place: *mut u32, bytes: Bytes, instruction: &Code) {
    let first = first_value(bytes);
    if can_read_at(instruction, bytes_at(first, bytes.size)) {
        *place = first;
    }
}

unsafe fn read_first_arguments(list: u32) {
    let mut place = list as usize + 1;
    while passed_with_number(place).align != 0 {
        let one = passed_with_number(place);
        one.place = first_value(bytes_at(one.place, one.size));
        place += 1;
    }
}

unsafe fn read_first_values() {
    COPIES_COUNT = 0;
    let mut i: usize = 0;
    while i < INLINED_COUNT {
        if block_at_instruction(i) != 0 {
            COPIES_COUNT = 0;
        }
        let instruction = instruction_with_number(i);
        let from_target = target_read(instruction);
        let from_source = source_read(instruction);
        let from_other = other_read(instruction);
        if from_target.size != 0 {
            instruction.target = first_value(from_target);
        }
        if from_source.size != 0 {
            read_first_value(&raw mut instruction.source, from_source, instruction);
        }
        if from_other.size != 0 {
            read_first_value(&raw mut instruction.other, from_other, instruction);
        }
        let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
        if is_call {
            read_first_arguments(instruction.source);
        }
        forget_copies(written(instruction));
        if instruction.op == Op::Copy {
            remember_copy(instruction);
        }
        i += 1;
    }
}

// Step 3. It goes from the last instruction to the first one

unsafe fn want_what_it_reads(instruction: &Code) {
    add_bytes(WANTED, target_read(instruction));
    add_bytes(WANTED, source_read(instruction));
    add_bytes(WANTED, other_read(instruction));
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    if is_call {
        let mut place = instruction.source as usize + 1;
        while passed_with_number(place).align != 0 {
            let one = passed_with_number(place);
            add_bytes(WANTED, bytes_at(one.place, one.size));
            place += 1;
        }
    }
    if instruction.op == Op::Return {
        add_bytes(WANTED, bytes_at(0, RESULT_END));
    }
}

unsafe fn add_set(to: *mut u64, from: *mut u64) {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *to.add(i) |= *from.add(i);
        i += 1;
    }
}

// WANTED at the end of a block: what the blocks after it can read
unsafe fn want_after_block(block: usize) {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *WANTED.add(i) = 0;
        i += 1;
    }
    let end = first_instruction_of_block(block + 1) as usize;
    let last = instruction_with_number(end - 1);
    let has_jump = last.op == Op::Jump || last.op == Op::JumpIfZero;
    if has_jump {
        let target = block_at_instruction(last.target as usize) as usize - 1;
        add_set(WANTED, READ_LATER.add(target * FRAME_WORDS));
    }
    let continues = last.op == Op::JumpIfZero || !ends_block(last.op);
    let has_next_block = continues && block + 1 < BLOCKS_COUNT;
    if has_next_block {
        add_set(WANTED, READ_LATER.add((block + 1) * FRAME_WORDS));
    }
}

unsafe fn want_before(instruction: &Code) {
    remove_bytes(WANTED, written(instruction));
    want_what_it_reads(instruction);
}

// If nothing reads what the instruction makes
unsafe fn is_unread(instruction: &Code) -> bool {
    if !is_only_a_value(instruction.op) {
        return false;
    }
    let bytes = written(instruction);
    let is_same_place = instruction.op == Op::Copy && instruction.source == instruction.target;
    return is_same_place || is_private(bytes) && !has_one_of(WANTED, bytes);
}

// WANTED at the start of a block. The values that are not read do not count
unsafe fn want_before_block(block: usize) {
    want_after_block(block);
    let first = first_instruction_of_block(block) as usize;
    let mut i = first_instruction_of_block(block + 1) as usize;
    while i > first {
        i -= 1;
        let instruction = instruction_with_number(i);
        let counts = !is_instruction_removed(i) && !is_unread(instruction);
        if counts {
            want_before(instruction);
        }
    }
}

// A loop goes back to a block that was already seen, so do it again until nothing changes
unsafe fn find_read_later() {
    let mut i: usize = 0;
    while i < BLOCKS_COUNT * FRAME_WORDS {
        *READ_LATER.add(i) = 0;
        i += 1;
    }
    let mut has_changed = true;
    while has_changed {
        has_changed = false;
        let mut block = BLOCKS_COUNT;
        while block > 0 {
            block -= 1;
            want_before_block(block);
            let known = READ_LATER.add(block * FRAME_WORDS);
            i = 0;
            while i < USED_WORDS {
                if *known.add(i) != *WANTED.add(i) {
                    *known.add(i) = *WANTED.add(i);
                    has_changed = true;
                }
                i += 1;
            }
        }
    }
}

unsafe fn remove_unread() {
    let mut block: usize = 0;
    while block < BLOCKS_COUNT {
        want_after_block(block);
        let first = first_instruction_of_block(block) as usize;
        let mut i = first_instruction_of_block(block + 1) as usize;
        while i > first {
            i -= 1;
            let instruction = instruction_with_number(i);
            if is_instruction_removed(i) {
                continue;
            }
            if is_unread(instruction) {
                set_is_instruction_removed(i, true);
            } else {
                want_before(instruction);
            }
        }
        block += 1;
    }
}

// Step 2

unsafe fn has_argument_in(call: &Code, bytes: Bytes) -> bool {
    let mut place = call.source as usize + 1;
    while passed_with_number(place).align != 0 {
        let one = passed_with_number(place);
        if do_touch(bytes_at(one.place, one.size), bytes) {
            return true;
        }
        place += 1;
    }
    return false;
}

unsafe fn touches(instruction: &Code, bytes: Bytes) -> bool {
    let is_in_numbers = do_touch(target_read(instruction), bytes)
        || do_touch(source_read(instruction), bytes)
        || do_touch(other_read(instruction), bytes)
        || do_touch(written(instruction), bytes);
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    return is_in_numbers || is_call && has_argument_in(instruction, bytes);
}

fn stays_inside(part: Bytes, whole: Bytes) -> bool {
    return !do_touch(part, whole) || is_in_bytes(part, whole);
}

// If each place of the instruction is all in these bytes, or all out of them
unsafe fn has_whole_places(instruction: &Code, bytes: Bytes) -> bool {
    let has_whole_numbers = stays_inside(target_read(instruction), bytes)
        && stays_inside(source_read(instruction), bytes)
        && stays_inside(other_read(instruction), bytes)
        && stays_inside(written(instruction), bytes);
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    if !has_whole_numbers {
        return false;
    }
    if !is_call {
        return true;
    }
    let mut place = instruction.source as usize + 1;
    while passed_with_number(place).align != 0 {
        let one = passed_with_number(place);
        if !stays_inside(bytes_at(one.place, one.size), bytes) {
            return false;
        }
        place += 1;
    }
    return true;
}

// The first instruction that makes a part of the value of a copy, if the value can be made at
// its last place, or NOT_FOUND
const NOT_FOUND: usize = 0xffffffff;

unsafe fn first_maker_of(copy: usize, block: usize) -> usize {
    let instruction = instruction_with_number(copy);
    let from = bytes_at(instruction.source, instruction.other);
    let to = bytes_at(instruction.target, instruction.other);
    let first = first_instruction_of_block(block) as usize;
    let mut i = copy;
    while i > first && copy - i < RESULT_DISTANCE {
        i -= 1;
        if is_instruction_removed(i) {
            continue;
        }
        let maker = instruction_with_number(i);
        let made = written(maker);
        let makes_all = made.start == from.start && made.size == from.size;
        let can_replace = makes_all && can_make_at(maker, from, to);
        if can_replace {
            return i;
        }
        let is_in_the_way = touches(maker, to) || !has_whole_places(maker, from);
        if is_in_the_way {
            return NOT_FOUND;
        }
    }
    // Made in parts. A part that comes from another block must stay at its place
    let is_all_made = i == first && !has_one_of(READ_LATER.add(block * FRAME_WORDS), from);
    return if is_all_made { first } else { NOT_FOUND };
}

// The result of a call is copied at the end. The other instructions could write a part of the
// new place before they read it
unsafe fn can_make_at(maker: &Code, from: Bytes, to: Bytes) -> bool {
    let reads_old_value = do_touch(source_read(maker), from) || do_touch(other_read(maker), from);
    if reads_old_value {
        return false;
    }
    let is_call = maker.op == Op::Call || maker.op == Op::CallPointer;
    if is_call {
        return !has_argument_in(maker, from);
    }
    let is_done_in_parts = is_wide(maker)
        || maker.op == Op::Copy
        || maker.op == Op::Atomic
        || maker.op == Op::CompareExchange;
    return !is_done_in_parts || !touches(maker, to);
}

fn moved_place(place: u32, size: u32, from: Bytes, to: Bytes) -> u32 {
    if do_touch(bytes_at(place, size), from) {
        return place - from.start + to.start;
    }
    return place;
}

// Use the bytes `to` in place of `from`
unsafe fn change_places(instruction: &mut Code, from: Bytes, to: Bytes) {
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    let target_size = if is_call || target_read(instruction).size != 0 {
        target_read(instruction).size
    } else {
        written(instruction).size
    };
    let source_size = source_read(instruction).size;
    let other_size = other_read(instruction).size;
    instruction.target = moved_place(instruction.target, target_size, from, to);
    instruction.source = moved_place(instruction.source, source_size, from, to);
    instruction.other = moved_place(instruction.other, other_size, from, to);
    if !is_call {
        return;
    }
    let mut place = instruction.source as usize;
    loop {
        let one = passed_with_number(place);
        one.place = moved_place(one.place, one.size, from, to);
        place += 1;
        if passed_with_number(place).align == 0 {
            return;
        }
    }
}

// Remove a copy when nobody else reads the first value: make this value at its last place
unsafe fn move_result(copy: usize, block: usize) {
    let instruction = instruction_with_number(copy);
    let from = bytes_at(instruction.source, instruction.other);
    let to = bytes_at(instruction.target, instruction.other);
    let can_move = instruction.op == Op::Copy
        && from.size != 0
        && !do_touch(from, to)
        && is_private(from)
        && is_private(to)
        && !has_one_of(WANTED, from);
    if !can_move {
        return;
    }
    let first_maker = first_maker_of(copy, block);
    if first_maker == NOT_FOUND {
        return;
    }
    let mut i = first_maker;
    while i < copy {
        change_places(instruction_with_number(i), from, to);
        i += 1;
    }
    set_is_instruction_removed(copy, true);
}

unsafe fn move_results() {
    let mut block: usize = 0;
    while block < BLOCKS_COUNT {
        want_after_block(block);
        let first = first_instruction_of_block(block) as usize;
        let mut i = first_instruction_of_block(block + 1) as usize;
        while i > first {
            i -= 1;
            move_result(i, block);
            if !is_instruction_removed(i) {
                want_before(instruction_with_number(i));
            }
        }
        block += 1;
    }
}

// Close the holes, and change the targets of the jumps
unsafe fn close_holes() {
    let mut kept: usize = 0;
    let mut i: usize = 0;
    // BLOCK_AT becomes the new place of each instruction
    while i < INLINED_COUNT {
        set_block_at_instruction(i, kept as u32);
        if !is_instruction_removed(i) {
            *instruction_with_number(kept) = *instruction_with_number(i);
            kept += 1;
        }
        i += 1;
    }
    set_block_at_instruction(INLINED_COUNT, kept as u32);
    INLINED_COUNT = kept;
    i = 0;
    while i < kept {
        let instruction = instruction_with_number(i);
        let is_jump = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
        if is_jump {
            instruction.target = block_at_instruction(instruction.target as usize);
        }
        i += 1;
    }
}

// Frame without the bytes that nothing uses

// By FRAME_UNIT bytes of the frame: their new place
static mut NEW_UNITS: *mut u32 = 0 as *mut u32;
const FRAME_UNIT: u32 = 16;

unsafe fn find_used() {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *WANTED.add(i) = *SHARED.add(i);
        i += 1;
    }
    add_bytes(WANTED, bytes_at(0, RESULT_END));
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        add_bytes(WANTED, written(instruction));
        want_what_it_reads(instruction);
        i += 1;
    }
}

// The place of a value without bytes can be after the end of the frame
unsafe fn new_place_of(place: u32) -> u32 {
    if is_register_place(place) {
        return place;
    }
    if place >= INLINED_FRAME {
        return 0;
    }
    return *NEW_UNITS.add((place / FRAME_UNIT) as usize) + place % FRAME_UNIT;
}

unsafe fn move_places(instruction: &mut Code) {
    if has_target_place(instruction.op) {
        instruction.target = new_place_of(instruction.target);
    }
    if has_other_place(instruction.op) {
        instruction.other = new_place_of(instruction.other);
    }
    let is_call = instruction.op == Op::Call || instruction.op == Op::CallPointer;
    if !is_call {
        if has_source_place(instruction.op) {
            instruction.source = new_place_of(instruction.source);
        }
        return;
    }
    let mut place = instruction.source as usize;
    loop {
        let one = passed_with_number(place);
        one.place = new_place_of(one.place);
        place += 1;
        if passed_with_number(place).align == 0 {
            return;
        }
    }
}

unsafe fn remove_free_bytes() {
    find_used();
    let mut unit: u32 = 0;
    let mut next: u32 = 0;
    while unit * FRAME_UNIT < INLINED_FRAME {
        *NEW_UNITS.add(unit as usize) = next;
        // The arguments do not move
        let is_used = unit * FRAME_UNIT < RESULT_END
            || has_one_of(WANTED, bytes_at(unit * FRAME_UNIT, FRAME_UNIT));
        if is_used {
            next += FRAME_UNIT;
        }
        unit += 1;
    }
    let mut i: usize = 0;
    while i < INLINED_COUNT {
        move_places(instruction_with_number(i));
        i += 1;
    }
    INLINED_FRAME = next;
}

// result_end: end of the result and of the arguments of the function
unsafe fn shorten(result_end: u32) {
    if INLINED_FRAME > FRAME_MAX {
        return;
    }
    USED_WORDS = (INLINED_FRAME as usize + 63) / 64;
    RESULT_END = result_end;
    find_blocks();
    if BLOCKS_COUNT > BLOCKS_MAX {
        return;
    }
    find_shared();
    read_first_values();
    find_read_later();
    move_results();
    find_read_later();
    remove_unread();
    keep_temporaries_in_registers();
    close_holes();
    remove_free_bytes();
}
