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
// Count of the questions that are open now
static mut DEPTH: u32 = 0;
const DEEPEST_QUESTION: u32 = 60;
// These questions
static mut SOLVING: [u32; 64] = [0; 64];
const NOT_REPEATED: u32 = 0xffffffff;
// The first open question that was found again below the current one, or NOT_REPEATED. Until
// that question has its answer, the answers below it are not sure
static mut FIRST_REPEATED: u32 = 0xffffffff;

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

/// Answers the question "is T: Trait true?" with YES, NO or MAYBE.
///
/// For `Vec<_>: Extend<u8>`, the answer is YES if only one impl is possible, and the variable `_`
/// gets the value `u8`. The impl and its arguments are in FOUND_IMPL and FOUND_ARGUMENTS.
unsafe fn solve(trait_use_id: u32) -> u32 {
    forget_impl();
    if DEPTH > DEEPEST_QUESTION {
        note_repeated(0);
        return MAYBE;
    }
    let question = normal_parts(resolve_all_variables(trait_use_id));
    let is_always_the_same = type_(question).has == 0;
    let known = &mut *KNOWN_USES.add(question as usize);
    let is_already_solved = is_always_the_same && known.is_known;
    if is_already_solved {
        FOUND_IMPL = known.found;
        FOUND_ARGUMENTS = known.arguments;
        FOUND_BOUND = false;
        return known.answer;
    }
    let answer_from_open = answer_if_open(question);
    if answer_from_open != NO_ANSWER {
        return answer_from_open;
    }
    let had_unseen_impl = HAS_UNSEEN_IMPL;
    let repeated_before = FIRST_REPEATED;
    HAS_UNSEEN_IMPL = false;
    FIRST_REPEATED = NOT_REPEATED;
    SOLVING[DEPTH as usize] = question;
    DEPTH += 1;
    let answer = solve_use(question);
    DEPTH -= 1;
    // Not sure if it used the answer of a question that is still open
    let is_sure = FIRST_REPEATED >= DEPTH;
    if is_sure {
        FIRST_REPEATED = NOT_REPEATED;
    }
    note_repeated(repeated_before);
    let can_be_kept = is_always_the_same && is_sure && !FOUND_BOUND && !HAS_UNSEEN_IMPL;
    HAS_UNSEEN_IMPL = HAS_UNSEEN_IMPL || had_unseen_impl;
    if can_be_kept {
        keep_answer(known, answer);
    }
    return answer;
}

// If a question needs itself, it is already open: its answer, or NO_ANSWER if it is not open
unsafe fn answer_if_open(question: u32) -> u32 {
    let has_variable = type_(question).has & HAS_VARIABLE != 0;
    let mut i: u32 = 0;
    while i < DEPTH {
        let open_question = SOLVING[i as usize];
        // With variables, each step would have new ones, without end
        let is_open_with_variables = has_variable && is_same_shape(open_question, question);
        if is_open_with_variables {
            note_repeated(i);
            return MAYBE;
        }
        if open_question == question {
            note_repeated(i);
            return NO;
        }
        i += 1;
    }
    return NO_ANSWER;
}

unsafe fn keep_answer(known: &mut KnownUse, answer: u32) {
    let mut arguments = FOUND_ARGUMENTS;
    if arguments != 0 {
        arguments = resolve_all_variables(arguments);
        if type_(arguments).has != 0 {
            return;
        }
    }
    *known = KnownUse {
        is_known: true,
        answer,
        found: FOUND_IMPL,
        arguments,
    };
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
    let is_enough = is_same && !IS_MANY;
    if is_enough {
        return true;
    }
    if is_same {
        let use_of_bound = resolve_all_variables(wanted);
        let is_only_use = FOUND_USE == 0 || FOUND_USE == use_of_bound;
        FOUND_USE = if is_only_use { use_of_bound } else { MANY };
    }
    go_back(before);
    return false;
}

// What was read does not say if the type has the trait
const NO_ANSWER: u32 = 3;

