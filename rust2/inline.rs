// Copyright (C) 2026 Eugenio BAYE

// Small functions, written again in the functions that call them.
//
// Rust programs call many functions of one line, like deref or next. A call costs more than
// their code, so the machine code of a function has the code of its small functions inside.
// Only the intermediate code changes, and only for the machine code: the interpreter still
// does each call.
//
// The frame of a small function is after all the other ones. The places of its code
// move by this distance, the arguments are copied there before, and the result after.
// Its Return becomes a jump to the end

// Tokens in the source of a small function, to know it before its code is made
const SMALL_TOKENS: u32 = 100;
const SMALL_CODE: u32 = 12;
const INLINE_DEPTH: u32 = 12;
// In a frame longer than this, two small functions can use the same bytes
const SHARED_FRAME: u32 = 8192;
// The code can become this number of times longer, and this number of instructions
const GROWTH: usize = 6;
const GROWTH_MIN: usize = 200;

// The code with the small functions inside
static mut INLINED: *mut Code = 0 as *mut Code;
static mut INLINED_COUNT: usize = 0;
static mut INLINED_MAX: usize = 0;
// End of all the frames in it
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

// If the function is small. Then its code is made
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

unsafe fn add_inlined(op: Op, target: u32, source: u32, other: u32) {
    *instruction_with_number(INLINED_COUNT) = Code {
        op,
        size: 0,
        flag: 0,
        target,
        source,
        other,
    };
    INLINED_COUNT += 1;
}

unsafe fn copy_inlined(target: u32, source: u32, size: u32) {
    if size != 0 {
        add_inlined(Op::Copy, target, source, size);
    }
}

// The same result and arguments, for a call from a frame that is at base
unsafe fn moved_passed(first: u32, base: u32) -> u32 {
    let moved = MOVED_PASSED + MOVED_COUNT;
    let mut place = first;
    loop {
        let one = passed_with_number(place as usize);
        *passed_with_number((MOVED_PASSED + MOVED_COUNT) as usize) = Passed {
            place: one.place + base,
            size: one.size,
            align: one.align,
        };
        MOVED_COUNT += 1;
        let is_last = place != first && one.align == 0;
        if is_last {
            return moved;
        }
        place += 1;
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

fn has_other_place(op: Op) -> bool {
    let is_operation = op as u32 >= Op::Add as u32 && op as u32 <= Op::MulOverflow as u32;
    return is_operation
        || op == Op::CopyMemory
        || op == Op::SetMemory
        || op == Op::CompareMemory
        || op == Op::Atomic
        || op == Op::CompareExchange;
}

// Add one instruction of a function whose frame is at base
unsafe fn add_moved(instruction: &Code, base: u32) {
    let op = instruction.op;
    let has_passed = (op == Op::Call || op == Op::CallPointer);
    let source = if has_passed {
        moved_passed(instruction.source, base)
    } else if has_source_place(op) {
        instruction.source + base
    } else {
        instruction.source
    };
    *instruction_with_number(INLINED_COUNT) = Code {
        op,
        size: instruction.size,
        flag: instruction.flag,
        target: if has_target_place(op) {
            instruction.target + base
        } else {
            instruction.target
        },
        source,
        other: if has_other_place(op) {
            instruction.other + base
        } else {
            instruction.other
        },
    };
    INLINED_COUNT += 1;
}

// The code of a small function in place of its call. The frame of the caller is from base
// to end
unsafe fn add_call(call: &Code, base: u32, end: u32, depth: u32) {
    let instance_info = instance_with_number(call.target);
    // With its own bytes, more of its values are private for shorten.rs, which removes the
    // bytes that are not used. A very large frame uses the same bytes again
    let free = if INLINED_FRAME < SHARED_FRAME {
        INLINED_FRAME
    } else {
        end
    };
    let own_base = round_up(free as u64, 16) as u32;
    let result = passed_with_number(call.source as usize);
    let mut at = result.size as u64;
    let mut place = call.source as usize + 1;
    while passed_with_number(place).align != 0 {
        let one = passed_with_number(place);
        at = round_up(at, one.align as u64);
        copy_inlined(own_base + at as u32, base + one.place, one.size);
        at += one.size as u64;
        place += 1;
    }
    let result_place = base + result.place;
    let result_size = result.size;
    add_function(
        instance_info.code,
        instance_info.code_count,
        own_base,
        instance_info.frame,
        depth + 1,
    );
    copy_inlined(result_place, own_base, result_size);
}

// Add the code of a function whose frame is at base. depth is 0 for the one that is made
unsafe fn add_function(code: *mut Code, count: u32, base: u32, frame: u32, depth: u32) {
    let end = base + frame;
    if end > INLINED_FRAME {
        INLINED_FRAME = end;
    }
    let new_places = NEW_PLACES.add(NEW_PLACES_COUNT);
    NEW_PLACES_COUNT += count as usize + 1;
    let mut i: u32 = 0;
    while i < count {
        *new_places.add(i as usize) = INLINED_COUNT as u32;
        let instruction = &*code.add(i as usize);
        let is_last_return = depth != 0 && instruction.op == Op::Return && i + 1 == count;
        let has_room = depth < INLINE_DEPTH && INLINED_COUNT < INLINED_MAX;
        let is_inside = instruction.op == Op::Call && has_room && is_small(instruction.target);
        if is_inside {
            add_call(instruction, base, end, depth);
        } else if !is_last_return {
            add_moved(instruction, base);
        }
        i += 1;
    }
    *new_places.add(count as usize) = INLINED_COUNT as u32;
    i = 0;
    while i < count {
        let old = &*code.add(i as usize);
        let new = INLINED.add(*new_places.add(i as usize) as usize);
        let is_jump = old.op == Op::Jump || old.op == Op::JumpIfZero;
        let is_return = depth != 0 && old.op == Op::Return && i + 1 != count;
        if is_jump {
            (*new).target = *new_places.add(old.target as usize);
        } else if is_return {
            (*new).op = Op::Jump;
            (*new).target = *new_places.add(count as usize);
        }
        i += 1;
    }
    NEW_PLACES_COUNT -= count as usize + 1;
}

// Write in INLINED the code of a function with its small functions inside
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
    add_function(ORIGINAL, count, 0, instance_info.frame, 0);
    shorten(instance_info.arguments_end);
}
