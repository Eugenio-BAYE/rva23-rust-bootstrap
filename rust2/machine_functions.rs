// Copyright (C) 2026 Eugenio BAYE

// Functions that are written here one instruction at a time, because no Rust code gives them: the
// start of the program, its end after a panic, and the work on many bytes of memory.
//
// The three functions for the memory use vectors. VSETVLI says how many bytes one step can do,
// and t6 gets this number.

// memmove(a0, a1, a2), without other registers than t5, t6 and v8 to v15
unsafe fn make_copy() {
    COPY_FUNCTION = CODE_SIZE;
    put_instruction_with_registers(SUB, T5, A0, A1);
    // The end is overwritten if to - from < size: then start with it
    let backward = branch(BLTU, T5, A2, UNKNOWN_PLACE);
    let next = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_with_number(VLE8, V8, A1, 0);
    put_instruction_with_number(VSE8, V8, A0, 0);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(ADD, A1, A1, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, next);
    put_return();
    finish_branch(backward);
    put_instruction_with_registers(ADD, A0, A0, A2);
    put_instruction_with_registers(ADD, A1, A1, A2);
    let again = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_with_registers(SUB, A0, A0, T6);
    put_instruction_with_registers(SUB, A1, A1, T6);
    put_instruction_with_number(VLE8, V8, A1, 0);
    put_instruction_with_number(VSE8, V8, A0, 0);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, again);
    put_return();
}

// Write a2 times the byte a1 at a0
unsafe fn make_set() {
    SET_FUNCTION = CODE_SIZE;
    let next = CODE_SIZE;
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_with_number(VMV, V8, A1, 0);
    put_instruction_with_number(VSE8, V8, A0, 0);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    branch(BNE, A2, ZERO, next);
    put_return();
}

// a0 = -1, 0 or 1 for the a2 bytes at a0 and a1
unsafe fn make_compare() {
    COMPARE_FUNCTION = CODE_SIZE;
    let next = CODE_SIZE;
    let end = branch(BEQ, A2, ZERO, UNKNOWN_PLACE);
    put_instruction_with_number(VSETVLI, T6, A2, VECTOR_BYTES);
    put_instruction_with_number(VLE8, V8, A0, 0);
    put_instruction_with_number(VLE8, V16, A1, 0);
    put_instruction_with_registers(VMSNE, V0, V16, V8);
    put_instruction_with_number(VFIRST, T5, ZERO, 0);
    // -1 if there is no difference
    put_instruction_with_number(SLTIU, A3, T5, -1);
    let found = branch(BNE, A3, ZERO, UNKNOWN_PLACE);
    put_instruction_with_registers(ADD, A0, A0, T6);
    put_instruction_with_registers(ADD, A1, A1, T6);
    put_instruction_with_registers(SUB, A2, A2, T6);
    let back = jump_to(next);
    finish_branch(found);
    put_instruction_with_registers(ADD, A0, A0, T5);
    put_instruction_with_registers(ADD, A1, A1, T5);
    put_instruction_with_number(LBU, A0, A0, 0);
    put_instruction_with_number(LBU, A1, A1, 0);
    put_instruction_with_registers(SLTU, A2, A0, A1);
    put_instruction_with_registers(SLTU, A3, A1, A0);
    put_instruction_with_registers(SUB, A0, A3, A2);
    put_return();
    finish_branch(end);
    load_number(A0, 0);
    put_return();
}

// Print the a2 bytes at a1, and stop the program
unsafe fn make_stop() {
    STOP_FUNCTION = CODE_SIZE;
    load_number(A0, 2);
    load_number(A7, LINUX_WRITE as i64);
    put_instruction_bits(ECALL);
    load_number(A0, PANIC_EXIT);
    load_number(A7, LINUX_EXIT_ALL as i64);
    put_instruction_bits(ECALL);
}

// Linux gives the arguments at sp. The functions have their own stack
unsafe fn make_start(entry: u32) {
    // 0 says that this is the first thread: see runtime/threads.rs. On a real processor, Linux
    // leaves a number of the program before
    move_register(TP, ZERO);
    move_register(S0, SP);
    load_number(A0, 0);
    load_number(A1, STACK_SIZE as i64);
    load_number(A2, READ_WRITE as i64);
    load_number(A3, NEW_MEMORY as i64);
    load_number(A4, -1);
    load_number(A5, 0);
    load_number(A7, LINUX_MMAP as i64);
    put_instruction_bits(ECALL);
    load_number(A1, STACK_SIZE as i64 - 16);
    put_instruction_with_registers(ADD, SP, A0, A1);
    put_instruction_with_number(ADDI, SP, SP, -32);
    // Result, number of arguments, their addresses
    put_instruction_with_number(LD, A0, S0, 0);
    put_store(SD, A0, SP, 8);
    put_instruction_with_number(ADDI, A0, S0, 8);
    put_store(SD, A0, SP, 16);
    let machine = Machine {
        frame: 0,
        calls_size: 0,
        arguments_end: 0,
        places: 0 as *mut u32,
        first_places: 0 as *mut u32,
        current: 0,
        jumps_count: 0,
    };
    machine.put_call(entry);
    put_instruction_with_number(LD, A0, SP, 0);
    load_number(A7, LINUX_EXIT_ALL as i64);
    put_instruction_bits(ECALL);
}
