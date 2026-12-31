// Copyright (C) 2026 Eugenio BAYE

// Which impl gives a trait to a type
//
// A trait is a list of functions that a type promises to have, and an impl is the code
// that gives them for one type or for many. In "impl<T: Clone> Clone for Vec<T>", the
// part T: Clone is a condition. The question "is Vec<u8>: Clone true?" is a TraitUse, and
// solve answers it: it finds the impl whose type can be Vec<u8>, so T is u8, then it asks
// the same question for the condition u8: Clone.
//
// Inside a function, some types are not known at first: see variables.rs. Then solve can also
// answer MAYBE: more than one impl is possible, and the question must be asked again later.

unsafe fn init_traits() {
    VARIABLES = reserve_memory() as *mut u32;
    VARIABLE_KINDS = reserve_memory();
    HIDDEN = reserve_memory() as *mut u32;
    DEFINERS = reserve_memory() as *mut Definer;
    TRAIL = reserve_memory() as *mut u32;
    CONDITIONS = reserve_memory() as *mut Condition;
    POSTPONED = reserve_memory() as *mut Condition;
    SIZED_PLACES = reserve_memory() as *mut u32;
    TRAIT_LISTS = reserve_memory() as *mut List;
    FACTS = reserve_memory() as *mut Condition;
    SPECIAL_PAIRS = reserve_memory() as *mut Pair;
    ANSWERS = reserve_memory() as *mut Answer;
    TRAIT_IMPLS = reserve_memory() as *mut Impl;
    IMPL_FIRST = reserve_memory() as *mut u32;
    KNOWN_USES = reserve_large() as *mut KnownUse;
}

const NO: u32 = 0;
const YES: u32 = 1;
// It depends on variables
const MAYBE: u32 = 2;

// What gave the last YES
static mut FOUND_IMPL: u32 = 0;
static mut FOUND_ARGUMENTS: u32 = 0;
static mut DEPTH: u32 = 0;
const DEPTH_MAX: u32 = 60;
// The questions that are open now
static mut SOLVING: [u32; 64] = [0; 64];
// The first open question that was found again below the current one, or DEPTH_NONE. Until
// that question has its answer, the answers below it are not sure
static mut FIRST_REPEATED: u32 = 0xffffffff;
const DEPTH_NONE: u32 = 0xffffffff;

unsafe fn note_repeated(depth: u32) {
    if depth < FIRST_REPEATED {
        FIRST_REPEATED = depth;
    }
}

// By type: the answer for a use without variables or parameters, that is always the same
struct KnownUse {
    is_known: bool,
    answer: u32,
    found: u32,
    arguments: u32,
}

static mut KNOWN_USES: *mut KnownUse = 0 as *mut KnownUse;

// If T: Trait is true. The variables get a value if there is only one answer
unsafe fn solve(trait_use_id: u32) -> u32 {
    forget_impl();
    if DEPTH > DEPTH_MAX {
        note_repeated(0);
        return MAYBE;
    }
    let wanted = normal_parts(resolve_all_variables(trait_use_id));
    let is_simple = type_(wanted).has == 0;
    let old = &mut *KNOWN_USES.add(wanted as usize);
    let is_already_solved = is_simple && old.is_known;
    if is_already_solved {
        FOUND_IMPL = old.found;
        FOUND_ARGUMENTS = old.arguments;
        FOUND_BOUND = false;
        return old.answer;
    }
    let has_variable = type_(wanted).has & HAS_VARIABLE != 0;
    let mut i: usize = 0;
    while i < DEPTH as usize {
        // It needs itself. With variables, each step would have new ones, without end
        let is_open_with_variables = has_variable && is_same_shape(SOLVING[i], wanted);
        if is_open_with_variables {
            note_repeated(i as u32);
            return MAYBE;
        }
        if SOLVING[i] == wanted {
            note_repeated(i as u32);
            return NO;
        }
        i += 1;
    }
    SOLVING[DEPTH as usize] = wanted;
    DEPTH += 1;
    let repeated_before = FIRST_REPEATED;
    FIRST_REPEATED = DEPTH_NONE;
    let had_unseen_impl = HAS_UNSEEN_IMPL;
    HAS_UNSEEN_IMPL = false;
    let answer = solve_use(wanted);
    DEPTH -= 1;
    let is_sure = FIRST_REPEATED >= DEPTH;
    if is_sure {
        FIRST_REPEATED = DEPTH_NONE;
    }
    note_repeated(repeated_before);
    let can_be_kept = is_simple && is_sure && !FOUND_BOUND && !HAS_UNSEEN_IMPL;
    HAS_UNSEEN_IMPL = HAS_UNSEEN_IMPL || had_unseen_impl;
    if can_be_kept {
        let arguments = if FOUND_ARGUMENTS == 0 {
            0
        } else {
            resolve_all_variables(FOUND_ARGUMENTS)
        };
        let can_be_shared = arguments == 0 || type_(arguments).has == 0;
        if can_be_shared {
            *old = KnownUse {
                is_known: true,
                answer,
                found: FOUND_IMPL,
                arguments,
            };
        }
    }
    return answer;
}

