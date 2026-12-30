// Copyright (C) 2026 Eugenio BAYE

// Type of each value and pattern in the functions
//
// The source gives few types: in "let a = 1; let b: u8 = a;" the type of a is only known
// after the second let. So each value is read once, from top to bottom, and a type that
// is not known is a variable (see traits.rs). Here 1 is a number of any size, and the
// second let makes it a u8. A number that never needs another type is an i32, or an f64.
//
// infer_value(value_tree, wanted_type) reads the value and gives its type. wanted_type is the type
// that the code around hopes for, or 0. It is only a help: the type of the result can be
// another one.
// infer_value_as(value_tree, type_id) is for a value that must get this type. Rust can
// change some values without a cast, like &[u8; 4] to &[u8], or &Box<T> to &T: can_become says if
// it is possible.
//
// Some questions have no answer yet, like T: Add when T is a variable. They wait in WAITS,
// and answer_waiting_questions() asks them again until nothing changes.
//
// The results for lower.rs are in tables by tree, like TREE_TYPES (type of each value)
// and DEREFS (count of * that the source does not write)

// Items of core that the language uses

const C_ADD: usize = 0;
const C_SUB: usize = 1;
const C_MUL: usize = 2;
const C_DIV: usize = 3;
const C_REM: usize = 4;
const C_BIT_AND: usize = 5;
const C_BIT_OR: usize = 6;
const C_BIT_XOR: usize = 7;
const C_SHL: usize = 8;
const C_SHR: usize = 9;
// With = : the same order
const C_ADD_ASSIGN: usize = 10;
const C_NOT: usize = 20;
const C_NEG: usize = 21;
const C_DEREF: usize = 22;
const C_INDEX: usize = 23;
const C_RANGE: usize = 24;
const C_RANGE_FROM: usize = 25;
const C_RANGE_TO: usize = 26;
const C_RANGE_FULL: usize = 27;
const C_RANGE_INCLUSIVE: usize = 28;
const C_RANGE_TO_INCLUSIVE: usize = 29;
const C_TRY: usize = 30;
const C_FROM_RESIDUAL: usize = 31;
const C_FN_ONCE: usize = 32;
const C_PARTIAL_EQ: usize = 33;
const C_PARTIAL_ORD: usize = 34;
const C_ITERATOR: usize = 35;
const C_INTO_ITERATOR: usize = 36;
const C_ARGUMENTS: usize = 37;
const C_CSTR: usize = 38;
const C_FUTURE: usize = 39;
const C_INTO_FUTURE: usize = 40;
const C_RESIDUAL: usize = 41;
const C_DEREF_PURE: usize = 42;
const C_YEET: usize = 43;
const CORE_COUNT: usize = 44;

static mut CORE: [u32; 44] = [0; 44];

unsafe fn core_item(module: &[u8], name: &[u8]) -> u32 {
    let core_root = crate_(find_crate(K_CORE)).root;
    let module_binding = find_binding(core_root, TYPES, name_number(module));
    let binding = find_binding(bound_definition(module_binding), TYPES, name_number(name));
    return bound_definition(binding);
}

// Find the items of core that the language uses, like Add for +
unsafe fn find_core() {
    COPY_TRAIT = core_item(b"marker", b"Copy");
    FREEZE_TRAIT = core_item(b"marker", b"Freeze");
    FN_TRAIT = core_item(b"ops", b"Fn");
    FN_MUT_TRAIT = core_item(b"ops", b"FnMut");
    let names: [&[u8]; 44] = [
        b"Add",
        b"Sub",
        b"Mul",
        b"Div",
        b"Rem",
        b"BitAnd",
        b"BitOr",
        b"BitXor",
        b"Shl",
        b"Shr",
        b"AddAssign",
        b"SubAssign",
        b"MulAssign",
        b"DivAssign",
        b"RemAssign",
        b"BitAndAssign",
        b"BitOrAssign",
        b"BitXorAssign",
        b"ShlAssign",
        b"ShrAssign",
        b"Not",
        b"Neg",
        b"Deref",
        b"Index",
        b"Range",
        b"RangeFrom",
        b"RangeTo",
        b"RangeFull",
        b"RangeInclusive",
        b"RangeToInclusive",
        b"Try",
        b"FromResidual",
        b"FnOnce",
        b"PartialEq",
        b"PartialOrd",
        b"Iterator",
        b"IntoIterator",
        b"Arguments",
        b"CStr",
        b"Future",
        b"IntoFuture",
        b"Residual",
        b"DerefPure",
        b"Yeet",
    ];
    let mut i: usize = 0;
    while i < CORE_COUNT {
        let module: &[u8] = if i <= C_FN_ONCE || i >= C_RESIDUAL {
            b"ops"
        } else if i <= C_PARTIAL_ORD {
            b"cmp"
        } else if i <= C_INTO_ITERATOR {
            b"iter"
        } else if i == C_ARGUMENTS {
            b"fmt"
        } else if i == C_CSTR {
            b"ffi"
        } else {
            b"future"
        };
        CORE[i] = core_item(module, names[i]);
        i += 1;
    }
}

// Functions and constants with a name, in the impls without trait and in the traits

struct Member {
    // Impl or Trait
    owner: u32,
    tree: u32,
    next: u32,
}

static mut MEMBERS: *mut Member = 0 as *mut Member;
static mut MEMBERS_COUNT: u32 = 0;
// By name
static mut MEMBER_FIRST: *mut u32 = 0 as *mut u32;

unsafe fn first_member_with_name(name: u32) -> u32 {
    return *MEMBER_FIRST.add(name as usize);
}

unsafe fn member_with_number<'a>(number: u32) -> &'a mut Member {
    return &mut *MEMBERS.add(number as usize);
}

unsafe fn add_members(list: u32, owner: u32) {
    let mut member = tree(list).first;
    while member != 0 {
        let kind = tree(member).kind;
        if kind == Node::Items {
            add_members(member, owner);
        }
        let is_member = kind == Node::Function || kind == Node::Constant;
        if is_member {
            MEMBERS_COUNT += 1;
            let first = MEMBER_FIRST.add(tree(member).value as usize);
            *member_with_number(MEMBERS_COUNT) = Member {
                owner,
                tree: member,
                next: *first,
            };
            *first = MEMBERS_COUNT;
        }
        member = tree(member).next;
    }
}

