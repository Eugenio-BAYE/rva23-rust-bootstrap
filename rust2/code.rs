// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Intermediate code. Each function has a frame of bytes for its variables, and the
// instructions read and write places of this frame
//
// This code is between Rust and RISC-V. It does not depend on the processor, and it runs
// in two ways: step() runs one instruction at a time, for the constants of a program and
// for the tests, and machine.rs changes the same code to RISC-V instructions. The tests
// compare both. a, b and c are places in the frame if the comment does not say more

#[derive(Clone, Copy, PartialEq)]
enum Op {
    // a = the number in b and c
    Number,
    // a = b, c bytes
    Copy,
    // a = address of b in the frame
    Address,
    // a = the c bytes at the address in b
    Load,
    // The c bytes at the address in a = b
    Store,
    // a = b + the number c, for an address
    Move,
    // a = b op c. With WITH_FLOAT the numbers are floats, with WITH_SIGN they have a sign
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
    // a = 1 if the result does not fit
    AddOverflow,
    SubOverflow,
    MulOverflow,
    // a = op b
    Not,
    Negate,
    CountOnes,
    LeadingZeros,
    TrailingZeros,
    SwapBytes,
    ReverseBits,
    // a = b with another size or kind. c is the new size, with TO_SIGNED and TO_FLOAT
    Convert,
    // Only for floats: square root of b, b without decimals (c is TO_FLOOR...), and
    // x * y + z with the 3 numbers at b
    Root,
    Round,
    MulAdd,
    // a is the number of a label, then the place of the instruction
    Jump,
    // Jump if the byte b is 0
    JumpIfZero,
    // a is an instance, or the place of a function pointer. b is in PASSED
    Call,
    CallPointer,
    // a = the address of the instance b
    Function,
    // a = the address of the memory in b and c
    Memory,
    // Copy c bytes from the address b to the address a. All are places in the frame
    CopyMemory,
    // Write c times the byte b at the address a
    SetMemory,
    // a = -1, 0 or 1. b and b + 8 are the addresses, c the place of the size
    CompareMemory,
    // a = 1 when a constant is computed
    IsConstant,
    // Linux call. a = result, b = place of 7 numbers
    LinuxCall,
    // a = old value of c.size bytes at the address in b, flag says how c changes it
    Atomic,
    // a = old value at the address in b. If it is the one in c, it becomes the next one
    // after c
    CompareExchange,
    Fence,
    Return,
    // This place is never reached. b and c are the text to print
    Stop,
}

const WITH_SIGN: u8 = 1;
const WITH_FLOAT: u8 = 2;
// Part of c with the size of the result, in a conversion
const RESULT_SIZE: u32 = 255;
const TO_SIGNED: u32 = 0x100;
const TO_FLOAT: u32 = 0x200;

struct Code {
    op: Op,
    size: u8,
    flag: u8,
    a: u32,
    b: u32,
    c: u32,
}

// Result, then arguments of a call. align is 0 after the last one
struct Passed {
    place: u32,
    size: u32,
    align: u32,
}

static mut PASSED: *mut Passed = 0 as *mut Passed;
static mut PASSED_COUNT: u32 = 0;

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