// If there are variables, all the bounds are read: two answers are too many
static mut IS_MANY: bool = false;
// The only answer until now, 0, or MANY
static mut FOUND_USE: u32 = 0;
// The last answer comes from a bound, not from an impl
static mut FOUND_BOUND: bool = false;
const MANY: u32 = 0xffffffff;

// If a bound is the wanted use. With IS_MANY it is only noted
unsafe fn is_same_use(bound: u32, wanted: u32) -> bool {
    let before = TRAIL_COUNT;
    let is_same = make_types_equal(bound, wanted);
    let is_only_one_needed = is_same && !IS_MANY;
    if is_only_one_needed {
        return true;
    }
    if is_same {
        let one = resolve_all_variables(wanted);
        let is_only_use = FOUND_USE == 0 || FOUND_USE == one;
        FOUND_USE = if is_only_use { one } else { MANY };
    }
    go_back(before);
    return false;
}

// What was read does not say if the type has the trait
const NO_ANSWER: u32 = 3;

// With the conditions of the item that uses the trait
unsafe fn solve_with_facts(trait_use_id: u32, type_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    let mut i: u32 = FACTS_START;
    let old_many = IS_MANY;
    let old_found = FOUND_USE;
    IS_MANY = type_(trait_use_id).has & HAS_VARIABLE != 0;
    FOUND_USE = 0;
    let mut is_found = false;
    while i < FACTS_COUNT && !is_found {
        let fact = fact_with_number(i).left;
        let is_right_trait =
            type_(fact).kind == TypeKind::TraitUse && type_(fact).subject == meaning;
        if is_right_trait {
            is_found = is_same_use(fact, trait_use_id);
        }
        i += 1;
    }
    // The conditions of the item are stronger than the bounds of the names
    let needs_own_bounds = !is_found && FOUND_USE == 0;
    if needs_own_bounds {
        is_found = solve_with_bounds(trait_use_id, type_id) == YES;
    }
    let found = FOUND_USE;
    IS_MANY = old_many;
    FOUND_USE = old_found;
    FOUND_BOUND = is_found || found != 0;
    if is_found {
        return YES;
    }
    if found == MANY {
        return MAYBE;
    }
    if found != 0 {
        make_types_equal(trait_use_id, found);
        return YES;
    }
    return NO_ANSWER;
}

// An impl was not used because the item that is read now does not see it. For another crate,
// the answer can be different, so solve does not keep it
static mut HAS_UNSEEN_IMPL: bool = false;

// If the item that is read now can use an impl. In core, u32 == _ can only be u32 == u32,
// even if another crate of the program has impl PartialEq<Value> for u32
unsafe fn is_impl_seen(number: u32) -> bool {
    let owner = impl_with_number(number).owner;
    return READING_CRATE == 0 || can_see_crate(READING_CRATE, owner);
}

// Try an impl, then go back to before
unsafe fn answer_of_impl(number: u32, trait_use_id: u32, before: usize) -> u32 {
    if !may_match(impl_with_number(number).of, trait_use_id) {
        return NO;
    }
    if !is_impl_seen(number) {
        HAS_UNSEEN_IMPL = true;
        return NO;
    }
    let answer = try_impl(number, trait_use_id);
    go_back(before);
    return answer;
}