// What is known about the trees

// Type of a value or of a pattern
static mut TREE_TYPES: *mut u32 = 0 as *mut u32;
// Type of the variable of a PatternName or of a SelfParameter
static mut VARIABLE_TYPES: *mut u32 = 0 as *mut u32;
// What a tree uses. For a method call it is the FunctionItem, and for a path it is one
// too: the function, the constant or the Constructor with its arguments. For the value
// or the pattern of a struct, it is the tree of the Fields
static mut CALLS: *mut u32 = 0 as *mut u32;

unsafe fn used_by_tree(tree_id: u32) -> u32 {
    return *CALLS.add(tree_id as usize);
}

unsafe fn set_used_by_tree(tree_id: u32, value: u32) {
    *CALLS.add(tree_id as usize) = value;
}

unsafe fn type_of_variable(pattern_tree: u32) -> u32 {
    return *VARIABLE_TYPES.add(pattern_tree as usize);
}

unsafe fn type_of_tree(tree_id: u32) -> u32 {
    return *TREE_TYPES.add(tree_id as usize);
}

// What happens to a value before its use, in this order. In a pattern, DEREFS and BORROW
// say how many references are removed and if the variable takes a reference
// Number of *
static mut DEREFS: *mut u8 = 0 as *mut u8;
// Then the type after &, or 0
static mut BORROW: *mut u32 = 0 as *mut u32;
// Then the type after a change like &[T; 3] to &[T], or 0
static mut CHANGE: *mut u32 = 0 as *mut u32;
// The values that must have another type, with this type
static mut AIMS: *mut Wait = 0 as *mut Wait;
static mut AIMS_COUNT: usize = 0;

unsafe fn changed_type_of(value_tree: u32) -> u32 {
    return *CHANGE.add(value_tree as usize);
}

unsafe fn borrow_type_of(tree_id: u32) -> u32 {
    return *BORROW.add(tree_id as usize);
}

unsafe fn set_borrow_type_of(tree_id: u32, value: u32) {
    *BORROW.add(tree_id as usize) = value;
}

unsafe fn derefs_count_of(tree_id: u32) -> u8 {
    return *DEREFS.add(tree_id as usize);
}

unsafe fn set_derefs_count_of(tree_id: u32, value: u8) {
    *DEREFS.add(tree_id as usize) = value;
}

// The value has the type from, and to where it is used
unsafe fn note_wanted_type(value_tree: u32, from_type: u32, to_type: u32) {
    *AIMS.add(AIMS_COUNT) = Wait {
        left: from_type,
        right: to_type,
        tree: value_tree,
        is_done: false,
    };
    AIMS_COUNT += 1;
}

// Conditions that wait for the value of some variables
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

struct AnyLoop {
    tree: u32,
    label: u32,
    // Type of the values after break, 0 if there is none
    result: u32,
    // Variable for the final type
    cell: u32,
    has_break: bool,
}

static mut LOOPS: *mut AnyLoop = 0 as *mut AnyLoop;
static mut LOOPS_COUNT: usize = 0;

unsafe fn loop_with_number<'a>(number: usize) -> &'a mut AnyLoop {
    return &mut *LOOPS.add(number);
}

// The two types of each value as type. They say something only at the end
static mut CASTS: *mut Wait = 0 as *mut Wait;
static mut CASTS_COUNT: usize = 0;

unsafe fn cast_with_number<'a>(number: usize) -> &'a mut Wait {
    return &mut *CASTS.add(number);
}

// Say how a value of the type from becomes to. false if it can not
unsafe fn find_steps(value_tree: u32, from: u32, to: u32) -> bool {
    let from_type = simplest_type(from);
    let to_type = simplest_type(to);
    // The last arguments of a C function can have any type
    let is_same_or_any = from_type == to_type
        || from_type == NEVER
        || to_type == UNKNOWN
        || type_(to_type).kind == TypeKind::Variable;
    if is_same_or_any {
        return true;
    }
    let type_info = type_(from_type);
    let other_info = type_(to_type);
    let is_reference =
        other_info.kind == TypeKind::Reference || other_info.kind == TypeKind::Pointer;
    let changes_reference = type_info.kind != TypeKind::Reference
        || !is_reference
        || type_info.subject < other_info.subject;
    if changes_reference {
        if !can_become(from_type, to_type) {
            return false;
        }
        keep_type(CHANGE.add(value_tree as usize), to_type);
        return true;
    }
    let mut type_id = type_part(from_type, INSIDE_TYPE);
    let mut steps: u8 = 1;
    while type_id != 0 && steps < 14 {
        let before = TRAIL_COUNT;
        let is_same = make_types_equal(type_id, type_part(to_type, INSIDE_TYPE));
        if !is_same {
            go_back(before);
        }
        let is_reached = is_same || can_lose_size(type_id, type_part(to_type, INSIDE_TYPE));
        if is_reached {
            set_derefs_count_of(value_tree, steps);
            let borrowed = type_of(other_info.kind, other_info.subject, type_id);
            keep_type(BORROW.add(value_tree as usize), borrowed);
            if !is_same {
                keep_type(CHANGE.add(value_tree as usize), to_type);
            }
            return true;
        }
        go_back(before);
        type_id = type_after_deref(type_id);
        steps += 1;
    }
    return false;
}

unsafe fn end_aims() {
    let mut i: usize = 0;
    while i < AIMS_COUNT {
        let aim = &*AIMS.add(i);
        if !find_steps(aim.tree, aim.left, aim.right) {
            wrong_type(aim.tree, aim.left, aim.right);
        }
        i += 1;
    }
    AIMS_COUNT = 0;
    i = 0;
    while i < CASTS_COUNT {
        let before = TRAIL_COUNT;
        let cast = cast_with_number(i);
        // The other casts are for numbers and pointers
        if !find_steps(cast.tree, cast.left, cast.right) {
            go_back(before);
        }
        i += 1;
    }
    CASTS_COUNT = 0;
}

