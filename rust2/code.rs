// Copyright (C) 2026 Eugenio BAYE

// Intermediate code. Each function has a frame of bytes for its variables, and the
// instructions read and write places of this frame
//
// This code is between Rust and RISC-V. It does not depend on the processor, and it runs
// in two ways: step() runs one instruction at a time, for the constants of a program and
// for the tests, and machine.rs changes the same code to RISC-V instructions. The tests
// compare both. `target`, `source` and `other` are places in the frame if the comment
// does not say more

#[derive(Clone, Copy, PartialEq)]
enum Op {
    // `target` = the number in `source` and `other`
    Number,
    // `target` = `source`, `other` bytes
    Copy,
    // `target` = address of `source` in the frame, for a value of `other` bytes
    Address,
    // `target` = the `other` bytes at the address in `source`
    Load,
    // The `other` bytes at the address in `target` = `source`
    Store,
    // `target` = `source` + the number `other`, for an address
    Move,
    // `target` = `source` op `other`. With WITH_FLOAT the numbers are floats, with
    // WITH_SIGN they have a sign
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRight,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    // `target` = 1 if the result does not fit
    AddOverflow,
    SubOverflow,
    MulOverflow,
    // `target` = op `source`
    Not,
    Negate,
    CountOnes,
    LeadingZeros,
    TrailingZeros,
    SwapBytes,
    ReverseBits,
    // `target` = `source` with another size or kind. `other` is the new size, with
    // TO_SIGNED and TO_FLOAT
    Convert,
    // Only for floats: square root of `source`, `source` without decimals (`other` is
    // TO_FLOOR...), and x * y + z with the 3 numbers at `source`
    Root,
    Round,
    MulAdd,
    // `target` is the number of a label, then the place of the instruction
    Jump,
    // Jump if the byte `source` is 0
    JumpIfZero,
    // `target` is an instance, or the place of a function pointer. `source` is in
    // PASSED
    Call,
    CallPointer,
    // `target` = the address of the instance `source`
    Function,
    // `target` = the address of the memory in `source` and `other`
    Memory,
    // Copy `other` bytes from the address `source` to the address `target`. All are
    // places in the frame
    CopyMemory,
    // Write `other` times the byte `source` at the address `target`
    SetMemory,
    // `target` = -1, 0 or 1. `source` and `source` + 8 are the addresses, `other` the
    // place of the size
    CompareMemory,
    // `target` = 1 when a constant is computed
    IsConstant,
    // Linux call. `target` = result, `source` = place of 7 numbers
    LinuxCall,
    // Linux call for a new thread. `target` = result, `source` = place of 6 numbers: the
    // address of the function that the thread calls, then the 5 arguments of the call
    NewThread,
    // `target` = the number that the call gave to this thread, 0 for the first one
    ThreadPointer,
    // `target` = old value of `other`.size bytes at the address in `source`, flag says
    // how `other` changes it
    Atomic,
    // `target` = old value at the address in `source`. If it is the one in `other`, it
    // becomes the next one after `other`
    CompareExchange,
    Fence,
    Return,
    // This place is never reached. `source` and `other` are the text to print
    Stop,
}

const WITH_SIGN: u8 = 1;
const WITH_FLOAT: u8 = 2;
// Part of `other` with the size of the result, in a conversion
const RESULT_SIZE: u32 = 255;
const TO_SIGNED: u32 = 0x100;
const TO_FLOAT: u32 = 0x200;

#[derive(Clone, Copy)]
struct Code {
    op: Op,
    size: u8,
    flag: u8,
    target: u32,
    source: u32,
    other: u32,
}

// Result, then arguments of a call. align is 0 after the last one
struct Passed {
    place: u32,
    size: u32,
    align: u32,
}

static mut PASSED: *mut Passed = 0 as *mut Passed;
static mut PASSED_COUNT: u32 = 0;

unsafe fn passed_with_number<'a>(number: usize) -> &'a mut Passed {
    return &mut *PASSED.add(number);
}

// One function for given types

