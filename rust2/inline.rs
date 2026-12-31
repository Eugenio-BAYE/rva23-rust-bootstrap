// Copyright (C) 2026 Eugenio BAYE

// Small functions, written again in the functions that call them.
//
// Rust programs call many functions of one line, like deref or next. A call costs more than
// their code, so the machine code of a function has the code of its small functions inside.
// Only the intermediate code changes, and only for the machine code: the interpreter still
// does each call.
//
// All these functions share one frame, and each one has its own part of it. So a small function
// is copied with other places: the ones of its part.

// Tokens in the source of a small function, to know it before its code is made
const SMALL_TOKENS: u32 = 100;
const SMALL_CODE: u32 = 12;
const INLINE_DEPTH: u32 = 12;
// In a frame longer than this, two small functions can use the same bytes
const SHARED_FRAME: u32 = 8192;
// The new code has at most GROWTH times the instructions of the function, plus GROWTH_MIN
const GROWTH: usize = 6;
const GROWTH_MIN: usize = 200;

// Part of the frame that one function uses
#[derive(Clone, Copy)]
struct FramePart {
    start: u32,
    end: u32,
}

// The code with the small functions inside
static mut INLINED: *mut Code = 0 as *mut Code;
static mut INLINED_COUNT: usize = 0;
static mut INLINED_MAX: usize = 0;
// End of the last part of the frame
static mut INLINED_FRAME: u32 = 0;
// The function without them
static mut ORIGINAL: *mut Code = 0 as *mut Code;
// New place of each instruction, for each function that is open
static mut NEW_PLACES: *mut u32 = 0 as *mut u32;
static mut NEW_PLACES_COUNT: usize = 0;
// The lists of PASSED that move are after all the others, and only for one function
const MOVED_PASSED: u32 = 0x4000000;
static mut MOVED_COUNT: u32 = 0;

unsafe fn instruction_with_number<'a>(number: usize) -> &'a mut Code {
    return &mut *INLINED.add(number);
}

unsafe fn init_inline() {
    INLINED = reserve_large() as *mut Code;
    ORIGINAL = reserve_large() as *mut Code;
    NEW_PLACES = reserve_memory() as *mut u32;
}

unsafe fn has_small_source(number: u32) -> bool {
    let instance_info = instance_with_number(number);
    if instance_info.kind == SHIM {
        return true;
    }
    let has_source = instance_info.kind == PLAIN || instance_info.kind == CLOSURE;
    if !has_source {
        return false;
    }
    let node = tree(instance_info.item);
    return node.token_end > node.token && node.token_end - node.token <= SMALL_TOKENS;
}

// If the function is small, its code is also ready after this
unsafe fn is_small(number: u32) -> bool {
    let instance_info = instance_with_number(number);
    if instance_info.code as u64 != 0 {
        return instance_info.code_count <= SMALL_CODE;
    }
    let was_made_before = instance_info.code_count != 0;
    let can_be_small = if was_made_before {
        instance_info.code_count <= SMALL_CODE
    } else {
        has_small_source(number)
    };
    if !can_be_small {
        return false;
    }
    make_code(number);
    if instance_info.code_count <= SMALL_CODE {
        return true;
    }
    forget_code(number);
    return false;
}

unsafe fn add_instruction(instruction: Code) {
    *instruction_with_number(INLINED_COUNT) = instruction;
    INLINED_COUNT += 1;
}

unsafe fn copy_bytes_in_frame(target: u32, source: u32, size: u32) {
    if size == 0 {
        return;
    }
    add_instruction(Code {
        op: Op::Copy,
        size: 0,
        flag: 0,
        target,
        source,
        other: size,
    });
}

