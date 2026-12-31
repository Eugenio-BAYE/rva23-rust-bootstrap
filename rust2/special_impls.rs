// Copyright (C) 2026 Eugenio BAYE

// Which one of two impls is more special. `impl Trait for u8` is more special than
// `impl<T> Trait for T`, so it is the one that u8 uses

// Answers of is_more_special
struct Pair {
    first: u32,
    second: u32,
    answer: bool,
}

const PAIRS: usize = 0x10000;
static mut SPECIAL_PAIRS: *mut Pair = 0 as *mut Pair;

// If all the types of the first impl are also in the second one, and not the opposite
unsafe fn is_more_special(first: u32, second: u32) -> bool {
    let pair = &mut *SPECIAL_PAIRS.add((first as usize * 1031 + second as usize) % PAIRS);
    let is_not_computed = pair.first != first || pair.second != second;
    if is_not_computed {
        let answer = is_part_of(first, second) && !is_part_of(second, first);
        pair.first = first;
        pair.second = second;
        pair.answer = answer;
    }
    return pair.answer;
}

// If each type of the first impl is also in the second one. Then the first one is more
// special
unsafe fn is_part_of(first: u32, second: u32) -> bool {
    let impl_info = impl_with_number(first);
    load_conditions(impl_info);
    // Only the conditions of the first impl are true here
    let start = FACTS_START;
    let count = FACTS_COUNT;
    let turn = FACTS_TURN;
    let unsized_start = UNSIZED_START;
    let unsized_count = UNSIZED_COUNT;
    UNSIZED_START = unsized_count;
    add_unsized(impl_info.tree);
    FACTS_START = count;
    LAST_TURN += 1;
    FACTS_TURN = LAST_TURN;
    let mut i: u32 = 0;
    while i < impl_info.conditions.count {
        let condition = condition_with_number(impl_info.conditions.first + i);
        add_fact(condition.left, condition.right);
        i += 1;
    }
    let before = TRAIL_COUNT;
    let answer = try_impl(second, impl_info.of) != NO;
    go_back(before);
    UNSIZED_START = unsized_start;
    UNSIZED_COUNT = unsized_count;
    FACTS_START = start;
    FACTS_COUNT = count;
    FACTS_TURN = turn;
    return answer;
}
