// Copyright (C) 2026 Eugenio BAYE

// Which one of two impls is more special. `impl Trait for u8` is more special than
// `impl<T> Trait for T`, so it is the one that u8 uses

// Answers of is_more_special
struct Pair {
    first: u32,
    second: u32,
    answer: bool,
}

// The answers that are kept. Two pairs at the same place replace each other
const PAIRS: usize = 0x10000;
// It spreads the pairs over the places
const ANY_PRIME: usize = 1031;
static mut SPECIAL_PAIRS: *mut Pair = 0 as *mut Pair;

// If all the types of the first impl are also in the second one, and not the opposite
unsafe fn is_more_special(first: u32, second: u32) -> bool {
    let place = (first as usize * ANY_PRIME + second as usize) % PAIRS;
    let pair = &mut *SPECIAL_PAIRS.add(place);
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
    let saved = save_facts();
    UNSIZED_START = UNSIZED_COUNT;
    add_unsized(impl_info.tree);
    FACTS_START = FACTS_COUNT;
    start_new_turn();
    let mut i: u32 = 0;
    while i < impl_info.conditions.count {
        let condition = condition_with_number(impl_info.conditions.first + i);
        add_fact(condition.left, condition.right);
        i += 1;
    }
    let before = TRAIL_COUNT;
    let answer = try_impl(second, impl_info.of) != NO;
    go_back(before);
    restore_facts(&saved);
    return answer;
}