unsafe fn instance(kind: u32, item: u32, arguments: u32) -> u32 {
    let list = INSTANCE_FIRST.add((item * 31 + arguments) as usize % INSTANCE_LISTS);
    let mut n = *list;
    while n != 0 {
        let i = &*INSTANCES.add(n as usize);
        let is_same = i.kind == kind && i.item == item && i.arguments == arguments;
        if is_same {
            return n;
        }
        n = i.next;
    }
    INSTANCES_COUNT += 1;
    *INSTANCES.add(INSTANCES_COUNT as usize) = Instance {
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
// frames of the interpreter
const TEXT_PLACE: u64 = 0x10000000;
const MEMORY_PLACE: u64 = 0x100000000;
const FRAMES_PLACE: u64 = 0x200000000;
static mut PROGRAM_START: u64 = 0;

// Before the other areas, that Linux could put there. The frames of the interpreter are
// after, to have the same addresses each time
unsafe fn init_program_memory(is_second: bool) {
    let own = &raw mut MEMORY_SIZE as u64;
    let is_mine = own >= FIRST_PROGRAM && own < SECOND_PROGRAM;
    PROGRAM_START = if is_mine || is_second {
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
        stop(b"the memory of the program is not free");
    }
    MEMORY = address as *mut u8;
    FRAMES = (PROGRAM_START + FRAMES_PLACE) as *mut u8;
}

unsafe fn new_memory(size: u64, align: u64) -> *mut u8 {
    MEMORY_SIZE = round_up(MEMORY_SIZE, align);
    let m = MEMORY.add(MEMORY_SIZE as usize);
    // Two values never have the same address
    MEMORY_SIZE += if size == 0 { 1 } else { size };
    return m;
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

unsafe fn init_code() {
    PASSED = reserve() as *mut Passed;
    FILE_NAMES = reserve() as *mut u64;
    CALL_PLACES = reserve() as *mut u64;
    TRACKED = reserve();
    FILE_LINES = reserve() as *mut *mut u32;
    FILE_LINES_COUNT = reserve() as *mut u32;
    LINE_STARTS = reserve() as *mut u32;
    INSTANCES = reserve() as *mut Instance;
    INSTANCE_FIRST = reserve() as *mut u32;
    FUNCTION_STUBS = reserve() as *mut u32;
    STUBS = reserve() as *mut u32;
    RUNNING = reserve() as *mut Running;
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
unsafe fn read_number(p: *mut u8, size: u64) -> u64 {
    let mut n: u64 = 0;
    copy_bytes(&raw mut n as *mut u8, p, if size > 8 { 8 } else { size });
    return n;
}

fn with_sign(n: u64, size: u64) -> u64 {
    if size >= 8 {
        return n;
    }
    let shift = 64 - size * 8;
    return ((n << shift) as i64 >> shift) as u64;
}

unsafe fn write_number(p: *mut u8, n: u64, size: u64) {
    let mut value = n;
    copy_bytes(p, &raw mut value as *mut u8, size);
}

fn cut(n: u64, size: u64) -> u64 {
    return if size >= 8 {
        n
    } else {
        n & (1 << size * 8) - 1
    };
}

fn count_ones(n: u64) -> u64 {
    let mut left = n;
    let mut count: u64 = 0;
    while left != 0 {
        left = left & left - 1;
        count += 1;
    }
    return count;
}

fn leading_zeros(n: u64, bits: u64) -> u64 {
    let mut count: u64 = 0;
    while count < bits && n >> bits - 1 - count & 1 == 0 {
        count += 1;
    }
    return count;
}

fn swap_bytes(n: u64, size: u64) -> u64 {
    let mut left = n;
    let mut out: u64 = 0;
    let mut i: u64 = 0;
    while i < size {
        out = out << 8 | left & 255;
        left = left >> 8;
        i += 1;
    }
    return out;
}

fn reverse_bits(n: u64, bits: u64) -> u64 {
    let mut out: u64 = 0;
    let mut i: u64 = 0;
    while i < bits {
        out = out << 1 | n >> i & 1;
        i += 1;
    }
    return out;
}

// High half of a product
fn high_product(a: u64, b: u64) -> u64 {
    let low = (a & 0xffffffff) * (b & 0xffffffff);
    let one = (a >> 32) * (b & 0xffffffff) + (low >> 32);
    let two = (a & 0xffffffff) * (b >> 32) + (one & 0xffffffff);
    return (a >> 32) * (b >> 32) + (one >> 32) + (two >> 32);
}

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

unsafe fn compute(op: Op, left: u64, right: u64, size: u64, is_signed: bool) -> u64 {
    match op {
        Op::Add => return left + right,
        Op::Sub => return left - right,
        Op::Mul => return left * right,
        Op::Div | Op::Rem => {
            if right == 0 {
                stop(b"division by 0");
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

unsafe fn enter(n: u32, frame: *mut u8, result: *mut u8, result_size: u64) {
    let i = &*INSTANCES.add(n as usize);
    if i.code as u64 == 0 {
        make_code(n);
    }
    let mut own = frame;
    let mut after = frame;
    // References to the temporary values of a constant stay valid
    if i.kind == VALUE {
        own = new_memory(i.frame as u64, 16);
    } else {
        after = frame.add(round_up(i.frame as u64, 16) as usize);
    }
    *RUNNING.add(RUNNING_COUNT) = Running {
        code: i.code,
        frame: own,
        result,
        result_size,
        instance: n,
        after,
    };
    RUNNING_COUNT += 1;
    if RUNNING_COUNT > RUNNING_MAX {
        too_many_calls();
    }
}

unsafe fn too_many_calls() {
    flush();
    put(b"too many calls inside each other:");
    let mut i: usize = 1;
    while i < 10 {
        put(b" ");
        put(instance_name((*RUNNING.add(RUNNING_COUNT - i)).instance));
        i += 1;
    }
    put(b"\n");
    flush();
    exit(1);
}

// Run an instance without arguments
unsafe fn run(n: u32, result: *mut u8, size: u64) {
    let first = RUNNING_COUNT;
    let mut frame = FRAMES;
    if first > 0 {
        // Calls can be in progress, with their arguments after the frame
        frame = (*RUNNING.add(first - 1)).after.add(FRAME_SPACE);
    }
    enter(n, frame, result, size);
    while RUNNING_COUNT > first {
        step(&mut *RUNNING.add(RUNNING_COUNT - 1));
    }
}

unsafe fn begin_call(r: &Running, n: u32, passed: u32) {
    let frame = r.after;
    let result = &*PASSED.add(passed as usize);
    let mut at = result.size as u64;
    let mut p = passed + 1;
    loop {
        let one = &*PASSED.add(p as usize);
        if one.align == 0 {
            break;
        }
        at = round_up(at, one.align as u64);
        copy_bytes(
            frame.add(at as usize),
            r.frame.add(one.place as usize),
            one.size as u64,
        );
        at += one.size as u64;
        p += 1;
    }
    enter(
        n,
        frame,
        r.frame.add(result.place as usize),
        result.size as u64,
    );
}

// Run instructions until a call or a return
unsafe fn step(running: &mut Running) {
    let frame = running.frame;
    loop {
        let instruction = &*running.code;
        running.code = running.code.add(1);
        let size = instruction.size as u64;
        let left = frame.add(instruction.a as usize);
        let right = frame.add(instruction.b as usize);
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
            Op::Copy => copy_bytes(left, right, instruction.c as u64),
            Op::Address => write_number(left, right as u64, 8),
            Op::Load => copy_bytes(left, read_number(right, 8) as *mut u8, instruction.c as u64),
            Op::Store => copy_bytes(read_number(left, 8) as *mut u8, right, instruction.c as u64),
            Op::Move => write_number(left, read_number(right, 8) + instruction.c as u64, 8),
            Op::Not => write_number(left, !read_number(right, size), size),
            Op::Negate => {
                if instruction.flag & WITH_FLOAT != 0 {
                    float_step(instruction, frame);
                } else {
                    write_number(left, 0 - read_number(right, size), size);
                }
            }
            Op::CountOnes => write_number(left, count_ones(read_number(right, size)), 4),
            Op::LeadingZeros => {
                write_number(left, leading_zeros(read_number(right, size), size * 8), 4)
            }
            Op::TrailingZeros => write_number(
                left,
                leading_zeros(reverse_bits(read_number(right, size), size * 8), size * 8),
                4,
            ),
            Op::SwapBytes => write_number(left, swap_bytes(read_number(right, size), size), size),
            Op::ReverseBits => {
                write_number(left, reverse_bits(read_number(right, size), size * 8), size)
            }
            Op::Convert => convert_step(instruction, frame),
            Op::Jump => {
                running.code = (*INSTANCES.add(running.instance as usize))
                    .code
                    .add(instruction.a as usize)
            }
            Op::JumpIfZero => {
                if *right == 0 {
                    running.code = (*INSTANCES.add(running.instance as usize))
                        .code
                        .add(instruction.a as usize);
                }
            }
            Op::Call => {
                begin_call(running, instruction.a, instruction.b);
                return;
            }
            Op::CallPointer => {
                begin_call(running, function_at(read_number(left, 8)), instruction.b);
                return;
            }
            Op::Function => write_number(left, address_of(instruction.b), 8),
            Op::Memory => {
                write_number(left, instruction.b as u64 | (instruction.c as u64) << 32, 8)
            }
            Op::CopyMemory => copy_bytes(
                read_number(left, 8) as *mut u8,
                read_number(right, 8) as *mut u8,
                read_number(frame.add(instruction.c as usize), 8),
            ),
            Op::SetMemory => set_memory_step(instruction, frame),
            Op::CompareMemory => compare_memory_step(instruction, frame),
            Op::IsConstant => *left = (IN_CONSTANT != 0) as u8,
            Op::LinuxCall => linux_step(instruction, frame),
            Op::Return => {
                RUNNING_COUNT -= 1;
                copy_bytes(running.result, frame, running.result_size);
                return;
            }
            Op::Stop => {
                flush();
                put_calls();
                stop(bytes(
                    (instruction.b as u64 | (instruction.c as u64) << 32) as *mut u8,
                    instruction.a as usize,
                ));
            }
            Op::Atomic => atomic_step(instruction, frame),
            Op::CompareExchange => compare_exchange_step(instruction, frame),
            Op::Fence => {}
            _ => compute_step(instruction, frame),
        }
    }
}

unsafe fn write_code_number(c: &Code, frame: *mut u8) {
    let size = c.size as u64;
    let a = frame.add(c.a as usize);
    write_number(
        a,
        c.b as u64 | (c.c as u64) << 32,
        if size > 8 { 8 } else { size },
    );
    if size == 16 {
        write_number(a.add(8), 0, 8);
    }
}

unsafe fn convert_step(c: &Code, frame: *mut u8) {
    let size = c.size as u64;
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let is_signed = c.flag & WITH_SIGN != 0;
    let is_with_float = c.flag & WITH_FLOAT != 0 || c.c & TO_FLOAT != 0;
    if is_with_float {
        float_convert(c, a, b);
        return;
    }
    let n = if is_signed {
        with_sign(read_number(b, size), size)
    } else {
        read_number(b, size)
    };
    let to = c.c as u64 & RESULT_SIZE as u64;
    write_number(a, n, if to > 8 { 8 } else { to });
    if to == 16 {
        write_number(
            a.add(8),
            if size == 16 {
                read_number(b.add(8), 8)
            } else {
                let is_below_zero = is_signed && (n as i64) < 0;
                if is_below_zero {
                    !0
                } else {
                    0
                }
            },
            8,
        );
    }
}

unsafe fn compare_memory_step(c: &Code, frame: *mut u8) {
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let x = read_number(b, 8) as *mut u8;
    let y = read_number(b.add(8), 8) as *mut u8;
    let count = read_number(frame.add(c.c as usize), 8);
    let mut i: usize = 0;
    while i < count as usize && *x.add(i) == *y.add(i) {
        i += 1;
    }
    let answer: i32 = if i == count as usize {
        0
    } else {
        if *x.add(i) < *y.add(i) {
            -1
        } else {
            1
        }
    };
    write_number(a, answer as u64, 4);
}

unsafe fn linux_step(c: &Code, frame: *mut u8) {
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let n = b as *mut u64;
    write_number(
        a,
        syscall(
            *n,
            *n.add(1),
            *n.add(2),
            *n.add(3),
            *n.add(4),
            *n.add(5),
            *n.add(6),
        ) as u64,
        8,
    );
}

unsafe fn atomic_step(c: &Code, frame: *mut u8) {
    let size = c.size as u64;
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let p = read_number(b, 8) as *mut u8;
    let old = read_number(p, size);
    write_number(
        p,
        change_number(
            c.flag,
            old,
            read_number(frame.add(c.c as usize), size),
            size,
        ),
        size,
    );
    write_number(a, old, size);
}

unsafe fn compare_exchange_step(c: &Code, frame: *mut u8) {
    let size = c.size as u64;
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let p = read_number(b, 8) as *mut u8;
    let old = read_number(p, size);
    let both = frame.add(c.c as usize);
    if old == read_number(both, size) {
        copy_bytes(p, both.add(size as usize), size);
    }
    write_number(a, old, size);
}

unsafe fn set_memory_step(c: &Code, frame: *mut u8) {
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let to = read_number(a, 8) as *mut u8;
    let count = read_number(frame.add(c.c as usize), 8);
    let mut i: usize = 0;
    while i < count as usize {
        *to.add(i) = *b;
        i += 1;
    }
}

unsafe fn compute_step(c: &Code, frame: *mut u8) {
    let size = c.size as u64;
    let a = frame.add(c.a as usize);
    let b = frame.add(c.b as usize);
    let is_signed = c.flag & WITH_SIGN != 0;
    if c.flag & WITH_FLOAT != 0 {
        float_step(c, frame);
        return;
    }
    if size > 8 {
        wide_step(c, frame);
        return;
    }
    let mut x = read_number(b, size);
    let mut y = read_number(frame.add(c.c as usize), size);
    if is_signed {
        x = with_sign(x, size);
        y = with_sign(y, size);
    }
    write_number(
        a,
        compute(c.op, x, y, size, is_signed),
        if is_test(c.op) { 1 } else { size },
    );
}

fn change_number(how: u8, old: u64, n: u64, size: u64) -> u64 {
    let is_less = if how == FETCH_MAX || how == FETCH_MIN {
        (with_sign(old, size) as i64) < with_sign(n, size) as i64
    } else {
        old < n
    };
    return match how {
        FETCH_ADD => old + n,
        FETCH_AND => old & n,
        FETCH_OR => old | n,
        FETCH_XOR => old ^ n,
        FETCH_NAND => !(old & n),
        FETCH_MAX | FETCH_UMAX => {
            if is_less {
                n
            } else {
                old
            }
        }
        FETCH_MIN | FETCH_UMIN => {
            if is_less {
                old
            } else {
                n
            }
        }
        _ => n,
    };
}

// The functions that are running, the last one first
unsafe fn put_calls() {
    let mut i = RUNNING_COUNT;
    while i > 0 && i + 16 > RUNNING_COUNT {
        i -= 1;
        write(2, instance_name((*RUNNING.add(i)).instance));
        write(2, if i > 0 { b" < " } else { b"\n" });
    }
}

// Addresses of the functions, that are not in the memory of the program. In the program
// that is made, there is a jump at each one

// Instance of each address, and address number + 1 of each instance
static mut STUBS: *mut u32 = 0 as *mut u32;
static mut STUBS_COUNT: u32 = 0;
static mut FUNCTION_STUBS: *mut u32 = 0 as *mut u32;

unsafe fn address_of(n: u32) -> u64 {
    let stub = FUNCTION_STUBS.add(n as usize);
    if *stub == 0 {
        *STUBS.add(STUBS_COUNT as usize) = n;
        STUBS_COUNT += 1;
        *stub = STUBS_COUNT;
    }
    return PROGRAM_START + (*stub as u64 - 1) * 16;
}

unsafe fn function_at(address: u64) -> u32 {
    let n = (address - PROGRAM_START) / 16;
    let is_wrong = address < PROGRAM_START || n >= STUBS_COUNT as u64 || address & 15 != 0;
    if is_wrong {
        stop(b"call of an address that is not a function");
    }
    return *STUBS.add(n as usize);
}

unsafe fn instance_name<'a>(n: u32) -> &'a [u8] {
    let i = &*INSTANCES.add(n as usize);
    if i.kind == DROP {
        return b"drop";
    }
    let is_shim = i.kind == SHIM || i.kind == POINTER_SHIM;
    if is_shim {
        return b"shim";
    }
    return if i.kind == CLOSURE {
        b"closure"
    } else {
        name_text(tree(i.item).value)
    };
}