unsafe fn end_casts() {
    let mut i: usize = 0;
    while i < CASTS_COUNT {
        let from = resolve_variable(cast_with_number(i).left);
        let to = resolve_variable(cast_with_number(i).right);
        let before = TRAIL_COUNT;
        let has_failed_try = type_(to).has & HAS_VARIABLE != 0 && !can_become(from, to);
        if has_failed_try {
            go_back(before);
            // *const T as *const _
            let can_give_type = type_(to).kind == TypeKind::Pointer && type_(from).count == 1;
            if can_give_type {
                make_types_equal(type_part(from, INSIDE_TYPE), type_part(to, INSIDE_TYPE));
            }
        }
        i += 1;
    }
}

// The code after the last value is never run
static mut IS_LOST: bool = false;
static mut ERRORS: u32 = 0;
// The first error: tree, its type and the wanted one
static mut WRONG_TREE: u32 = 0;
static mut WRONG_TYPE: u32 = 0;
static mut WRONG_WANT: u32 = 0;

unsafe fn wrong_type(tree_id: u32, type_kind: u32, wanted_type: u32) {
    if ERRORS == 0 {
        WRONG_TREE = tree_id;
        WRONG_TYPE = type_kind;
        WRONG_WANT = wanted_type;
    }
    ERRORS += 1;
}

// Stop if the types of an item are wrong
unsafe fn check_types(item: u32) {
    if ERRORS == 0 {
        return;
    }
    flush();
    put(b"type ");
    put_type(resolve_all_variables(WRONG_TYPE));
    if WRONG_WANT != 0 {
        put(b" and not ");
        put_type(resolve_all_variables(WRONG_WANT));
    }
    put(b"\n");
    let at = tree(if WRONG_TREE == 0 { item } else { WRONG_TREE });
    fail_at(
        token(at.token as usize).file,
        at.start as usize,
        b"wrong type here",
    );
}
// Conditions of the items, by tree
static mut ITEM_LISTS: *mut List = 0 as *mut List;

// Without a change if the types are different
unsafe fn try_unify(first: u32, second: u32) -> bool {
    let before = TRAIL_COUNT;
    if make_types_equal(first, second) {
        return true;
    }
    go_back(before);
    return false;
}

