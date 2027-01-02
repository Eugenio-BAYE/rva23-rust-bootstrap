// Copyright (C) 2026 Eugenio BAYE

// Intermediate code. Each function has a frame of bytes for its variables, and the
// instructions read and write places of this frame
//
// This code is between Rust and RISC-V. It does not depend on the processor, and it runs
// in two ways: interpreter.rs runs one instruction at a time, for the constants of a program
// and for the tests, and machine.rs changes the same code to RISC-V instructions. The tests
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
// Flag of an Op::Load for read_volatile: the read happens even if nothing uses the value
const MUST_STAY: u8 = 1;

#[derive(Clone, Copy)]
struct Code {
    op: Op,
    size: u8,
    flag: u8,
    target: u32,
    source: u32,
    other: u32,
}

// `source` has the low 32 bits of the number, and `other` the high ones
fn number_in_two_halves(instruction: &Code) -> u64 {
    return (instruction.source as u64) | ((instruction.other as u64) << 32);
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
// The instances are in many lists, to find one without looking at all the others. A calculation
// with its numbers gives its list, and INSTANCE_FIRST has the first instance of each one
const INSTANCE_LISTS: usize = 0x100000;
static mut INSTANCE_FIRST: *mut u32 = 0 as *mut u32;

unsafe fn instance_with_number<'a>(number: u32) -> &'a mut Instance {
    return &mut *INSTANCES.add(number as usize);
}

/// Gives the number of an instance, and makes it the first time.
///
/// `double::<u8>` and `double::<u32>` are two instances: the same item, with other arguments.
unsafe fn instance(kind: u32, item: u32, arguments: u32) -> u32 {
    let list_number = (item * 31 + arguments) as usize % INSTANCE_LISTS;
    let first_of_list = INSTANCE_FIRST.add(list_number);
    let mut known_instance = *first_of_list;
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
        next: *first_of_list,
        code: 0 as *mut Code,
        code_count: 0,
        frame: 0,
        arguments_end: 0,
    };
    *first_of_list = INSTANCES_COUNT;
    return INSTANCES_COUNT;
}

// Memory of the program that is run: constants, texts

static mut MEMORY: *mut u8 = 0 as *mut u8;
static mut MEMORY_SIZE: u64 = 0;

// The addresses of the texts and of the constants are the same in the program that is
// made, so it cannot be at the place of rust2 itself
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
    // rust2 can itself be a program that rust2 made. Then it is at the first place
    let own_address = &raw mut MEMORY_SIZE as u64;
    let is_first_place_used = FIRST_PROGRAM <= own_address && own_address < SECOND_PROGRAM;
    PROGRAM_START = if is_first_place_used || is_second {
        SECOND_PROGRAM
    } else {
        FIRST_PROGRAM
    };
    // At this address only, and like in reserve
    let wanted_address = PROGRAM_START + MEMORY_PLACE;
    let size = FRAMES_PLACE - MEMORY_PLACE + TABLE_SIZE;
    let address = syscall(
        LINUX_MMAP,
        wanted_address,
        size,
        READ_WRITE,
        NEW_MEMORY | ONLY_HERE,
        NO_FILE,
        0,
    ) as u64;
    if address != wanted_address {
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

// The two places can have common bytes, so the direction of the copy matters: a byte must be read
// before another one is written over it
unsafe fn copy_bytes(target: *mut u8, source: *mut u8, size: u64) {
    let has_aligned_places = ((target as u64) | (source as u64)) & 7 == 0;
    if size == 8 && has_aligned_places {
        *(target as *mut u64) = *(source as *mut u64);
        return;
    }
    let mut i: usize = 0;
    let is_target_before = target as u64 <= source as u64;
    if is_target_before {
        while i < size as usize {
            *target.add(i) = *source.add(i);
            i += 1;
        }
        return;
    }
    i = size as usize;
    while i > 0 {
        i -= 1;
        *target.add(i) = *source.add(i);
    }
}

// The number of `size` bytes at an address, without sign. A longer one gives its first 8 bytes
unsafe fn read_number(place: *mut u8, size: u64) -> u64 {
    let mut number: u64 = 0;
    let read_size = if size > 8 { 8 } else { size };
    copy_bytes(&raw mut number as *mut u8, place, read_size);
    return number;
}

unsafe fn write_number(place: *mut u8, number: u64, size: u64) {
    let mut value = number;
    copy_bytes(place, &raw mut value as *mut u8, size);
}

fn is_test(op: Op) -> bool {
    return Op::Equal as u32 <= op as u32 && op as u32 <= Op::MulOverflow as u32;
}

// Addresses of the functions, that are not in the memory of the program. In the program
// that is made, there is a jump at each one

// Instance of each address, and address number + 1 of each instance, or 0 if it has no address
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
    let stub_number = *stub as u64 - 1;
    return PROGRAM_START + stub_number * STUB_SIZE;
}

unsafe fn function_at(address: u64) -> u32 {
    let distance = address - PROGRAM_START;
    let stub_number = distance / STUB_SIZE;
    let is_stub =
        PROGRAM_START <= address && stub_number < STUBS_COUNT as u64 && distance % STUB_SIZE == 0;
    if !is_stub {
        stop_with_message(b"call of an address that is not a function");
    }
    return instance_of_stub(stub_number as u32);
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
    if instance_info.kind == CLOSURE {
        return b"closure";
    }
    return tree_name(instance_info.item);
}
