// Copyright (C) 2026 Eugenio BAYE

// What the registers contain, to not read the same place of the frame again.
//
// machine.rs writes most results in the frame, and an instruction just after often reads them. For
// "b = a + 1, c = b * 2", without this file:
//     sd a2, 40(sp)     write b
//     ld a0, 40(sp)     read b, but a2 still has it
// Here the second instruction becomes "mv a0, a2". If a0 already has the value, there is no
// instruction at all.
//
// All the writes stay, so the frame is always right, and it is never wrong to forget something.
// A register is forgotten when it changes, and a place when it is written. All are forgotten
// after a call, and where a jump can arrive: the registers can come from another path there.
// A write with an address that is not sp can change any place, so all the places are forgotten.

// If the register is read again, it gives the same number as this load from sp
struct KnownPlace {
    register: u32,
    // Bytes from sp
    distance: i64,
    // LB, LHU, LD...
    load: u32,
}

const KNOWN_PLACES_MAX: usize = 32;
const NO_REGISTER: u32 = 32;
static mut KNOWN_PLACES: *mut KnownPlace = 0 as *mut KnownPlace;
static mut KNOWN_PLACES_COUNT: usize = 0;

unsafe fn known_place<'a>(number: usize) -> &'a mut KnownPlace {
    return &mut *KNOWN_PLACES.add(number);
}

// The number in each register is equal to its last bytes, without a sign or with a sign: how many
// bytes. For 200 it is 1 without a sign, and 2 with a sign
static mut UNSIGNED_SIZE: [u8; 32] = [8; 32];
static mut SIGNED_SIZE: [u8; 32] = [8; 32];

// True in the code that only runs if the function jumps: the known places are for the other path
static mut IS_LEAVING: bool = false;

// Fields of an instruction

const OPERATION_BITS: u32 = 0x7f;
const LOAD: u32 = 0x3;
const STORE: u32 = 0x23;
const BRANCH: u32 = 0x63;
const WITH_NUMBER: u32 = 0x13;
const WITH_NUMBER_32: u32 = 0x1b;
const WITH_REGISTERS: u32 = 0x33;
const WITH_REGISTERS_32: u32 = 0x3b;
// The operation and the 3 bits that choose between LB, LHU, LD...
const CODE_BITS: u32 = 0x707f;
// The same for an instruction with two registers, that uses 7 more bits
const FULL_CODE_BITS: u32 = 0xfe00707f;
const NO_SIGN: u32 = 0x4000;
const SIZE_BITS: u32 = 0x3000;
const REGISTER_MASK: u32 = 31;

fn target_register(bits: u32) -> u32 {
    return (bits >> TO_REGISTER_BIT) & REGISTER_MASK;
}

fn first_register(bits: u32) -> u32 {
    return (bits >> FIRST_REGISTER_BIT) & REGISTER_MASK;
}

fn second_register(bits: u32) -> u32 {
    return (bits >> SECOND_REGISTER_BIT) & REGISTER_MASK;
}

fn number_of_instruction(bits: u32) -> i64 {
    return ((bits as i32) >> NUMBER_BIT) as i64;
}

// Bytes from sp in a store: the number is in two parts
fn store_distance(bits: u32) -> i64 {
    let high_part = ((bits as i32) >> 25) << 5;
    let low_part = target_register(bits);
    return (high_part as i64) | (low_part as i64);
}

// Bytes that a load or a store reads or writes: 1, 2, 4 or 8
fn access_size(bits: u32) -> i64 {
    let size_bits = (bits & SIZE_BITS) >> 12;
    return 1 << size_bits;
}

// Forget

unsafe fn forget_places() {
    KNOWN_PLACES_COUNT = 0;
}

unsafe fn forget_registers() {
    forget_places();
    let mut register: usize = 0;
    while register < 32 {
        UNSIGNED_SIZE[register] = 8;
        SIGNED_SIZE[register] = 8;
        register += 1;
    }
}

// A jump arrives here
unsafe fn note_arrival() {
    if !IS_LEAVING {
        forget_registers();
    }
}