// The conditions of an item, with the arguments of a use
unsafe fn add_waits_of_item(item: u32, arguments: u32) {
    let list = &mut *ITEM_LISTS.add(item as usize);
    if !list.is_ready {
        list.is_ready = true;
        list.first = CONDITIONS_COUNT;
        add_conditions(item);
        list.count = CONDITIONS_COUNT - list.first;
    }
    let first = list.first;
    let count = list.count;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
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

struct FoundMember {
    // 0 if there is none
    number: u32,
    answer: u32,
}

struct Body {
    item: u32,
    module: u32,
    // Type of return, 0 in a constant
    result: u32,
    // In a try block without a type: the type of its last value. Or 0
    try_output: u32,
}

unsafe fn init_infer() {
    MEMBERS = reserve_memory() as *mut Member;
    MEMBER_FIRST = reserve_memory() as *mut u32;
    TREE_TYPES = reserve_memory() as *mut u32;
    VARIABLE_TYPES = reserve_memory() as *mut u32;
    CALLS = reserve_memory() as *mut u32;
    init_captures();
    VARIABLE_CLOSURE = reserve_memory() as *mut u32;
    CLOSURE_OUTSIDE = reserve_memory() as *mut u32;
    LOOPS = reserve_memory() as *mut AnyLoop;
    DEREFS = reserve_memory();
    BORROW = reserve_memory() as *mut u32;
    CHANGE = reserve_memory() as *mut u32;
    AIMS = reserve_memory() as *mut Wait;
    CASTS = reserve_memory() as *mut Wait;
    WAITS = reserve_memory() as *mut Wait;
    KEPT_TYPES = reserve_memory() as *mut u64;
    ITEM_LISTS = reserve_memory() as *mut List;
}

unsafe fn wait(left: u32, right: u32) {
    *WAITS.add(WAITS_COUNT) = Wait {
        left,
        right,
        tree: 0,
        is_done: false,
    };
    WAITS_COUNT += 1;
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
    return new_type(
        type_(type_id).kind,
        type_(type_id).subject,
        type_(type_id).detail,
        start,
    );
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
    let inside = new_type(
        type_(known_type).kind,
        type_(known_type).subject,
        type_(known_type).detail,
        start,
    );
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

const TURNS_MAX: u32 = 50;

// Use what is known now, until nothing changes
unsafe fn answer_waiting_questions() {
    let mut turns: u32 = 0;
    loop {
        let mut has_changed = false;
        let mut i = WAITS_START;
        while i < WAITS_COUNT {
            let wait_info = &mut *WAITS.add(i);
            i += 1;
            if wait_info.is_done {
                continue;
            }
            let before = TRAIL_COUNT;
            wait_info.is_done = if wait_info.right == 0 {
                try_trait(wait_info.left)
            } else {
                try_equal(wait_info.left, wait_info.right)
            };
            let has_learned = wait_info.is_done || TRAIL_COUNT != before;
            if has_learned {
                has_changed = true;
            }
        }
        turns += 1;
        let is_finished = !has_changed || turns > TURNS_MAX;
        if is_finished {
            return;
        }
    }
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
    let is_projection_known =
        type_(left).kind != TypeKind::Projection || type_(left).has & HAS_VARIABLE == 0;
    if is_projection_known {
        let value = without_trait_names(left);
        // right can be a name too, like A::Item for an A that is not known yet
        if !make_types_equal(value, without_trait_names(right)) {
            wrong_type(0, right, value);
        }
    }
    return is_projection_known;
}

// The type, after some work if it is a variable
unsafe fn known_after_work(type_id: u32) -> u32 {
    let known_type = resolve_variable(type_id);
    let is_solid = !is_unknown(known_type);
    if is_solid {
        return known_type;
    }
    answer_waiting_questions();
    return resolve_variable(type_id);
}

unsafe fn named_type(meaning: u32, left: u32) -> u32 {
    let start = STACK_COUNT;
    if left != 0 {
        push_type(left);
    }
    return new_type(TypeKind::Named, meaning, 0, start);
}

unsafe fn use_of(meaning: u32, type_id: u32, other: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(type_id);
    if other != 0 {
        push_type(other);
    }
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// Type of <type_id as Trait<other>>::Name
unsafe fn name_type(core: usize, name: &[u8], type_id: u32, other: u32) -> u32 {
    let trait_use_id = use_of(CORE[core], type_id, other);
    let wanted_name = trait_name(CORE[core], name_number(name));
    return without_trait_names(name_of_use(trait_use_id, wanted_name));
}

unsafe fn is_true(trait_use_id: u32) -> bool {
    let before = TRAIL_COUNT;
    if solve(trait_use_id) == YES {
        return true;
    }
    go_back(before);
    return false;
}

fn is_number_kind(type_kind: TypeKind) -> bool {
    return type_kind == TypeKind::Primitive || type_kind == TypeKind::Variable;
}

unsafe fn is_numeric(type_id: u32) -> bool {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Variable {
        return type_info.detail != ANY;
    }
    return type_info.kind == TypeKind::Primitive
        && (is_integer_name(type_info.subject) || is_float_name(type_info.subject));
}

unsafe fn is_primitive(type_id: u32, name: u32) -> bool {
    return type_(type_id).kind == TypeKind::Primitive && type_(type_id).subject == name;
}

unsafe fn has_size(type_id: u32) -> bool {
    return type_(type_id).kind != TypeKind::Slice
        && type_(type_id).kind != TypeKind::Dyn
        && !is_primitive(type_id, K_STR);
}

// Type of the last field, inside the structs
unsafe fn last_part(type_id: u32) -> u32 {
    let known_type = resolve_variable(type_id);
    if !is_named(type_(known_type), Def::Struct) {
        return known_type;
    }
    let field = tree(child(type_tree(known_type), STRUCT_FIELDS)).last;
    return if field == 0 {
        known_type
    } else {
        last_part(type_of_field(field, known_type))
    };
}

// The type that * gives, or 0
unsafe fn type_after_deref(type_id: u32) -> u32 {
    let known_type = known_after_work(type_id);
    let type_info = type_(known_type);
    if type_info.kind == TypeKind::Reference {
        return known_after_work(type_part(known_type, INSIDE_TYPE));
    }
    let has_no_deref = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Primitive
        || type_info.kind == TypeKind::Slice
        || type_info.kind == TypeKind::Array
        || type_info.kind == TypeKind::Tuple
        || type_info.kind == TypeKind::Pointer;
    if has_no_deref {
        return 0;
    }
    // Arc<_, _> can be enough to know what is inside
    let before = TRAIL_COUNT;
    let answer = solve(use_of(CORE[C_DEREF], known_type, 0));
    if answer != YES {
        go_back(before);
    }
    if answer == NO {
        return 0;
    }
    return known_after_work(name_type(C_DEREF, b"Target", known_type, 0));
}

// &T to &U or *const U, or *const T to *const U
unsafe fn can_pointer_become(from_type: u32, to_type: u32) -> bool {
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let before = TRAIL_COUNT;
    let inside = resolve_variable(type_part(to_type, INSIDE_TYPE));
    if make_types_equal(type_part(from_type, INSIDE_TYPE), inside) {
        return true;
    }
    go_back(before);
    if can_lose_size(type_part(from_type, INSIDE_TYPE), inside) {
        return true;
    }
    go_back(before);
    if from_info.kind == TypeKind::Pointer {
        return false;
    }
    let mut type_id = type_after_deref(type_part(from_type, INSIDE_TYPE));
    let mut steps: u32 = 0;
    while type_id != 0 && steps < 12 {
        let here = TRAIL_COUNT;
        let fits_inside = make_types_equal(type_id, inside)
            || to_info.kind == TypeKind::Reference && can_lose_size(type_id, inside);
        if fits_inside {
            return true;
        }
        go_back(here);
        type_id = type_after_deref(type_id);
        steps += 1;
    }
    return false;
}

// Box<T> to Box<dyn Trait>: only the first part can change
unsafe fn can_first_part_become(from_type: u32, to_type: u32) -> bool {
    let count = type_(from_type).count;
    let mut i: u32 = 1;
    while i < count {
        if !make_types_equal(type_part(from_type, i), type_part(to_type, i)) {
            return false;
        }
        i += 1;
    }
    return can_lose_size(
        type_part(from_type, INSIDE_TYPE),
        type_part(to_type, INSIDE_TYPE),
    ) || can_become(
        type_part(from_type, INSIDE_TYPE),
        type_part(to_type, INSIDE_TYPE),
    );
}

// If a type can become another one without a word in the source: &mut T to &T, &[T; 3]
// to &[T]...
unsafe fn can_become(from: u32, to: u32) -> bool {
    let from_type = resolve_variable(from);
    let to_type = resolve_variable(to);
    let is_already_right = from_type == to_type || from_type == NEVER;
    if is_already_right {
        return true;
    }
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let has_variable = from_info.kind == TypeKind::Variable || to_info.kind == TypeKind::Variable;
    if has_variable {
        return make_types_equal(from_type, to_type);
    }
    let before = TRAIL_COUNT;
    let can_be_pointer = (from_info.kind == TypeKind::Reference
        || from_info.kind == TypeKind::Pointer && to_info.kind == TypeKind::Pointer)
        && (to_info.kind == TypeKind::Reference || to_info.kind == TypeKind::Pointer)
        && (from_info.subject != 0 || to_info.subject == 0);
    if can_be_pointer {
        return can_pointer_become(from_type, to_type);
    }
    let is_function_to_pointer = to_info.kind == TypeKind::FunctionPointer
        && (from_info.kind == TypeKind::FunctionItem || from_info.kind == TypeKind::Closure);
    if is_function_to_pointer {
        let first = without_trait_names(function_signature(from_type));
        return make_types_equal(first, function_signature(to_type));
    }
    let are_function_pointers =
        from_info.kind == TypeKind::FunctionPointer && to_info.kind == TypeKind::FunctionPointer;
    if are_function_pointers {
        return make_types_equal(function_signature(from_type), function_signature(to_type));
    }
    if make_types_equal(from_type, to_type) {
        return true;
    }
    go_back(before);
    let is_same_struct = from_info.kind == TypeKind::Named
        && to_info.kind == TypeKind::Named
        && from_info.subject == to_info.subject
        && from_info.count > 0;
    if is_same_struct {
        return can_first_part_become(from_type, to_type);
    }
    return false;
}

// [T; 3] to [T], T to dyn Trait, S<[T; 3]> to S<[T]>
unsafe fn can_lose_size(from: u32, to: u32) -> bool {
    let from_type = resolve_variable(from);
    let to_type = resolve_variable(to);
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let is_array_to_slice = to_info.kind == TypeKind::Slice && from_info.kind == TypeKind::Array;
    if is_array_to_slice {
        return make_types_equal(
            type_part(from_type, INSIDE_TYPE),
            type_part(to_type, INSIDE_TYPE),
        );
    }
    let is_to_dyn = to_info.kind == TypeKind::Dyn && !is_unknown(from_type);
    if is_to_dyn {
        // The closure can learn its types from the trait
        let mut trait_use_id: u32 = 0;
        let mut i: u32 = 0;
        while i < to_info.count && from_info.kind != TypeKind::Dyn {
            let last_part = type_part(to_type, i);
            let start = STACK_COUNT;
            if type_(last_part).kind == TypeKind::TraitUse {
                push_type(from_type);
                push_parts(last_part);
                trait_use_id = new_type(TypeKind::TraitUse, type_(last_part).subject, 0, start);
                wait(trait_use_id, 0);
            }
            // Name = A in dyn Trait<Name = A>
            let is_name = type_(last_part).kind == TypeKind::Equal && trait_use_id != 0;
            if is_name {
                let name = type_(last_part).subject;
                let value = type_part(last_part, EQUAL_TYPE);
                wait(name_of_use(trait_use_id, name), value);
            }
            i += 1;
        }
        return true;
    }
    let is_same_struct = to_info.kind == TypeKind::Named
        && from_info.kind == TypeKind::Named
        && from_info.subject == to_info.subject
        && from_info.count > 0
        && from_info.subject != 0
        && definition(from_info.subject).kind == Def::Struct;
    if is_same_struct {
        return can_last_field_lose_size(from_type, to_type);
    }
    return false;
}

// S<[T; 3], U> to S<[T], U>: only the parameters that the last field uses can change
unsafe fn can_last_field_lose_size(from_type: u32, to_type: u32) -> bool {
    let item = type_tree(from_type);
    let last_field = tree(child(item, STRUCT_FIELDS)).last;
    if last_field == 0 {
        return false;
    }
    let written = type_from(child(last_field, FIELD_TYPE), item);
    let mut i: u32 = 0;
    while i < type_(from_type).count {
        let can_change = uses_parameter(written, i);
        let is_accepted =
            can_change || make_types_equal(type_part(from_type, i), type_part(to_type, i));
        if !is_accepted {
            return false;
        }
        i += 1;
    }
    return can_lose_size(
        replace_parameters(written, from_type),
        replace_parameters(written, to_type),
    );
}

// Before a change of type, find the variables inside
unsafe fn prepare(type_id: u32) {
    let known_type = type_(resolve_all_variables(type_id));
    let has_unknown_part = known_type.has & HAS_VARIABLE != 0
        && (known_type.kind != TypeKind::Variable || known_type.detail == ANY);
    if has_unknown_part {
        answer_waiting_questions();
    }
}

// Result of if and match: all the branches have the same type
struct Branches {
    // 0 before the first type that is not !
    result: u32,
    // Variable for the final type
    cell: u32,
}

impl Branches {
    // Add the type of one branch of an if or a match. The type of the whole is the one
    // that all the branches can become
    unsafe fn add(&mut self, value_tree: u32, type_id: u32) {
        note_wanted_type(value_tree, type_id, self.cell);
        prepare(type_id);
        let known_type = resolve_variable(type_id);
        if known_type == NEVER {
            return;
        }
        if self.result == 0 {
            self.result = known_type;
            return;
        }
        let before = TRAIL_COUNT;
        if can_become(known_type, self.result) {
            return;
        }
        go_back(before);
        // Two functions become pointers
        let old = resolve_variable(self.result);
        let are_two_functions = is_one_function(old) && is_one_function(known_type);
        if are_two_functions {
            self.result = function_pointer(old);
            if can_become(known_type, self.result) {
                return;
            }
        }
        if can_become(self.result, known_type) {
            self.result = known_type;
            return;
        }
        wrong_type(0, known_type, self.result);
    }

    unsafe fn end(&self) -> u32 {
        let type_id = if self.result == 0 { NEVER } else { self.result };
        let is_cell_free = type_(resolve_variable(self.cell)).kind == TypeKind::Variable;
        if is_cell_free {
            set_variable(resolve_variable(self.cell), type_id);
        }
        return type_id;
    }
}

// The type of a function or of a closure, that no other one has
unsafe fn is_one_function(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::FunctionItem
        || type_(type_id).kind == TypeKind::Closure;
}

unsafe fn function_pointer(type_id: u32) -> u32 {
    let signature = without_trait_names(function_signature(type_id));
    let start = STACK_COUNT;
    push_parts(type_part(signature, SIGNATURE_PARAMETERS));
    push_type(type_part(signature, SIGNATURE_RESULT));
    return new_type(TypeKind::FunctionPointer, 0, 0, start);
}

// Type of a parameter in a signature, or 0 if the signature does not say it
unsafe fn parameter_hope(signature: u32, index: u32) -> u32 {
    if signature == 0 {
        return 0;
    }
    let parameters = resolve_variable(type_part(signature, SIGNATURE_PARAMETERS));
    let is_known = type_(parameters).kind == TypeKind::Tuple && index < type_(parameters).count;
    return if is_known {
        type_part(parameters, index)
    } else {
        0
    };
}

// What the use of a closure says about it. parameters is a tuple, or 0
struct WantedSignature {
    parameters: u32,
    result: u32,
}

// dyn Fn(parameters) -> result
unsafe fn dyn_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i: u32 = 0;
    while i < type_(wanted_type).count {
        let bound = type_part(wanted_type, i);
        let has_parameters = type_(bound).kind == TypeKind::TraitUse && type_(bound).count == 1;
        if has_parameters {
            found.parameters = type_part(bound, FIRST_ARGUMENT);
        }
        if type_(bound).kind == TypeKind::Equal {
            found.result = type_part(bound, EQUAL_TYPE);
        }
        i += 1;
    }
    return found;
}

// A variable that must have Fn(parameters) -> result, from the list of what waits
unsafe fn variable_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i = WAITS_START;
    while i < WAITS_COUNT {
        let wait_info = &*WAITS.add(i);
        i += 1;
        let own = resolve_variable(type_part(wait_info.left, USE_SELF));
        if own != wanted_type {
            continue;
        }
        // T: Fn(parameters), or <T as FnOnce>::Output = result
        let has_result = wait_info.right != 0;
        let used = type_(wait_info.left).subject;
        let used_trait = if has_result {
            definition(used).parent
        } else {
            used
        };
        if !is_function_trait(used_trait) {
            continue;
        }
        if has_result {
            found.result = wait_info.right;
        }
        if found.parameters == 0 {
            found.parameters = resolve_variable(type_part(wait_info.left, USE_ARGUMENT));
        }
    }
    return found;
}

// impl Fn(parameters) -> result
unsafe fn opaque_signature(wanted_type: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let impl_tree = type_(wanted_type).subject;
    let first = CONDITIONS_COUNT;
    add_bounds(wanted_type, tree(impl_tree).first, opaque_item(impl_tree));
    let mut i = first;
    while i < CONDITIONS_COUNT {
        let condition = condition_with_number(i);
        i += 1;
        let used = type_(condition.left).subject;
        if condition.right == 0 {
            if is_function_trait(used) {
                found.parameters = without_trait_names(type_part(condition.left, USE_ARGUMENT));
            }
        } else if is_function_trait(definition(used).parent) {
            found.result = without_trait_names(condition.right);
        }
    }
    return found;
}

impl Body {
    unsafe fn save(&self, tree_id: u32, known_type: u32) -> u32 {
        keep_type(TREE_TYPES.add(tree_id as usize), known_type);
        return known_type;
    }

    unsafe fn type_in(&self, tree_id: u32) -> u32 {
        let written = type_from(tree_id, self.item);
        return without_trait_names(with_new_variables(written));
    }

    // The value must have this type, or can become it
    unsafe fn infer_value_as(&mut self, value_tree: u32, wanted_type: u32) {
        prepare(wanted_type);
        let type_id = self.infer_value(value_tree, wanted_type);
        self.become_type(value_tree, type_id, wanted_type);
    }

    unsafe fn become_type(&self, value_tree: u32, type_id: u32, wanted_type: u32) {
        note_wanted_type(value_tree, type_id, wanted_type);
        if resolve_variable(type_id) == NEVER {
            mark_lost(wanted_type);
        }
        prepare(type_id);
        let before = TRAIL_COUNT;
        if can_become(type_id, wanted_type) {
            return;
        }
        go_back(before);
        answer_waiting_questions();
        if can_become(type_id, wanted_type) {
            return;
        }
        go_back(before);
        wrong_type(value_tree, type_id, wanted_type);
    }
}

// Kind of a variable without a type because the code is never run
const LOST: u8 = 3;

// The value for this type never exists, like the result of || loop {}. If nothing else gives
// the type, end_variable does
unsafe fn mark_lost(wanted_type: u32) {
    let type_id = resolve_variable(wanted_type);
    let is_open = type_(type_id).kind == TypeKind::Variable && type_(type_id).detail == ANY;
    if is_open {
        set_number_kind_of_variable(type_(type_id).subject, LOST);
    }
}

const BY_VALUE: u32 = 0;
const BY_REFERENCE: u32 = 1;
const BY_MUT: u32 = 2;

// Second answers of some functions
static mut STRUCT_TYPE: u32 = 0;
static mut PATH_USE: u32 = 0;
// How self changes for the method that was found
static mut METHOD_BORROW: u32 = 0;
static mut METHOD_CHANGE: u32 = 0;
// Type of the value as the method takes it
static mut METHOD_SELF: u32 = 0;
static mut MEMBER_ARGUMENTS: u32 = 0;
static mut MEMBER_SELF: u32 = 0;
// The same arguments, then the ones of the method
static mut METHOD_ARGUMENTS: u32 = 0;

// If a crate can use a function of another one: #[unstable(feature = "a")] needs
// #![feature(a)]
// A function that is not stable is only used if there is no other
static mut ALLOWS_UNSTABLE: bool = false;

// If the type after as is useful for the value
unsafe fn is_soft(value_tree: u32) -> bool {
    let node = tree(value_tree);
    let is_around_value =
        node.kind == Node::Paren || node.kind == Node::Unary && node.value != b'*' as u32;
    if is_around_value {
        return is_soft(node.first);
    }
    return node.kind == Node::Literal || node.kind == Node::Closure;
}

// += to +
fn without_equal(operator: u32) -> u32 {
    return if operator >= THREE_CHARACTERS {
        operator & 0xffff
    } else {
        operator & 0xff
    };
}

// Place in CORE of the trait for an operator
fn operator_trait(operator: u32) -> usize {
    if operator == operator_made_of(b'+', 0, 0) {
        return C_ADD;
    }
    if operator == operator_made_of(b'-', 0, 0) {
        return C_SUB;
    }
    if operator == operator_made_of(b'*', 0, 0) {
        return C_MUL;
    }
    if operator == operator_made_of(b'/', 0, 0) {
        return C_DIV;
    }
    if operator == operator_made_of(b'%', 0, 0) {
        return C_REM;
    }
    if operator == operator_made_of(b'&', 0, 0) {
        return C_BIT_AND;
    }
    if operator == operator_made_of(b'|', 0, 0) {
        return C_BIT_OR;
    }
    if operator == operator_made_of(b'^', 0, 0) {
        return C_BIT_XOR;
    }
    if operator == operator_made_of(b'<', b'<', 0) {
        return C_SHL;
    }
    if operator == operator_made_of(b'>', b'>', 0) {
        return C_SHR;
    }
    let is_equality =
        operator == operator_made_of(b'=', b'=', 0) || operator == operator_made_of(b'!', b'=', 0);
    if is_equality {
        return C_PARTIAL_EQ;
    }
    return C_PARTIAL_ORD;
}

unsafe fn float_suffix(text: &[u8]) -> u32 {
    let mut i: usize = 1;
    while i < text.len() {
        if text[i] == b'f' {
            let mut start = i;
            while text[start - 1] == b'_' {
                start -= 1;
            }
            return name_number(&text[i..]);
        }
        i += 1;
    }
    return 0;
}

unsafe fn type_or_extern(tree_id: u32) -> bool {
    return tree(tree_id).kind == Node::Function;
}

unsafe fn is_function_trait(meaning: u32) -> bool {
    let name = definition(meaning).name;
    return is_core_trait(meaning) && (name == K_FN_TRAIT || name == K_FNMUT || name == K_FNONCE);
}

// If a bound can be about this type or one of its parts
unsafe fn has_rigid(type_id: u32) -> bool {
    if is_rigid(type_id) {
        return true;
    }
    let known_type = resolve_variable(type_id);
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        if has_rigid(type_part(known_type, i)) {
            return true;
        }
        i += 1;
    }
    return false;
}

