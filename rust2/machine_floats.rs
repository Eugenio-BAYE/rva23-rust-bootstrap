// Copyright (C) 2026 Eugenio BAYE

// Floats. The float registers have the same numbers as the other ones: A0 is fa0 here. An f16 is
// computed as an f32, and an f128 by functions of compiler_builtins.

// Field of the rounding in a float instruction, 7 is the current one
const ANY_ROUNDING: u32 = 0x7000;
// Place of the size in a load or a store of a float, and of the rounding in a computation
const FLOAT_SIZE_BIT: u32 = 12;
const ROUNDING_BIT: u32 = 12;
const THIRD_REGISTER_BIT: u32 = 27;
// Size of a float in a computation: f32 is 0, DOUBLE is f64
const HALF: u32 = DOUBLE * 2;
// Type of the integer in a conversion
const SIGNED_64_BITS: u32 = 2;
const UNSIGNED_64_BITS: u32 = 3;

fn float_load_instruction(size: u64) -> u32 {
    return FLOAT_LOAD | (size_bits(size) << FLOAT_SIZE_BIT);
}

fn float_store_instruction(size: u64) -> u32 {
    return FLOAT_STORE | (size_bits(size) << FLOAT_SIZE_BIT);
}

// What the name of a function of compiler_builtins says about a conversion
struct Conversion {
    from_float: bool,
    to_float: bool,
    is_signed: bool,
    is_longer: bool,
    size: u64,
    result_size: u64,
}

impl Machine {
    unsafe fn read_float(&self, to_register: u32, place: u32, size: u64) {
        self.read_with(
            float_load_instruction(size),
            to_register,
            self.distance_from_sp(place),
        );
        if size == 2 {
            put_instruction_with_registers(FLOAT_TO_FLOAT, to_register, to_register, 2);
        }
    }

    unsafe fn write_float(&self, from_register: u32, place: u32, size: u64) {
        if size == 2 {
            put_instruction_with_registers(FLOAT_TO_FLOAT | HALF, from_register, from_register, 0);
        }
        self.write_with(
            float_store_instruction(size),
            from_register,
            self.distance_from_sp(place),
        );
    }

    // Change the sign bit. It is in the last 8 bytes of an f128
    unsafe fn put_float_negation(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let mut last_part: u32 = 0;
        let mut part_size = size;
        if size == 16 {
            last_part = 8;
            part_size = 8;
            let target_distance = self.distance_from_sp(instruction.target);
            self.put_memory_copy(
                SP,
                target_distance,
                SP,
                self.distance_from_sp(instruction.source),
                8,
            );
        }
        self.read_from_frame(A0, instruction.source + last_part, part_size, false);
        load_number(A1, 1);
        put_instruction_with_number(SLLI, A1, A1, part_size as i64 * 8 - 1);
        put_instruction_with_registers(XOR, A0, A0, A1);
        self.write_in_frame(A0, instruction.target + last_part, part_size);
    }

    // The two floats are in A0 and A1
    unsafe fn put_float_comparison(&mut self, instruction: &Code, size_field: u32) {
        let code = if instruction.op == Op::Less {
            FLT
        } else if instruction.op == Op::LessEqual {
            FLE
        } else {
            FEQ
        };
        put_instruction_with_registers(code | size_field, A2, A0, A1);
        if instruction.op == Op::NotEqual {
            put_instruction_with_number(XORI, A2, A2, 1);
        }
        self.write_in_frame(A2, instruction.target, 1);
    }

    unsafe fn put_float_operation(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        if instruction.op == Op::Negate {
            self.put_float_negation(instruction);
            return;
        }
        if size == 16 {
            return self.put_long_float_operation(instruction);
        }
        let size_field = if size == 8 { DOUBLE } else { 0 };
        if instruction.op == Op::Rem {
            return self.put_float_rest(instruction);
        }
        let is_small_multiply_add = instruction.op == Op::MulAdd && size == 2;
        if is_small_multiply_add {
            return self.put_small_multiply_add(instruction);
        }
        self.read_float(A0, instruction.source, size);
        match instruction.op {
            Op::Root => put_instruction_with_registers(FSQRT | size_field, A2, A0, 0),
            Op::Round => {
                let rounding = match instruction.other {
                    TO_FLOOR => 2,
                    TO_CEILING => 3,
                    TO_ZERO => 1,
                    TO_EVEN => 0,
                    _ => 4,
                };
                put_instruction_with_registers(
                    FROUND | size_field | (rounding << ROUNDING_BIT),
                    A2,
                    A0,
                    4,
                );
            }
            Op::MulAdd => {
                self.read_float(A1, instruction.source + size as u32, size);
                self.read_float(A3, instruction.source + size as u32 * 2, size);
                put_instruction_with_registers(
                    FMADD | size_field | (A3 << THIRD_REGISTER_BIT),
                    A2,
                    A0,
                    A1,
                );
            }
            _ => self.read_float(A1, instruction.other, size),
        }
        if is_test(instruction.op) {
            self.put_float_comparison(instruction, size_field);
            return;
        }
        match instruction.op {
            Op::Add => put_instruction_with_registers(FADD | size_field, A2, A0, A1),
            Op::Sub => put_instruction_with_registers(FSUB | size_field, A2, A0, A1),
            Op::Mul => put_instruction_with_registers(FMUL | size_field, A2, A0, A1),
            Op::Div => put_instruction_with_registers(FDIV | size_field, A2, A0, A1),
            _ => {}
        }
        self.write_float(A2, instruction.target, size);
    }

