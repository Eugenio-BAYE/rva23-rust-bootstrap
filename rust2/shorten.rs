// Copyright (C) 2026 Eugenio BAYE

// Remove the copies that are not useful from the code of inline.rs.
//
// lower.rs gives a new place to each value, so there are many instructions like
// "b = a, c = b". Three steps, on the instructions of INLINED:
// 1. an instruction that reads a copy reads the first value (read_first_values)
// 2. a value that is only made to be copied is made at its last place (move_results)
// 3. a value that nobody reads is not made (remove_unread_values)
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
// By instruction: if a block starts there, and its number
static mut IS_BLOCK_START: *mut u8 = 0 as *mut u8;
static mut BLOCK_STARTING_AT: *mut u32 = 0 as *mut u32;
// By instruction of the last code: if a jump arrives there
static mut IS_JUMP_TARGET: *mut u8 = 0 as *mut u8;
// By instruction: its place after the removal of the other ones
static mut NEW_INSTRUCTION_PLACES: *mut u32 = 0 as *mut u32;
// A set of bytes of the frame has one bit for each byte.
// By block, FRAME_WORDS numbers: bytes that this block or one after it can read
static mut READ_LATER: *mut u64 = 0 as *mut u64;
// Bytes that have an address
static mut BYTES_WITH_ADDRESS: *mut u64 = 0 as *mut u64;
// Bytes that can still be read, at one instruction
static mut BYTES_STILL_READ: *mut u64 = 0 as *mut u64;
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

unsafe fn is_block_start(place: usize) -> bool {
    return *IS_BLOCK_START.add(place) != 0;
}

unsafe fn set_is_block_start(place: usize, is_true: bool) {
    *IS_BLOCK_START.add(place) = is_true as u8;
}

unsafe fn block_starting_at(place: usize) -> usize {
    return *BLOCK_STARTING_AT.add(place) as usize;
}

unsafe fn set_is_jump_target(place: usize, is_true: bool) {
    *IS_JUMP_TARGET.add(place) = is_true as u8;
}

unsafe fn is_jump_target(place: usize) -> bool {
    return *IS_JUMP_TARGET.add(place) != 0;
}

// A copy of the block, while the two places still have the same value
#[derive(Clone, Copy)]
struct KnownCopy {
    target: Bytes,
    source: Bytes,
}

static mut KNOWN_COPIES: *mut KnownCopy = 0 as *mut KnownCopy;
static mut COPIES_COUNT: usize = 0;

unsafe fn known_copy<'a>(number: usize) -> &'a mut KnownCopy {
    return &mut *KNOWN_COPIES.add(number);
}

unsafe fn init_shorten() {
    BLOCKS = reserve_memory() as *mut u32;
    IS_BLOCK_START = reserve_memory();
    BLOCK_STARTING_AT = reserve_memory() as *mut u32;
    IS_JUMP_TARGET = reserve_memory();
    NEW_INSTRUCTION_PLACES = reserve_memory() as *mut u32;
    KNOWN_COPIES = reserve_memory() as *mut KnownCopy;
    READ_LATER = reserve_memory() as *mut u64;
    BYTES_WITH_ADDRESS = reserve_memory() as *mut u64;
    BYTES_STILL_READ = reserve_memory() as *mut u64;
    IS_REMOVED = reserve_memory();
    NEW_UNITS = reserve_memory() as *mut u32;
}

fn bytes_at(start: u32, size: u32) -> Bytes {
    return Bytes { start, size };
}

fn have_common_bytes(first: Bytes, second: Bytes) -> bool {
    return first.start < second.start + second.size
        && second.start < first.start + first.size
        && first.size != 0
        && second.size != 0;
}

fn is_in_bytes(part: Bytes, whole: Bytes) -> bool {
    return whole.start <= part.start && part.start + part.size <= whole.start + whole.size;
}

// Sets of bytes