// A type that only has the traits of its conditions
unsafe fn is_rigid(type_id: u32) -> bool {
    let type_kind = type_(resolve_variable(type_id)).kind;
    return type_kind == TypeKind::Parameter
        || type_kind == TypeKind::Projection
        || type_kind == TypeKind::Opaque
        || type_kind == TypeKind::Dyn;
}

unsafe fn type_tree(type_id: u32) -> u32 {
    return definition(type_(type_id).subject).tree;
}

// Field by its name, or by its place if the name is 0
unsafe fn named_field(fields: u32, name: u32, place: u32) -> u32 {
    let mut field = tree(fields).first;
    let mut index: u32 = 0;
    let is_place = name != 0 && is_digit(name_text(name)[0]);
    let mut wanted = place;
    if is_place {
        wanted = integer_value(name_text(name)).low as u32;
    }
    while field != 0 {
        let is_place_wanted = name == 0 || is_place;
        if is_place_wanted {
            if index == wanted {
                return field;
            }
        } else {
            if tree(field).value == name {
                return field;
            }
        }
        index += 1;
        field = tree(field).next;
    }
    return 0;
}

// module is where the field is used, 0 to see the private ones
unsafe fn field_type(type_id: u32, name: u32, place: u32, module: u32) -> u32 {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Tuple {
        let is_tuple_field = name == 0 && place < type_info.count;
        return if is_tuple_field {
            type_part(type_id, place)
        } else {
            0
        };
    }
    if type_info.kind != TypeKind::Named {
        return 0;
    }
    let meaning = definition(type_info.subject);
    let has_no_fields = meaning.kind != Def::Struct && meaning.kind != Def::Union;
    if has_no_fields {
        return 0;
    }
    let field = named_field(child(meaning.tree, STRUCT_FIELDS), name, place);
    let cannot_be_used =
        field == 0 || module != 0 && !is_visible(visibility_module(field, meaning.parent), module);
    if cannot_be_used {
        return 0;
    }
    let written = type_from(child(field, FIELD_TYPE), meaning.tree);
    return replace_parameters(written, type_id);
}

