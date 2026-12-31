// Copyright (C) 2026 Eugenio BAYE

// Runs the intermediate code, one instruction at a time.
//
// rust2 needs it for the constants of a program. For "const SIZE: usize = double(4);", it must run
// double before it can write the program.
//
// RUNNING has the functions that are running: the first one, the one that it called, and so on.
// Only the last one advances. A call adds a function, and a return removes it.

struct Running {
    // The next instruction
    code: *mut Code,
    frame: *mut u8,
    // Where the result goes
    result: *mut u8,
    result_size: u64,
    instance: u32,
    // Where the frame of the next function starts
    next_frame: *mut u8,
}

const RUNNING_MAX: usize = 0x1000000;
// Between the frame of the caller and the next one, for the arguments
const FRAME_SPACE: usize = 0x10000;
// Functions that an error message shows
const SHOWN_CALLS: usize = 24;

static mut RUNNING: *mut Running = 0 as *mut Running;
static mut RUNNING_COUNT: usize = 0;
static mut FRAMES: *mut u8 = 0 as *mut u8;
// 0, or the number of constants that are being computed, one inside the other
static mut IN_CONSTANT: u32 = 0;

unsafe fn running_function<'a>(number: usize) -> &'a mut Running {
    return &mut *RUNNING.add(number);
}

/// Runs a function without arguments until it returns, and writes its result.
///
/// Other functions can be running already: a function can need a constant that is not computed yet.
unsafe fn run(instance: u32, result: *mut u8, size: u64) {
    let already_running = RUNNING_COUNT;
    let mut frame = FRAMES;
    if already_running > 0 {
        // The last function can have the arguments of a call after its frame
        let last_function = running_function(already_running - 1);
        frame = last_function.next_frame.add(FRAME_SPACE);
    }
    start_function(instance, frame, result, size);
    while RUNNING_COUNT > already_running {
        run_until_call_or_return(running_function(RUNNING_COUNT - 1));
    }
}

unsafe fn start_function(instance: u32, first_frame: *mut u8, result: *mut u8, result_size: u64) {
    let instance_info = instance_with_number(instance);
    if instance_info.code as u64 == 0 {
        make_code(instance);
    }
    let frame_size = instance_info.frame as u64;
    let mut frame = first_frame;
    let mut next_frame = first_frame;
    if instance_info.kind == VALUE {
        // References to the temporary values of a constant stay valid
        frame = new_memory(frame_size, 16);
    } else {
        next_frame = first_frame.add(round_up(frame_size, 16) as usize);
    }
    *running_function(RUNNING_COUNT) = Running {
        code: instance_info.code,
        frame,
        result,
        result_size,
        instance,
        next_frame,
    };
    RUNNING_COUNT += 1;
    if RUNNING_COUNT > RUNNING_MAX {
        fail_running(b"too many calls inside each other:");
    }
}

// The arguments go in the frame of the function that starts, after its result
unsafe fn start_called_function(caller: &Running, instance: u32, passed: u32) {
    let frame = caller.next_frame;
    let result = passed_with_number(passed as usize);
    let mut distance = result.size as u64;
    let mut number = passed as usize + 1;
    while passed_with_number(number).align != 0 {
        let argument = passed_with_number(number);
        distance = round_up(distance, argument.align as u64);
        let target = frame.add(distance as usize);
        let source = caller.frame.add(argument.place as usize);
        copy_bytes(target, source, argument.size as u64);
        distance += argument.size as u64;
        number += 1;
    }
    let result_place = caller.frame.add(result.place as usize);
    start_function(instance, frame, result_place, result.size as u64);
}

unsafe fn jump(running: &mut Running, target: u32) {
    let first_instruction = instance_with_number(running.instance).code;
    running.code = first_instruction.add(target as usize);
}