const PLAIN: u32 = 0;
// Function that calls the FunctionItem in item, that has no code of its own
const SHIM: u32 = 1;
const CLOSURE: u32 = 2;
// Value of a constant or of a static
const VALUE: u32 = 3;
// Function pointer made from a closure
const CLOSURE_POINTER: u32 = 4;
// Like SHIM, but the first argument is the address of the value
const POINTER_SHIM: u32 = 5;
// Drops the type in item
const DROP: u32 = 6;

struct Instance {
    kind: u32,
    // Tree or type
    item: u32,
    // Tuple of types
    arguments: u32,
    next: u32,
    // 0 if the code is not made yet
    code: *mut Code,
    code_count: u32,
    frame: u32,
    // End of the result and of the arguments in the frame
    arguments_end: u32,
}

static mut INSTANCES: *mut Instance = 0 as *mut Instance;
static mut INSTANCES_COUNT: u32 = 0;
static mut INSTANCE_FIRST: *mut u32 = 0 as *mut u32;

unsafe fn instance_with_number<'a>(number: u32) -> &'a mut Instance {
    return &mut *INSTANCES.add(number as usize);
}

unsafe fn instance(kind: u32, item: u32, arguments: u32) -> u32 {
    let list = INSTANCE_FIRST.add((item * 31 + arguments) as usize % INSTANCE_LISTS);
    let mut known_instance = *list;
    while known_instance != 0 {
        let instance_info = instance_with_number(known_instance);
        let is_same = instance_info.kind == kind
            && instance_info.item == item
            && instance_info.arguments == arguments;
        if is_same {
            return known_instance;
        }
        known_instance = instance_info.next;
    }
    INSTANCES_COUNT += 1;
    *instance_with_number(INSTANCES_COUNT) = Instance {
        kind,
        item,
        arguments,
        next: *list,
        code: 0 as *mut Code,
        code_count: 0,
        frame: 0,
        arguments_end: 0,
    };
    *list = INSTANCES_COUNT;
    return INSTANCES_COUNT;
}

// Memory of the program that is run: constants, texts

static mut MEMORY: *mut u8 = 0 as *mut u8;
static mut MEMORY_SIZE: u64 = 0;

// The addresses of the texts and of the constants are the same in the program that is
// made, so it cannot be at the place of rust2 itself
const INSTANCE_LISTS: usize = 0x100000;
const RUNNING_MAX: usize = 0x1000000;
// Between the frame of the caller and the next one, for the arguments
const FRAME_SPACE: usize = 0x10000;
const FIRST_PROGRAM: u64 = 0x1000000000;
const SECOND_PROGRAM: u64 = 0x1800000000;
// Places in the program: functions that have an address, all the functions, memory, and
// frames of the interpreter. The memory is less than 2 GB after the functions, so that two
// instructions can give an address in it
const TEXT_PLACE: u64 = 0x10000000;
const MEMORY_PLACE: u64 = 0x40000000;
const FRAMES_PLACE: u64 = 0x200000000;
static mut PROGRAM_START: u64 = 0;

// Before the other areas, that Linux could put there. The frames of the interpreter are
// after, to have the same addresses each time
unsafe fn init_program_memory(is_second: bool) {
    let own = &raw mut MEMORY_SIZE as u64;
    let is_mine = own >= FIRST_PROGRAM && own < SECOND_PROGRAM;
    let is_smaller_part = is_mine || is_second;
    PROGRAM_START = if is_smaller_part {
        SECOND_PROGRAM
    } else {
        FIRST_PROGRAM
    };
    // At this address only, and like in reserve
    let wanted = PROGRAM_START + MEMORY_PLACE;
    let address = syscall(
        LINUX_MMAP,
        wanted,
        FRAMES_PLACE - MEMORY_PLACE + TABLE_SIZE,
        READ_WRITE,
        NEW_MEMORY | ONLY_HERE,
        NO_FILE,
        0,
    ) as u64;
    if address != wanted {
        stop_with_message(b"the memory of the program is not free");
    }
    MEMORY = address as *mut u8;
    FRAMES = (PROGRAM_START + FRAMES_PLACE) as *mut u8;
}

unsafe fn new_memory(size: u64, align: u64) -> *mut u8 {
    MEMORY_SIZE = round_up(MEMORY_SIZE, align);
    let bytes = MEMORY.add(MEMORY_SIZE as usize);
    // Two values never have the same address
    MEMORY_SIZE += if size == 0 { 1 } else { size };
    return bytes;
}