// The result and the arguments of a call, for a caller whose places move by frame_start. The
// original list stays, because the function can be copied again somewhere else
unsafe fn copy_argument_list(first: u32, frame_start: u32) -> u32 {
    let new_first = MOVED_PASSED + MOVED_COUNT;
    let mut number = first;
    loop {
        let passed = passed_with_number(number as usize);
        *passed_with_number((MOVED_PASSED + MOVED_COUNT) as usize) = Passed {
            place: passed.place + frame_start,
            size: passed.size,
            align: passed.align,
        };
        MOVED_COUNT += 1;
        let is_end_of_list = number != first && passed.align == 0;
        if is_end_of_list {
            return new_first;
        }
        number += 1;
    }
}

// Which of the 3 numbers of an instruction are places in the frame
fn has_target_place(op: Op) -> bool {
    let is_other_number = op == Op::Jump
        || op == Op::JumpIfZero
        || op == Op::Call
        || op == Op::Fence
        || op == Op::Return
        || op == Op::Stop;
    return !is_other_number;
}

fn has_source_place(op: Op) -> bool {
    let is_other_number = op == Op::Number
        || op == Op::Jump
        || op == Op::Call
        || op == Op::CallPointer
        || op == Op::Function
        || op == Op::Memory
        || op == Op::IsConstant
        || op == Op::ThreadPointer
        || op == Op::Fence
        || op == Op::Return
        || op == Op::Stop;
    return !is_other_number;
}

// An operation on two values: from Add to MulOverflow in the list of Op
fn is_computation(op: Op) -> bool {
    return Op::Add as u32 <= op as u32 && op as u32 <= Op::MulOverflow as u32;
}

fn has_other_place(op: Op) -> bool {
    return is_computation(op)
        || op == Op::CopyMemory
        || op == Op::SetMemory
        || op == Op::CompareMemory
        || op == Op::Atomic
        || op == Op::CompareExchange;
}

// Add an instruction of a function whose places move by frame_start
unsafe fn add_moved_instruction(instruction: &Code, frame_start: u32) {
    let op = instruction.op;
    let mut moved = *instruction;
    if has_target_place(op) {
        moved.target += frame_start;
    }
    if has_source_place(op) {
        moved.source += frame_start;
    }
    if has_other_place(op) {
        moved.other += frame_start;
    }
    if is_call(op) {
        moved.source = copy_argument_list(instruction.source, frame_start);
    }
    add_instruction(moved);
}

/// Writes the code of a small function in place of its call.
///
/// "y = double(x)" becomes:
///
/// ```text
/// a = x        the argument
/// r = a + a    the code of double
/// y = r        the result
/// ```
unsafe fn replace_call_with_code(call: &Code, caller: FramePart, depth: u32) {
    let function = instance_with_number(call.target);
    let result = passed_with_number(call.source as usize);
    let result_place = caller.start + result.place;
    let result_size = result.size;
    let function_start = free_place_after(caller);
    let function_part = FramePart {
        start: function_start,
        end: function_start + function.frame,
    };

    copy_arguments(call, caller.start, function_start);
    add_function(function.code, function.code_count, function_part, depth + 1);
    copy_bytes_in_frame(result_place, function_start, result_size);
}

// Bytes that no other function uses are better: shorten.rs can then remove more copies. But in a
// very large frame, two small functions can use the same bytes, one after the other
unsafe fn free_place_after(caller: FramePart) -> u32 {
    let has_small_frame = INLINED_FRAME < SHARED_FRAME;
    let first_free_byte = if has_small_frame {
        INLINED_FRAME
    } else {
        caller.end
    };
    return round_up(first_free_byte as u64, 16) as u32;
}

// A function finds its arguments after the bytes of its result
unsafe fn copy_arguments(call: &Code, caller_start: u32, function_start: u32) {
    let result = passed_with_number(call.source as usize);
    let mut distance = result.size as u64;
    let mut number = call.source as usize + 1;
    while passed_with_number(number).align != 0 {
        let argument = passed_with_number(number);
        distance = round_up(distance, argument.align as u64);
        let new_place = function_start + distance as u32;
        copy_bytes_in_frame(new_place, caller_start + argument.place, argument.size);
        distance += argument.size as u64;
        number += 1;
    }
}