    // f32 is not enough to round only once, but f64 is
    unsafe fn put_small_multiply_add(&self, instruction: &Code) {
        let mut i: u32 = 0;
        while i < 3 {
            self.read_with(
                float_load_instruction(2),
                A0 + i,
                self.distance_from_sp(instruction.source + i * 2),
            );
            put_instruction_with_registers(
                (FLOAT_TO_FLOAT & !ANY_ROUNDING) | DOUBLE,
                A0 + i,
                A0 + i,
                2,
            );
            i += 1;
        }
        put_instruction_with_registers(FMADD | DOUBLE | (A2 << THIRD_REGISTER_BIT), A0, A0, A1);
        put_instruction_with_registers(FLOAT_TO_FLOAT | HALF, A0, A0, 1);
        self.write_with(
            float_store_instruction(2),
            A0,
            self.distance_from_sp(instruction.target),
        );
    }

    unsafe fn put_float_rest(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        // f16 is given as f32
        let size_in_call = if size == 2 { 4 } else { size };
        let store = float_store_instruction(size_in_call);
        self.read_float(A0, instruction.source, size);
        self.read_float(A1, instruction.other, size);
        put_store(store, A0, SP, size_in_call as i64);
        put_store(store, A1, SP, size_in_call as i64 * 2);
        let name: &[u8] = if size == 8 { b"fmod" } else { b"fmodf" };
        self.put_call_of_symbol(name);
        put_instruction_with_number(float_load_instruction(size_in_call), A2, SP, 0);
        self.write_float(A2, instruction.target, size);
    }

    // RVA23 has no instruction for f128: call a function of compiler_builtins
    unsafe fn put_long_float_operation(&mut self, instruction: &Code) {
        let is_order = is_test(instruction.op);
        let name: &[u8] = match instruction.op {
            Op::Add => b"__addtf3",
            Op::Sub => b"__subtf3",
            Op::Mul => b"__multf3",
            Op::Div => b"__divtf3",
            Op::Rem => b"fmodf128",
            Op::Equal => b"__eqtf2",
            Op::NotEqual => b"__netf2",
            Op::Less => b"__lttf2",
            Op::LessEqual => b"__letf2",
            Op::Root => b"sqrtf128",
            Op::MulAdd => b"fmaf128",
            _ => b"rounding of f128",
        };
        // The result of a comparison is a number that is compared with 0
        let first_argument: i64 = 16;
        let arguments_count: i64 = if instruction.op == Op::MulAdd {
            3
        } else if instruction.op == Op::Root {
            1
        } else {
            2
        };
        self.put_memory_copy(
            SP,
            first_argument,
            SP,
            self.distance_from_sp(instruction.source),
            16,
        );
        if arguments_count > 1 {
            let second_place = if instruction.op == Op::MulAdd {
                instruction.source + 16
            } else {
                instruction.other
            };
            let second_distance = self.distance_from_sp(second_place);
            self.put_memory_copy(SP, first_argument + 16, SP, second_distance, 16);
        }
        if arguments_count > 2 {
            self.put_memory_copy(
                SP,
                first_argument + 32,
                SP,
                self.distance_from_sp(instruction.source + 32),
                16,
            );
        }
        self.put_call_of_symbol(name);
        if !is_order {
            self.put_memory_copy(SP, self.distance_from_sp(instruction.target), SP, 0, 16);
            return;
        }
        put_instruction_with_number(LW, A0, SP, 0);
        match instruction.op {
            Op::Equal => put_instruction_with_number(SLTIU, A0, A0, 1),
            Op::NotEqual => put_instruction_with_registers(SLTU, A0, ZERO, A0),
            Op::Less => put_instruction_with_registers(SLT, A0, A0, ZERO),
            _ => {
                put_instruction_with_registers(SLT, A0, ZERO, A0);
                put_instruction_with_number(XORI, A0, A0, 1);
            }
        }
        self.write_in_frame(A0, instruction.target, 1);
    }