// Bits of the word number index that are in bytes
fn word_mask(bytes: Bytes, index: u32) -> u64 {
    let word_start = index * 64;
    let first_bit = if bytes.start > word_start {
        bytes.start - word_start
    } else {
        0
    };
    let end_bit = bytes.start + bytes.size - word_start;
    let up_to_end: u64 = if end_bit >= 64 {
        !0
    } else {
        (1 << end_bit) - 1
    };
    let from_first_bit: u64 = !0 << first_bit;
    return from_first_bit & up_to_end;
}

unsafe fn clear_set(set: *mut u64) {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *set.add(i) = 0;
        i += 1;
    }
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
    return !has_one_of(BYTES_WITH_ADDRESS, bytes);
}

unsafe fn mark_jump_targets() {
    let mut i: usize = 0;
    while i <= INLINED_COUNT {
        set_is_jump_target(i, false);
        i += 1;
    }
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        if is_jump(instruction.op) {
            set_is_jump_target(instruction.target as usize, true);
        }
        i += 1;
    }
}

// What an instruction reads and writes in the frame. A call also reads its arguments

fn is_wide(instruction: &Code) -> bool {
    return instruction.size == 16
        || (instruction.op == Op::Convert && (instruction.other & RESULT_SIZE) == 16);
}

fn target_read(instruction: &Code) -> Bytes {
    let is_address = instruction.op == Op::Store
        || instruction.op == Op::CopyMemory
        || instruction.op == Op::SetMemory
        || instruction.op == Op::CallPointer;
    let size = if is_address { 8 } else { 0 };
    return bytes_at(instruction.target, size);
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

unsafe fn written_bytes(instruction: &Code) -> Bytes {
    let size = instruction.size as u32;
    if is_call(instruction.op) {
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

fn is_call(op: Op) -> bool {
    return op == Op::Call || op == Op::CallPointer;
}

fn is_jump(op: Op) -> bool {
    return op == Op::Jump || op == Op::JumpIfZero;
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
    return is_jump(op) || op == Op::Return || op == Op::Stop;
}

// Blocks

unsafe fn find_blocks() {
    let mut i: usize = 0;
    while i <= INLINED_COUNT {
        set_is_block_start(i, false);
        set_is_instruction_removed(i, false);
        i += 1;
    }
    set_is_block_start(0, true);
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        if is_jump(instruction.op) {
            set_is_block_start(instruction.target as usize, true);
        }
        if ends_block(instruction.op) {
            set_is_block_start(i + 1, true);
        }
        i += 1;
    }
    BLOCKS_COUNT = 0;
    i = 0;
    while i < INLINED_COUNT {
        if is_block_start(i) {
            set_first_instruction_of_block(BLOCKS_COUNT, i as u32);
            *BLOCK_STARTING_AT.add(i) = BLOCKS_COUNT as u32;
            BLOCKS_COUNT += 1;
        }
        i += 1;
    }
    set_first_instruction_of_block(BLOCKS_COUNT, INLINED_COUNT as u32);
}

unsafe fn find_bytes_with_address() {
    clear_set(BYTES_WITH_ADDRESS);
    let mut i: usize = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        if instruction.op == Op::Address {
            add_bytes(
                BYTES_WITH_ADDRESS,
                bytes_at(instruction.source, instruction.other),
            );
        }
        i += 1;
    }
}

// Step 1

// The place of the first value for these bytes, or their own place
unsafe fn first_value(bytes: Bytes) -> u32 {
    let mut i: usize = 0;
    while i < COPIES_COUNT {
        let copy = known_copy(i);
        let is_copied = bytes.size != 0 && is_in_bytes(bytes, copy.target);
        if is_copied {
            let distance_from_start = bytes.start - copy.target.start;
            return copy.source.start + distance_from_start;
        }
        i += 1;
    }
    return bytes.start;
}

// The copies from or to these bytes are not true any more
unsafe fn forget_copies(bytes: Bytes) {
    let mut kept_count: usize = 0;
    let mut i: usize = 0;
    while i < COPIES_COUNT {
        let copy = *known_copy(i);
        let is_still_true =
            !have_common_bytes(copy.target, bytes) && !have_common_bytes(copy.source, bytes);
        if is_still_true {
            *known_copy(kept_count) = copy;
            kept_count += 1;
        }
        i += 1;
    }
    COPIES_COUNT = kept_count;
}

unsafe fn remember_copy(instruction: &Code) {
    let target = bytes_at(instruction.target, instruction.other);
    let source = bytes_at(instruction.source, instruction.other);
    let is_useful = COPIES_COUNT < COPIES_MAX
        && !have_common_bytes(target, source)
        && is_private(target)
        && is_private(source);
    if is_useful {
        *known_copy(COPIES_COUNT) = KnownCopy { target, source };
        COPIES_COUNT += 1;
    }
}

// An instruction can write a part of its result before it reads the end of its source, so
// they must not touch
unsafe fn can_read_at(instruction: &Code, bytes: Bytes) -> bool {
    let is_done_in_parts = is_wide(instruction) || instruction.op == Op::Copy;
    return !is_done_in_parts || !have_common_bytes(bytes, written_bytes(instruction));
}

unsafe fn read_first_value(place: *mut u32, bytes: Bytes, instruction: &Code) {
    let first = first_value(bytes);
    if can_read_at(instruction, bytes_at(first, bytes.size)) {
        *place = first;
    }
}

unsafe fn read_first_arguments(list: u32) {
    let mut argument_number = list as usize + 1;
    while passed_with_number(argument_number).align != 0 {
        let argument = passed_with_number(argument_number);
        argument.place = first_value(bytes_at(argument.place, argument.size));
        argument_number += 1;
    }
}

/// Reads the first value in place of its copy.
///
/// "b = a; c = b" becomes "b = a; c = a". It stops at the end of a block, or when a or b changes.
unsafe fn read_first_values() {
    COPIES_COUNT = 0;
    let mut i: usize = 0;
    while i < INLINED_COUNT {
        if is_block_start(i) {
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
        if is_call(instruction.op) {
            read_first_arguments(instruction.source);
        }
        forget_copies(written_bytes(instruction));
        if instruction.op == Op::Copy {
            remember_copy(instruction);
        }
        i += 1;
    }
}

// What is still read: for steps 2 and 3, that go from the last instruction to the first one

unsafe fn add_bytes_read_by(instruction: &Code) {
    add_bytes(BYTES_STILL_READ, target_read(instruction));
    add_bytes(BYTES_STILL_READ, source_read(instruction));
    add_bytes(BYTES_STILL_READ, other_read(instruction));
    if is_call(instruction.op) {
        let mut argument_number = instruction.source as usize + 1;
        while passed_with_number(argument_number).align != 0 {
            let argument = passed_with_number(argument_number);
            add_bytes(BYTES_STILL_READ, bytes_at(argument.place, argument.size));
            argument_number += 1;
        }
    }
    if instruction.op == Op::Return {
        add_bytes(BYTES_STILL_READ, bytes_at(0, RESULT_END));
    }
}

unsafe fn add_set(set: *mut u64, added_set: *mut u64) {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *set.add(i) |= *added_set.add(i);
        i += 1;
    }
}

// BYTES_STILL_READ at the end of a block: what the blocks after it can read
unsafe fn find_bytes_read_after_block(block: usize) {
    clear_set(BYTES_STILL_READ);
    let end = first_instruction_of_block(block + 1) as usize;
    let last = instruction_with_number(end - 1);
    if is_jump(last.op) {
        let target_block = block_starting_at(last.target as usize);
        add_set(BYTES_STILL_READ, READ_LATER.add(target_block * FRAME_WORDS));
    }
    let continues = last.op == Op::JumpIfZero || !ends_block(last.op);
    let has_next_block = continues && block + 1 < BLOCKS_COUNT;
    if has_next_block {
        add_set(BYTES_STILL_READ, READ_LATER.add((block + 1) * FRAME_WORDS));
    }
}

unsafe fn go_before_instruction(instruction: &Code) {
    remove_bytes(BYTES_STILL_READ, written_bytes(instruction));
    add_bytes_read_by(instruction);
}

// If nothing reads what the instruction makes
unsafe fn is_unread(instruction: &Code) -> bool {
    let must_stay = instruction.op == Op::Load && instruction.flag == MUST_STAY;
    let has_effect = must_stay || !is_only_a_value(instruction.op);
    if has_effect {
        return false;
    }
    let bytes = written_bytes(instruction);
    let is_copy_to_itself = instruction.op == Op::Copy && instruction.source == instruction.target;
    let is_never_read = is_private(bytes) && !has_one_of(BYTES_STILL_READ, bytes);
    return is_copy_to_itself || is_never_read;
}

// BYTES_STILL_READ at the start of a block. The values that are not read do not count
unsafe fn find_bytes_read_from_block(block: usize) {
    find_bytes_read_after_block(block);
    let first = first_instruction_of_block(block) as usize;
    let mut i = first_instruction_of_block(block + 1) as usize;
    while i > first {
        i -= 1;
        let instruction = instruction_with_number(i);
        let counts = !is_instruction_removed(i) && !is_unread(instruction);
        if counts {
            go_before_instruction(instruction);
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
            find_bytes_read_from_block(block);
            let known = READ_LATER.add(block * FRAME_WORDS);
            i = 0;
            while i < USED_WORDS {
                if *known.add(i) != *BYTES_STILL_READ.add(i) {
                    *known.add(i) = *BYTES_STILL_READ.add(i);
                    has_changed = true;
                }
                i += 1;
            }
        }
    }
}

// Step 2

unsafe fn has_argument_in(call: &Code, bytes: Bytes) -> bool {
    let mut argument_number = call.source as usize + 1;
    while passed_with_number(argument_number).align != 0 {
        let argument = passed_with_number(argument_number);
        if have_common_bytes(bytes_at(argument.place, argument.size), bytes) {
            return true;
        }
        argument_number += 1;
    }
    return false;
}

unsafe fn uses_bytes(instruction: &Code, bytes: Bytes) -> bool {
    let is_in_numbers = have_common_bytes(target_read(instruction), bytes)
        || have_common_bytes(source_read(instruction), bytes)
        || have_common_bytes(other_read(instruction), bytes)
        || have_common_bytes(written_bytes(instruction), bytes);
    return is_in_numbers || (is_call(instruction.op) && has_argument_in(instruction, bytes));
}

fn stays_inside(part: Bytes, whole: Bytes) -> bool {
    return !have_common_bytes(part, whole) || is_in_bytes(part, whole);
}

// If each place of the instruction is all in these bytes, or all out of them
unsafe fn has_whole_places(instruction: &Code, bytes: Bytes) -> bool {
    let has_whole_numbers = stays_inside(target_read(instruction), bytes)
        && stays_inside(source_read(instruction), bytes)
        && stays_inside(other_read(instruction), bytes)
        && stays_inside(written_bytes(instruction), bytes);
    if !has_whole_numbers {
        return false;
    }
    if !is_call(instruction.op) {
        return true;
    }
    let mut argument_number = instruction.source as usize + 1;
    while passed_with_number(argument_number).align != 0 {
        let argument = passed_with_number(argument_number);
        if !stays_inside(bytes_at(argument.place, argument.size), bytes) {
            return false;
        }
        argument_number += 1;
    }
    return true;
}

// The first instruction that makes a part of the value of a copy, if the value can be made at
// its last place, or NOT_FOUND
const NOT_FOUND: usize = 0xffffffff;

unsafe fn first_maker_of(copy: usize, block: usize) -> usize {
    let instruction = instruction_with_number(copy);
    let old_bytes = bytes_at(instruction.source, instruction.other);
    let new_bytes = bytes_at(instruction.target, instruction.other);
    let first = first_instruction_of_block(block) as usize;
    let mut i = copy;
    while i > first && copy - i < RESULT_DISTANCE {
        i -= 1;
        if is_instruction_removed(i) {
            continue;
        }
        let maker = instruction_with_number(i);
        let made_bytes = written_bytes(maker);
        let makes_all = made_bytes.start == old_bytes.start && made_bytes.size == old_bytes.size;
        let can_replace = makes_all && can_make_at(maker, old_bytes, new_bytes);
        if can_replace {
            return i;
        }
        let is_in_the_way = uses_bytes(maker, new_bytes) || !has_whole_places(maker, old_bytes);
        if is_in_the_way {
            return NOT_FOUND;
        }
    }
    // Made in parts. A part that comes from another block must stay at its place
    let is_all_made = i == first && !has_one_of(READ_LATER.add(block * FRAME_WORDS), old_bytes);
    if is_all_made {
        return first;
    }
    return NOT_FOUND;
}

// The result of a call is copied at the end. The other instructions could write a part of the
// new place before they read it
unsafe fn can_make_at(maker: &Code, old_bytes: Bytes, new_bytes: Bytes) -> bool {
    let reads_old_value = have_common_bytes(source_read(maker), old_bytes)
        || have_common_bytes(other_read(maker), old_bytes);
    if reads_old_value {
        return false;
    }
    if is_call(maker.op) {
        return !has_argument_in(maker, old_bytes);
    }
    let is_done_in_parts = is_wide(maker)
        || maker.op == Op::Copy
        || maker.op == Op::Atomic
        || maker.op == Op::CompareExchange;
    return !is_done_in_parts || !uses_bytes(maker, new_bytes);
}

fn moved_place(place: u32, size: u32, old_bytes: Bytes, new_bytes: Bytes) -> u32 {
    if have_common_bytes(bytes_at(place, size), old_bytes) {
        return place - old_bytes.start + new_bytes.start;
    }
    return place;
}

// Use new_bytes in place of old_bytes
unsafe fn change_places(instruction: &mut Code, old_bytes: Bytes, new_bytes: Bytes) {
    let target_size = if is_call(instruction.op) || target_read(instruction).size != 0 {
        target_read(instruction).size
    } else {
        written_bytes(instruction).size
    };
    let source_size = source_read(instruction).size;
    let other_size = other_read(instruction).size;
    instruction.target = moved_place(instruction.target, target_size, old_bytes, new_bytes);
    instruction.source = moved_place(instruction.source, source_size, old_bytes, new_bytes);
    instruction.other = moved_place(instruction.other, other_size, old_bytes, new_bytes);
    if !is_call(instruction.op) {
        return;
    }
    let mut argument_number = instruction.source as usize;
    loop {
        let argument = passed_with_number(argument_number);
        argument.place = moved_place(argument.place, argument.size, old_bytes, new_bytes);
        argument_number += 1;
        if passed_with_number(argument_number).align == 0 {
            return;
        }
    }
}

// Remove a copy when nobody else reads the first value: make this value at its last place
unsafe fn move_result(copy: usize, block: usize) {
    let instruction = instruction_with_number(copy);
    let old_bytes = bytes_at(instruction.source, instruction.other);
    let new_bytes = bytes_at(instruction.target, instruction.other);
    let can_move = instruction.op == Op::Copy
        && old_bytes.size != 0
        && !have_common_bytes(old_bytes, new_bytes)
        && is_private(old_bytes)
        && is_private(new_bytes)
        && !has_one_of(BYTES_STILL_READ, old_bytes);
    if !can_move {
        return;
    }
    let first_maker = first_maker_of(copy, block);
    if first_maker == NOT_FOUND {
        return;
    }
    let mut i = first_maker;
    while i < copy {
        change_places(instruction_with_number(i), old_bytes, new_bytes);
        i += 1;
    }
    set_is_instruction_removed(copy, true);
}

/// Makes a value directly at its last place, if it was only made to be copied.
///
/// "b = x + y; c = b" becomes "c = x + y", if nothing else reads b.
unsafe fn move_results() {
    let mut block: usize = 0;
    while block < BLOCKS_COUNT {
        find_bytes_read_after_block(block);
        let first = first_instruction_of_block(block) as usize;
        let mut i = first_instruction_of_block(block + 1) as usize;
        while i > first {
            i -= 1;
            move_result(i, block);
            if !is_instruction_removed(i) {
                go_before_instruction(instruction_with_number(i));
            }
        }
        block += 1;
    }
}

// Step 3

/// Removes the instructions that make a value that nobody reads.
///
/// After step 1, "b = a; c = b" is "b = a; c = a". If nothing else reads b, only "c = a" stays.
unsafe fn remove_unread_values() {
    let mut block: usize = 0;
    while block < BLOCKS_COUNT {
        find_bytes_read_after_block(block);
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
                go_before_instruction(instruction);
            }
        }
        block += 1;
    }
}