// Types of all the values of a function, a constant or a static
unsafe fn infer_item(function: u32) {
    let constant = constant_value(function);
    let module = if constant == 0 {
        tree(child(function, FUNCTION_BODY)).rest
    } else {
        tree(function).other
    };
    let is_field = tree(function).kind == Node::Field;
    enter_item(if is_field {
        tree(function).rest
    } else {
        function
    });
    NEEDS_CAPTURES = false;
    DEFINING = function;
    start_variables();
    LOOPS_COUNT = 0;
    IS_LOST = false;
    if constant == 0 {
        infer_function(function, module);
    } else {
        let mut body = Body {
            item: function,
            module,
            result: 0,
            try_output: 0,
        };
        let written = written_type(function);
        body.infer_value_as(constant, body.type_in(written));
    }
    end_variables(crate_of(module).edition);
    find_captures(if constant == 0 {
        child(function, FUNCTION_BODY)
    } else {
        constant
    });
    DEFINING = 0;
    check_types(function);
    forget_variables();
}

unsafe fn infer_function(function: u32, module: u32) {
    let result = without_projections(written_result(function));
    let mut body = Body {
        item: function,
        module,
        result,
        try_output: 0,
    };
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let type_id = without_projections(parameter_type(parameter, function));
        if tree(parameter).kind == Node::SelfParameter {
            keep_type(VARIABLE_TYPES.add(parameter as usize), type_id);
        } else {
            body.infer_pattern(tree(parameter).first, type_id, BY_VALUE);
        }
        parameter = tree(parameter).next;
    }
    add_hidden_waits(result);
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        if definer.function == function {
            let hidden_type = child(definer.alias, ALIAS_TYPE);
            add_hidden_waits(type_from(hidden_type, definer.alias));
        }
        i += 1;
    }
    body.infer_block_as(child(function, FUNCTION_BODY), result);
}

