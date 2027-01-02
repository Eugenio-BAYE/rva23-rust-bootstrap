// Copyright (C) 2026 Eugenio BAYE

// The changes of type that the source does not write: &[u8; 4] can become &[u8], and &Box<T> can
// become &T

// The values that must have another type, with this type
static mut CHANGES: *mut Wait = 0 as *mut Wait;
static mut CHANGES_COUNT: usize = 0;
// How many * can be added to reach a type
const MOST_DEREFS: u8 = 12;
// The two types of each value as type. They say something only at the end
static mut CASTS: *mut Wait = 0 as *mut Wait;
static mut CASTS_COUNT: usize = 0;

// The value has the type from, and to where it is used
unsafe fn note_wanted_type(value_tree: u32, from_type: u32, to_type: u32) {
    *CHANGES.add(CHANGES_COUNT) = Wait {
        left: from_type,
        right: to_type,
        tree: value_tree,
        is_done: false,
    };
    CHANGES_COUNT += 1;
}

unsafe fn cast_with_number<'a>(number: usize) -> &'a mut Wait {
    return &mut *CASTS.add(number);
}

/// If a type can become another one without a word in the source.
///
/// `&mut T` can become `&T`, `&[T; 3]` can become `&[T]`, and a function can become a pointer to a
/// function. The variables inside get their values.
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
    // A pointer never becomes a reference
    let are_pointers = from_info.kind == TypeKind::Pointer && to_info.kind == TypeKind::Pointer;
    let has_right_kind = from_info.kind == TypeKind::Reference || are_pointers;
    // & never becomes &mut
    let has_right_access = from_info.subject != 0 || to_info.subject == 0;
    let can_be_pointer = has_right_kind && is_address(to_info) && has_right_access;
    if can_be_pointer {
        return can_pointer_become(from_type, to_type);
    }
    let is_function_to_pointer =
        to_info.kind == TypeKind::FunctionPointer && is_one_function(from_type);
    if is_function_to_pointer {
        let signature = without_trait_names(function_signature(from_type));
        return make_types_equal(signature, function_signature(to_type));
    }
    let are_function_pointers =
        from_info.kind == TypeKind::FunctionPointer && to_info.kind == TypeKind::FunctionPointer;
    if are_function_pointers {
        return make_types_equal(function_signature(from_type), function_signature(to_type));
    }
    if try_unify(from_type, to_type) {
        return true;
    }
    let is_same_struct = from_info.kind == TypeKind::Named
        && to_info.kind == TypeKind::Named
        && from_info.subject == to_info.subject
        && from_info.count > 0;
    if is_same_struct {
        return can_first_part_become(from_type, to_type);
    }
    return false;
}