// Run the code

struct Running {
    code: *mut Code,
    frame: *mut u8,
    // Where the result goes, and the instance
    result: *mut u8,
    result_size: u64,
    instance: u32,
    // Where the frame of the next function starts
    after: *mut u8,
}

static mut RUNNING: *mut Running = 0 as *mut Running;
static mut RUNNING_COUNT: usize = 0;
static mut FRAMES: *mut u8 = 0 as *mut u8;
static mut IN_CONSTANT: u32 = 0;

unsafe fn call_with_number<'a>(number: usize) -> &'a mut Running {
    return &mut *RUNNING.add(number);
}

unsafe fn init_code() {
    PASSED = reserve_memory() as *mut Passed;
    FILE_NAMES = reserve_memory() as *mut u64;
    CALL_PLACES = reserve_memory() as *mut u64;
    TRACKED = reserve_memory();
    INSTANCES = reserve_memory() as *mut Instance;
    INSTANCE_FIRST = reserve_memory() as *mut u32;
    FUNCTION_STUBS = reserve_memory() as *mut u32;
    STUBS = reserve_memory() as *mut u32;
    RUNNING = reserve_memory() as *mut Running;
}

unsafe fn copy_bytes(to: *mut u8, from: *mut u8, size: u64) {
    let is_aligned_word = size == 8 && (to as u64 | from as u64) & 7 == 0;
    if is_aligned_word {
        *(to as *mut u64) = *(from as *mut u64);
        return;
    }
    let mut i: usize = 0;
    if (to as u64) <= from as u64 {
        while i < size as usize {
            *to.add(i) = *from.add(i);
            i += 1;
        }
        return;
    }
    i = size as usize;
    while i > 0 {
        i -= 1;
        *to.add(i) = *from.add(i);
    }
}

// The number of size bytes at an address, without sign
unsafe fn read_number(place: *mut u8, size: u64) -> u64 {
    let mut index: u64 = 0;
    copy_bytes(
        &raw mut index as *mut u8,
        place,
        if size > 8 { 8 } else { size },
    );
    return index;
}

fn with_sign(number: u64, size: u64) -> u64 {
    if size >= 8 {
        return number;
    }
    let shift = 64 - size * 8;
    return ((number << shift) as i64 >> shift) as u64;
}

unsafe fn write_number(place: *mut u8, number: u64, size: u64) {
    let mut value = number;
    copy_bytes(place, &raw mut value as *mut u8, size);
}

fn cut(number: u64, size: u64) -> u64 {
    return if size >= 8 {
        number
    } else {
        number & (1 << size * 8) - 1
    };
}

fn count_ones(number: u64) -> u64 {
    let mut left = number;
    let mut count: u64 = 0;
    while left != 0 {
        left = left & left - 1;
        count += 1;
    }
    return count;
}

fn leading_zeros(number: u64, bits: u64) -> u64 {
    let mut count: u64 = 0;
    while count < bits && number >> bits - 1 - count & 1 == 0 {
        count += 1;
    }
    return count;
}

fn swap_bytes(number: u64, size: u64) -> u64 {
    let mut left = number;
    let mut out: u64 = 0;
    let mut i: u64 = 0;
    while i < size {
        out = out << 8 | left & 255;
        left = left >> 8;
        i += 1;
    }
    return out;
}

fn reverse_bits(number: u64, bits: u64) -> u64 {
    let mut out: u64 = 0;
    let mut i: u64 = 0;
    while i < bits {
        out = out << 1 | number >> i & 1;
        i += 1;
    }
    return out;
}

// High half of a product
fn high_product(left: u64, right: u64) -> u64 {
    let low = (left & 0xffffffff) * (right & 0xffffffff);
    let one = (left >> 32) * (right & 0xffffffff) + (low >> 32);
    let two = (left & 0xffffffff) * (right >> 32) + (one & 0xffffffff);
    return (left >> 32) * (right >> 32) + (one >> 32) + (two >> 32);
}