// Find the most special impl
unsafe fn solve_with_impls(trait_use_id: u32, before: usize) -> u32 {
    let has_variable = type_(trait_use_id).has & HAS_VARIABLE != 0;
    let mut best: u32 = 0;
    let mut maybe = false;
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let answer = answer_of_impl(number, trait_use_id, before);
        if answer != NO {
            let is_sure = answer == YES || !has_variable;
            let is_better = best == 0 || is_more_special(number, best) && is_sure;
            let is_best_sure = !maybe || !has_variable;
            let is_worse = best != 0 && is_more_special(best, number) && is_best_sure;
            let has_no_best = !is_better && !is_worse;
            if has_no_best {
                FOUND_IMPL = 0;
                FOUND_BOUND = false;
                return MAYBE;
            }
            if is_better {
                best = number;
                maybe = answer == MAYBE;
            }
        }
        number = impl_with_number(number).next;
    }
    if best == 0 {
        return NO;
    }
    try_impl(best, trait_use_id);
    FOUND_BOUND = false;
    return if maybe { MAYBE } else { YES };
}

// For an answer that is not from an impl: a type inside the question can have found one
unsafe fn forget_impl() {
    FOUND_IMPL = 0;
    FOUND_ARGUMENTS = 0;
}

unsafe fn solve_use(trait_use_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    let type_id = resolve_variable(type_part(trait_use_id, USE_SELF));
    let before = TRAIL_COUNT;
    if can_be_any_type(type_id) {
        return MAYBE;
    }
    if type_(type_id).kind != TypeKind::Variable {
        let answer = solve_with_facts(trait_use_id, type_id);
        if answer != NO_ANSWER {
            forget_impl();
            return answer;
        }
    }
    // Too many answers are possible
    if is_unknown(type_id) {
        return MAYBE;
    }
    FOUND_BOUND = false;
    let special = solve_compiler_trait(trait_use_id, type_id);
    if special != NO_ANSWER {
        forget_impl();
        return special;
    }
    return solve_with_impls(trait_use_id, before);
}

// A name of a trait whose value depends on a variable, like <_ as ToOwned>::Owned
unsafe fn can_be_any_type(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Projection && type_(type_id).has & HAS_VARIABLE != 0;
}

// If all the conditions of an impl or of a trait alias are true: YES, NO or MAYBE
unsafe fn solve_conditions(list: &List, arguments: u32) -> u32 {
    let mut answer = YES;
    let first = list.first;
    let count = list.count;
    // An equality can give the variables of the next conditions
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        if condition.right == 0 {
            let one = solve(replace_parameters(condition.left, arguments));
            if one == NO {
                return NO;
            }
            if one == MAYBE {
                answer = MAYBE;
            }
        } else {
            let left = simplest_type(replace_parameters(condition.left, arguments));
            let right = simplest_type(replace_parameters(condition.right, arguments));
            let is_not_known = can_be_any_type(left) || can_be_any_type(right);
            if is_not_known {
                answer = MAYBE;
            } else if !make_types_equal(left, right) {
                return NO;
            }
        }
        i += 1;
    }
    return answer;
}

// Compare the use of a trait with one impl. Then the conditions of the impl must be true.
// The answer is YES, NO or MAYBE
unsafe fn try_impl(number: u32, trait_use_id: u32) -> u32 {
    let impl_info = impl_with_number(number);
    let arguments = new_arguments(parameters_count(impl_info.tree));
    if !unify_impl(replace_parameters(impl_info.of, arguments), trait_use_id) {
        return NO;
    }
    load_conditions(impl_info);
    let mut index: u32 = 0;
    while index < impl_info.sized_count {
        let one = resolve_variable(type_part(
            arguments,
            *SIZED_PLACES.add((impl_info.sized + index) as usize),
        ));
        let type_kind = type_(one).kind;
        let has_no_size = type_kind == TypeKind::Slice
            || type_kind == TypeKind::Dyn
            || type_kind == TypeKind::Primitive && type_(one).subject == K_STR
            || type_kind == TypeKind::Parameter && !is_sized(one);
        if has_no_size {
            return NO;
        }
        index += 1;
    }
    let answer = solve_conditions(&impl_info.conditions, arguments);
    if answer == NO {
        return NO;
    }
    FOUND_IMPL = impl_info.tree;
    FOUND_ARGUMENTS = arguments;
    return answer;
}

unsafe fn push_after(type_id: u32, first: u32) {
    let mut i = first;
    while i < type_(type_id).count {
        push_type(type_part(type_id, i));
        i += 1;
    }
}