// &T to &U or *const U, or *const T to *const U
unsafe fn can_pointer_become(from_type: u32, to_type: u32) -> bool {
    let before = TRAIL_COUNT;
    let source_type = type_part(from_type, INSIDE_TYPE);
    let target_type = resolve_variable(type_part(to_type, INSIDE_TYPE));
    if make_types_equal(source_type, target_type) {
        return true;
    }
    go_back(before);
    if can_lose_size(source_type, target_type) {
        return true;
    }
    go_back(before);
    if type_(from_type).kind == TypeKind::Pointer {
        return false;
    }
    // &Box<T> to &T
    let is_to_reference = type_(to_type).kind == TypeKind::Reference;
    let mut type_id = type_after_deref(source_type);
    let mut derefs: u8 = 0;
    while type_id != 0 && derefs < MOST_DEREFS {
        let before_deref = TRAIL_COUNT;
        let is_reached = make_types_equal(type_id, target_type)
            || is_to_reference && can_lose_size(type_id, target_type);
        if is_reached {
            return true;
        }
        go_back(before_deref);
        type_id = type_after_deref(type_id);
        derefs += 1;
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
    let from_inside = type_part(from_type, INSIDE_TYPE);
    let to_inside = type_part(to_type, INSIDE_TYPE);
    return can_lose_size(from_inside, to_inside) || can_become(from_inside, to_inside);
}

// [T; 3] to [T], T to dyn Trait, S<[T; 3]> to S<[T]>
unsafe fn can_lose_size(from: u32, to: u32) -> bool {
    let from_type = resolve_variable(from);
    let to_type = resolve_variable(to);
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let is_array_to_slice = to_info.kind == TypeKind::Slice && from_info.kind == TypeKind::Array;
    if is_array_to_slice {
        let from_item = type_part(from_type, INSIDE_TYPE);
        return make_types_equal(from_item, type_part(to_type, INSIDE_TYPE));
    }
    let is_to_dyn = to_info.kind == TypeKind::Dyn && !is_unknown(from_type);
    if is_to_dyn {
        if from_info.kind != TypeKind::Dyn {
            wait_for_dyn(from_type, to_type);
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

// A type becomes dyn Trait<Name = A>, so it must have the trait, and its Name must be A. A
// closure can learn its types from this
unsafe fn wait_for_dyn(from_type: u32, dyn_type: u32) {
    let mut trait_use_id: u32 = 0;
    let mut i: u32 = 0;
    while i < type_(dyn_type).count {
        let part = type_part(dyn_type, i);
        let part_info = type_(part);
        if part_info.kind == TypeKind::TraitUse {
            trait_use_id = use_of_dyn(from_type, part);
            wait(trait_use_id, 0);
        }
        let is_name = part_info.kind == TypeKind::Equal && trait_use_id != 0;
        if is_name {
            let projection = name_of_use(trait_use_id, part_info.subject);
            wait(projection, type_part(part, EQUAL_TYPE));
        }
        i += 1;
    }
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
    let from_field = replace_parameters(written, from_type);
    let to_field = replace_parameters(written, to_type);
    return can_lose_size(from_field, to_field);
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
    let answer = solve(trait_use_of(CORE[C_DEREF], known_type, 0));
    if answer != YES {
        go_back(before);
    }
    if answer == NO {
        return 0;
    }
    return known_after_work(name_type(C_DEREF, b"Target", known_type, 0));
}

// Type of the last field, inside the structs
unsafe fn last_part(type_id: u32) -> u32 {
    let known_type = resolve_variable(type_id);
    if !is_named(type_(known_type), Def::Struct) {
        return known_type;
    }
    let field = tree(child(type_tree(known_type), STRUCT_FIELDS)).last;
    if field == 0 {
        return known_type;
    }
    return last_part(type_of_field(field, known_type));
}

/// Notes how a value of the type `from` becomes a value of the type `to`. False if it cannot.
///
/// From `&Box<[u8; 4]>` to `&[u8]`: two `*` give `[u8; 4]`, then the code borrows it as
/// `&[u8; 4]`, and this reference changes to `&[u8]`.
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
    let from_info = type_(from_type);
    let to_info = type_(to_type);
    let is_new_borrow = from_info.kind == TypeKind::Reference
        && is_address(to_info)
        && from_info.subject >= to_info.subject;
    if !is_new_borrow {
        if !can_become(from_type, to_type) {
            return false;
        }
        keep_type(CHANGE.add(value_tree as usize), to_type);
        return true;
    }
    let target_type = type_part(to_type, INSIDE_TYPE);
    let mut type_id = type_part(from_type, INSIDE_TYPE);
    let mut derefs: u8 = 1;
    while type_id != 0 && derefs <= MOST_DEREFS + 1 {
        let before = TRAIL_COUNT;
        let is_same = make_types_equal(type_id, target_type);
        if !is_same {
            go_back(before);
        }
        let is_reached = is_same || can_lose_size(type_id, target_type);
        if is_reached {
            set_derefs_count_of(value_tree, derefs);
            let borrowed = type_of(to_info.kind, to_info.subject, type_id);
            keep_type(BORROW.add(value_tree as usize), borrowed);
            if !is_same {
                keep_type(CHANGE.add(value_tree as usize), to_type);
            }
            return true;
        }
        go_back(before);
        type_id = type_after_deref(type_id);
        derefs += 1;
    }
    return false;
}

// At the end, all the types are known
unsafe fn finish_type_changes() {
    let mut i: usize = 0;
    while i < CHANGES_COUNT {
        let change = &*CHANGES.add(i);
        if !find_steps(change.tree, change.left, change.right) {
            wrong_type(change.tree, change.left, change.right);
        }
        i += 1;
    }
    CHANGES_COUNT = 0;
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

// Before the end, a cast to *const _ can still say the type of _
unsafe fn resolve_casts() {
    let mut i: usize = 0;
    while i < CASTS_COUNT {
        let from = resolve_variable(cast_with_number(i).left);
        let to = resolve_variable(cast_with_number(i).right);
        let before = TRAIL_COUNT;
        let must_learn = type_(to).has & HAS_VARIABLE != 0;
        let is_impossible = must_learn && !can_become(from, to);
        if is_impossible {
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

// Without a change if the types are different
unsafe fn try_unify(first: u32, second: u32) -> bool {
    let before = TRAIL_COUNT;
    if make_types_equal(first, second) {
        return true;
    }
    go_back(before);
    return false;
}

// Result of if and match: all the branches have the same type
#[derive(Clone, Copy)]
struct Branches {
    // 0 before the first type that is not !
    result: u32,
    // Variable for the final type
    cell: u32,
}

// result can be 0
unsafe fn new_branches(result: u32) -> Branches {
    return Branches {
        result,
        cell: new_variable(ANY),
    };
}

impl Branches {
    // Add the type of one branch of an if or a match. The type of the whole is the one
    // that all the branches can become
    unsafe fn add(&mut self, value_tree: u32, type_id: u32) {
        note_wanted_type(value_tree, type_id, self.cell);
        find_variables_inside(type_id);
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
        let result = resolve_variable(self.result);
        let are_two_functions = is_one_function(result) && is_one_function(known_type);
        if are_two_functions {
            self.result = function_pointer(result);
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
        let cell = resolve_variable(self.cell);
        if type_(cell).kind == TypeKind::Variable {
            set_variable(cell, type_id);
        }
        return type_id;
    }
}