// Add the code of a function, with its small functions inside. depth is 0 for the function that
// is made, 1 for a function that it calls, 2 for a function that this one calls
unsafe fn add_function(code: *mut Code, count: u32, part: FramePart, depth: u32) {
    if part.end > INLINED_FRAME {
        INLINED_FRAME = part.end;
    }
    let new_places = NEW_PLACES.add(NEW_PLACES_COUNT);
    NEW_PLACES_COUNT += count as usize + 1;
    add_instructions(code, count, part, depth, new_places);
    change_jump_targets(code, count, depth, new_places);
    NEW_PLACES_COUNT -= count as usize + 1;
}

unsafe fn new_place_in(new_places: *mut u32, number: u32) -> u32 {
    return *new_places.add(number as usize);
}

unsafe fn set_new_place(new_places: *mut u32, number: u32, place: usize) {
    *new_places.add(number as usize) = place as u32;
}

// new_places gets the new place of each instruction, then the place after the last one. The jumps
// need it: if 3 instructions replace instruction 1, a jump to 2 must become a jump to 4
unsafe fn add_instructions(
    code: *mut Code,
    count: u32,
    part: FramePart,
    depth: u32,
    new_places: *mut u32,
) {
    let mut i: u32 = 0;
    while i < count {
        set_new_place(new_places, i, INLINED_COUNT);
        let instruction = &*code.add(i as usize);
        // After its last instruction, a small function continues in the code of its caller
        let is_useless_return = depth != 0 && instruction.op == Op::Return && i + 1 == count;
        let has_room = depth < INLINE_DEPTH && INLINED_COUNT < INLINED_MAX;
        let is_small_call = instruction.op == Op::Call && has_room && is_small(instruction.target);
        if is_small_call {
            replace_call_with_code(instruction, part, depth);
        } else if !is_useless_return {
            add_moved_instruction(instruction, part.start);
        }
        i += 1;
    }
    set_new_place(new_places, count, INLINED_COUNT);
}

// The jumps go to the new places. In a small function, a return becomes a jump to its end
unsafe fn change_jump_targets(code: *mut Code, count: u32, depth: u32, new_places: *mut u32) {
    let end_of_function = new_place_in(new_places, count);
    let mut i: u32 = 0;
    while i < count {
        let original = &*code.add(i as usize);
        let new_place = new_place_in(new_places, i);
        let is_early_return = depth != 0 && original.op == Op::Return && i + 1 != count;
        if is_jump(original.op) {
            let new_target = new_place_in(new_places, original.target);
            instruction_with_number(new_place as usize).target = new_target;
        } else if is_early_return {
            let new_jump = instruction_with_number(new_place as usize);
            new_jump.op = Op::Jump;
            new_jump.target = end_of_function;
        }
        i += 1;
    }
}

/// Writes in INLINED the code of a function, with the code of its small functions inside.
///
/// The code of the function itself does not change, because the interpreter also uses it.
unsafe fn inline_small_functions(number: u32) {
    let instance_info = instance_with_number(number);
    if PASSED_COUNT > MOVED_PASSED {
        stop_with_message(b"too many arguments in the program");
    }
    let count = instance_info.code_count;
    let mut place: usize = 0;
    while place < count as usize {
        *ORIGINAL.add(place) = *instance_info.code.add(place);
        place += 1;
    }
    // The code of the small functions takes its place, and stays
    forget_code(number);
    INLINED_COUNT = 0;
    INLINED_FRAME = 0;
    MOVED_COUNT = 0;
    INLINED_MAX = count as usize * GROWTH + GROWTH_MIN;
    let whole_frame = FramePart {
        start: 0,
        end: instance_info.frame,
    };
    add_function(ORIGINAL, count, whole_frame, 0);
    shorten(instance_info.arguments_end);
}