// If the exact result does not fit in size bytes
unsafe fn has_overflow(op: Op, left: u64, right: u64, size: u64, is_signed: bool) -> bool {
    if is_signed {
        let signed_left = left as i64;
        let signed_right = right as i64;
        if op == Op::MulOverflow {
            let product = left * right;
            if size < 8 {
                return with_sign(product, size) != product;
            }
            let has_zero = signed_left == 0 || signed_right == 0;
            if has_zero {
                return false;
            }
            if signed_left == -1 {
                return right == 1 << 63;
            }
            if signed_right == -1 {
                return left == 1 << 63;
            }
            return product as i64 / signed_right != signed_left;
        }
        let result = if op == Op::AddOverflow {
            left + right
        } else {
            left - right
        };
        if size < 8 {
            return with_sign(result, size) != result;
        }
        return if op == Op::AddOverflow {
            ((result as i64) < signed_left) != (signed_right < 0)
        } else {
            (result as i64 > signed_left) != (signed_right < 0)
        };
    }
    if op == Op::SubOverflow {
        return left < right;
    }
    let result = if op == Op::AddOverflow {
        left + right
    } else {
        left * right
    };
    if size < 8 {
        return result >> size * 8 != 0;
    }
    return if op == Op::AddOverflow {
        result < left
    } else {
        high_product(left, right) != 0
    };
}

unsafe fn divide(op: Op, left: u64, right: u64, is_signed: bool) -> u64 {
    if right == 0 {
        stop_with_message(b"division by 0");
    }
    if !is_signed {
        return if op == Op::Div {
            left / right
        } else {
            left % right
        };
    }
    if right as i64 == -1 {
        return if op == Op::Div { 0 - left } else { 0 };
    }
    return if op == Op::Div {
        (left as i64 / right as i64) as u64
    } else {
        (left as i64 % right as i64) as u64
    };
}

// One operator on two numbers that are already read
unsafe fn compute(op: Op, left: u64, right: u64, size: u64, is_signed: bool) -> u64 {
    match op {
        Op::Add => return left + right,
        Op::Sub => return left - right,
        Op::Mul => return left * right,
        Op::Div | Op::Rem => return divide(op, left, right, is_signed),
        Op::And => return left & right,
        Op::Or => return left | right,
        Op::Xor => return left ^ right,
        Op::ShiftLeft => return left << (right & size * 8 - 1),
        Op::ShiftRight => {
            return if is_signed {
                (left as i64 >> (right & size * 8 - 1)) as u64
            } else {
                left >> (right & size * 8 - 1)
            }
        }
        Op::Equal => return (left == right) as u64,
        Op::NotEqual => return (left != right) as u64,
        Op::Less => {
            return if is_signed {
                (left as i64) < right as i64
            } else {
                left < right
            } as u64
        }
        Op::LessEqual => {
            return if is_signed {
                left as i64 <= right as i64
            } else {
                left <= right
            } as u64
        }
        _ => return has_overflow(op, left, right, size, is_signed) as u64,
    }
}

fn is_test(op: Op) -> bool {
    return op as u32 >= Op::Equal as u32 && op as u32 <= Op::MulOverflow as u32;
}

const SHOWN_CALLS: usize = 24;

unsafe fn enter(instance: u32, frame: *mut u8, result: *mut u8, result_size: u64) {
    let instance_info = instance_with_number(instance);
    if instance_info.code as u64 == 0 {
        make_code(instance);
    }
    let mut own = frame;
    let mut after = frame;
    // References to the temporary values of a constant stay valid
    if instance_info.kind == VALUE {
        own = new_memory(instance_info.frame as u64, 16);
    } else {
        after = frame.add(round_up(instance_info.frame as u64, 16) as usize);
    }
    *call_with_number(RUNNING_COUNT) = Running {
        code: instance_info.code,
        frame: own,
        result,
        result_size,
        instance,
        after,
    };
    RUNNING_COUNT += 1;
    if RUNNING_COUNT > RUNNING_MAX {
        fail_running(b"too many calls inside each other:");
    }
}

// Stop with a message and the last functions that are running, the deepest first
unsafe fn fail_running(message: &[u8]) {
    flush();
    put(message);
    let mut i: usize = 1;
    while i < SHOWN_CALLS && i <= RUNNING_COUNT {
        put(b" ");
        let instance = call_with_number(RUNNING_COUNT - i).instance;
        put(instance_name(instance));
        i += 1;
    }
    put(b"\n");
    flush();
    exit(1);
}