/// Runs the instructions of a function until it calls another one or returns.
///
/// For Add with `target` = 16, `source` = 0 and `other` = 8, it reads the numbers at the bytes 0
/// and 8 of the frame, and writes their sum at the byte 16.
unsafe fn run_until_call_or_return(running: &mut Running) {
    let frame = running.frame;
    loop {
        let instruction = &*running.code;
        running.code = running.code.add(1);
        let size = instruction.size as u64;
        let target = frame.add(instruction.target as usize);
        let source = frame.add(instruction.source as usize);
        let is_one_value_operation = Op::Not as u32 <= instruction.op as u32
            && instruction.op as u32 <= Op::ReverseBits as u32;
        let is_float = (instruction.flag & WITH_FLOAT) != 0;
        if is_one_value_operation && size == 16 && !is_float {
            wide_step(instruction, frame);
            continue;
        }
        match instruction.op {
            Op::Number => number_step(instruction, frame),
            Op::Copy => copy_bytes(target, source, instruction.other as u64),
            Op::Address => write_number(target, source as u64, 8),
            Op::Load => {
                let address = read_number(source, 8) as *mut u8;
                copy_bytes(target, address, instruction.other as u64);
            }
            Op::Store => {
                let address = read_number(target, 8) as *mut u8;
                copy_bytes(address, source, instruction.other as u64);
            }
            Op::Move => {
                let address = read_number(source, 8);
                write_number(target, address + instruction.other as u64, 8);
            }
            Op::Not => write_number(target, !read_number(source, size), size),
            Op::Negate => negate_step(instruction, frame),
            Op::CountOnes
            | Op::LeadingZeros
            | Op::TrailingZeros
            | Op::SwapBytes
            | Op::ReverseBits => bits_step(instruction, frame),
            Op::Convert => convert_step(instruction, frame),
            Op::Jump => jump(running, instruction.target),
            Op::JumpIfZero => {
                if *source == 0 {
                    jump(running, instruction.target);
                }
            }
            Op::Call => {
                start_called_function(running, instruction.target, instruction.source);
                return;
            }
            Op::CallPointer => {
                let address = read_number(target, 8);
                start_called_function(running, function_at(address), instruction.source);
                return;
            }
            Op::Function => write_number(target, address_of(instruction.source), 8),
            Op::Memory => write_number(target, number_in_two_halves(instruction), 8),
            Op::CopyMemory => copy_memory_step(instruction, frame),
            Op::SetMemory => set_memory_step(instruction, frame),
            Op::CompareMemory => compare_memory_step(instruction, frame),
            Op::IsConstant => *target = (IN_CONSTANT != 0) as u8,
            Op::LinuxCall => linux_step(instruction, frame),
            Op::NewThread => stop_with_message(b"no threads in the interpreter"),
            Op::ThreadPointer => write_number(target, 0, 8),
            Op::Return => {
                RUNNING_COUNT -= 1;
                copy_bytes(running.result, frame, running.result_size);
                return;
            }
            Op::Stop => {
                flush();
                put_calls();
                let text = number_in_two_halves(instruction) as *mut u8;
                stop_with_message(bytes(text, instruction.target as usize));
            }
            Op::Atomic => atomic_step(instruction, frame),
            Op::CompareExchange => compare_exchange_step(instruction, frame),
            Op::Fence => {}
            _ => compute_step(instruction, frame),
        }
    }
}

// Each function below does one instruction

unsafe fn number_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let written_size = if size > 8 { 8 } else { size };
    write_number(target, number_in_two_halves(instruction), written_size);
    if size == 16 {
        write_number(target.add(8), 0, 8);
    }
}

unsafe fn negate_step(instruction: &Code, frame: *mut u8) {
    let is_float = (instruction.flag & WITH_FLOAT) != 0;
    if is_float {
        float_step(instruction, frame);
        return;
    }
    let size = instruction.size as u64;
    let number = read_number(frame.add(instruction.source as usize), size);
    write_number(frame.add(instruction.target as usize), 0 - number, size);
}

// The operations that see a number as a list of bits or bytes
unsafe fn bits_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let bits_count = size * 8;
    let number = read_number(frame.add(instruction.source as usize), size);
    let target = frame.add(instruction.target as usize);
    // A count is a u32
    match instruction.op {
        Op::CountOnes => write_number(target, count_ones(number), 4),
        Op::LeadingZeros => write_number(target, leading_zeros(number, bits_count), 4),
        Op::TrailingZeros => {
            let reversed = reverse_bits(number, bits_count);
            write_number(target, leading_zeros(reversed, bits_count), 4)
        }
        Op::SwapBytes => write_number(target, swap_bytes(number, size), size),
        _ => write_number(target, reverse_bits(number, bits_count), size),
    }
}

// Change the size of a number, or change between numbers and floats
unsafe fn convert_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let is_signed = (instruction.flag & WITH_SIGN) != 0;
    let from_float = (instruction.flag & WITH_FLOAT) != 0;
    let to_float = (instruction.other & TO_FLOAT) != 0;
    if from_float || to_float {
        float_convert(instruction, target, source);
        return;
    }
    let mut number = read_number(source, size);
    if is_signed {
        number = with_sign(number, size);
    }
    let result_size = (instruction.other & RESULT_SIZE) as u64;
    if result_size <= 8 {
        write_number(target, number, result_size);
        return;
    }
    let is_negative = is_signed && (number as i64) < 0;
    let mut high_half: u64 = if is_negative { !0 } else { 0 };
    if size == 16 {
        high_half = read_number(source.add(8), 8);
    }
    write_number(target, number, 8);
    write_number(target.add(8), high_half, 8);
}