    unsafe fn put_float_to_float(&mut self, instruction: &Code, size: u64, result_size: u64) {
        self.read_float(A0, instruction.source, size);
        // From and to f32, except for f64
        let is_from_double = size == 8 && result_size != 8;
        if is_from_double {
            let size_field = if result_size == 2 { HALF } else { 0 };
            put_instruction_with_registers(FLOAT_TO_FLOAT | size_field, A0, A0, 1);
        }
        let is_to_double = size != 8 && result_size == 8;
        if is_to_double {
            put_instruction_with_registers((FLOAT_TO_FLOAT & !ANY_ROUNDING) | DOUBLE, A0, A0, 0);
        }
        let is_double_to_small = size == 8 && result_size == 2;
        if is_double_to_small {
            self.write_with(
                float_store_instruction(2),
                A0,
                self.distance_from_sp(instruction.target),
            );
        } else {
            self.write_float(A0, instruction.target, result_size);
        }
    }

    // Between integers and floats. A conversion with 128 bits is a call
    unsafe fn put_conversion(&mut self, instruction: &Code) {
        let size = instruction.size as u64;
        let result_size = instruction.other as u64 & RESULT_SIZE as u64;
        let from_float = instruction.flag & WITH_FLOAT != 0;
        let to_float = instruction.other & TO_FLOAT != 0;
        let is_signed = instruction.flag & WITH_SIGN != 0;
        let needs_call = (from_float || to_float) && (size == 16 || result_size == 16);
        if needs_call {
            self.put_conversion_with_call(instruction, size, result_size);
            return;
        }
        let is_float_to_float = from_float && to_float;
        if is_float_to_float {
            self.put_float_to_float(instruction, size, result_size);
            return;
        }
        if from_float {
            self.put_float_to_integer(instruction, size, result_size);
            return;
        }
        // A register has 8 bytes: the high half of 16 bytes is written after
        let read_size = if size == 16 { 8 } else { size };
        let is_small = !to_float && size <= 8 && result_size <= 8;
        if is_small {
            let value = self.register_with_value(A0, instruction.source, size, is_signed);
            self.keep_value(value, instruction.target, result_size);
            return;
        }
        self.read_from_frame(A0, instruction.source, read_size, is_signed);
        if to_float {
            let size_field = if result_size == 8 { DOUBLE } else { 0 };
            let integer_type = if is_signed {
                SIGNED_64_BITS
            } else {
                UNSIGNED_64_BITS
            };
            put_instruction_with_registers(INTEGER_TO_FLOAT | size_field, A0, A0, integer_type);
            self.write_float(A0, instruction.target, result_size);
            return;
        }
        let written_size = if result_size == 16 { 8 } else { result_size };
        self.write_in_frame(A0, instruction.target, written_size);
        if result_size == 16 {
            if size == 16 {
                self.read_from_frame(A0, instruction.source + 8, 8, false);
            } else if is_signed {
                put_instruction_with_number(SRAI, A0, A0, 63);
            } else {
                load_number(A0, 0);
            }
            self.write_in_frame(A0, instruction.target + 8, 8);
        }
    }

    // The nearest number that fits, and 0 for NaN
    unsafe fn put_float_to_integer(&self, instruction: &Code, size: u64, result_size: u64) {
        let is_signed = instruction.other & TO_SIGNED != 0;
        let size_field = if size == 8 { DOUBLE } else { 0 };
        self.read_float(A0, instruction.source, size);
        let integer_type = if is_signed {
            SIGNED_64_BITS
        } else {
            UNSIGNED_64_BITS
        };
        put_instruction_with_registers(FLOAT_TO_INTEGER | size_field, A0, A0, integer_type);
        if result_size < 8 {
            put_limits(result_size, is_signed);
        }
        // -1 for a number, 0 for NaN
        put_instruction_with_registers(FEQ | size_field, A1, A0, A0);
        put_instruction_with_registers(SUB, A1, ZERO, A1);
        put_instruction_with_registers(AND, A0, A0, A1);
        self.write_in_frame(A0, instruction.target, result_size);
    }