// Run an instance without arguments
unsafe fn run(instance: u32, result: *mut u8, size: u64) {
    let first = RUNNING_COUNT;
    let mut frame = FRAMES;
    if first > 0 {
        // Calls can be in progress, with their arguments after the frame
        frame = call_with_number(first - 1).after.add(FRAME_SPACE);
    }
    enter(instance, frame, result, size);
    while RUNNING_COUNT > first {
        step(call_with_number(RUNNING_COUNT - 1));
    }
}

unsafe fn begin_call(running: &Running, instance: u32, passed: u32) {
    let frame = running.after;
    let result = passed_with_number(passed as usize);
    let mut at = result.size as u64;
    let mut argument = passed + 1;
    loop {
        let one = passed_with_number(argument as usize);
        if one.align == 0 {
            break;
        }
        at = round_up(at, one.align as u64);
        copy_bytes(
            frame.add(at as usize),
            running.frame.add(one.place as usize),
            one.size as u64,
        );
        at += one.size as u64;
        argument += 1;
    }
    enter(
        instance,
        frame,
        running.frame.add(result.place as usize),
        result.size as u64,
    );
}

unsafe fn negate_step(instruction: &Code, frame: *mut u8) {
    if instruction.flag & WITH_FLOAT != 0 {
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
    let bits = size * 8;
    let number = read_number(frame.add(instruction.source as usize), size);
    let target = frame.add(instruction.target as usize);
    // A count is a u32
    match instruction.op {
        Op::CountOnes => write_number(target, count_ones(number), 4),
        Op::LeadingZeros => write_number(target, leading_zeros(number, bits), 4),
        Op::TrailingZeros => {
            let reversed = reverse_bits(number, bits);
            write_number(target, leading_zeros(reversed, bits), 4)
        }
        Op::SwapBytes => write_number(target, swap_bytes(number, size), size),
        _ => write_number(target, reverse_bits(number, bits), size),
    }
}

unsafe fn jump(running: &mut Running, target: u32) {
    let first = instance_with_number(running.instance).code;
    running.code = first.add(target as usize);
}

unsafe fn jump_if_zero(running: &mut Running, value: u8, target: u32) {
    if value == 0 {
        jump(running, target);
    }
}

// Run instructions until a call or a return
unsafe fn step(running: &mut Running) {
    let frame = running.frame;
    loop {
        let instruction = &*running.code;
        running.code = running.code.add(1);
        let size = instruction.size as u64;
        let left = frame.add(instruction.target as usize);
        let right = frame.add(instruction.source as usize);
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let is_wide_unary = size == 16
            && instruction.flag & WITH_FLOAT == 0
            && instruction.op as u32 >= Op::Not as u32
            && instruction.op as u32 <= Op::ReverseBits as u32;
        if is_wide_unary {
            wide_step(instruction, frame);
            continue;
        }
        match instruction.op {
            Op::Number => write_code_number(instruction, frame),
            Op::Copy => copy_bytes(left, right, instruction.other as u64),
            Op::Address => write_number(left, right as u64, 8),
            Op::Load => copy_bytes(
                left,
                read_number(right, 8) as *mut u8,
                instruction.other as u64,
            ),
            Op::Store => copy_bytes(
                read_number(left, 8) as *mut u8,
                right,
                instruction.other as u64,
            ),
            Op::Move => write_number(left, read_number(right, 8) + instruction.other as u64, 8),
            Op::Not => write_number(left, !read_number(right, size), size),
            Op::Negate => negate_step(instruction, frame),
            Op::CountOnes
            | Op::LeadingZeros
            | Op::TrailingZeros
            | Op::SwapBytes
            | Op::ReverseBits => bits_step(instruction, frame),
            Op::Convert => convert_step(instruction, frame),
            Op::Jump => jump(running, instruction.target),
            Op::JumpIfZero => jump_if_zero(running, *right, instruction.target),
            Op::Call => {
                begin_call(running, instruction.target, instruction.source);
                return;
            }
            Op::CallPointer => {
                let address = read_number(left, 8);
                begin_call(running, function_at(address), instruction.source);
                return;
            }
            Op::Function => write_number(left, address_of(instruction.source), 8),
            Op::Memory => write_number(
                left,
                instruction.source as u64 | (instruction.other as u64) << 32,
                8,
            ),
            Op::CopyMemory => copy_bytes(
                read_number(left, 8) as *mut u8,
                read_number(right, 8) as *mut u8,
                read_number(frame.add(instruction.other as usize), 8),
            ),
            Op::SetMemory => set_memory_step(instruction, frame),
            Op::CompareMemory => compare_memory_step(instruction, frame),
            Op::IsConstant => *left = (IN_CONSTANT != 0) as u8,
            Op::LinuxCall => linux_step(instruction, frame),
            Op::NewThread => stop_with_message(b"no threads in the interpreter"),
            Op::ThreadPointer => write_number(left, 0, 8),
            Op::Return => {
                RUNNING_COUNT -= 1;
                copy_bytes(running.result, frame, running.result_size);
                return;
            }
            Op::Stop => {
                flush();
                put_calls();
                stop_with_message(bytes(
                    (instruction.source as u64 | (instruction.other as u64) << 32) as *mut u8,
                    instruction.target as usize,
                ));
            }
            Op::Atomic => atomic_step(instruction, frame),
            Op::CompareExchange => compare_exchange_step(instruction, frame),
            Op::Fence => {}
            _ => compute_step(instruction, frame),
        }
    }
}

unsafe fn write_code_number(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    write_number(
        target,
        instruction.source as u64 | (instruction.other as u64) << 32,
        if size > 8 { 8 } else { size },
    );
    if size == 16 {
        write_number(target.add(8), 0, 8);
    }
}

// Change the size of a number, or change between numbers and floats
unsafe fn convert_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let is_signed = instruction.flag & WITH_SIGN != 0;
    let is_with_float = instruction.flag & WITH_FLOAT != 0 || instruction.other & TO_FLOAT != 0;
    if is_with_float {
        float_convert(instruction, target, source);
        return;
    }
    let number = if is_signed {
        with_sign(read_number(source, size), size)
    } else {
        read_number(source, size)
    };
    let to = instruction.other as u64 & RESULT_SIZE as u64;
    write_number(target, number, if to > 8 { 8 } else { to });
    if to == 16 {
        let high_half = if size == 16 {
            read_number(source.add(8), 8)
        } else {
            let is_below_zero = is_signed && (number as i64) < 0;
            if is_below_zero {
                !0
            } else {
                0
            }
        };
        write_number(target.add(8), high_half, 8);
    }
}