// The last known place takes its position in the list
unsafe fn forget_known_place(i: usize) {
    KNOWN_PLACES_COUNT -= 1;
    let last = known_place(KNOWN_PLACES_COUNT);
    *known_place(i) = KnownPlace {
        register: last.register,
        distance: last.distance,
        load: last.load,
    };
}

unsafe fn forget_register(register: u32) {
    let mut i = KNOWN_PLACES_COUNT;
    while i > 0 {
        i -= 1;
        if known_place(i).register == register {
            forget_known_place(i);
        }
    }
    UNSIGNED_SIZE[register as usize] = 8;
    SIGNED_SIZE[register as usize] = 8;
}

unsafe fn forget_bytes(distance: i64, size: i64) {
    let mut i = KNOWN_PLACES_COUNT;
    while i > 0 {
        i -= 1;
        let known = known_place(i);
        let end = distance + size;
        let known_end = known.distance + access_size(known.load);
        let is_touched = known.distance < end && distance < known_end;
        if is_touched {
            forget_known_place(i);
        }
    }
}

// Remember

unsafe fn remember_place(register: u32, distance: i64, load: u32) {
    if KNOWN_PLACES_COUNT == KNOWN_PLACES_MAX {
        return;
    }
    *known_place(KNOWN_PLACES_COUNT) = KnownPlace {
        register,
        distance,
        load,
    };
    KNOWN_PLACES_COUNT += 1;
}

unsafe fn register_with_place(distance: i64, load: u32, wanted_register: u32) -> u32 {
    let mut found = NO_REGISTER;
    let mut i: usize = 0;
    while i < KNOWN_PLACES_COUNT {
        let known = known_place(i);
        let is_same_load = known.distance == distance && known.load == load;
        if is_same_load {
            if known.register == wanted_register {
                return wanted_register;
            }
            found = known.register;
        }
        i += 1;
    }
    return found;
}

unsafe fn remember_sizes(register: u32, unsigned_size: u8, signed_size: u8) {
    UNSIGNED_SIZE[register as usize] = unsigned_size;
    SIGNED_SIZE[register as usize] = signed_size;
}

// A number without a sign needs a longer size to have a sign: 200 is a u8, but not an i8
fn size_with_sign(unsigned_size: u8) -> u8 {
    if unsigned_size == 8 {
        return 8;
    }
    return unsigned_size * 2;
}

unsafe fn note_load(bits: u32) {
    let register = target_register(bits);
    let size = access_size(bits) as u8;
    let base = first_register(bits);
    forget_register(register);
    let has_no_sign = (bits & NO_SIGN) != 0;
    if has_no_sign {
        remember_sizes(register, size, size_with_sign(size));
    } else {
        remember_sizes(register, 8, size);
    }
    if base == SP {
        remember_place(register, number_of_instruction(bits), bits & CODE_BITS);
    }
}

unsafe fn note_store(bits: u32) {
    if first_register(bits) != SP {
        forget_places();
        return;
    }
    let register = second_register(bits);
    let distance = store_distance(bits);
    let size = access_size(bits);
    forget_bytes(distance, size);
    if register == ZERO {
        return;
    }
    // LB, LH, LW or LD: the size has the same bits in a store
    let load = LOAD | (bits & SIZE_BITS);
    if size == 8 {
        remember_place(register, distance, LD);
        return;
    }
    if UNSIGNED_SIZE[register as usize] as i64 <= size {
        remember_place(register, distance, load | NO_SIGN);
    }
    if SIGNED_SIZE[register as usize] as i64 <= size {
        remember_place(register, distance, load);
    }
}

// The two registers now have the same number
unsafe fn note_move(to_register: u32, from_register: u32) {
    if to_register == from_register {
        return;
    }
    forget_register(to_register);
    let count = KNOWN_PLACES_COUNT;
    let mut i: usize = 0;
    while i < count {
        let known = known_place(i);
        if known.register == from_register {
            remember_place(to_register, known.distance, known.load);
        }
        i += 1;
    }
    remember_sizes(
        to_register,
        UNSIGNED_SIZE[from_register as usize],
        SIGNED_SIZE[from_register as usize],
    );
}