unsafe fn new_instruction_place(place: usize) -> u32 {
    return *NEW_INSTRUCTION_PLACES.add(place);
}

unsafe fn set_new_instruction_place(place: usize, new_place: usize) {
    *NEW_INSTRUCTION_PLACES.add(place) = new_place as u32;
}

// Close the holes, and change the targets of the jumps
unsafe fn close_holes() {
    let mut kept_count: usize = 0;
    let mut i: usize = 0;
    while i < INLINED_COUNT {
        set_new_instruction_place(i, kept_count);
        if !is_instruction_removed(i) {
            *instruction_with_number(kept_count) = *instruction_with_number(i);
            kept_count += 1;
        }
        i += 1;
    }
    set_new_instruction_place(INLINED_COUNT, kept_count);
    INLINED_COUNT = kept_count;
    i = 0;
    while i < kept_count {
        let instruction = instruction_with_number(i);
        if is_jump(instruction.op) {
            instruction.target = new_instruction_place(instruction.target as usize);
        }
        i += 1;
    }
}

// Frame without the bytes that nothing uses

// By FRAME_UNIT bytes of the frame: their new place
static mut NEW_UNITS: *mut u32 = 0 as *mut u32;
const FRAME_UNIT: u32 = 16;

unsafe fn find_used_bytes() {
    let mut i: usize = 0;
    while i < USED_WORDS {
        *BYTES_STILL_READ.add(i) = *BYTES_WITH_ADDRESS.add(i);
        i += 1;
    }
    add_bytes(BYTES_STILL_READ, bytes_at(0, RESULT_END));
    i = 0;
    while i < INLINED_COUNT {
        let instruction = instruction_with_number(i);
        add_bytes(BYTES_STILL_READ, written_bytes(instruction));
        add_bytes_read_by(instruction);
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
    if !is_call(instruction.op) {
        if has_source_place(instruction.op) {
            instruction.source = new_place_of(instruction.source);
        }
        return;
    }
    let mut argument_number = instruction.source as usize;
    loop {
        let argument = passed_with_number(argument_number);
        argument.place = new_place_of(argument.place);
        argument_number += 1;
        if passed_with_number(argument_number).align == 0 {
            return;
        }
    }
}

unsafe fn remove_free_bytes() {
    find_used_bytes();
    let mut unit: u32 = 0;
    let mut next: u32 = 0;
    while unit * FRAME_UNIT < INLINED_FRAME {
        *NEW_UNITS.add(unit as usize) = next;
        let unit_start = unit * FRAME_UNIT;
        // The arguments do not move
        let is_argument = unit_start < RESULT_END;
        let unit_bytes = bytes_at(unit_start, FRAME_UNIT);
        let is_used = is_argument || has_one_of(BYTES_STILL_READ, unit_bytes);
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

/// Removes the useless copies of the function in INLINED, then the bytes of its frame that nothing
/// uses. result_end is the end of the result and of the arguments of the function.
///
/// A very large function does not change: it is correct without this work, only slower.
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
    find_bytes_with_address();
    read_first_values();
    find_read_later();
    move_results();
    find_read_later();
    remove_unread_values();
    keep_temporaries_in_registers();
    close_holes();
    remove_free_bytes();
}