unsafe fn compare_memory_step(instruction: &Code, frame: *mut u8) {
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let left = read_number(source, 8) as *mut u8;
    let right = read_number(source.add(8), 8) as *mut u8;
    let count = read_number(frame.add(instruction.other as usize), 8);
    let mut i: usize = 0;
    while i < count as usize && *left.add(i) == *right.add(i) {
        i += 1;
    }
    let answer: i32 = if i == count as usize {
        0
    } else if *left.add(i) < *right.add(i) {
        -1
    } else {
        1
    };
    write_number(target, answer as u64, 4);
}

unsafe fn linux_step(instruction: &Code, frame: *mut u8) {
    // Its value would depend on the computer that compiles. Most often the constant has failed
    // and wants to write why
    if IN_CONSTANT != 0 {
        fail_running(b"a constant fails or calls Linux in:");
    }
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let arguments = source as *mut u64;
    write_number(
        target,
        syscall(
            *arguments,
            *arguments.add(1),
            *arguments.add(2),
            *arguments.add(3),
            *arguments.add(4),
            *arguments.add(5),
            *arguments.add(6),
        ) as u64,
        8,
    );
}

unsafe fn atomic_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let place = read_number(source, 8) as *mut u8;
    let old = read_number(place, size);
    let given = read_number(frame.add(instruction.other as usize), size);
    write_number(
        place,
        change_number(instruction.flag, old, given, size),
        size,
    );
    write_number(target, old, size);
}

unsafe fn compare_exchange_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let place = read_number(source, 8) as *mut u8;
    let old = read_number(place, size);
    let both = frame.add(instruction.other as usize);
    if old == read_number(both, size) {
        copy_bytes(place, both.add(size as usize), size);
    }
    write_number(target, old, size);
}