// With the conditions of the item that uses the trait
unsafe fn solve_with_facts(trait_use_id: u32, type_id: u32) -> u32 {
    let wanted_trait = type_(trait_use_id).subject;
    let many_before = IS_MANY;
    let found_before = FOUND_USE;
    IS_MANY = type_(trait_use_id).has & HAS_VARIABLE != 0;
    FOUND_USE = 0;
    let mut is_found = false;
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT && !is_found {
        let fact = fact_with_number(i).left;
        let is_right_trait =
            type_(fact).kind == TypeKind::TraitUse && type_(fact).subject == wanted_trait;
        if is_right_trait {
            is_found = is_same_use(fact, trait_use_id);
        }
        i += 1;
    }
    // The conditions of the item are stronger than the bounds of the names
    let needs_own_bounds = !is_found && FOUND_USE == 0;
    if needs_own_bounds {
        is_found = solve_with_bounds(trait_use_id, type_id);
    }
    let found = FOUND_USE;
    IS_MANY = many_before;
    FOUND_USE = found_before;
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
    let mut best_answer = NO;
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let answer = answer_of_impl(number, trait_use_id, before);
        if answer != NO {
            // With a variable, an impl that is only possible cannot replace another one
            let can_replace = answer == YES || !has_variable;
            let can_stay = best_answer == YES || !has_variable;
            let is_better = best == 0 || is_more_special(number, best) && can_replace;
            let is_worse = best != 0 && is_more_special(best, number) && can_stay;
            let are_both_possible = !is_better && !is_worse;
            if are_both_possible {
                FOUND_IMPL = 0;
                FOUND_BOUND = false;
                return MAYBE;
            }
            if is_better {
                best = number;
                best_answer = answer;
            }
        }
        number = impl_with_number(number).next;
    }
    if best == 0 {
        return NO;
    }
    // Once more, to give the values to the variables
    try_impl(best, trait_use_id);
    FOUND_BOUND = false;
    return best_answer;
}

// For an answer that is not from an impl: a type inside the question can have found one
unsafe fn forget_impl() {
    FOUND_IMPL = 0;
    FOUND_ARGUMENTS = 0;
}

unsafe fn solve_use(trait_use_id: u32) -> u32 {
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
    let answer = solve_compiler_trait(trait_use_id, type_id);
    if answer != NO_ANSWER {
        forget_impl();
        return answer;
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
    // In this order, because an equality can give the variables of the next conditions
    let mut i: u32 = 0;
    while i < count {
        let condition_answer = solve_condition(condition_with_number(first + i), arguments);
        if condition_answer == NO {
            return NO;
        }
        if condition_answer == MAYBE {
            answer = MAYBE;
        }
        i += 1;
    }
    return answer;
}

unsafe fn solve_condition(condition: &Condition, arguments: u32) -> u32 {
    let left = replace_parameters(condition.left, arguments);
    if condition.right == 0 {
        return solve(left);
    }
    let right_type = condition.right;
    let left_value = simplest_type(left);
    let right_value = simplest_type(replace_parameters(right_type, arguments));
    return solve_equality(left_value, right_value);
}

/// Compares a question with one impl: YES, NO or MAYBE.
///
/// With `Vec<u8>: Clone` and `impl<T: Clone> Clone for Vec<T>`, T is u8, then the condition
/// `u8: Clone` must be true.
unsafe fn try_impl(number: u32, trait_use_id: u32) -> u32 {
    let impl_info = impl_with_number(number);
    let arguments = new_arguments(parameters_count(impl_info.tree));
    if !unify_impl(replace_parameters(impl_info.of, arguments), trait_use_id) {
        return NO;
    }
    load_conditions(impl_info);
    if !have_sizes(impl_info, arguments) {
        return NO;
    }
    let answer = solve_conditions(&impl_info.conditions, arguments);
    if answer == NO {
        return NO;
    }
    FOUND_IMPL = impl_info.tree;
    FOUND_ARGUMENTS = arguments;
    return answer;
}

// If the arguments of an impl have a size, for its parameters without ?Sized
unsafe fn have_sizes(impl_info: &Impl, arguments: u32) -> bool {
    let mut i: u32 = 0;
    while i < impl_info.sized_count {
        let parameter = *SIZED_PLACES.add((impl_info.sized + i) as usize);
        let argument = resolve_variable(type_part(arguments, parameter));
        let is_unsized_parameter =
            type_(argument).kind == TypeKind::Parameter && !is_sized(argument);
        let has_no_size = is_never_sized(argument) || is_unsized_parameter;
        if has_no_size {
            return false;
        }
        i += 1;
    }
    return true;
}
