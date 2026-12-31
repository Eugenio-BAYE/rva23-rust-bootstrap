// Copyright (C) 2026 Eugenio BAYE

// What is true in the item that is read now. In `fn f<T: Ord>()`, T: Ord is true, and so is T: Eq
// because Ord needs it

// What is true in the item that is read now, with the traits that the others need
static mut FACTS: *mut Condition = 0 as *mut Condition;
static mut FACTS_COUNT: u32 = 0;
// It changes with the facts
static mut FACTS_TURN: u32 = 1;
static mut LAST_TURN: u32 = 1;
// First one that is true now
static mut FACTS_START: u32 = 0;
// Crate of the item that is read now, 0 to use the impls of all the crates
static mut READING_CRATE: u32 = 0;

unsafe fn fact_with_number<'a>(number: u32) -> &'a mut Condition {
    return &mut *FACTS.add(number as usize);
}

// Add something that is true in this item, like T: Ord, then what the trait itself asks
// for, like T: Eq
unsafe fn add_fact(left: u32, right: u32) {
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        let is_known_fact = fact.left == left && fact.right == right;
        if is_known_fact {
            return;
        }
        i += 1;
    }
    *fact_with_number(FACTS_COUNT) = Condition { left, right };
    FACTS_COUNT += 1;
    if right != 0 {
        return;
    }
    // What the trait needs
    let list = trait_conditions(type_(left).subject);
    let first = list.first;
    let count = list.count;
    i = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        let own_left = replace_parameters(condition.left, left);
        let mut own_right: u32 = 0;
        if condition.right != 0 {
            own_right = replace_parameters(condition.right, left);
        }
        add_fact(own_left, own_right);
        i += 1;
    }
}

// The answers that were kept for the old facts are not used any more
unsafe fn start_new_turn() {
    LAST_TURN += 1;
    FACTS_TURN = LAST_TURN;
}

/// Starts to work on an item: its conditions, and the ones of the items around, become the facts.
///
/// For a function in `impl<T: Clone> Clone for Vec<T>`, the facts are its own conditions, and
/// `T: Clone`.
unsafe fn enter_item(item: u32) {
    READING_CRATE = crate_with_tree(item);
    FACTS_COUNT = 0;
    UNSIZED_COUNT = 0;
    start_new_turn();
    let mut owner = item;
    while owner != 0 {
        add_facts_of(owner);
        owner = outside_item(owner);
    }
    // T::Name: Trait can be used with another name of the same type
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        fact.left = normal_parts(fact.left);
        i += 1;
    }
    start_new_turn();
}

unsafe fn add_facts_of(item: u32) {
    let first = CONDITIONS_COUNT;
    IS_ENTERING = true;
    add_conditions(item);
    IS_ENTERING = false;
    if tree(item).kind == Node::Trait {
        // Inside a trait, Self has this trait
        let start = STACK_COUNT;
        push_own_parameters(item);
        let trait_use_id = new_type(TypeKind::TraitUse, tree(item).other, 0, start);
        add_condition(trait_use_id, 0);
    }
    let end = CONDITIONS_COUNT;
    let mut i = first;
    while i < end {
        let condition = condition_with_number(i);
        // where u8: Trait does not say more than the impls
        let is_about_parameter = type_(condition.left).has & HAS_PARAMETER != 0;
        if is_about_parameter {
            add_fact(condition.left, condition.right);
        }
        i += 1;
    }
}

// To use other facts for a short time, then these ones again
struct SavedFacts {
    start: u32,
    count: u32,
    turn: u32,
    unsized_start: usize,
    unsized_count: usize,
}

unsafe fn save_facts() -> SavedFacts {
    return SavedFacts {
        start: FACTS_START,
        count: FACTS_COUNT,
        turn: FACTS_TURN,
        unsized_start: UNSIZED_START,
        unsized_count: UNSIZED_COUNT,
    };
}

unsafe fn restore_facts(saved: &SavedFacts) {
    FACTS_START = saved.start;
    FACTS_COUNT = saved.count;
    FACTS_TURN = saved.turn;
    UNSIZED_START = saved.unsized_start;
    UNSIZED_COUNT = saved.unsized_count;
}