// The value that a function gives for impl Trait must have this trait
unsafe fn add_hidden_waits(type_id: u32) {
    if !is_defining(type_id) {
        let mut i: u32 = 0;
        while i < type_(type_id).count {
            add_hidden_waits(type_part(type_id, i));
            i += 1;
        }
        return;
    }
    let hidden = hidden_type(type_id);
    let mut i = CONDITIONS_COUNT;
    add_bounds(
        type_id,
        tree(type_(type_id).subject).first,
        opaque_item(type_(type_id).subject),
    );
    let end = CONDITIONS_COUNT;
    while i < end {
        let condition = condition_with_number(i);
        wait(with_type(condition.left, type_id, hidden), condition.right);
        if condition.right != 0 {
            add_hidden_waits(condition.right);
        }
        i += 1;
    }
}

// The type with new_one at the places of old
unsafe fn with_type(type_id: u32, old: u32, new_one: u32) -> u32 {
    if type_id == old {
        return new_one;
    }
    if type_(type_id).count == 0 {
        return type_id;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(with_type(type_part(type_id, i), old, new_one));
        i += 1;
    }
    return new_type(
        type_(type_id).kind,
        type_(type_id).subject,
        type_(type_id).detail,
        start,
    );
}

// Module of the names in a value, or 0
unsafe fn module_inside(value_tree: u32) -> u32 {
    let has_module =
        tree(value_tree).kind == Node::ValuePath || tree(value_tree).kind == Node::MethodCall;
    if has_module {
        return tree(value_tree).other;
    }
    let mut current = tree(value_tree).first;
    while current != 0 {
        let inside = module_inside(current);
        if inside != 0 {
            return inside;
        }
        current = tree(current).next;
    }
    return 0;
}