fn larger_size(left: u8, right: u8) -> u8 {
    if left > right {
        return left;
    }
    return right;
}

/// Notes what is known about the result of an instruction that does not use the memory.
///
/// After `mv a1, a0`, a1 has the same known places as a0. After `sltu a2, a0, a1`, a2 is 0 or 1,
/// so one byte is enough for it.
unsafe fn note_compute(bits: u32) {
    let register = target_register(bits);
    if register == SP {
        forget_registers();
        return;
    }
    let first_register = first_register(bits);
    let number = number_of_instruction(bits);
    let code = bits & CODE_BITS;
    let is_move = code == ADDI && number == 0 && first_register != ZERO;
    if is_move {
        note_move(register, first_register);
        return;
    }
    let first = first_register as usize;
    let first_unsigned = UNSIGNED_SIZE[first];
    let first_signed = SIGNED_SIZE[first];
    let second = second_register(bits) as usize;
    let second_unsigned = UNSIGNED_SIZE[second];
    let second_signed = SIGNED_SIZE[second];
    forget_register(register);
    let full_code = bits & FULL_CODE_BITS;
    let is_load_of_number = code == ADDI && first_register == ZERO;
    let is_small_number = is_load_of_number && 0 <= number && number < 128;
    let is_comparison = code == SLTIU || full_code == SLT || full_code == SLTU;
    if is_small_number || is_comparison {
        remember_sizes(register, 1, 1);
        return;
    }
    let is_not = code == XORI && number == 1;
    if is_not {
        remember_sizes(register, first_unsigned, first_signed);
        return;
    }
    let operation = bits & OPERATION_BITS;
    let has_32_bit_result =
        operation == WITH_NUMBER_32 || operation == WITH_REGISTERS_32 || operation == LUI;
    if has_32_bit_result {
        remember_sizes(register, 8, 4);
        return;
    }
    let is_bitwise = full_code == AND || full_code == OR || full_code == XOR;
    if is_bitwise {
        remember_sizes(
            register,
            larger_size(first_unsigned, second_unsigned),
            larger_size(first_signed, second_signed),
        );
    }
}

/// Changes what is known about the registers and the frame, after each instruction.
///
/// After `sd a0, 16(sp)`, the 8 bytes at sp + 16 are known to be in a0.
unsafe fn note_instruction(bits: u32) {
    if IS_LEAVING {
        return;
    }
    match bits & OPERATION_BITS {
        LOAD => note_load(bits),
        STORE => note_store(bits),
        BRANCH => {}
        WITH_NUMBER | WITH_NUMBER_32 | WITH_REGISTERS | WITH_REGISTERS_32 | LUI | AUIPC => {
            note_compute(bits)
        }
        FLOAT_STORE => {
            forget_places();
        }
        // It only changes a float register, but a load of vectors has the same bits
        FLOAT_LOAD => {}
        _ => forget_registers(),
    }
}

/// Avoids an instruction that reads the memory, if a register already has the value.
///
/// ```text
/// sd a0, 16(sp)
/// ld a1, 16(sp)    a0 still has this value, so this becomes: mv a1, a0
/// ```
///
/// It returns false if the instruction is still necessary.
unsafe fn reuse_value_in_register(bits: u32) -> bool {
    let is_load_from_frame = (bits & OPERATION_BITS) == LOAD && first_register(bits) == SP;
    if !is_load_from_frame || IS_LEAVING {
        return false;
    }
    let wanted_register = target_register(bits);
    let distance = number_of_instruction(bits);
    let load = bits & CODE_BITS;
    let register = register_with_place(distance, load, wanted_register);
    if register == NO_REGISTER {
        return false;
    }
    if register != wanted_register {
        move_register(wanted_register, register);
    }
    return true;
}

unsafe fn init_registers() {
    KNOWN_PLACES = reserve_memory() as *mut KnownPlace;
}
