// Copyright (C) 2026 Eugenio BAYE

// Values that stay in a register and are never written in the frame.
//
// For "if a + 1 < b", the results of + and < are read once, just after, and never again:
//     add  s2, a0, a1        and not   add a2, a0, a1; sd a2, 40(sp)
//     sltu s3, s2, a2        and not   ld a0, 40(sp); ...
//
// This runs after the steps of shorten.rs. A value gets a register if
// - its place is private and has 1, 2, 4 or 8 bytes, and all its reads are of the whole place
// - all its reads are in the same block, after the instruction that makes it
// - all the instructions from there to the last read keep s2 to s11. A call does not: no
//   function saves these registers
//
// The place in the instructions then becomes a number from REGISTER_PLACES, which says the
// register. machine.rs is the only reader of these numbers

const REGISTER_PLACES: u32 = 0xffffff00;
const FIRST_TEMPORARY: u32 = 18;
const TEMPORARIES_COUNT: usize = 10;
// A value that is read further than this stays in the frame
const TEMPORARY_DISTANCE: usize = 64;

// For each register from FIRST_TEMPORARY: the last instruction that reads its value
static mut LAST_READS: [usize; 10] = [0; 10];

fn is_register_place(place: u32) -> bool {
    return place >= REGISTER_PLACES;
}

fn register_of_place(place: u32) -> u32 {
    return place - REGISTER_PLACES;
}

fn has_register_size(size: u32) -> bool {
    return size == 1 || size == 2 || size == 4 || size == 8;
}

// If the RISC-V code of this instruction does not change s2 to s11, and can read and write them
fn keeps_temporaries(instruction: &Code) -> bool {
    let is_integer = instruction.flag & WITH_FLOAT == 0 && instruction.size <= 8;
    return match instruction.op {
        Op::Number => instruction.size <= 8,
        Op::Copy | Op::Address | Op::Load | Op::Store | Op::Move => true,
        Op::Function | Op::Memory | Op::Jump | Op::JumpIfZero => true,
        Op::Convert => {
            is_integer && instruction.other & TO_FLOAT == 0 && instruction.other & RESULT_SIZE <= 8
        }
        Op::Not | Op::Negate | Op::CountOnes | Op::LeadingZeros => is_integer,
        Op::TrailingZeros | Op::SwapBytes | Op::ReverseBits => is_integer,
        _ => {
            let is_operation = instruction.op as u32 >= Op::Add as u32
                && instruction.op as u32 <= Op::MulOverflow as u32;
            is_operation && is_integer
        }
    };
}

unsafe fn does_read(instruction: &Code, bytes: Bytes) -> bool {
    if is_call(instruction.op) && has_argument_in(instruction, bytes) {
        return true;
    }
    if instruction.op == Op::Return {
        return bytes.start < RESULT_END;
    }
    return have_common_bytes(target_read(instruction), bytes)
        || have_common_bytes(source_read(instruction), bytes)
        || have_common_bytes(other_read(instruction), bytes);
}

fn is_whole_or_other(read: Bytes, bytes: Bytes) -> bool {
    let is_whole = read.start == bytes.start && read.size == bytes.size;
    return is_whole || !have_common_bytes(read, bytes);
}

fn reads_whole_place(instruction: &Code, bytes: Bytes) -> bool {
    return is_whole_or_other(target_read(instruction), bytes)
        && is_whole_or_other(source_read(instruction), bytes)
        && is_whole_or_other(other_read(instruction), bytes);
}

// The last instruction that reads the value that maker writes, or NOT_FOUND if the value must
// be in the frame. BYTES_STILL_READ has the bytes that the next blocks read
unsafe fn last_read_of(maker: usize, block_end: usize) -> usize {
    let bytes = written_bytes(instruction_with_number(maker));
    let mut last_read = NOT_FOUND;
    let mut has_lost_registers = false;
    let mut i = maker + 1;
    while i < block_end {
        if i - maker > TEMPORARY_DISTANCE {
            return NOT_FOUND;
        }
        if is_instruction_removed(i) {
            i += 1;
            continue;
        }
        let instruction = instruction_with_number(i);
        has_lost_registers = has_lost_registers || !keeps_temporaries(instruction);
        if does_read(instruction, bytes) {
            if has_lost_registers || !reads_whole_place(instruction, bytes) {
                return NOT_FOUND;
            }
            last_read = i;
        }
        let new_bytes = written_bytes(instruction);
        if have_common_bytes(new_bytes, bytes) {
            // The value ends here
            return if is_in_bytes(bytes, new_bytes) {
                last_read
            } else {
                NOT_FOUND
            };
        }
        i += 1;
    }
    return if has_one_of(BYTES_STILL_READ, bytes) {
        NOT_FOUND
    } else {
        last_read
    };
}

// A register whose value is not read any more, or NOT_FOUND
unsafe fn free_temporary(maker: usize) -> usize {
    let mut i: usize = 0;
    while i < TEMPORARIES_COUNT {
        if LAST_READS[i] < maker {
            return i;
        }
        i += 1;
    }
    return NOT_FOUND;
}

unsafe fn read_register(instruction: &mut Code, bytes: Bytes, register_place: u32) {
    if have_common_bytes(target_read(instruction), bytes) {
        instruction.target = register_place;
    }
    if have_common_bytes(source_read(instruction), bytes) {
        instruction.source = register_place;
    }
    if have_common_bytes(other_read(instruction), bytes) {
        instruction.other = register_place;
    }
}

unsafe fn keep_in_register(maker: usize, block_end: usize) {
    let instruction = instruction_with_number(maker);
    let bytes = written_bytes(instruction);
    let can_be_temporary = keeps_temporaries(instruction)
        && has_register_size(bytes.size)
        && !is_register_place(bytes.start)
        && is_private(bytes);
    if !can_be_temporary {
        return;
    }
    let last_read = last_read_of(maker, block_end);
    if last_read == NOT_FOUND {
        return;
    }
    let free = free_temporary(maker);
    if free == NOT_FOUND {
        return;
    }
    LAST_READS[free] = last_read;
    let register_place = REGISTER_PLACES + FIRST_TEMPORARY + free as u32;
    let mut i = maker + 1;
    while i <= last_read {
        if !is_instruction_removed(i) {
            read_register(instruction_with_number(i), bytes, register_place);
        }
        i += 1;
    }
    instruction.target = register_place;
}

unsafe fn keep_temporaries_in_registers() {
    let mut block: usize = 0;
    while block < BLOCKS_COUNT {
        find_bytes_read_after_block(block);
        let block_end = first_instruction_of_block(block + 1) as usize;
        let mut i = first_instruction_of_block(block) as usize;
        let mut register: usize = 0;
        while register < TEMPORARIES_COUNT {
            LAST_READS[register] = 0;
            register += 1;
        }
        while i < block_end {
            if !is_instruction_removed(i) {
                keep_in_register(i, block_end);
            }
            i += 1;
        }
        block += 1;
    }
}