unsafe fn copy_memory_step(instruction: &Code, frame: *mut u8) {
    let target_address = read_number(frame.add(instruction.target as usize), 8);
    let source_address = read_number(frame.add(instruction.source as usize), 8);
    let size = read_number(frame.add(instruction.other as usize), 8);
    copy_bytes(target_address as *mut u8, source_address as *mut u8, size);
}

unsafe fn set_memory_step(instruction: &Code, frame: *mut u8) {
    let address = read_number(frame.add(instruction.target as usize), 8) as *mut u8;
    let byte = *frame.add(instruction.source as usize);
    let count = read_number(frame.add(instruction.other as usize), 8);
    let mut i: usize = 0;
    while i < count as usize {
        *address.add(i) = byte;
        i += 1;
    }
}

// The result is given by the first bytes that are different
unsafe fn compare_memory_step(instruction: &Code, frame: *mut u8) {
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let left = read_number(source, 8) as *mut u8;
    let right = read_number(source.add(8), 8) as *mut u8;
    let count = read_number(frame.add(instruction.other as usize), 8) as usize;
    let mut i: usize = 0;
    while i < count && *left.add(i) == *right.add(i) {
        i += 1;
    }
    let result: i32 = if i == count {
        0
    } else if *left.add(i) < *right.add(i) {
        -1
    } else {
        1
    };
    write_number(target, result as u64, 4);
}

unsafe fn linux_step(instruction: &Code, frame: *mut u8) {
    // Its value would depend on the computer that compiles. Most often the constant has failed
    // and wants to write why
    if IN_CONSTANT != 0 {
        fail_running(b"a constant fails or calls Linux in:");
    }
    let target = frame.add(instruction.target as usize);
    let numbers = frame.add(instruction.source as usize) as *mut u64;
    let result = syscall(
        *numbers,
        *numbers.add(1),
        *numbers.add(2),
        *numbers.add(3),
        *numbers.add(4),
        *numbers.add(5),
        *numbers.add(6),
    );
    write_number(target, result as u64, 8);
}

unsafe fn atomic_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let address = read_number(source, 8) as *mut u8;
    let old = read_number(address, size);
    let number = read_number(frame.add(instruction.other as usize), size);
    let new = change_number(instruction.flag, old, number, size);
    write_number(address, new, size);
    write_number(target, old, size);
}

unsafe fn compare_exchange_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let address = read_number(source, 8) as *mut u8;
    let old = read_number(address, size);
    let wanted_place = frame.add(instruction.other as usize);
    let new_place = wanted_place.add(size as usize);
    if old == read_number(wanted_place, size) {
        copy_bytes(address, new_place, size);
    }
    write_number(target, old, size);
}

unsafe fn compute_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let is_float = (instruction.flag & WITH_FLOAT) != 0;
    if is_float {
        float_step(instruction, frame);
        return;
    }
    if size > 8 {
        wide_step(instruction, frame);
        return;
    }
    let is_signed = (instruction.flag & WITH_SIGN) != 0;
    let mut left = read_number(frame.add(instruction.source as usize), size);
    let mut right = read_number(frame.add(instruction.other as usize), size);
    if is_signed {
        left = with_sign(left, size);
        right = with_sign(right, size);
    }
    let result = compute(instruction.op, left, right, size, is_signed);
    let result_size = if is_test(instruction.op) { 1 } else { size };
    write_number(frame.add(instruction.target as usize), result, result_size);
}

// Errors

// Stop with a message and the last functions that are running, the deepest first
unsafe fn fail_running(message: &[u8]) {
    flush();
    put(message);
    let mut i: usize = 1;
    while i < SHOWN_CALLS && i <= RUNNING_COUNT {
        put(b" ");
        let instance = running_function(RUNNING_COUNT - i).instance;
        put(instance_name(instance));
        i += 1;
    }
    put(b"\n");
    flush();
    exit(1);
}

// The functions that are running, the last one first
unsafe fn put_calls() {
    let mut i = RUNNING_COUNT;
    while i > 0 && i + 16 > RUNNING_COUNT {
        i -= 1;
        let instance = running_function(i).instance;
        write(2, instance_name(instance));
        write(2, if i > 0 { b" < " } else { b"\n" });
    }
}