unsafe fn set_memory_step(instruction: &Code, frame: *mut u8) {
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let to = read_number(target, 8) as *mut u8;
    let count = read_number(frame.add(instruction.other as usize), 8);
    let mut i: usize = 0;
    while i < count as usize {
        *to.add(i) = *source;
        i += 1;
    }
}

unsafe fn compute_step(instruction: &Code, frame: *mut u8) {
    let size = instruction.size as u64;
    let target = frame.add(instruction.target as usize);
    let source = frame.add(instruction.source as usize);
    let is_signed = instruction.flag & WITH_SIGN != 0;
    if instruction.flag & WITH_FLOAT != 0 {
        float_step(instruction, frame);
        return;
    }
    if size > 8 {
        wide_step(instruction, frame);
        return;
    }
    let mut left = read_number(source, size);
    let mut right = read_number(frame.add(instruction.other as usize), size);
    if is_signed {
        left = with_sign(left, size);
        right = with_sign(right, size);
    }
    write_number(
        target,
        compute(instruction.op, left, right, size, is_signed),
        if is_test(instruction.op) { 1 } else { size },
    );
}

// What an atomic operation writes in place of the old number
fn change_number(how: u8, old: u64, number: u64, size: u64) -> u64 {
    let is_max_or_min = how == FETCH_MAX || how == FETCH_MIN;
    let is_less = if is_max_or_min {
        (with_sign(old, size) as i64) < with_sign(number, size) as i64
    } else {
        old < number
    };
    return match how {
        FETCH_ADD => old + number,
        FETCH_AND => old & number,
        FETCH_OR => old | number,
        FETCH_XOR => old ^ number,
        FETCH_NAND => !(old & number),
        FETCH_MAX | FETCH_UMAX => {
            if is_less {
                number
            } else {
                old
            }
        }
        FETCH_MIN | FETCH_UMIN => {
            if is_less {
                old
            } else {
                number
            }
        }
        _ => number,
    };
}

// The functions that are running, the last one first
unsafe fn put_calls() {
    let mut i = RUNNING_COUNT;
    while i > 0 && i + 16 > RUNNING_COUNT {
        i -= 1;
        let instance = call_with_number(i).instance;
        write(2, instance_name(instance));
        write(2, if i > 0 { b" < " } else { b"\n" });
    }
}

// Addresses of the functions, that are not in the memory of the program. In the program
// that is made, there is a jump at each one

// Instance of each address, and address number + 1 of each instance
static mut STUBS: *mut u32 = 0 as *mut u32;
static mut STUBS_COUNT: u32 = 0;
static mut FUNCTION_STUBS: *mut u32 = 0 as *mut u32;

unsafe fn instance_of_stub(stub: u32) -> u32 {
    return *STUBS.add(stub as usize);
}

unsafe fn set_instance_of_stub(stub: u32, value: u32) {
    *STUBS.add(stub as usize) = value;
}

unsafe fn address_of(instance: u32) -> u64 {
    let stub = FUNCTION_STUBS.add(instance as usize);
    if *stub == 0 {
        set_instance_of_stub(STUBS_COUNT, instance);
        STUBS_COUNT += 1;
        *stub = STUBS_COUNT;
    }
    return PROGRAM_START + (*stub as u64 - 1) * 16;
}

unsafe fn function_at(address: u64) -> u32 {
    let slot = (address - PROGRAM_START) / 16;
    let is_wrong = address < PROGRAM_START || slot >= STUBS_COUNT as u64 || address & 15 != 0;
    if is_wrong {
        stop_with_message(b"call of an address that is not a function");
    }
    return instance_of_stub(slot as u32);
}

unsafe fn instance_name<'a>(instance: u32) -> &'a [u8] {
    let instance_info = instance_with_number(instance);
    if instance_info.kind == DROP {
        return b"drop";
    }
    let is_shim = instance_info.kind == SHIM || instance_info.kind == POINTER_SHIM;
    if is_shim {
        return b"shim";
    }
    return if instance_info.kind == CLOSURE {
        b"closure"
    } else {
        tree_name(instance_info.item)
    };
}