    // With 128 bits: functions of compiler_builtins, like __fixdfti
    unsafe fn put_conversion_with_call(&mut self, instruction: &Code, size: u64, result_size: u64) {
        let from_float = instruction.flag & WITH_FLOAT != 0;
        let to_float = instruction.other & TO_FLOAT != 0;
        let is_signed = if from_float {
            instruction.other & TO_SIGNED != 0
        } else {
            instruction.flag & WITH_SIGN != 0
        };
        let size_in_call = size_for_call(size, from_float, to_float);
        let result_size_in_call = size_for_call(result_size, to_float, from_float);
        let mut name: [u8; 16] = [0; 16];
        let name_length = write_conversion_name(
            &mut name,
            &Conversion {
                from_float,
                to_float,
                is_signed,
                is_longer: size < result_size,
                size: size_in_call,
                result_size: result_size_in_call,
            },
        );
        let argument_place = round_up(result_size_in_call, size_in_call) as i64;
        let needs_larger_float = size_in_call != size && from_float;
        if needs_larger_float {
            self.read_float(A0, instruction.source, size);
            put_store(float_store_instruction(4), A0, SP, argument_place);
        } else if size_in_call != size {
            self.read_from_frame(A0, instruction.source, size, is_signed);
            put_store(SD, A0, SP, argument_place);
        } else {
            self.put_memory_copy(
                SP,
                argument_place,
                SP,
                self.distance_from_sp(instruction.source),
                size,
            );
        }
        self.put_call_of_symbol(&name[..name_length]);
        let needs_smaller_float = result_size_in_call != result_size && to_float;
        if needs_smaller_float {
            put_instruction_with_number(float_load_instruction(4), A0, SP, 0);
            self.write_float(A0, instruction.target, result_size);
            return;
        }
        let needs_limit = !to_float && result_size < 8;
        if needs_limit {
            put_instruction_with_number(LD, A0, SP, 0);
            put_limits(result_size, is_signed);
            put_store(SD, A0, SP, 0);
        }
        self.put_memory_copy(
            SP,
            self.distance_from_sp(instruction.target),
            SP,
            0,
            result_size,
        );
    }
}

/// Writes the instructions that change a0 to the nearest number that fits in this size.
///
/// With a size of 1 and a sign, 300 becomes 127 and -300 becomes -128. It uses a1.
unsafe fn put_limits(size: u64, is_signed: bool) {
    let bits_count = size * 8 - is_signed as u64;
    let largest_number = (1 << bits_count) - 1;
    load_number(A1, largest_number);
    if !is_signed {
        put_instruction_with_registers(MINU, A0, A0, A1);
        return;
    }
    put_instruction_with_registers(MIN, A0, A0, A1);
    // The smallest number is the largest one with all its bits changed: 127 and -128
    put_instruction_with_number(XORI, A1, A1, -1);
    put_instruction_with_registers(MAX, A0, A0, A1);
}

/// Writes the name of the function that does a conversion. The result is its length.
///
/// From f64 to i128 it is `__fixdfti`: "fix" for an integer, "df" for an f64 (double float) and
/// "ti" for an i128. From f64 to u128 it is `__fixunsdfti`.
fn write_conversion_name(name: &mut [u8; 16], conversion: &Conversion) -> usize {
    let from_float = conversion.from_float;
    let to_float = conversion.to_float;
    let has_two_floats = from_float && to_float;
    let verb = conversion_verb(from_float, to_float, conversion.is_longer);
    let mut length = append(name, 0, verb);
    let is_unsigned_integer = !conversion.is_signed && !has_two_floats;
    if is_unsigned_integer {
        let unsigned: &[u8] = if from_float { b"uns" } else { b"un" };
        length = append(name, length, unsigned);
    }
    name[length] = size_letter(conversion.size, from_float);
    name[length + 1] = number_type_letter(from_float);
    name[length + 2] = size_letter(conversion.result_size, to_float);
    name[length + 3] = number_type_letter(to_float);
    length += 4;
    if has_two_floats {
        name[length] = b'2';
        length += 1;
    }
    return length;
}

fn number_type_letter(is_float: bool) -> u8 {
    if is_float {
        return b'f';
    }
    return b'i';
}

// Write text at the place start of name. The result is the place after it
fn append(name: &mut [u8; 16], start: usize, text: &[u8]) -> usize {
    let mut i: usize = 0;
    while i < text.len() {
        name[start + i] = text[i];
        i += 1;
    }
    return start + text.len();
}

fn conversion_verb(from_float: bool, to_float: bool, is_longer: bool) -> &'static [u8] {
    if !to_float {
        return b"__fix";
    }
    if !from_float {
        return b"__float";
    }
    if is_longer {
        return b"__extend";
    }
    return b"__trunc";
}

// compiler_builtins has no function for an integer below 64 bits, or between f16 and an
// integer. So a small integer becomes 64 bits, and this f16 becomes f32
fn size_for_call(size: u64, is_float: bool, other_is_float: bool) -> u64 {
    let is_small_integer = !is_float && size < 8;
    if is_small_integer {
        return 8;
    }
    let is_small_float = size == 2 && !other_is_float;
    if is_small_float {
        return 4;
    }
    return size;
}

fn size_letter(size: u64, is_float: bool) -> u8 {
    if is_float {
        return match size {
            2 => b'h',
            4 => b's',
            8 => b'd',
            _ => b't',
        };
    }
    if size == 16 {
        return b't';
    }
    return b'd';
}
