// Copyright (C) 2026 Eugenio BAYE

// The questions that have no answer yet, like T: Add when T is a variable. They wait in WAITS, and
// answer_waiting_questions asks them again until nothing changes

// A question that waits for the value of some variables: T: Trait, or T::Name == right. It is also
// a change of type from left to right, in CHANGES and CASTS
struct Wait {
    left: u32,
    // 0 for a TraitUse
    right: u32,
    // Tree of the value for a change of type
    tree: u32,
    is_done: bool,
}

static mut WAITS: *mut Wait = 0 as *mut Wait;
static mut WAITS_COUNT: usize = 0;
static mut WAITS_START: usize = 0;
// Conditions of the items, by tree
static mut ITEM_LISTS: *mut List = 0 as *mut List;
const TURNS_MAX: u32 = 50;

// Ask this question later
unsafe fn wait(left: u32, right: u32) {
    *WAITS.add(WAITS_COUNT) = Wait {
        left,
        right,
        tree: 0,
        is_done: false,
    };
    WAITS_COUNT += 1;
}

// The conditions of an item. They are found at the first use
unsafe fn conditions_of<'a>(item: u32) -> &'a List {
    let list = &mut *ITEM_LISTS.add(item as usize);
    if !list.is_ready {
        list.is_ready = true;
        list.first = CONDITIONS_COUNT;
        add_conditions(item);
        list.count = CONDITIONS_COUNT - list.first;
    }
    return list;
}

// The conditions of an item, with the arguments of a use
unsafe fn add_waits_of_item(item: u32, arguments: u32) {
    let list = conditions_of(item);
    let mut i: u32 = 0;
    while i < list.count {
        let condition = condition_with_number(list.first + i);
        let left = replace_parameters(condition.left, arguments);
        if condition.right == 0 {
            wait(without_trait_names(left), 0);
        } else {
            let right = replace_parameters(condition.right, arguments);
            make_types_equal(without_trait_names(left), without_trait_names(right));
        }
        i += 1;
    }
}

// Use what is known now, until nothing changes
unsafe fn answer_waiting_questions() {
    let mut turns: u32 = 0;
    while turns <= TURNS_MAX && learn_from_questions() {
        turns += 1;
    }
}

// Ask each question again. True if one has its answer, or gave a value to a variable
unsafe fn learn_from_questions() -> bool {
    let mut has_learned = false;
    let mut i = WAITS_START;
    while i < WAITS_COUNT {
        let question = &mut *WAITS.add(i);
        i += 1;
        if question.is_done {
            continue;
        }
        let before = TRAIL_COUNT;
        if question.right == 0 {
            question.is_done = try_trait(question.left);
        } else {
            question.is_done = try_equal(question.left, question.right);
        }
        has_learned |= question.is_done || TRAIL_COUNT != before;
    }
    return has_learned;
}

// Ask again if T: Trait is true. False if it must still wait
unsafe fn try_trait(wanted: u32) -> bool {
    let trait_use_id = resolve_all_variables(wanted);
    let answer = solve(trait_use_id);
    return answer != MAYBE || type_(trait_use_id).has & HAS_VARIABLE == 0;
}

// <T as Trait>::Name = right. False if it must still wait
unsafe fn try_equal(projection: u32, right: u32) -> bool {
    let left = simplest_type(projection);
    let must_wait = type_(left).kind == TypeKind::Projection && type_(left).has & HAS_VARIABLE != 0;
    if must_wait {
        return false;
    }
    let value = without_trait_names(left);
    // right can be a name too, like A::Item for an A that is not known yet
    if !make_types_equal(value, without_trait_names(right)) {
        wrong_type(0, right, value);
    }
    return true;
}

// The type, after some work if it is a variable
unsafe fn known_after_work(type_id: u32) -> u32 {
    let known_type = resolve_variable(type_id);
    if !is_unknown(known_type) {
        return known_type;
    }
    answer_waiting_questions();
    return resolve_variable(type_id);
}

// Without names of traits: if one depends on variables, it is a new variable
unsafe fn without_trait_names(type_id: u32) -> u32 {
    let known_type = resolve_all_variables(type_id);
    if type_(known_type).has & HAS_PROJECTION == 0 {
        return known_type;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        push_type(without_trait_names(type_part(known_type, i)));
        i += 1;
    }
    let type_info = type_(known_type);
    let inside = new_type(type_info.kind, type_info.subject, type_info.detail, start);
    if type_(inside).kind != TypeKind::Projection {
        return inside;
    }
    let simpler = resolve_all_variables(without_projections(inside));
    if type_(simpler).kind != TypeKind::Projection {
        if type_(inside).has & HAS_VARIABLE != 0 {
            wait(projection_use(inside), 0);
        }
        return without_trait_names(simpler);
    }
    if type_(simpler).has & HAS_VARIABLE == 0 {
        return simpler;
    }
    if is_only_a_name(simpler) {
        return simpler;
    }
    let variable = new_variable(ANY);
    wait(simpler, variable);
    return variable;
}

// X::Name<_> for a parameter X: Trait. No impl gives its value, so it stays a name, and
// &X::Name<_> can be compared with &&X::Name<u8>
unsafe fn is_only_a_name(projection: u32) -> bool {
    let trait_use_id = projection_use(projection);
    let can_change_later = type_(trait_use_id).has & HAS_VARIABLE != 0;
    if can_change_later {
        return false;
    }
    return solve(trait_use_id) == YES && FOUND_IMPL == 0;
}

// _ in a type is a new variable
unsafe fn with_new_variables(type_id: u32) -> u32 {
    if type_id == UNKNOWN {
        return new_variable(ANY);
    }
    let count = type_(type_id).count;
    if count == 0 {
        return type_id;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < count {
        push_type(with_new_variables(type_part(type_id, i)));
        i += 1;
    }
    let type_info = type_(type_id);
    return new_type(type_info.kind, type_info.subject, type_info.detail, start);
}

// If T: Trait is true for sure
unsafe fn is_true(trait_use_id: u32) -> bool {
    let before = TRAIL_COUNT;
    if solve(trait_use_id) == YES {
        return true;
    }
    go_back(before);
    return false;
}

// Before a change of type, more must be known about it
unsafe fn find_variables_inside(type_id: u32) {
    let known_type = type_(resolve_all_variables(type_id));
    let has_unknown_part = known_type.has & HAS_VARIABLE != 0
        && (known_type.kind != TypeKind::Variable || known_type.detail == ANY);
    if has_unknown_part {
        answer_waiting_questions();
    }
}