// Types in a value that is part of a type, like the length of an array
unsafe fn infer_length(value_tree: u32, item: u32) {
    let mut module = module_inside(value_tree);
    if module == 0 {
        module = crate_(CRATES_COUNT).root;
    }
    enter_item(item);
    NEEDS_CAPTURES = false;
    DEFINING = 0;
    start_variables();
    LOOPS_COUNT = 0;
    IS_LOST = false;
    let mut body = Body {
        item,
        module,
        result: 0,
        try_output: 0,
    };
    let wanted_type = *VALUE_WANTS.add(value_tree as usize);
    let type_id = if tree(value_tree).kind == Node::Block {
        body.infer_block(value_tree, wanted_type)
    } else {
        body.infer_value(value_tree, wanted_type)
    };
    if wanted_type != 0 {
        body.become_type(value_tree, type_id, wanted_type);
    }
    let is_any_integer = type_(resolve_variable(type_id)).kind == TypeKind::Variable;
    if is_any_integer {
        make_types_equal(type_id, primitive_type(K_USIZE));
    }
    end_variables(crate_of(module).edition);
    find_captures(value_tree);
    check_types(value_tree);
    forget_variables();
}

// A lost variable can be the same as another one, which then has the same end
unsafe fn end_lost_variable(variable: u32, edition: u32) {
    let type_id = resolve_variable(simple_type(TypeKind::Variable, variable, ANY));
    let is_open = type_(type_id).kind == TypeKind::Variable && type_(type_id).detail == ANY;
    if is_open {
        set_variable(type_id, if edition < 2024 { UNIT } else { NEVER });
    }
}

unsafe fn end_variable(variable: u32, kind: u32) {
    let type_id = simple_type(TypeKind::Variable, variable, kind);
    if number_kind_of_variable(variable) as u32 == kind {
        set_variable(
            type_id,
            primitive_type(if kind == INTEGER { K_I32 } else { K_F64 }),
        );
    }
}

// Give a type to the variables that nothing decided
unsafe fn end_variables(edition: u32) {
    answer_waiting_questions();
    // Numbers without a type are i32 or f64
    let mut turn: u32 = 0;
    while turn < 2 {
        let mut variable = FIRST_VARIABLE;
        while variable <= VARIABLES_COUNT {
            if number_kind_of_variable(variable) == LOST {
                end_lost_variable(variable, edition);
            }
            if type_in_variable(variable) == 0 {
                let kind = if turn == 0 { INTEGER } else { FLOAT };
                end_variable(variable, kind);
            }
            variable += 1;
        }
        turn += 1;
    }
    end_casts();
    answer_waiting_questions();
    end_aims();
}

// The variables of one item. The next item uses the same numbers again: with new numbers for
// each item, rustc needs hundreds of millions of types like &_ and (_, _)
static mut FIRST_VARIABLE: u32 = 1;
static mut FIRST_TRAIL: usize = 0;
static mut COUNT_BEFORE: u32 = 0;
// Addresses of the types that are read after the inference
static mut KEPT_TYPES: *mut u64 = 0 as *mut u64;
static mut KEPT_TYPES_COUNT: usize = 0;

// The code generation also makes variables. They have the numbers before this one, so that all
// the items have the same numbers
const FIRST_OF_ITEM: u32 = 0x1000000;

unsafe fn start_variables() {
    COUNT_BEFORE = VARIABLES_COUNT;
    VARIABLES_COUNT = FIRST_OF_ITEM - 1;
    FIRST_VARIABLE = FIRST_OF_ITEM;
    FIRST_TRAIL = TRAIL_COUNT;
    WAITS_START = WAITS_COUNT;
    KEPT_TYPES_COUNT = 0;
    // The ones before are from the code generation, which can still use them
    DRAFTS_COUNT = 0;
}

unsafe fn keep_type(place: *mut u32, type_id: u32) {
    *place = type_id;
    *KEPT_TYPES.add(KEPT_TYPES_COUNT) = place as u64;
    KEPT_TYPES_COUNT += 1;
}

// Replace the variables in all the types that are kept, then their numbers are free
unsafe fn forget_variables() {
    let mut i: usize = 0;
    while i < KEPT_TYPES_COUNT {
        let place = *KEPT_TYPES.add(i) as *mut u32;
        *place = without_variables(resolve_all_variables(*place));
        i += 1;
    }
    VARIABLES_COUNT = COUNT_BEFORE;
    TRAIL_COUNT = FIRST_TRAIL;
    WAITS_COUNT = WAITS_START;
    free_drafts();
}

// A variable that still has no value is an unknown type
unsafe fn without_variables(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return type_id;
    }
    if type_(type_id).kind == TypeKind::Variable {
        return UNKNOWN;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(without_variables(type_part(type_id, i)));
        i += 1;
    }
    return new_type(
        type_(type_id).kind,
        type_(type_id).subject,
        type_(type_id).detail,
        start,
    );
}

// Type of a value or of a pattern, if it is known now
unsafe fn known_type_of(value_tree: u32) -> u32 {
    return resolve_variable(type_of_tree(value_tree));
}
