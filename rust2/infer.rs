// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Type of each value and pattern in the functions
//
// The source gives few types: in "let a = 1; let b: u8 = a;" the type of a is only known
// after the second let. So each value is read once, from top to bottom, and a type that
// is not known is a variable (see traits.rs). Here 1 is a number of any size, and the
// second let makes it a u8. A number that never needs another type is an i32, or an f64.
//
// value(v, want) reads the value v and gives its type. want is the type that the code
// around hopes for, or 0. It is only a help: the type of the result can be another one.
// value_as(v, t) is for a value that must become a t. Rust can change some values without
// a cast, like &[u8; 4] to &[u8], or &Box<T> to &T: can_become says if it is possible.
//
// Some questions have no answer yet, like T: Add when T is a variable. They wait in WAITS,
// and work() asks them again until nothing changes.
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
const CORE_COUNT: usize = 41;

static mut CORE: [u32; 41] = [0; 41];

unsafe fn core_item(module: &[u8], name: &[u8]) -> u32 {
    let core_root = crate_(find_crate(K_CORE)).root;
    let module_binding = find_binding(core_root, TYPES, name_number(module));
    let binding = find_binding(bound_definition(module_binding), TYPES, name_number(name));
    return bound_definition(binding);
}

unsafe fn find_core() {
    COPY_TRAIT = core_item(b"marker", b"Copy");
    FREEZE_TRAIT = core_item(b"marker", b"Freeze");
    FN_TRAIT = core_item(b"ops", b"Fn");
    FN_MUT_TRAIT = core_item(b"ops", b"FnMut");
    let names: [&[u8]; 41] = [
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
    ];
    let mut i: usize = 0;
    while i < CORE_COUNT {
        let module: &[u8] = if i <= C_FN_ONCE {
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
            *MEMBERS.add(MEMBERS_COUNT as usize) = Member {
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

// The value v has the type from, and to where it is used
unsafe fn aim(v: u32, from: u32, to: u32) {
    *AIMS.add(AIMS_COUNT) = Wait {
        left: from,
        right: to,
        tree: v,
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

// The two types of each value as type. They say something only at the end
static mut CASTS: *mut Wait = 0 as *mut Wait;
static mut CASTS_COUNT: usize = 0;

// Say how a value of the type from becomes to. false if it can not
unsafe fn find_steps(v: u32, from: u32, to: u32) -> bool {
    let from_type = simplest(from);
    let to_type = simplest(to);
    // The last arguments of a C function can have any type
    let is_same_or_any = from_type == to_type
        || from_type == NEVER
        || to_type == UNKNOWN
        || type_(to_type).is == Is::Variable;
    if is_same_or_any {
        return true;
    }
    let type_info = type_(from_type);
    let other_info = type_(to_type);
    let is_reference = other_info.is == Is::Reference || other_info.is == Is::Pointer;
    let changes_reference =
        type_info.is != Is::Reference || !is_reference || type_info.subject < other_info.subject;
    if changes_reference {
        if !can_become(from_type, to_type) {
            return false;
        }
        *CHANGE.add(v as usize) = to_type;
        return true;
    }
    let mut t = part(from_type, INSIDE_TYPE);
    let mut steps: u8 = 1;
    while t != 0 && steps < 14 {
        let before = TRAIL_COUNT;
        let is_same = unify(t, part(to_type, INSIDE_TYPE));
        if !is_same {
            go_back(before);
        }
        let is_reached = is_same || can_lose_size(t, part(to_type, INSIDE_TYPE));
        if is_reached {
            *DEREFS.add(v as usize) = steps;
            *BORROW.add(v as usize) = type_of(other_info.is, other_info.subject, t);
            if !is_same {
                *CHANGE.add(v as usize) = to_type;
            }
            return true;
        }
        go_back(before);
        t = deref(t);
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
        let cast = &*CASTS.add(i);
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
        let from = known((*CASTS.add(i)).left);
        let to = known((*CASTS.add(i)).right);
        let before = TRAIL_COUNT;
        let has_failed_try = type_(to).has & HAS_VARIABLE != 0 && !can_become(from, to);
        if has_failed_try {
            go_back(before);
            // *const T as *const _
            let can_give_type = type_(to).is == Is::Pointer && type_(from).count == 1;
            if can_give_type {
                unify(part(from, INSIDE_TYPE), part(to, INSIDE_TYPE));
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

unsafe fn wrong_type(t: u32, is: u32, want: u32) {
    if ERRORS == 0 {
        WRONG_TREE = t;
        WRONG_TYPE = is;
        WRONG_WANT = want;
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
    put_type(known_all(WRONG_TYPE));
    if WRONG_WANT != 0 {
        put(b" and not ");
        put_type(known_all(WRONG_WANT));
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
    if unify(first, second) {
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
        let condition = &*CONDITIONS.add((first + i) as usize);
        let left = replace(condition.left, arguments);
        if condition.right == 0 {
            wait(settle(left), 0);
        } else {
            let right = replace(condition.right, arguments);
            unify(settle(left), settle(right));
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
}

unsafe fn init_infer() {
    MEMBERS = reserve() as *mut Member;
    MEMBER_FIRST = reserve() as *mut u32;
    TREE_TYPES = reserve() as *mut u32;
    VARIABLE_TYPES = reserve() as *mut u32;
    CALLS = reserve() as *mut u32;
    init_captures();
    VARIABLE_CLOSURE = reserve() as *mut u32;
    CLOSURE_OUTSIDE = reserve() as *mut u32;
    LOOPS = reserve() as *mut AnyLoop;
    DEREFS = reserve();
    BORROW = reserve() as *mut u32;
    CHANGE = reserve() as *mut u32;
    AIMS = reserve() as *mut Wait;
    CASTS = reserve() as *mut Wait;
    WAITS = reserve() as *mut Wait;
    ITEM_LISTS = reserve() as *mut List;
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
unsafe fn fresh(t: u32) -> u32 {
    if t == UNKNOWN {
        return new_variable(ANY);
    }
    let count = type_(t).count;
    if count == 0 {
        return t;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < count {
        push(fresh(part(t, i)));
        i += 1;
    }
    return new_type(type_(t).is, type_(t).subject, type_(t).detail, start);
}

// Without names of traits: if one depends on variables, it is a new variable
unsafe fn settle(t: u32) -> u32 {
    let known_type = known_all(t);
    if type_(known_type).has & HAS_PROJECTION == 0 {
        return known_type;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        push(settle(part(known_type, i)));
        i += 1;
    }
    let inside = new_type(
        type_(known_type).is,
        type_(known_type).subject,
        type_(known_type).detail,
        start,
    );
    if type_(inside).is != Is::Projection {
        return inside;
    }
    let simpler = known_all(normal(inside));
    if type_(simpler).is != Is::Projection {
        if type_(inside).has & HAS_VARIABLE != 0 {
            wait(projection_use(inside), 0);
        }
        return settle(simpler);
    }
    if type_(simpler).has & HAS_VARIABLE == 0 {
        return simpler;
    }
    let v = new_variable(ANY);
    wait(simpler, v);
    return v;
}

const TURNS_MAX: u32 = 50;

// Use what is known now, until nothing changes
unsafe fn work() {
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
    let of = known_all(wanted);
    let answer = solve(of);
    return answer != MAYBE || type_(of).has & HAS_VARIABLE == 0;
}

// <T as Trait>::Name = right. False if it must still wait
unsafe fn try_equal(projection: u32, right: u32) -> bool {
    let left = simplest(projection);
    let is_projection_known =
        type_(left).is != Is::Projection || type_(left).has & HAS_VARIABLE == 0;
    if is_projection_known {
        unify(settle(left), right);
    }
    return is_projection_known;
}

// The type, after some work if it is a variable
unsafe fn solid(t: u32) -> u32 {
    let known_type = known(t);
    let is_solid = !is_unknown(known_type);
    if is_solid {
        return known_type;
    }
    work();
    return known(t);
}

unsafe fn named(meaning: u32, left: u32) -> u32 {
    let start = STACK_COUNT;
    if left != 0 {
        push(left);
    }
    return new_type(Is::Named, meaning, 0, start);
}

unsafe fn use_of(meaning: u32, t: u32, other: u32) -> u32 {
    let start = STACK_COUNT;
    push(t);
    if other != 0 {
        push(other);
    }
    return new_type(Is::TraitUse, meaning, 0, start);
}

// Type of <t as Trait<other>>::Name
unsafe fn name_type(core: usize, name: &[u8], t: u32, other: u32) -> u32 {
    let of = use_of(CORE[core], t, other);
    let wanted_name = trait_name(CORE[core], name_number(name));
    return settle(name_of_use(of, wanted_name));
}

unsafe fn is_true(of: u32) -> bool {
    let before = TRAIL_COUNT;
    if solve(of) == YES {
        return true;
    }
    go_back(before);
    return false;
}

fn is_number_kind(is: Is) -> bool {
    return is == Is::Primitive || is == Is::Variable;
}

unsafe fn is_numeric(t: u32) -> bool {
    let type_info = type_(t);
    if type_info.is == Is::Variable {
        return type_info.detail != ANY;
    }
    return type_info.is == Is::Primitive
        && (is_integer_name(type_info.subject) || is_float_name(type_info.subject));
}

unsafe fn is_primitive(t: u32, name: u32) -> bool {
    return type_(t).is == Is::Primitive && type_(t).subject == name;
}

unsafe fn has_size(t: u32) -> bool {
    return type_(t).is != Is::Slice && type_(t).is != Is::Dyn && !is_primitive(t, K_STR);
}

// Type of the last field, inside the structs
unsafe fn last_part(t: u32) -> u32 {
    let known_type = known(t);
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
unsafe fn deref(t: u32) -> u32 {
    let known_type = solid(t);
    let type_info = type_(known_type);
    if type_info.is == Is::Reference {
        return known(part(known_type, INSIDE_TYPE));
    }
    let has_no_deref = type_info.is == Is::Variable
        || type_info.is == Is::Primitive
        || type_info.is == Is::Slice
        || type_info.is == Is::Array
        || type_info.is == Is::Tuple
        || type_info.is == Is::Pointer;
    if has_no_deref {
        return 0;
    }
    let has_no_deref_trait = !is_true(use_of(CORE[C_DEREF], known_type, 0));
    if has_no_deref_trait {
        return 0;
    }
    return solid(name_type(C_DEREF, b"Target", known_type, 0));
}

// If a type can become another one without a word in the source: &mut T to &T, &[T; 3]
// to &[T]...
unsafe fn can_become(from: u32, to: u32) -> bool {
    let from_type = known(from);
    let to_type = known(to);
    let is_already_right = from_type == to_type || from_type == NEVER;
    if is_already_right {
        return true;
    }
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let has_variable = from_info.is == Is::Variable || to_info.is == Is::Variable;
    if has_variable {
        return unify(from_type, to_type);
    }
    let before = TRAIL_COUNT;
    let can_be_pointer = (from_info.is == Is::Reference
        || from_info.is == Is::Pointer && to_info.is == Is::Pointer)
        && (to_info.is == Is::Reference || to_info.is == Is::Pointer)
        && (from_info.subject != 0 || to_info.subject == 0);
    if can_be_pointer {
        let inside = known(part(to_type, INSIDE_TYPE));
        if unify(part(from_type, INSIDE_TYPE), inside) {
            return true;
        }
        go_back(before);
        if can_lose_size(part(from_type, INSIDE_TYPE), inside) {
            return true;
        }
        go_back(before);
        if from_info.is == Is::Pointer {
            return false;
        }
        let mut t = deref(part(from_type, INSIDE_TYPE));
        let mut steps: u32 = 0;
        while t != 0 && steps < 12 {
            let here = TRAIL_COUNT;
            let fits_inside =
                unify(t, inside) || to_info.is == Is::Reference && can_lose_size(t, inside);
            if fits_inside {
                return true;
            }
            go_back(here);
            t = deref(t);
            steps += 1;
        }
        return false;
    }
    let is_function_to_pointer = to_info.is == Is::FunctionPointer
        && (from_info.is == Is::FunctionItem || from_info.is == Is::Closure);
    if is_function_to_pointer {
        let first = settle(function_signature(from_type));
        return unify(first, function_signature(to_type));
    }
    let are_function_pointers =
        from_info.is == Is::FunctionPointer && to_info.is == Is::FunctionPointer;
    if are_function_pointers {
        return unify(function_signature(from_type), function_signature(to_type));
    }
    if unify(from_type, to_type) {
        return true;
    }
    go_back(before);
    // Box<T> to Box<dyn Trait>
    let is_same_struct = from_info.is == Is::Named
        && to_info.is == Is::Named
        && from_info.subject == to_info.subject
        && from_info.count > 0;
    if is_same_struct {
        let mut i: u32 = 1;
        while i < from_info.count {
            if !unify(part(from_type, i), part(to_type, i)) {
                return false;
            }
            i += 1;
        }
        return can_lose_size(part(from_type, INSIDE_TYPE), part(to_type, INSIDE_TYPE))
            || can_become(part(from_type, INSIDE_TYPE), part(to_type, INSIDE_TYPE));
    }
    return false;
}

// [T; 3] to [T], T to dyn Trait, S<[T; 3]> to S<[T]>
unsafe fn can_lose_size(from: u32, to: u32) -> bool {
    let from_type = known(from);
    let to_type = known(to);
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let is_array_to_slice = to_info.is == Is::Slice && from_info.is == Is::Array;
    if is_array_to_slice {
        return unify(part(from_type, INSIDE_TYPE), part(to_type, INSIDE_TYPE));
    }
    let is_to_dyn = to_info.is == Is::Dyn && from_info.is != Is::Variable;
    if is_to_dyn {
        // The closure can learn its types from the trait
        let mut i: u32 = 0;
        while i < to_info.count && from_info.is != Is::Dyn {
            let last_part = part(to_type, i);
            let start = STACK_COUNT;
            if type_(last_part).is == Is::TraitUse {
                push(from_type);
                push_parts(last_part);
                let of = new_type(Is::TraitUse, type_(last_part).subject, 0, start);
                wait(of, 0);
            }
            i += 1;
        }
        return true;
    }
    let is_same_struct = to_info.is == Is::Named
        && from_info.is == Is::Named
        && from_info.subject == to_info.subject
        && from_info.count > 0
        && from_info.subject != 0
        && definition(from_info.subject).kind == Def::Struct;
    if is_same_struct {
        let last = from_info.count - 1;
        let mut i: u32 = 0;
        while i < last {
            if !unify(part(from_type, i), part(to_type, i)) {
                return false;
            }
            i += 1;
        }
        return can_lose_size(part(from_type, last), part(to_type, last));
    }
    return false;
}

// Result of if and match: all the branches have the same type
struct Branches {
    // 0 before the first type that is not !
    result: u32,
    // Variable for the final type
    cell: u32,
}

impl Branches {
    unsafe fn add(&mut self, v: u32, t: u32) {
        aim(v, t, self.cell);
        let known_type = known(t);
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
        let old = known(self.result);
        let are_two_functions = (type_(old).is == Is::FunctionItem || type_(old).is == Is::Closure)
            && type_(known_type).is == type_(old).is;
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
        let t = if self.result == 0 { NEVER } else { self.result };
        let is_cell_free = type_(known(self.cell)).is == Is::Variable;
        if is_cell_free {
            set_variable(known(self.cell), t);
        }
        return t;
    }
}

unsafe fn function_pointer(t: u32) -> u32 {
    let signature = settle(function_signature(t));
    let start = STACK_COUNT;
    push_parts(part(signature, SIGNATURE_PARAMETERS));
    push(part(signature, SIGNATURE_RESULT));
    return new_type(Is::FunctionPointer, 0, 0, start);
}

// Type of a parameter in a signature, or 0 if the signature does not say it
unsafe fn parameter_hope(signature: u32, index: u32) -> u32 {
    if signature == 0 {
        return 0;
    }
    let parameters = known(part(signature, SIGNATURE_PARAMETERS));
    let is_known = type_(parameters).is == Is::Tuple && index < type_(parameters).count;
    return if is_known { part(parameters, index) } else { 0 };
}

// What the use of a closure says about it. parameters is a tuple, or 0
struct WantedSignature {
    parameters: u32,
    result: u32,
}

// dyn Fn(parameters) -> result
unsafe fn dyn_signature(want: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i: u32 = 0;
    while i < type_(want).count {
        let bound = part(want, i);
        let has_parameters = type_(bound).is == Is::TraitUse && type_(bound).count == 1;
        if has_parameters {
            found.parameters = part(bound, FIRST_ARGUMENT);
        }
        if type_(bound).is == Is::Equal {
            found.result = part(bound, EQUAL_TYPE);
        }
        i += 1;
    }
    return found;
}

// A variable that must have Fn(parameters) -> result, from the list of what waits
unsafe fn variable_signature(want: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let mut i = WAITS_START;
    while i < WAITS_COUNT {
        let wait_info = &*WAITS.add(i);
        i += 1;
        let own = known(part(wait_info.left, USE_SELF));
        if own != want {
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
            found.parameters = known(part(wait_info.left, USE_ARGUMENT));
        }
    }
    return found;
}

// impl Fn(parameters) -> result
unsafe fn opaque_signature(want: u32) -> WantedSignature {
    let mut found = WantedSignature {
        parameters: 0,
        result: UNKNOWN,
    };
    let impl_tree = type_(want).subject;
    let first = CONDITIONS_COUNT;
    add_bounds(want, tree(impl_tree).first, opaque_item(impl_tree));
    let mut i = first;
    while i < CONDITIONS_COUNT {
        let condition = &*CONDITIONS.add(i as usize);
        i += 1;
        let used = type_(condition.left).subject;
        if condition.right == 0 {
            if is_function_trait(used) {
                found.parameters = settle(part(condition.left, USE_ARGUMENT));
            }
        } else if is_function_trait(definition(used).parent) {
            found.result = settle(condition.right);
        }
    }
    return found;
}

impl Body {
    unsafe fn save(&self, t: u32, known_type: u32) -> u32 {
        *TREE_TYPES.add(t as usize) = known_type;
        return known_type;
    }

    unsafe fn type_in(&self, t: u32) -> u32 {
        let written = type_from(t, self.item);
        return settle(fresh(written));
    }

    // The value must have this type, or can become it
    unsafe fn value_as(&mut self, v: u32, want: u32) {
        let t = self.value(v, want);
        self.become_type(v, t, want);
    }

    // Before a change of type, find the variables inside
    unsafe fn prepare(&self, t: u32) {
        let known_type = type_(known_all(t));
        let has_unknown_part = known_type.has & HAS_VARIABLE != 0
            && (known_type.is != Is::Variable || known_type.detail == ANY);
        if has_unknown_part {
            work();
        }
    }

    unsafe fn become_type(&self, v: u32, t: u32, want: u32) {
        aim(v, t, want);
        self.prepare(t);
        let before = TRAIL_COUNT;
        if can_become(t, want) {
            return;
        }
        go_back(before);
        work();
        if can_become(t, want) {
            return;
        }
        go_back(before);
        wrong_type(v, t, want);
    }

    // want is only what we hope, or 0
    unsafe fn value(&mut self, v: u32, want: u32) -> u32 {
        let t = self.value_type(v, want);
        if known(t) == NEVER {
            IS_LOST = true;
        }
        return self.save(v, t);
    }

    unsafe fn value_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        match node.kind {
            Node::Paren => return self.value(node.first, want),
            Node::Literal => return self.literal_type(node.value, want),
            Node::ValuePath => return self.path_use(v, v),
            Node::Binary => return self.binary(v, want),
            Node::Assign => return self.assign_type(v),
            Node::AnyPlace => return new_variable(ANY),
            Node::AssignOperator => {
                let left = self.value(node.first, 0);
                self.operator(v, left, child(v, RIGHT_VALUE), C_ADD_ASSIGN);
                return UNIT;
            }
            Node::Unary => return self.unary(v, want),
            Node::Reference => return self.reference_type(v, want),
            Node::Cast => return self.cast_type(v),
            Node::Range => return self.range(v, want),
            Node::Call => return self.call(v, want),
            Node::MethodCall => return self.method_call(v, want),
            Node::FieldValue => {
                let t = self.value(node.first, 0);
                return self.field(node.first, t, node.value, 0);
            }
            Node::TupleField => return self.tuple_field(v),
            Node::Index => return self.index(v),
            Node::Try => return self.try_type(v),
            Node::Await => {
                let t = self.value(node.first, 0);
                return name_type(C_INTO_FUTURE, b"Output", t, 0);
            }
            Node::Tuple => return self.tuple_type(v, want),
            Node::Array => return self.array_type(v, want),
            Node::Repeat => return self.repeat_type(v, want),
            Node::StructValue => return self.struct_value(v, want),
            Node::BlockValue => return self.block_type(v, want),
            Node::ConstBlock => return self.block(node.first, want),
            Node::TryBlock => return self.try_block_type(v, want),
            Node::If => return self.if_value(v, want),
            Node::LetCondition => {
                let t = self.value(child(v, LET_CONDITION_VALUE), 0);
                self.pattern(node.first, t, BY_VALUE);
                return primitive(K_BOOL);
            }
            Node::While => return self.while_type(v),
            Node::For => return self.for_type(v),
            Node::Loop => return self.loop_type(v, want),
            Node::Match => return self.match_value(v, want),
            Node::Closure => return self.closure(v, want),
            Node::Return => return self.return_type(v),
            Node::Break => return self.break_type(v),
            Node::Continue => return NEVER,
            Node::Become => {
                self.value_as(node.first, self.result);
                return NEVER;
            }
            Node::FormatArguments => return self.format_type(v, want),
            Node::Assembly => return self.assembly_type(v),
            Node::BuiltinValue => return self.builtin_type(v),
            _ => return new_variable(ANY),
        }
    }

    unsafe fn assign_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if tree(node.first).kind == Node::AnyPlace {
            self.value(child(v, RIGHT_VALUE), 0);
            return UNIT;
        }
        let t = self.value(node.first, 0);
        self.value_as(child(v, RIGHT_VALUE), t);
        return UNIT;
    }

    unsafe fn reference_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let wanted = if want == 0 { 0 } else { known(want) };
        let mut inside: u32 = 0;
        let wants_address =
            wanted != 0 && (type_(wanted).is == Is::Reference || type_(wanted).is == Is::Pointer);
        if wants_address {
            inside = known(part(wanted, INSIDE_TYPE));
            // &[1, 2] can become a slice
            let will_change_later = type_(inside).is == Is::Dyn
                && tree(node.first).kind != Node::Closure
                || type_(inside).is == Is::Named && !has_size(last_part(inside))
                || is_primitive(inside, K_STR);
            if will_change_later {
                inside = 0;
            }
        }
        let t = self.value(node.first, inside);
        return type_of(
            if node.flags & FLAG_RAW != 0 {
                Is::Pointer
            } else {
                Is::Reference
            },
            node.flags & FLAG_MUT,
            t,
        );
    }

    unsafe fn cast_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = self.type_in(child(v, CAST_TYPE));
        let known_type = known(t);
        let from = self.value(node.first, if is_soft(node.first) { t } else { 0 });
        *CASTS.add(CASTS_COUNT) = Wait {
            left: from,
            right: t,
            tree: node.first,
            is_done: false,
        };
        CASTS_COUNT += 1;
        return t;
    }

    unsafe fn try_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = solid(self.value(node.first, 0));
        let residual = name_type(C_TRY, b"Residual", t, 0);
        if self.result != 0 {
            wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        }
        return name_type(C_TRY, b"Output", t, 0);
    }

    unsafe fn tuple_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let wanted = if want == 0 { 0 } else { known(want) };
        let mut index: u32 = 0;
        let mut current = node.first;
        while current != 0 {
            let has_want =
                wanted != 0 && type_(wanted).is == Is::Tuple && index < type_(wanted).count;
            let one = if has_want { part(wanted, index) } else { 0 };
            let mut t = self.value(current, one);
            if has_want {
                let before = TRAIL_COUNT;
                if can_become(t, one) {
                    aim(current, t, one);
                    t = one;
                } else {
                    go_back(before);
                }
            }
            push(t);
            index += 1;
            current = tree(current).next;
        }
        return new_type(Is::Tuple, 0, 0, start);
    }

    unsafe fn array_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let one = self.element_wanted(want);
        let mut branches = Branches {
            result: one,
            cell: new_variable(ANY),
        };
        let mut index: u64 = 0;
        let mut current = node.first;
        while current != 0 {
            let hope = branches.result;
            let t = self.value(current, hope);
            branches.add(current, t);
            index += 1;
            current = tree(current).next;
        }
        if branches.result == 0 {
            branches.result = new_variable(ANY);
        }
        push(branches.end());
        push(number(index));
        return new_type(Is::Array, 0, 0, start);
    }

    unsafe fn repeat_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let start = STACK_COUNT;
        let one = self.element_wanted(want);
        let mut t = self.value(node.first, one);
        let has_wanted_type = one != 0 && can_become(t, one);
        if has_wanted_type {
            aim(node.first, t, one);
            t = one;
        }
        push(t);
        let count = constant_from(child(v, REPEAT_COUNT), self.item);
        push(fresh(count));
        return new_type(Is::Array, 0, 0, start);
    }

    unsafe fn block_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        if node.value == 0 {
            return self.block(node.first, want);
        }
        self.open_loop(v, want);
        let t = self.block(node.first, want);
        let own_loop = self.close_loop();
        if !own_loop.has_break {
            return t;
        }
        let mut branches = Branches {
            result: own_loop.result,
            cell: own_loop.cell,
        };
        branches.add(node.first, t);
        return branches.end();
    }

    unsafe fn try_block_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let result = self.result;
        self.result = if want == 0 { new_variable(ANY) } else { want };
        let t = self.block(node.first, 0);
        unify(name_type(C_TRY, b"Output", self.result, 0), t);
        let answer = self.result;
        self.result = result;
        return answer;
    }

    unsafe fn while_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        self.value_as(node.first, primitive(K_BOOL));
        self.open_loop(v, 0);
        let was_lost = IS_LOST;
        self.block_as(child(v, WHILE_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn for_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let t = self.value(child(v, FOR_VALUE), 0);
        let iterator = name_type(C_INTO_ITERATOR, b"IntoIter", t, 0);
        let item = name_type(C_ITERATOR, b"Item", iterator, 0);
        self.pattern(node.first, item, BY_VALUE);
        self.open_loop(v, 0);
        let was_lost = IS_LOST;
        self.block_as(child(v, FOR_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn loop_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        self.open_loop(v, want);
        self.block_as(node.first, UNIT);
        let own_loop = self.close_loop();
        IS_LOST = !own_loop.has_break;
        if !own_loop.has_break {
            return NEVER;
        }
        let branches = Branches {
            result: if own_loop.result == 0 {
                UNIT
            } else {
                own_loop.result
            },
            cell: own_loop.cell,
        };
        return branches.end();
    }

    unsafe fn return_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if tree(node.first).kind == Node::Nothing {
            if self.result != 0 {
                unify(self.result, UNIT);
            }
        } else {
            self.value_as(node.first, self.result);
        }
        return NEVER;
    }

    unsafe fn break_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let own_loop = self.find_loop(node.value);
        let has_value = tree(node.first).kind != Node::Nothing;
        let hope = (*LOOPS.add(own_loop)).result;
        let t = if has_value {
            self.value(node.first, hope)
        } else {
            UNIT
        };
        (*LOOPS.add(own_loop)).has_break = true;
        let mut branches = Branches {
            result: (*LOOPS.add(own_loop)).result,
            cell: (*LOOPS.add(own_loop)).cell,
        };
        branches.add(node.first, t);
        (*LOOPS.add(own_loop)).result = branches.result;
        return NEVER;
    }

    unsafe fn format_type(&mut self, v: u32, want: u32) -> u32 {
        let node = tree(v);
        let mut format = new_format(v);
        let mut index: u32 = 0;
        let mut current = tree(node.first).next;
        while current != 0 {
            // A width or a precision
            let want = if format.is_count(index) {
                primitive(K_USIZE)
            } else {
                0
            };
            let t = self.value(format_value(current), want);
            if want != 0 {
                unify(t, want);
            }
            index += 1;
            current = tree(current).next;
        }
        return named(CORE[C_ARGUMENTS], 0);
    }

    unsafe fn assembly_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let mut operator = node.first;
        while operator != 0 {
            let mut current = tree(operator).first;
            while current != 0 {
                if tree(operator).value != 0 {
                    self.value(current, 0);
                }
                current = tree(current).next;
            }
            operator = tree(operator).next;
        }
        return UNIT;
    }

    unsafe fn builtin_type(&mut self, v: u32) -> u32 {
        let node = tree(v);
        if node.value == K_TYPE_ASCRIBE {
            let t = self.type_in(child(v, ASCRIBED_TYPE));
            self.value_as(node.first, t);
            return t;
        }
        return if node.value == K_OFFSET_OF {
            primitive(K_USIZE)
        } else {
            new_variable(ANY)
        };
    }

    unsafe fn element_wanted(&self, want: u32) -> u32 {
        if want == 0 {
            return 0;
        }
        let wanted = known(want);
        let has_no_element = type_(wanted).is != Is::Array && type_(wanted).is != Is::Slice;
        if has_no_element {
            return 0;
        }
        let one = known(part(wanted, INSIDE_TYPE));
        return if is_unknown(one) { 0 } else { one };
    }

    unsafe fn literal_type(&self, place: u32, want: u32) -> u32 {
        let t = token(place as usize);
        let text = token_text(t);
        let wanted = if want == 0 { 0 } else { known(want) };
        match t.kind {
            Kind::Integer => {
                let suffix = integer_value(text).suffix;
                if suffix < text.len() {
                    return primitive(name_number(&text[suffix..]));
                }
                let wants_other_number = wanted != 0
                    && is_numeric(wanted)
                    && !(type_(wanted).is == Is::Primitive && is_float_name(type_(wanted).subject))
                    && type_(wanted).detail != FLOAT;
                if wants_other_number {
                    return wanted;
                }
                // 0 as *const T, 65 as char
                let is_address = wanted != 0 && type_(wanted).is == Is::Pointer;
                if is_address {
                    return primitive(K_USIZE);
                }
                let is_character = wanted != 0 && is_primitive(wanted, K_CHAR);
                if is_character {
                    return primitive(K_U8);
                }
                return new_variable(INTEGER);
            }
            Kind::Float => {
                let suffix = float_suffix(text);
                if suffix != 0 {
                    return primitive(suffix);
                }
                let wants_float = wanted != 0
                    && type_(wanted).is == Is::Primitive
                    && is_float_name(type_(wanted).subject);
                if wants_float {
                    return wanted;
                }
                return new_variable(FLOAT);
            }
            Kind::Character => return primitive(K_CHAR),
            Kind::Byte => return primitive(K_U8),
            Kind::Text => return type_of(Is::Reference, 0, primitive(K_STR)),
            Kind::ByteText => {
                let size = TEXTS_SIZE;
                let count = text_value(t.kind, text).len();
                TEXTS_SIZE = size;
                let start = STACK_COUNT;
                push(primitive(K_U8));
                push(number(count as u64));
                return type_of(Is::Reference, 0, new_type(Is::Array, 0, 0, start));
            }
            Kind::CText => return type_of(Is::Reference, 0, named(CORE[C_CSTR], 0)),
            _ => return primitive(K_BOOL),
        }
    }

    // Blocks

    // The value at the end of a block
    unsafe fn last_value(&mut self, v: u32, want: u32) -> u32 {
        let mut result = self.value(v, want);
        let hope = self.solid_want(want);
        let before = TRAIL_COUNT;
        if hope != 0 {
            if can_become(result, hope) {
                aim(v, result, hope);
                result = hope;
            } else {
                go_back(before);
            }
        }
        if known(result) == NEVER {
            result = self.lost_type();
        }
        return result;
    }

    unsafe fn statement(&mut self, statement: u32) {
        match tree(statement).kind {
            Node::Let => self.let_statement(statement),
            Node::StatementSemicolon => {
                self.value(tree(statement).first, 0);
            }
            Node::StatementValue => self.value_as(tree(statement).first, UNIT),
            _ => {}
        }
    }

    unsafe fn block(&mut self, block_tree: u32, want: u32) -> u32 {
        let module = self.module;
        if tree(block_tree).other != 0 {
            self.module = tree(block_tree).other;
        }
        let was_lost = IS_LOST;
        IS_LOST = false;
        let mut result = UNIT;
        let mut has_value = false;
        let mut statement = tree(block_tree).first;
        while statement != 0 {
            result = UNIT;
            has_value = tree(statement).kind == Node::StatementValue && self.is_last(statement);
            if has_value {
                result = self.last_value(tree(statement).first, want);
            } else {
                self.statement(statement);
            }
            statement = tree(statement).next;
        }
        let never_ends = !has_value && IS_LOST;
        if never_ends {
            result = NEVER;
        }
        IS_LOST = IS_LOST || was_lost;
        self.module = module;
        return self.save(block_tree, result);
    }

    // Type of { return }: the one that the code around needs
    unsafe fn lost_type(&self) -> u32 {
        let v = new_variable(ANY);
        *IS_NUMBER.add(type_(v).subject as usize) = LOST;
        return v;
    }

    // An item or a ; after a value does not change it
    unsafe fn is_last(&self, statement: u32) -> bool {
        let mut next = tree(statement).next;
        while next != 0 {
            let kind = tree(next).kind;
            let is_value =
                kind != Node::StatementItem && kind != Node::Items && kind != Node::Nothing;
            if is_value {
                return false;
            }
            next = tree(next).next;
        }
        return true;
    }

    unsafe fn block_as(&mut self, block: u32, want: u32) {
        let t = self.block(block, want);
        self.become_type(block, t, want);
    }

    unsafe fn let_statement(&mut self, statement: u32) {
        let written = child(statement, LET_TYPE);
        let v = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mut t: u32 = 0;
        if tree(written).kind != Node::Nothing {
            t = self.type_in(written);
            if tree(v).kind != Node::Nothing {
                self.value_as(v, t);
            }
        } else if tree(v).kind != Node::Nothing {
            t = self.value(v, 0);
        } else {
            t = new_variable(ANY);
        }
        let was_lost = IS_LOST;
        if tree(other).kind != Node::Nothing {
            self.block(other, NEVER);
        }
        IS_LOST = was_lost;
        self.pattern(
            tree(statement).first,
            if known(t) == NEVER { NEVER } else { t },
            BY_VALUE,
        );
    }

    unsafe fn if_value(&mut self, v: u32, want: u32) -> u32 {
        let other = child(v, IF_ELSE);
        self.value_as(tree(v).first, primitive(K_BOOL));
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(want),
            cell: new_variable(ANY),
        };
        IS_LOST = false;
        if tree(other).kind == Node::Nothing {
            let t = self.block(child(v, IF_BLOCK), UNIT);
            self.become_type(child(v, IF_BLOCK), t, UNIT);
            IS_LOST = before;
            return UNIT;
        }
        let one = self.block(child(v, IF_BLOCK), want);
        branches.add(child(v, IF_BLOCK), one);
        let first = IS_LOST;
        IS_LOST = false;
        let two = self.value(other, want);
        branches.add(other, two);
        IS_LOST = before || IS_LOST && first;
        return branches.end();
    }

    unsafe fn solid_want(&self, want: u32) -> u32 {
        if want == 0 {
            return 0;
        }
        let wanted = known(want);
        let has_no_wish = is_unknown(wanted) || wanted == NEVER;
        return if has_no_wish { 0 } else { wanted };
    }

    unsafe fn match_value(&mut self, v: u32, want: u32) -> u32 {
        let first = tree(v).first;
        let t = self.value(first, 0);
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(want),
            cell: new_variable(ANY),
        };
        let mut all_lost = true;
        let mut arm = tree(first).next;
        // The patterns can give the type
        while arm != 0 {
            self.pattern(tree(arm).first, t, BY_VALUE);
            arm = tree(arm).next;
        }
        arm = tree(first).next;
        while arm != 0 {
            let condition = child(arm, ARM_CONDITION);
            if tree(condition).kind != Node::Nothing {
                self.value_as(condition, primitive(K_BOOL));
            }
            let body = child(arm, ARM_VALUE);
            if tree(body).kind != Node::Nothing {
                IS_LOST = false;
                let one = self.value(body, if want == 0 { branches.result } else { want });
                branches.add(body, one);
                if !IS_LOST {
                    all_lost = false;
                }
            }
            arm = tree(arm).next;
        }
        IS_LOST = before || all_lost;
        return branches.end();
    }

    // Loops

    unsafe fn open_loop(&self, v: u32, want: u32) {
        *LOOPS.add(LOOPS_COUNT) = AnyLoop {
            tree: v,
            label: tree(v).value,
            result: self.solid_want(want),
            cell: new_variable(ANY),
            has_break: false,
        };
        LOOPS_COUNT += 1;
    }

    unsafe fn close_loop(&self) -> AnyLoop {
        LOOPS_COUNT -= 1;
        let own_loop = &*LOOPS.add(LOOPS_COUNT);
        return AnyLoop {
            tree: own_loop.tree,
            label: own_loop.label,
            result: own_loop.result,
            cell: own_loop.cell,
            has_break: own_loop.has_break,
        };
    }

    unsafe fn find_loop(&self, label: u32) -> usize {
        let mut i = LOOPS_COUNT;
        while i > 0 {
            i -= 1;
            let is_wanted_loop = label == 0 && tree((*LOOPS.add(i)).tree).kind != Node::BlockValue
                || label != 0 && (*LOOPS.add(i)).label == label;
            if is_wanted_loop {
                return i;
            }
        }
        return 0;
    }

    // Operators

    unsafe fn binary(&mut self, v: u32, want: u32) -> u32 {
        let operator = tree(v).value;
        let boolean = primitive(K_BOOL);
        let is_and_or_or = operator == op(b'&', b'&', 0) || operator == op(b'|', b'|', 0);
        if is_and_or_or {
            self.value_as(tree(v).first, boolean);
            let was_lost = IS_LOST;
            self.value_as(child(v, RIGHT_VALUE), boolean);
            IS_LOST = was_lost;
            return boolean;
        }
        let left = self.value(tree(v).first, 0);
        return self.operator(v, left, child(v, RIGHT_VALUE), C_ADD);
    }

    // first is C_ADD or C_ADD_ASSIGN
    unsafe fn operator(&mut self, v: u32, left_type: u32, right: u32, first: usize) -> u32 {
        let left = solid(left_type);
        let symbol = tree(v).value;
        let trait_number = operator_trait(if first == C_ADD {
            symbol
        } else {
            without_equal(symbol)
        });
        let is_shift = trait_number == C_SHL || trait_number == C_SHR;
        let is_compare = trait_number == C_PARTIAL_EQ || trait_number == C_PARTIAL_ORD;
        let is_simple =
            is_numeric(left) || is_primitive(left, K_BOOL) || is_primitive(left, K_CHAR);
        // String + &String: there is only one impl, so the right value becomes &str
        let mut wanted = 0;
        let is_right_free = !is_simple && !is_compare && type_(left).is != Is::Variable;
        if is_right_free {
            wanted = new_variable(ANY);
            let before = TRAIL_COUNT;
            let has_no_operator = solve(use_of(CORE[trait_number + first], left, wanted)) == NO;
            if has_no_operator {
                go_back(before);
            }
            wanted = known(wanted);
            if type_(wanted).is != Is::Reference {
                wanted = 0;
            }
        }
        let mut right_type =
            solid(self.value(right, if is_simple && !is_shift { left } else { wanted }));
        if wanted != 0 {
            self.become_type(right, right_type, wanted);
            right_type = known(wanted);
        }
        let answer = if is_compare { primitive(K_BOOL) } else { left };
        let is_plain_operation = is_simple
            && (is_numeric(right_type)
                || is_primitive(right_type, K_BOOL)
                || is_primitive(right_type, K_CHAR));
        if is_plain_operation {
            let is_right_accepted = is_shift || unify(left, right_type);
            if is_right_accepted {
                return answer;
            }
        }
        if is_compare {
            let can_compare_pointers = type_(left).is == Is::Pointer
                && type_(right_type).is == Is::Pointer
                || type_(left).is == Is::Variable;
            if can_compare_pointers {
                if unify(left, right_type) {
                    return answer;
                }
            }
            wait(use_of(CORE[trait_number], left, right_type), 0);
            return answer;
        }
        let is_right_unknown = type_(right_type).is == Is::Variable && is_simple && !is_shift;
        if is_right_unknown {
            // 1 + x.into(): the same type is the usual case
            let of = use_of(CORE[trait_number + first], left, right_type);
            if first == C_ADD {
                return name_type(trait_number, b"Output", left, right_type);
            }
            wait(of, 0);
            return UNIT;
        }
        let of = use_of(CORE[trait_number + first], left, right_type);
        if first != C_ADD {
            wait(of, 0);
            return UNIT;
        }
        return name_type(trait_number, b"Output", left, right_type);
    }

    unsafe fn unary(&mut self, v: u32, want: u32) -> u32 {
        let character = tree(v).value as u8;
        if character == b'*' {
            let t = solid(self.value(tree(v).first, 0));
            let has_target = type_(t).is == Is::Pointer || type_(t).is == Is::Reference;
            if has_target {
                return part(t, INSIDE_TYPE);
            }
            return name_type(C_DEREF, b"Target", t, 0);
        }
        let t = solid(self.value(tree(v).first, want));
        let is_own_result = is_numeric(t) || is_primitive(t, K_BOOL) || t == NEVER;
        if is_own_result {
            return t;
        }
        let trait_name = if character == b'!' { C_NOT } else { C_NEG };
        return name_type(trait_name, b"Output", t, 0);
    }

    unsafe fn range(&mut self, v: u32, want: u32) -> u32 {
        let first = tree(v).first;
        let last = child(v, RANGE_LAST);
        let has_first = tree(first).kind != Node::Nothing;
        let has_last = tree(last).kind != Node::Nothing;
        let is_inclusive = tree(v).value != TWO_DOTS;
        let wanted = if want == 0 { 0 } else { known(want) };
        let has_wanted_range =
            wanted != 0 && type_(wanted).is == Is::Named && type_(wanted).count == 1;
        let mut t = if has_wanted_range {
            part(wanted, FIRST_ARGUMENT)
        } else {
            0
        };
        if has_first {
            let one = self.value(first, t);
            t = one;
        }
        if has_last {
            let two = self.value(last, t);
            if has_first {
                let mut branches = Branches {
                    result: t,
                    cell: new_variable(ANY),
                };
                aim(first, t, branches.cell);
                branches.add(last, two);
                t = branches.end();
            } else {
                t = two;
            }
        }
        let range_kind = if !has_last {
            if has_first {
                C_RANGE_FROM
            } else {
                C_RANGE_FULL
            }
        } else if has_first {
            if is_inclusive {
                C_RANGE_INCLUSIVE
            } else {
                C_RANGE
            }
        } else if is_inclusive {
            C_RANGE_TO_INCLUSIVE
        } else {
            C_RANGE_TO
        };
        return named(CORE[range_kind], if has_first || has_last { t } else { 0 });
    }

    unsafe fn index(&mut self, v: u32) -> u32 {
        let base = self.value(tree(v).first, 0);
        let index_type = self.value(child(v, INDEX_NUMBER), 0);
        let i = solid(index_type);
        let mut t = solid(base);
        let mut steps: u32 = 0;
        while t != 0 && steps < 12 {
            let type_info = type_(t);
            let is_list = type_info.is == Is::Array || type_info.is == Is::Slice;
            let is_position = is_list && (is_numeric(i) || type_(i).is == Is::Variable);
            let is_item = is_position && try_unify(i, primitive(K_USIZE));
            if is_item {
                *DEREFS.add(tree(v).first as usize) = steps as u8;
                return part(t, INSIDE_TYPE);
            }
            let before = TRAIL_COUNT;
            let of = use_of(CORE[C_INDEX], t, i);
            let answer = solve(of);
            if answer == NO {
                go_back(before);
            }
            let is_found = answer != NO && type_(t).is != Is::Reference;
            if is_found {
                *DEREFS.add(tree(v).first as usize) = steps as u8;
                return name_type(C_INDEX, b"Output", t, i);
            }
            go_back(before);
            t = deref(t);
            steps += 1;
        }
        wrong_type(v, t, 0);
        return new_variable(ANY);
    }

    // Fields

    unsafe fn field(&self, v: u32, base: u32, name: u32, place: u32) -> u32 {
        let mut t = solid(base);
        let mut steps: u32 = 0;
        while t != 0 && steps < 20 {
            let found = field_type(t, name, place, self.module);
            if found != 0 {
                *DEREFS.add(v as usize) = steps as u8;
                return settle(found);
            }
            t = deref(t);
            steps += 1;
        }
        // A macro can use private fields
        let found = field_type(known(base), name, place, 0);
        if found != 0 {
            return settle(found);
        }
        wrong_type(v, base, 0);
        return new_variable(ANY);
    }

    unsafe fn tuple_field(&mut self, v: u32) -> u32 {
        let node = tree(v);
        let text = token_text(token(node.value as usize));
        let mut start: usize = 0;
        let mut end = text.len();
        if node.other != 0 {
            let mut dot: usize = 0;
            while text[dot] != b'.' {
                dot += 1;
            }
            if node.other == 1 {
                end = dot;
            } else {
                start = dot + 1;
            }
        }
        let mut index: u32 = 0;
        while start < end {
            index = index * 10 + (text[start] - b'0') as u32;
            start += 1;
        }
        let base = self.value(node.first, 0);
        return self.field(node.first, base, 0, index);
    }

    // Structs

    // Fields of the struct or of the variant of a Path. The type is in ANSWER
    unsafe fn struct_path(&mut self, path: u32) -> u32 {
        let node = tree(path);
        let is_enum_variant = is_path_to(node, Def::Variant);
        if is_enum_variant {
            STRUCT_TYPE = self.variant_type(path, definition(node.other).parent);
            return fields_of(node.other);
        }
        IN_VALUE = true;
        // Self::Variant
        let has_one_step = node.kind == Node::Path && node.rest == 1;
        if has_one_step {
            let name = tree(node.last).value;
            let before = tree(path).rest;
            let mut step = node.first;
            while tree(step).next != node.last && step != node.last {
                step = tree(step).next;
            }
            let next = tree(step).next;
            tree(step).next = 0;
            tree(path).rest = 0;
            let written = path_type(path, self.item);
            let t = settle(fresh(written));
            tree(step).next = next;
            tree(path).rest = before;
            if is_named(type_(t), Def::Enum) {
                let binding = find_binding(type_(t).subject, TYPES, name);
                if binding != 0 {
                    IN_VALUE = false;
                    STRUCT_TYPE = t;
                    return fields_of(bound_definition(binding));
                }
            }
        }
        let t = settle(fresh(path_type(path, self.item)));
        IN_VALUE = false;
        STRUCT_TYPE = t;
        if type_(t).is != Is::Named {
            return 0;
        }
        return fields_of(type_(t).subject);
    }

    // Enum of a path to a variant: the arguments are before or after the name
    unsafe fn variant_type(&mut self, path: u32, meaning: u32) -> u32 {
        let last = tree(path).last;
        let mut segment = last;
        let has_no_arguments = tree(tree(last).first).kind != Node::GenericArguments;
        if has_no_arguments {
            let mut step = tree(path).first;
            while step != last {
                segment = step;
                step = tree(step).next;
            }
            let are_arguments_missing = tree(tree(segment).first).kind != Node::GenericArguments;
            if are_arguments_missing {
                segment = last;
            }
        }
        let start = STACK_COUNT;
        IN_VALUE = true;
        push_arguments(definition(meaning).tree, segment, start, false, self.item);
        IN_VALUE = false;
        let named = new_type(Is::Named, meaning, 0, start);
        return settle(fresh(named));
    }

    unsafe fn struct_value(&mut self, v: u32, want: u32) -> u32 {
        let path = tree(v).first;
        let fields = self.struct_path(path);
        *CALLS.add(v as usize) = fields;
        let t = STRUCT_TYPE;
        if want != 0 {
            let before = TRAIL_COUNT;
            if !unify(t, want) {
                go_back(before);
            }
        }
        let mut field = tree(path).next;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let one = if fields == 0 {
                    0
                } else {
                    named_field(fields, tree(field).value, 0)
                };
                if one == 0 {
                    wrong_type(field, t, 0);
                    self.value(tree(field).first, 0);
                } else {
                    let field_type = settle(type_of_field(one, t));
                    self.value_as(tree(field).first, field_type);
                }
            } else if tree(field).kind != Node::Nothing {
                self.value_as(field, t);
            }
            field = tree(field).next;
        }
        return t;
    }

    // Closures

    unsafe fn closure(&mut self, v: u32, want: u32) -> u32 {
        HAS_CLOSURE = true;
        *VALUE_ITEMS.add(v as usize) = self.item;
        let parameters = child(v, CLOSURE_PARAMETERS);
        let written = child(v, CLOSURE_RESULT);
        let body = child(v, CLOSURE_BODY);
        let signature = if want == 0 {
            0
        } else {
            self.wanted_signature(known(want))
        };
        let start = STACK_COUNT;
        let mut parameter = tree(parameters).first;
        let mut index: u32 = 0;
        while parameter != 0 {
            let mut t: u32 = 0;
            let has_written_type = tree(child(parameter, PARAMETER_TYPE)).kind != Node::Nothing;
            if has_written_type {
                t = self.type_in(child(parameter, PARAMETER_TYPE));
            }
            let hope = parameter_hope(signature, index);
            if hope != 0 {
                if t == 0 {
                    t = hope;
                } else {
                    unify(t, hope);
                }
            }
            push(if t == 0 { new_variable(ANY) } else { t });
            index += 1;
            parameter = tree(parameter).next;
        }
        let types = new_type(Is::Tuple, 0, 0, start);
        let mut result: u32 = 0;
        if tree(written).kind != Node::Nothing {
            result = self.type_in(written);
        }
        let gives_result =
            result == 0 && signature != 0 && part(signature, SIGNATURE_RESULT) != UNKNOWN;
        if gives_result {
            result = part(signature, SIGNATURE_RESULT);
        }
        if result == 0 {
            result = new_variable(ANY);
        }
        push(types);
        push(result);
        push_own_parameters(self.item);
        let t = new_type(Is::Closure, v, 0, start);
        // The trait can now say more, but only after the body for the result
        parameter = tree(parameters).first;
        index = 0;
        while parameter != 0 {
            self.pattern(tree(parameter).first, part(types, index), BY_VALUE);
            index += 1;
            parameter = tree(parameter).next;
        }
        let was_lost = IS_LOST;
        let loops = LOOPS_COUNT;
        let outside = self.result;
        if tree(v).flags & (FLAG_ASYNC | FLAG_GEN) == 0 {
            self.result = result;
            self.value_as(body, result);
        }
        self.result = outside;
        LOOPS_COUNT = loops;
        IS_LOST = was_lost;
        return t;
    }

    // What a closure must be: (tuple of parameters, result), 0 if nothing says it
    unsafe fn wanted_signature(&self, want: u32) -> u32 {
        let found = match type_(want).is {
            Is::FunctionPointer => return function_signature(want),
            Is::Dyn => dyn_signature(want),
            Is::Variable => variable_signature(want),
            Is::Opaque => opaque_signature(want),
            _ => return 0,
        };
        if found.parameters == 0 {
            return 0;
        }
        let start = STACK_COUNT;
        push(settle(found.parameters));
        push(if found.result == UNKNOWN {
            UNKNOWN
        } else {
            settle(found.result)
        });
        return new_type(Is::Tuple, 0, 0, start);
    }

    // Calls

    unsafe fn call(&mut self, v: u32, want: u32) -> u32 {
        let callee_tree = tree(v).first;
        let mut t = solid(self.value(callee_tree, 0));
        let arguments = tree(callee_tree).next;
        let mut steps: u32 = 0;
        while t != 0 && steps < 12 {
            let is = type_(t).is;
            let can_be_called =
                is == Is::FunctionItem || is == Is::FunctionPointer || is == Is::Closure;
            if can_be_called {
                *DEREFS.add(callee_tree as usize) = steps as u8;
                let signature = settle(function_signature(t));
                return self.arguments(arguments, signature, 0, want);
            }
            if is != Is::Reference {
                let start = STACK_COUNT;
                let mut argument = arguments;
                while argument != 0 {
                    push(new_variable(ANY));
                    argument = tree(argument).next;
                }
                let types = new_type(Is::Tuple, 0, 0, start);
                let can_be_called = is_true(use_of(CORE[C_FN_ONCE], t, types));
                if can_be_called {
                    *DEREFS.add(callee_tree as usize) = steps as u8;
                    push(types);
                    push(name_type(C_FN_ONCE, b"Output", t, types));
                    return self.arguments(arguments, new_type(Is::Tuple, 0, 0, start), 0, want);
                }
            }
            t = deref(t);
            steps += 1;
        }
        wrong_type(callee_tree, t, 0);
        let mut argument = arguments;
        while argument != 0 {
            self.value(argument, 0);
            argument = tree(argument).next;
        }
        return new_variable(ANY);
    }

    // An argument whose parameter has the type t. hoped is t, if the result is what we want
    unsafe fn argument(&mut self, v: u32, t: u32, hoped: u32) {
        let mut hope = self.solid_want(hoped);
        let is_hope_unsized = hope != 0 && !has_size(hope);
        if is_hope_unsized {
            hope = 0;
        }
        let own = self.value(v, if hope == 0 { t } else { hope });
        self.prepare(own);
        let before = TRAIL_COUNT;
        let does_not_fit = hope == 0 || !can_become(own, hope) || !unify(hope, t);
        if does_not_fit {
            go_back(before);
            self.become_type(v, own, t);
        } else {
            aim(v, own, hope);
        }
    }

    // The arguments must have the types of the signature, after the ones to skip
    unsafe fn arguments(&mut self, first: u32, signature: u32, skip: u32, want: u32) -> u32 {
        let types = known(part(signature, SIGNATURE_PARAMETERS));
        let result = part(signature, SIGNATURE_RESULT);
        // If the result is what we want, what are the arguments?
        let mut hopes = types;
        let wants_known_type = want != 0 && type_(known(want)).is != Is::Variable;
        if wants_known_type {
            let before = TRAIL_COUNT;
            if unify(result, want) {
                hopes = known_all(types);
            }
            go_back(before);
        }
        let mut pass: u32 = 0;
        // The closures are at the end: the other arguments say more about their types
        while pass < 2 {
            let mut number = skip;
            let mut argument = first;
            while argument != 0 {
                let is_closure = tree(argument).kind == Node::Closure;
                let is_turn = is_closure == (pass == 1);
                let starts_closure = is_turn && is_closure;
                if starts_closure {
                    work();
                }
                let has_parameter = number < type_(types).count;
                if is_turn && has_parameter {
                    self.argument(argument, part(types, number), part(hopes, number));
                } else if is_turn {
                    self.value(argument, 0);
                }
                number += 1;
                argument = tree(argument).next;
            }
            pass += 1;
        }
        return result;
    }

    // Conditions of a function that is used, with its arguments
    unsafe fn add_waits(&self, item: u32, arguments: u32) {
        let mut owner = item;
        while owner != 0 {
            if tree(owner).kind == Node::Trait {
                wait(use_of_trait(owner, arguments), 0);
            } else {
                add_waits_of_item(owner, arguments);
            }
            owner = outside_item(owner);
        }
    }

    // Type of a function with its own arguments. The ones of the impl or of the trait
    // are in outside
    unsafe fn function_type(&self, function: u32, outside: u32, segment: u32) -> u32 {
        let start = STACK_COUNT;
        if outside != 0 {
            push_parts(outside);
        }
        IN_VALUE = true;
        push_arguments(function, segment, start, false, self.item);
        IN_VALUE = false;
        // impl Trait in the parameters
        while ((STACK_COUNT - start) as u32) < parameters_count(function) {
            push(UNKNOWN);
        }
        let function_type = new_type(Is::FunctionItem, function, 0, start);
        let t = settle(fresh(function_type));
        self.add_waits(function, t);
        return t;
    }

    // Type of a path, and note in the tree user what it is
    unsafe fn path_use(&mut self, v: u32, user: u32) -> u32 {
        PATH_USE = 0;
        let t = self.path_value(v);
        *CALLS.add(user as usize) = PATH_USE;
        return t;
    }

    unsafe fn path_value(&mut self, v: u32) -> u32 {
        let path = tree(v).first;
        let node = tree(path);
        let segment = node.last;
        if node.kind == Node::QualifiedPath {
            return self.qualified_value(v);
        }
        if node.value == MEANS_VARIABLE {
            return *VARIABLE_TYPES.add(node.other as usize);
        }
        let is_constant_parameter = node.value == MEANS_PARAMETER && node.rest == 0;
        if is_constant_parameter {
            return type_from(tree(node.other).first, self.item);
        }
        let is_self_constructor = node.value == MEANS_SELF && node.rest == 0;
        if is_self_constructor {
            // Self is the function that makes a struct
            let t = self.settled_path(path);
            if type_(t).is != Is::Named {
                return new_variable(ANY);
            }
            let constructor = self.constructor_of(type_(t).subject);
            return self.constructor_value(constructor, t);
        }
        if node.rest > 0 {
            return self.member_of_path(v);
        }
        let meaning = definition(node.other);
        match meaning.kind {
            Def::Function => {
                return if type_or_extern(meaning.tree) {
                    self.function_type(meaning.tree, 0, segment)
                } else {
                    new_variable(ANY)
                }
            }
            Def::Constant => {
                PATH_USE = simple_type(Is::FunctionItem, meaning.tree, 0);
                let written = type_from(child(meaning.tree, CONSTANT_TYPE), meaning.tree);
                return settle(written);
            }
            Def::Static => {
                return settle(type_from(child(meaning.tree, STATIC_TYPE), meaning.tree))
            }
            Def::Constructor => return self.constructor_path(v),
            Def::TraitFunction | Def::TraitConstant => return self.trait_member_path(v),
            _ => return new_variable(ANY),
        }
    }

    // <T>::name or <T as Trait>::name
    unsafe fn qualified_value(&mut self, v: u32) -> u32 {
        let trait_path = tree(v).first;
        let node = tree(trait_path);
        let path = tree(node.last);
        let base = self.type_in(node.first);
        let name = path.last;
        if node.value == 0 {
            return self.member_value(base, name, tree(v).other);
        }
        if path.rest != 0 {
            // <T as Trait>::Name::function
            let mut step = path.first;
            while tree(step).next != name {
                step = tree(step).next;
            }
            tree(step).next = 0;
            path.rest -= 1;
            path.last = step;
            let t = self.settled_path(trait_path);
            tree(step).next = name;
            path.rest += 1;
            path.last = name;
            return self.member_value(t, name, tree(v).other);
        }
        let mut step = path.first;
        let mut segments = node.value;
        while segments > 1 {
            step = tree(step).next;
            segments -= 1;
        }
        let meaning = definition(path.other);
        let start = STACK_COUNT;
        push(base);
        push_arguments(
            definition(meaning.parent).tree,
            step,
            start,
            false,
            self.item,
        );
        let arguments_type = new_type(Is::Tuple, 0, 0, start);
        let outside = settle(fresh(arguments_type));
        return self.member_type(meaning.tree, outside, name);
    }

    // Type::name, where only the first steps of the path are resolved
    unsafe fn member_of_path(&mut self, v: u32) -> u32 {
        let path = tree(v).first;
        let node = tree(path);
        let segment = node.last;
        if node.rest == 1 {
            let fields = self.struct_path(path);
            // Self::Variant
            let t = STRUCT_TYPE;
            let can_be_variant = fields != 0 && is_named(type_(t), Def::Enum);
            if can_be_variant {
                let binding = find_binding(type_(t).subject, VALUES, tree(segment).value);
                if binding != 0 {
                    return self.constructor_value(bound_definition(binding), t);
                }
            }
        }
        let mut step = node.first;
        while tree(step).next != segment {
            step = tree(step).next;
        }
        tree(step).next = 0;
        tree(path).last = step;
        tree(path).rest -= 1;
        IN_VALUE = true;
        let t = self.settled_path(path);
        IN_VALUE = false;
        tree(step).next = segment;
        tree(path).last = segment;
        tree(path).rest += 1;
        return self.member_value(t, segment, tree(v).other);
    }

    unsafe fn constructor_path(&mut self, v: u32) -> u32 {
        let own_path = tree(v).first;
        let node = tree(own_path);
        let segment = node.last;
        let path = tree(node.last);
        let name = path.last;
        let t = self.settled_path(own_path);
        let meaning = definition(node.other);
        let start = STACK_COUNT;
        let parent = definition(meaning.parent);
        let mut t: u32 = 0;
        if parent.kind == Def::Variant {
            t = self.variant_type(own_path, parent.parent);
        } else {
            let start = STACK_COUNT;
            IN_VALUE = true;
            // The name can be an alias of the struct
            push_arguments(parent.tree, segment, start, false, self.item);
            IN_VALUE = false;
            let named = new_type(Is::Named, meaning.parent, 0, start);
            t = settle(fresh(named));
        }
        return self.constructor_value(node.other, t);
    }

    unsafe fn trait_member_path(&mut self, v: u32) -> u32 {
        let path = tree(v).first;
        let node = tree(path);
        let segment = node.last;
        let meaning = definition(node.other);
        let start = STACK_COUNT;
        let arguments_type = new_type(Is::Tuple, 0, 0, start);
        let outside = settle(fresh(arguments_type));
        // Trait::function: the type is not known
        let mut step = node.first;
        while tree(step).next != segment {
            step = tree(step).next;
        }
        let start = STACK_COUNT;
        push(UNKNOWN);
        IN_VALUE = true;
        push_arguments(
            definition(meaning.parent).tree,
            step,
            start,
            false,
            self.item,
        );
        IN_VALUE = false;
        let outside = settle(fresh(new_type(Is::Tuple, 0, 0, start)));
        return self.member_type(meaning.tree, outside, segment);
    }

    unsafe fn settled_path(&self, path: u32) -> u32 {
        let written = path_type(path, self.item);
        return settle(fresh(written));
    }

    unsafe fn constructor_of(&self, meaning: u32) -> u32 {
        let mut i = meaning + 1;
        // It is defined just after the struct
        let is_constructor = i <= DEFINITIONS_COUNT
            && definition(i).kind == Def::Constructor
            && definition(i).parent == meaning;
        if is_constructor {
            return i;
        }
        i = 0;
        return i;
    }

    unsafe fn constructor_value(&self, meaning: u32, t: u32) -> u32 {
        if meaning == 0 {
            return t;
        }
        let start = STACK_COUNT;
        push_parts(t);
        PATH_USE = new_type(Is::FunctionItem, meaning, 1, start);
        let has_no_fields = tree(fields_of(meaning)).flags & FLAG_PAREN == 0;
        return if has_no_fields { t } else { PATH_USE };
    }

    // Function or constant of an impl or of a trait
    unsafe fn member_type(&self, member: u32, outside: u32, segment: u32) -> u32 {
        if tree(member).kind == Node::Function {
            return self.function_type(member, outside, segment);
        }
        self.add_waits(member, outside);
        let start = STACK_COUNT;
        push_parts(outside);
        PATH_USE = new_type(Is::FunctionItem, member, 0, start);
        let written = type_from(child(member, CONSTANT_TYPE), member);
        return settle(replace(written, outside));
    }

    // Type::name
    unsafe fn member_value(&mut self, t: u32, segment: u32, module: u32) -> u32 {
        let known_type = solid(t);
        let mut found = self.find_member(known_type, tree(segment).value, module, false);
        if found == 0 {
            ALLOWS_UNSTABLE = true;
            found = self.find_member(known_type, tree(segment).value, module, false);
            ALLOWS_UNSTABLE = false;
        }
        if found == 0 {
            wrong_type(segment, t, 0);
            return new_variable(ANY);
        }
        return self.member_type(found, MEMBER_ARGUMENTS, segment);
    }

    // If a member can be used in this pass of find_member
    unsafe fn is_in_pass(&self, member: &Member, pass: u32, t: u32, module: u32) -> bool {
        let is_trait = tree(member.owner).kind == Node::Trait;
        if pass == 0 {
            return !is_trait || has_rigid(t);
        }
        return is_trait && self.is_in_scope(tree(member.owner).other, module);
    }

    unsafe fn best_member(
        &self,
        t: u32,
        name: u32,
        module: u32,
        is_method: bool,
        pass: u32,
    ) -> FoundMember {
        let before = TRAIL_COUNT;
        let mut best = FoundMember {
            number: 0,
            answer: NO,
        };
        let mut number = *MEMBER_FIRST.add(name as usize);
        while number != 0 {
            let member = &*MEMBERS.add(number as usize);
            let is_trait = tree(member.owner).kind == Node::Trait;
            let has_self = tree(member.tree).kind == Node::Function
                && tree(first_parameter(member.tree)).kind == Node::SelfParameter;
            let can_use = !is_method || has_self;
            let is_stable = ALLOWS_UNSTABLE || is_stable_for(member.tree, crate_of(module).root);
            let is_tried_now = can_use && is_stable && self.is_in_pass(member, pass, t, module);
            if is_tried_now {
                let waits = WAITS_COUNT;
                let answer = self.try_member(member.owner, member.tree, t, is_method);
                WAITS_COUNT = waits;
                let is_bound = is_trait && FOUND_BOUND && is_rigid(MEMBER_SELF);
                go_back(before);
                let is_possible = answer != NO && (pass > 0 || !is_trait || is_bound);
                let is_better =
                    is_possible && (best.number == 0 || best.answer == MAYBE && answer == YES);
                if is_better {
                    best.number = number;
                    best.answer = answer;
                }
            }
            number = member.next;
        }
        return best;
    }

    // Function or constant that a type has. For a method, t is the type of self. The
    // arguments of the impl or of the trait are in MEMBER_ARGUMENTS
    unsafe fn find_member(&self, t: u32, name: u32, module: u32, is_method: bool) -> u32 {
        let before = TRAIL_COUNT;
        // First the impls without trait, and the traits in the conditions
        let mut pass: u32 = 0;
        while pass < 2 {
            let best = self.best_member(t, name, module, is_method, pass);
            if best.number != 0 {
                let member = &*MEMBERS.add(best.number as usize);
                self.try_member(member.owner, member.tree, t, is_method);
                let is_only_type_sure =
                    best.answer == MAYBE && tree(member.owner).kind == Node::Trait;
                if is_only_type_sure {
                    // Only the type is sure, not the arguments of the trait
                    go_back(before);
                    self.unify_member(member.owner, member.tree, t, is_method);
                }
                return member.tree;
            }
            pass += 1;
        }
        return 0;
    }

    unsafe fn unify_member(&self, owner: u32, member: u32, t: u32, is_method: bool) -> bool {
        let arguments = new_arguments(parameters_count(owner));
        MEMBER_ARGUMENTS = arguments;
        let is_trait = tree(owner).kind == Node::Trait;
        let own = if is_trait {
            simple_type(Is::Parameter, 0, K_SELF_TYPE)
        } else {
            type_from(child(owner, IMPL_TYPE), owner)
        };
        MEMBER_SELF = settle(replace(own, arguments));
        if !is_method {
            return unify(MEMBER_SELF, t);
        }
        let parameter = first_parameter(member);
        // The type of self can have parameters of the function
        let all = parameters_count(member);
        let start = STACK_COUNT;
        push_parts(arguments);
        while ((STACK_COUNT - start) as u32) < all {
            push(new_variable(ANY));
        }
        let with_own = new_type(Is::Tuple, 0, 0, start);
        let written = self_parameter_type(parameter, member);
        return unify(settle(replace(written, with_own)), t);
    }

    unsafe fn try_member(&self, owner: u32, member: u32, t: u32, is_method: bool) -> u32 {
        FOUND_BOUND = false;
        if !self.unify_member(owner, member, t, is_method) {
            return NO;
        }
        let arguments = MEMBER_ARGUMENTS;
        let own = MEMBER_SELF;
        if tree(owner).kind == Node::Trait {
            let is_self_unknown = is_unknown(known(own));
            if is_self_unknown {
                return NO;
            }
            let start = STACK_COUNT;
            push_parts(arguments);
            let of = new_type(Is::TraitUse, tree(owner).other, 0, start);
            return solve(of);
        }
        let list = &mut *ITEM_LISTS.add(owner as usize);
        if !list.is_ready {
            list.is_ready = true;
            list.first = CONDITIONS_COUNT;
            add_conditions(owner);
            list.count = CONDITIONS_COUNT - list.first;
        }
        let first = list.first;
        let count = list.count;
        let mut i: u32 = 0;
        while i < count {
            let condition = &*CONDITIONS.add((first + i) as usize);
            let is_condition_false =
                condition.right == 0 && solve(replace(condition.left, arguments)) == NO;
            if is_condition_false {
                return NO;
            }
            i += 1;
        }
        return YES;
    }

    unsafe fn is_in_scope(&self, meaning: u32, module: u32) -> bool {
        let owner = outside_item(self.item);
        if owner != 0 {
            let is_own_trait = tree(owner).kind == Node::Trait && tree(owner).other == meaning;
            if is_own_trait {
                return true;
            }
            let of = if tree(owner).kind == Node::Impl {
                impl_trait(owner)
            } else {
                0
            };
            let is_trait_of_impl = of != 0 && type_(of).subject == meaning;
            if is_trait_of_impl {
                return true;
            }
        }
        let mut around = module;
        while around != 0 {
            let mut inside = *INSIDE.add(around as usize);
            while inside != 0 {
                let binding_info = &*BINDINGS.add(inside as usize);
                if binding_info.definition == meaning {
                    return true;
                }
                inside = binding_info.after;
            }
            let mut unnamed = *UNNAMED.add(around as usize);
            while unnamed != 0 {
                let i = &*IMPORTS.add(unnamed as usize);
                if i.definition == meaning {
                    return true;
                }
                unnamed = i.after;
            }
            if definition(around).kind == Def::Module {
                break;
            }
            around = definition(around).parent;
        }
        let prelude = crate_of(module).prelude;
        if prelude == 0 {
            return false;
        }
        let inside = find_binding(prelude, TYPES, definition(meaning).name);
        return inside != 0 && bound_definition(inside) == meaning;
    }

    // The method for a value of type t, or for what it gives with *
    unsafe fn search_method(&mut self, first: u32, own: u32, name: u32, module: u32) -> u32 {
        let mut t = own;
        let mut steps: u32 = 0;
        let mut last = t;
        while t != 0 && steps < 20 {
            let found = self.find_method(t, name, module);
            if found != 0 {
                *DEREFS.add(first as usize) = steps as u8;
                return found;
            }
            last = t;
            t = deref(t);
            steps += 1;
        }
        // [T; 3] has the methods of [T]
        if type_(last).is == Is::Array {
            let slice_type = type_of(Is::Slice, 0, part(last, INSIDE_TYPE));
            let found = self.find_method(slice_type, name, module);
            if found != 0 {
                *DEREFS.add(first as usize) = (steps - 1) as u8;
                if METHOD_BORROW != 0 {
                    METHOD_CHANGE = METHOD_BORROW;
                    METHOD_BORROW = type_of(Is::Reference, type_(METHOD_BORROW).subject, last);
                }
                return found;
            }
        }
        return 0;
    }

    unsafe fn method_call(&mut self, v: u32, want: u32) -> u32 {
        let first = tree(v).first;
        let segment = tree(first).next;
        let name = tree(segment).value;
        let module = tree(v).other;
        let own = self.value(first, 0);
        self.prepare(own);
        let mut found = self.search_method(first, known(own), name, module);
        if found == 0 {
            ALLOWS_UNSTABLE = true;
            found = self.search_method(first, known(own), name, module);
            ALLOWS_UNSTABLE = false;
        }
        if found != 0 {
            return self.use_method(v, found, segment, want);
        }
        wrong_type(segment, own, 0);
        let mut argument = tree(segment).next;
        while argument != 0 {
            self.value(argument, 0);
            argument = tree(argument).next;
        }
        return new_variable(ANY);
    }

    // self is t, &t, &mut t, or *const T for *mut T
    unsafe fn find_method_of(&self, t: u32, name: u32, module: u32) -> u32 {
        METHOD_SELF = t;
        return self.find_member(t, name, module, true);
    }

    unsafe fn find_method(&self, t: u32, name: u32, module: u32) -> u32 {
        if is_unknown(t) {
            return 0;
        }
        METHOD_BORROW = 0;
        METHOD_CHANGE = 0;
        let mut found = self.find_method_of(t, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = type_of(Is::Reference, 0, t);
        found = self.find_method_of(METHOD_BORROW, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = type_of(Is::Reference, FLAG_MUT, t);
        found = self.find_method_of(METHOD_BORROW, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = 0;
        let is_mut_pointer = type_(t).is == Is::Pointer && type_(t).subject != 0;
        if is_mut_pointer {
            METHOD_CHANGE = type_of(Is::Pointer, 0, part(t, INSIDE_TYPE));
            found = self.find_method_of(METHOD_CHANGE, name, module);
        }
        return found;
    }

    unsafe fn use_method(&mut self, v: u32, function: u32, segment: u32, want: u32) -> u32 {
        *BORROW.add(tree(v).first as usize) = METHOD_BORROW;
        *CHANGE.add(tree(v).first as usize) = METHOD_CHANGE;
        let t = self.function_type(function, MEMBER_ARGUMENTS, segment);
        *CALLS.add(v as usize) = t;
        let signature = settle(function_signature(t));
        // self: Box<Self, A> gives A
        let before = TRAIL_COUNT;
        let own_parameter = part(part(signature, SIGNATURE_PARAMETERS), FIRST_ARGUMENT);
        if !unify(own_parameter, METHOD_SELF) {
            go_back(before);
        }
        return self.arguments(tree(segment).next, signature, 1, want);
    }

    // Patterns

    // a..b, where a and b can be Nothing
    unsafe fn range_pattern(&mut self, first: u32, t: u32) {
        let mut current = first;
        while current != 0 {
            if tree(current).kind != Node::Nothing {
                unify(self.value(current, t), t);
            }
            current = tree(current).next;
        }
    }

    // mode says if the variables take a reference, because a & was removed
    unsafe fn pattern(&mut self, pattern_tree: u32, given: u32, mode: u32) {
        let node = tree(pattern_tree);
        let mut t = given;
        let mut own_mode = mode;
        if self.sees_through(pattern_tree) {
            t = solid(t);
            while type_(t).is == Is::Reference {
                *DEREFS.add(pattern_tree as usize) += 1;
                let is_shared = type_(t).subject == 0 || own_mode == BY_REFERENCE;
                own_mode = if is_shared { BY_REFERENCE } else { BY_MUT };
                t = solid(part(t, INSIDE_TYPE));
            }
        }
        self.save(pattern_tree, t);
        match node.kind {
            Node::PatternName => self.name_pattern(pattern_tree, t, own_mode),
            Node::PatternParen => self.pattern(node.first, t, own_mode),
            Node::PatternOr => self.patterns(node.first, t, own_mode),
            Node::PatternPath => {
                let v = new_tree(Node::ValuePath, node.start);
                tree(v).first = node.first;
                tree(v).other = node.other;
                unify(self.path_use(v, pattern_tree), t);
            }
            Node::PatternValue => {
                let found = self.value(node.first, t);
                try_unify(found, t);
            }
            Node::PatternRange => {
                self.range_pattern(node.first, t);
            }
            Node::PatternReference => self.reference_pattern(pattern_tree, t),
            Node::PatternTuple => self.pattern_tuple(pattern_tree, t, own_mode),
            Node::PatternSlice => self.slice_pattern(pattern_tree, t, own_mode),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.variant_pattern(pattern_tree, t, own_mode)
            }
            Node::PatternBox => {
                let inside = deref(t);
                if inside != 0 {
                    self.pattern(node.first, inside, own_mode);
                }
            }
            _ => {}
        }
    }

    unsafe fn name_pattern(&mut self, pattern: u32, t: u32, mode: u32) {
        let node = tree(pattern);
        let mut own = if mode == BY_VALUE {
            t
        } else {
            type_of(Is::Reference, (mode == BY_MUT) as u32, t)
        };
        if node.flags & FLAG_REF != 0 {
            own = type_of(Is::Reference, node.flags & FLAG_MUT, t);
        }
        if own != t {
            *BORROW.add(pattern as usize) = own;
        }
        if node.other == pattern {
            *VARIABLE_TYPES.add(pattern as usize) = own;
        } else {
            unify(*VARIABLE_TYPES.add(node.other as usize), own);
        }
        if tree(node.first).kind != Node::Nothing {
            self.pattern(node.first, t, mode);
        }
    }

    unsafe fn reference_pattern(&mut self, pattern: u32, t: u32) {
        let node = tree(pattern);
        let inside = new_variable(ANY);
        let known_type = solid(t);
        if type_(known_type).is == Is::Reference {
            unify(inside, part(known_type, INSIDE_TYPE));
        } else {
            unify(
                known_type,
                type_of(Is::Reference, node.flags & FLAG_MUT, inside),
            );
        }
        self.pattern(node.first, inside, BY_VALUE);
    }

    unsafe fn slice_pattern(&mut self, pattern: u32, t: u32, mode: u32) {
        let node = tree(pattern);
        let known_type = solid(t);
        let is_list = type_(known_type).is == Is::Array || type_(known_type).is == Is::Slice;
        let one = if is_list {
            part(known_type, INSIDE_TYPE)
        } else {
            new_variable(ANY)
        };
        if type_(known_type).is == Is::Array {
            self.unify_count(node.first, part(known_type, ARRAY_COUNT));
        }
        let rest = if type_(known_type).is == Is::Array {
            self.rest_type(node.first, known_type)
        } else {
            type_of(Is::Slice, 0, one)
        };
        let mut current = node.first;
        while current != 0 {
            // name @ ..
            let is_named_rest = tree(current).kind == Node::PatternName
                && tree(tree(current).first).kind == Node::PatternRest;
            if is_named_rest {
                self.pattern(current, rest, mode);
            } else {
                if tree(current).kind != Node::PatternRest {
                    self.pattern(current, one, mode);
                }
            }
            current = tree(current).next;
        }
    }

    unsafe fn variant_pattern(&mut self, pattern: u32, t: u32, mode: u32) {
        let node = tree(pattern);
        let mut fields: u32 = 0;
        if node.kind == Node::PatternStruct {
            fields = self.struct_path(node.first);
        } else {
            let v = new_tree(Node::ValuePath, node.start);
            tree(v).first = node.first;
            let constructor = self.path_value(v);
            let is_constructor =
                type_(constructor).is == Is::FunctionItem && type_(constructor).detail == 1;
            if is_constructor {
                fields = fields_of(type_(constructor).subject);
                STRUCT_TYPE = constructor_type(type_(constructor).subject, constructor);
            } else {
                STRUCT_TYPE = constructor;
            }
        }
        let own = STRUCT_TYPE;
        unify(own, t);
        if fields == 0 {
            wrong_type(pattern, t, 0);
            return;
        }
        *CALLS.add(pattern as usize) = fields;
        self.pattern_fields(pattern, fields, own, mode);
    }

    // If the pattern is for the inside of a reference
    unsafe fn sees_through(&self, pattern: u32) -> bool {
        let node = tree(pattern);
        return match node.kind {
            Node::PatternTuple
            | Node::PatternTupleStruct
            | Node::PatternStruct
            | Node::PatternSlice
            | Node::PatternRange
            | Node::PatternBox => true,
            Node::PatternPath => {
                let path = tree(node.first);
                path.kind == Node::Path
                    && (path.value == MEANS_DEFINITION
                        && path.rest == 0
                        && definition(path.other).kind == Def::Constructor
                        || path.value == MEANS_SELF)
            }
            Node::PatternValue => {
                let mut literal = node.first;
                while tree(literal).kind == Node::Paren {
                    literal = tree(literal).first;
                }
                let kind = if tree(literal).kind == Node::Literal {
                    token(tree(literal).value as usize).kind
                } else {
                    Kind::Integer
                };
                kind != Kind::Text && kind != Kind::ByteText && kind != Kind::CText
            }
            _ => false,
        };
    }

    unsafe fn patterns(&mut self, first: u32, t: u32, mode: u32) {
        let mut current = first;
        while current != 0 {
            self.pattern(current, t, mode);
            current = tree(current).next;
        }
    }

    // [a, b] is a pattern for 2 values
    unsafe fn unify_count(&self, first: u32, count: u32) {
        let mut index: u64 = 0;
        let mut current = first;
        while current != 0 {
            let has_rest = tree(current).kind == Node::PatternRest
                || tree(current).kind == Node::PatternName
                    && tree(tree(current).first).kind == Node::PatternRest;
            if has_rest {
                return;
            }
            index += 1;
            current = tree(current).next;
        }
        unify(count, number(index));
    }

    // Type of name @ .. in [a, name @ .., b]
    unsafe fn rest_type(&self, first: u32, t: u32) -> u32 {
        let mut index: u64 = 0;
        let mut current = first;
        while current != 0 {
            index += 1;
            current = tree(current).next;
        }
        let count = known(part(t, ARRAY_COUNT));
        let start = STACK_COUNT;
        push(part(t, INSIDE_TYPE));
        push(if type_(count).is == Is::Number {
            number(number_value(count) + 1 - index)
        } else {
            new_variable(ANY)
        });
        return new_type(Is::Array, 0, 0, start);
    }

    unsafe fn pattern_tuple(&mut self, pattern: u32, t: u32, mode: u32) {
        let known_type = solid(t);
        let mut count: u32 = 0;
        let mut has_rest = false;
        let mut current = tree(pattern).first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                has_rest = true;
            } else {
                count += 1;
            }
            current = tree(current).next;
        }
        let is_all_unknown = type_(known_type).is == Is::Variable && !has_rest;
        if is_all_unknown {
            unify(known_type, new_arguments(count));
        }
        let own = known(known_type);
        if type_(own).is != Is::Tuple {
            wrong_type(pattern, t, 0);
            return;
        }
        let mut index: u32 = 0;
        current = tree(pattern).first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = type_(own).count - (count - index);
            } else {
                if index < type_(own).count {
                    self.pattern(current, part(own, index), mode);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn pattern_fields(&mut self, pattern: u32, fields: u32, own: u32, mode: u32) {
        let mut total: u32 = 0;
        let mut field = tree(fields).first;
        while field != 0 {
            total += 1;
            field = tree(field).next;
        }
        let mut count: u32 = 0;
        let mut current = tree(tree(pattern).first).next;
        while current != 0 {
            if tree(current).kind != Node::PatternRest {
                count += 1;
            }
            current = tree(current).next;
        }
        let mut index: u32 = 0;
        current = tree(tree(pattern).first).next;
        while current != 0 {
            let kind = tree(current).kind;
            if kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                let one = if kind == Node::PatternField {
                    named_field(fields, tree(current).value, 0)
                } else {
                    named_field(fields, 0, index)
                };
                let inside = if kind == Node::PatternField {
                    tree(current).first
                } else {
                    current
                };
                if one == 0 {
                    wrong_type(pattern, own, 0);
                } else {
                    let field_type = settle(type_of_field(one, own));
                    self.pattern(inside, field_type, mode);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }
}

// Kind of a variable without a type because the code is never run
const LOST: u8 = 3;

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

// If a crate can use a function of another one: #[unstable(feature = "a")] needs
// #![feature(a)]
// A function that is not stable is only used if there is no other
static mut ALLOWS_UNSTABLE: bool = false;

// If a name is in #![feature(...)]
unsafe fn has_feature(attribute: u32, name: &[u8]) -> bool {
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == Kind::Name || is_symbol(i, b',') {
        let text = token_text(token(i));
        if same_text(text, name) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_stable_for(member: u32, root: u32) -> bool {
    let place = find_attribute(member, K_UNSTABLE);
    // The functions of the crate itself
    let owner = definition(root).owner;
    let is_in_crate = member > crate_(owner).trees
        && (owner == CRATES_COUNT || member <= crate_(owner + 1).trees);
    if is_in_crate {
        return true;
    }
    let is_always_stable = place == 0 || token(place + 1).value != K_FEATURE;
    if is_always_stable {
        return true;
    }
    let name = text_value(token(place + 3).kind, token_text(token(place + 3)));
    let mut attribute = tree(definition(root).tree).attributes;
    while attribute != 0 {
        let is_allowed = meta_name(attribute) == K_FEATURE && has_feature(attribute, name);
        if is_allowed {
            return true;
        }
        attribute = tree(attribute).next;
    }
    return false;
}

// If the type after as is useful for the value
unsafe fn is_soft(v: u32) -> bool {
    let node = tree(v);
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

fn operator_trait(operator: u32) -> usize {
    if operator == op(b'+', 0, 0) {
        return C_ADD;
    }
    if operator == op(b'-', 0, 0) {
        return C_SUB;
    }
    if operator == op(b'*', 0, 0) {
        return C_MUL;
    }
    if operator == op(b'/', 0, 0) {
        return C_DIV;
    }
    if operator == op(b'%', 0, 0) {
        return C_REM;
    }
    if operator == op(b'&', 0, 0) {
        return C_BIT_AND;
    }
    if operator == op(b'|', 0, 0) {
        return C_BIT_OR;
    }
    if operator == op(b'^', 0, 0) {
        return C_BIT_XOR;
    }
    if operator == op(b'<', b'<', 0) {
        return C_SHL;
    }
    if operator == op(b'>', b'>', 0) {
        return C_SHR;
    }
    let is_equality = operator == op(b'=', b'=', 0) || operator == op(b'!', b'=', 0);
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

unsafe fn type_or_extern(t: u32) -> bool {
    return tree(t).kind == Node::Function;
}

unsafe fn is_function_trait(meaning: u32) -> bool {
    let name = definition(meaning).name;
    return is_core_trait(meaning) && (name == K_FN_TRAIT || name == K_FNMUT || name == K_FNONCE);
}

// A type that only has the traits of its conditions
// If a bound can be about this type or one of its parts
unsafe fn has_rigid(t: u32) -> bool {
    if is_rigid(t) {
        return true;
    }
    let known_type = known(t);
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        if has_rigid(part(known_type, i)) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_rigid(t: u32) -> bool {
    let is = type_(known(t)).is;
    return is == Is::Parameter || is == Is::Projection || is == Is::Opaque || is == Is::Dyn;
}

unsafe fn type_tree(t: u32) -> u32 {
    return definition(type_(t).subject).tree;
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
unsafe fn field_type(t: u32, name: u32, place: u32, module: u32) -> u32 {
    let type_info = type_(t);
    if type_info.is == Is::Tuple {
        let is_tuple_field = name == 0 && place < type_info.count;
        return if is_tuple_field { part(t, place) } else { 0 };
    }
    if type_info.is != Is::Named {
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
    return replace(written, t);
}

// Types of all the values of a function, a constant or a static
unsafe fn infer_item(function: u32) {
    let constant = constant_value(function);
    let module = if constant == 0 {
        tree(child(function, FUNCTION_BODY)).rest
    } else {
        tree(function).other
    };
    enter_item(function);
    HAS_CLOSURE = false;
    DEFINING = function;
    WAITS_START = WAITS_COUNT;
    LOOPS_COUNT = 0;
    IS_LOST = false;
    if constant == 0 {
        infer_function(function, module);
    } else {
        let mut body = Body {
            item: function,
            module,
            result: 0,
        };
        let written = written_type(function);
        body.value_as(constant, body.type_in(written));
    }
    end_variables(crate_of(module).edition);
    find_captures(if constant == 0 {
        child(function, FUNCTION_BODY)
    } else {
        constant
    });
    DEFINING = 0;
    check_types(function);
}

unsafe fn infer_function(function: u32, module: u32) {
    let result = normal(written_result(function));
    let mut body = Body {
        item: function,
        module,
        result,
    };
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let t = normal(parameter_type(parameter, function));
        if tree(parameter).kind == Node::SelfParameter {
            *VARIABLE_TYPES.add(parameter as usize) = t;
        } else {
            body.pattern(tree(parameter).first, t, BY_VALUE);
        }
        parameter = tree(parameter).next;
    }
    body.block_as(child(function, FUNCTION_BODY), result);
}

// Module of the names in a value, or 0
unsafe fn module_inside(v: u32) -> u32 {
    let has_module = tree(v).kind == Node::ValuePath || tree(v).kind == Node::MethodCall;
    if has_module {
        return tree(v).other;
    }
    let mut current = tree(v).first;
    while current != 0 {
        let inside = module_inside(current);
        if inside != 0 {
            return inside;
        }
        current = tree(current).next;
    }
    return 0;
}

// Types in the value v of a type, like the length of an array
unsafe fn infer_length(v: u32, item: u32) {
    let mut module = module_inside(v);
    if module == 0 {
        module = crate_(CRATES_COUNT).root;
    }
    enter_item(item);
    HAS_CLOSURE = false;
    DEFINING = 0;
    WAITS_START = WAITS_COUNT;
    LOOPS_COUNT = 0;
    IS_LOST = false;
    let mut body = Body {
        item,
        module,
        result: 0,
    };
    let t = if tree(v).kind == Node::Block {
        body.block(v, 0)
    } else {
        body.value(v, 0)
    };
    let is_any_integer = type_(known(t)).is == Is::Variable;
    if is_any_integer {
        unify(t, primitive(K_USIZE));
    }
    end_variables(crate_of(module).edition);
    find_captures(v);
    check_types(v);
}

unsafe fn end_variable(v: u32, kind: u32, edition: u32) {
    let t = simple_type(Is::Variable, v, kind);
    if *IS_NUMBER.add(v as usize) == LOST {
        let lost_type = if edition < 2024 { UNIT } else { NEVER };
        set_variable(simple_type(Is::Variable, v, ANY), lost_type);
    }
    if *IS_NUMBER.add(v as usize) as u32 == kind {
        set_variable(t, primitive(if kind == INTEGER { K_I32 } else { K_F64 }));
    }
}

// Give a type to the variables that nothing decided
unsafe fn end_variables(edition: u32) {
    work();
    // Numbers without a type are i32 or f64
    let mut turn: u32 = 0;
    while turn < 2 {
        let mut v = FIRST_VARIABLE;
        while v <= VARIABLES_COUNT {
            if *VARIABLES.add(v as usize) == 0 {
                let kind = if turn == 0 { INTEGER } else { FLOAT };
                end_variable(v, kind, edition);
            }
            v += 1;
        }
        turn += 1;
    }
    end_casts();
    work();
    end_aims();
    FIRST_VARIABLE = VARIABLES_COUNT + 1;
}

static mut FIRST_VARIABLE: u32 = 1;

// Type of a value or of a pattern, if it is known now
unsafe fn known_type_of(v: u32) -> u32 {
    return known(*TREE_TYPES.add(v as usize));
}
