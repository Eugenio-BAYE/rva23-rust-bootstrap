// Copyright (C) 2026 Eugenio BAYE

// Arguments of the calls whose code is being written.
//
// In "add(1, double(2))", the arguments of add are not all known when the code of double(2) is
// written. So there is one list for all the calls: the arguments of double are after the first
// argument of add, and they are forgotten when its call is written.

#[derive(Clone, Copy)]
struct Argument {
    // In the frame of the caller
    place: u32,
    type_id: u32,
}

const ARGUMENTS_MAX: usize = 4096;
static mut ARGUMENTS: *mut Argument = 0 as *mut Argument;
static mut ARGUMENTS_COUNT: usize = 0;

unsafe fn init_arguments() {
    ARGUMENTS = reserve_memory() as *mut Argument;
}

unsafe fn argument_at(number: usize) -> Argument {
    return *ARGUMENTS.add(number);
}

unsafe fn set_argument(number: usize, place: u32, type_id: u32) {
    *ARGUMENTS.add(number) = Argument { place, type_id };
}

// 0 if the call has fewer arguments
unsafe fn place_of_argument(number: usize) -> u32 {
    if number >= ARGUMENTS_COUNT {
        return 0;
    }
    return argument_at(number).place;
}

// The number of the first argument of a new call
unsafe fn begin_arguments() -> usize {
    return ARGUMENTS_COUNT;
}

unsafe fn push_argument(place: u32, type_id: u32) {
    if ARGUMENTS_COUNT == ARGUMENTS_MAX {
        stop_with_message(b"too many arguments");
    }
    set_argument(ARGUMENTS_COUNT, place, type_id);
    ARGUMENTS_COUNT += 1;
}

// Put an argument before the ones of this call
unsafe fn insert_argument(start: usize, place: u32, type_id: u32) {
    push_argument(place, type_id);
    let mut i = ARGUMENTS_COUNT - 1;
    while i > start {
        let argument = argument_at(i - 1);
        set_argument(i, argument.place, argument.type_id);
        i -= 1;
    }
    set_argument(start, place, type_id);
}

// The tuple type (u8, u32) for the arguments of f(a, b)
unsafe fn type_of_arguments(start: usize) -> u32 {
    let first = STACK_COUNT;
    let mut i = start;
    while i < ARGUMENTS_COUNT {
        push_type(argument_at(i).type_id);
        i += 1;
    }
    return new_type(TypeKind::Tuple, 0, 0, first);
}

unsafe fn forget_arguments(start: usize) {
    ARGUMENTS_COUNT = start;
}

/// Makes the list that a call instruction uses: the result, then the arguments from `start`.
///
/// The result of this function is the number of the list in PASSED. An entry with an align of 0
/// ends the list.
unsafe fn pass(start: usize, target_place: u32, result: u32) -> u32 {
    let first = PASSED_COUNT;
    pass_value(target_place, result);
    let mut i = start;
    while i < ARGUMENTS_COUNT {
        let argument = argument_at(i);
        pass_value(argument.place, argument.type_id);
        i += 1;
    }
    add_passed(0, 0, 0);
    forget_arguments(start);
    return first;
}

unsafe fn pass_value(place: u32, type_id: u32) {
    let value_layout = layout_of(type_id);
    add_passed(place, value_layout.size as u32, value_layout.align as u32);
}

unsafe fn add_passed(place: u32, size: u32, align: u32) {
    *passed_with_number(PASSED_COUNT as usize) = Passed { place, size, align };
    PASSED_COUNT += 1;
}
