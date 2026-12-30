// Copyright (C) 2026 Eugenio BAYE

// dyn Trait. The table of a type for a trait has the function that drops it (or 0), its
// size, its alignment, the functions of the trait, and the tables of the traits that it
// needs
//
// With &dyn Trait, the real type of the value is not known when the program is compiled. So
// the reference has two addresses: the value, and the table of its type. A call reads the
// address of the function in the table

const TABLE_SIZE_WORD: u32 = 1;
const TABLE_ALIGN_WORD: u32 = 2;
const TABLE_FUNCTIONS: u32 = 3;

// By TraitUse whose first part is the type
static mut TABLES: *mut u64 = 0 as *mut u64;

// Main trait of dyn Trait for a type. The definition is 0 if there is none
unsafe fn main_trait(meaning: u32, type_id: u32) -> u32 {
    let start = STACK_COUNT;
    push(type_id);
    let mut i: u32 = 0;
    while i < type_(meaning).count {
        let bound = part(meaning, i);
        let is_main = type_(bound).is == Is::TraitUse && !is_auto_trait(type_(bound).subject);
        if is_main {
            push_parts(bound);
            return new_type(Is::TraitUse, type_(bound).subject, 0, start);
        }
        i += 1;
    }
    return new_type(Is::TraitUse, 0, 0, start);
}

// Number of the function f in its trait, or the count of functions if f is 0
unsafe fn function_number(tree_id: u32, function: u32, first: u32) -> u32 {
    let mut number = first;
    let mut member = tree(tree_id).first;
    while member != 0 {
        if member == function {
            return number;
        }
        if tree(member).kind == Node::Function {
            number += 1;
        }
        if tree(member).kind == Node::Items {
            number = function_number(member, function, number);
            let is_found = function != 0 && number > 0 && is_inside_items(member, function);
            if is_found {
                return number;
            }
        }
        member = tree(member).next;
    }
    return number;
}

unsafe fn is_inside_items(tree_id: u32, function: u32) -> bool {
    let mut member = tree(tree_id).first;
    while member != 0 {
        let is_inside = member == function
            || tree(member).kind == Node::Items && is_inside_items(member, function);
        if is_inside {
            return true;
        }
        member = tree(member).next;
    }
    return false;
}

unsafe fn has_sized_bound(predicate: u32) -> bool {
    let mut bound = tree(child(predicate, PREDICATE_BOUNDS)).first;
    while bound != 0 {
        let path = bound_path(bound);
        let is_sized = path != 0 && definition(tree(path).other).name == K_SIZED;
        if is_sized {
            return true;
        }
        bound = tree(bound).next;
    }
    return false;
}

// A function that dyn Trait can have: with self, without types to choose, and without
// where Self: Sized
unsafe fn is_in_table(function: u32) -> bool {
    let has_own_parameters = has_own_code(function)
        || parameters_count(function) > parameters_count(outside_item(function));
    if has_own_parameters {
        return false;
    }
    let mut predicate = tree(child(function, FUNCTION_WHERE)).first;
    while predicate != 0 {
        let needs_size =
            is_self_path(child(predicate, PREDICATE_TYPE)) && has_sized_bound(predicate);
        if needs_size {
            return false;
        }
        predicate = tree(predicate).next;
    }
    return true;
}

unsafe fn fill_table(of: u32, tree_id: u32, words: *mut u64, first: u32) -> u32 {
    let mut number = first;
    let mut member = tree(tree_id).first;
    while member != 0 {
        if tree(member).kind == Node::Items {
            number = fill_table(of, member, words, number);
        }
        if tree(member).kind == Node::Function {
            if is_in_table(member) {
                let start = STACK_COUNT;
                push_parts(of);
                let method = new_type(Is::FunctionItem, member, 0, start);
                *words.add(number as usize) = address_of(table_function(method));
            }
            number += 1;
        }
        member = tree(member).next;
    }
    return number;
}

unsafe fn table_function(type_id: u32) -> u32 {
    let function = type_(type_id).subject;
    let own = parameter_type(first_parameter(function), function);
    // The table has only the address of self
    let is_self = type_(own).is == Is::Parameter && type_(own).subject == 0;
    if is_self {
        return instance(POINTER_SHIM, type_id, UNIT);
    }
    choose_function(type_id);
    return found_instance(type_id);
}

// The trait n that a trait needs, or 0 after the last one
unsafe fn needed_trait(of: u32, number: u32) -> u32 {
    if type_(of).subject == 0 {
        return 0;
    }
    let list = trait_conditions(type_(of).subject);
    let first = list.first;
    let count = list.count;
    let mut left = number;
    let mut i: u32 = 0;
    while i < count {
        let condition = &*CONDITIONS.add((first + i) as usize);
        let is_trait_of_parameter = condition.right == 0
            && type_(part(condition.left, USE_SELF)).is == Is::Parameter
            && definition(type_(condition.left).subject).name != K_SIZED;
        if is_trait_of_parameter {
            if left == 0 {
                return finish(replace(condition.left, of));
            }
            left -= 1;
        }
        i += 1;
    }
    return 0;
}

// The table of a type for dyn Trait: its drop function, its size, its alignment, the
// functions of the trait, then the tables of the other traits that it needs
unsafe fn table(of: u32) -> u64 {
    let at = TABLES.add(of as usize);
    if *at != 0 {
        return *at;
    }
    let meaning = type_(of).subject;
    let type_id = part(of, USE_SELF);
    let functions = if meaning == 0 {
        0
    } else {
        function_number(definition(meaning).tree, 0, 0)
    };
    let mut needed: u32 = 0;
    while needed_trait(of, needed) != 0 {
        needed += 1;
    }
    let words = new_memory((TABLE_FUNCTIONS + functions + needed) as u64 * 8, 8) as *mut u64;
    *at = words as u64;
    let own_layout = layout(type_id);
    *words.add(TABLE_SIZE_WORD as usize) = own_layout.size;
    *words.add(TABLE_ALIGN_WORD as usize) = own_layout.align;
    if needs_drop(type_id) {
        *words = address_of(instance(DROP, type_id, UNIT));
    }
    if meaning != 0 {
        fill_table(of, definition(meaning).tree, words, TABLE_FUNCTIONS);
    }
    let mut i: u32 = 0;
    while i < needed {
        *words.add((TABLE_FUNCTIONS + functions + i) as usize) = table(needed_trait(of, i));
        i += 1;
    }
    return *at;
}

unsafe fn is_needed(of: u32, wanted: u32, depth: u32) -> bool {
    if of == wanted {
        return true;
    }
    if depth > 20 {
        return false;
    }
    let mut i: u32 = 0;
    loop {
        let one = needed_trait(of, i);
        if one == 0 {
            return false;
        }
        if is_needed(one, wanted, depth + 1) {
            return true;
        }
        i += 1;
    }
}

impl Builder {
    unsafe fn table_word(&mut self, table_at: u32, word: u32, to: u32) {
        let at = self.space(8, 8);
        self.emit(Op::Move, 8, 0, at, table_at, word * 8);
        self.emit(Op::Load, 0, 0, to, at, 8);
    }

    // Place in the frame of the table for wanted, from the table for a trait that needs it
    unsafe fn find_table(&mut self, table_at: u32, of: u32, wanted: u32) -> u32 {
        if of == wanted {
            return table_at;
        }
        let functions = if type_(of).subject == 0 {
            0
        } else {
            function_number(definition(type_(of).subject).tree, 0, 0)
        };
        let mut i: u32 = 0;
        loop {
            let one = needed_trait(of, i);
            if one == 0 {
                fail_type(b"no table for ", wanted);
            }
            if is_needed(one, wanted, 0) {
                let at = self.space(8, 8);
                self.table_word(table_at, TABLE_FUNCTIONS + functions + i, at);
                return self.find_table(at, one, wanted);
            }
            i += 1;
        }
    }

    // The arguments are ready. The first one has the address of the value and its table
    unsafe fn call_table(&mut self, type_id: u32, start: usize, to: u32, result: u32) {
        let callee = type_(type_id).subject;
        let owner = outside_item(callee);
        let first = STACK_COUNT;
        let mut i: u32 = 0;
        while i < parameters_count(owner) {
            push(part(type_id, i));
            i += 1;
        }
        let of = new_type(Is::TraitUse, tree(owner).other, 0, first);
        let own = ARGUMENTS[start];
        let own_type = part(type_id, USE_SELF);
        let table_at = self.find_table(own + 8, main_trait(own_type, own_type), of);
        let function = self.space(8, 8);
        self.table_word(
            table_at,
            TABLE_FUNCTIONS + function_number(owner, callee, 0),
            function,
        );
        ARGUMENTS[start + 1] = primitive(K_USIZE);
        let passed = pass(start, to, result);
        self.emit(Op::CallPointer, 0, 0, function, passed, 0);
    }

    // Call dyn Fn. The arguments become a tuple
    unsafe fn call_dyn(&mut self, slot: &Slot, start: usize, to: u32, result: u32) {
        let of = main_trait(slot.kind, slot.kind);
        let owner = definition(type_(of).subject).tree;
        let is_not_function = type_(of).subject == 0 || !is_function_trait(type_(of).subject);
        if is_not_function {
            fail_type(b"call that is not done: ", slot.kind);
        }
        let mut member = tree(owner).first;
        while tree(member).kind != Node::Function {
            member = tree(member).next;
        }
        let tuple_kind = part(of, USE_ARGUMENT);
        let tuple = self.temporary(tuple_kind);
        let mut i: u32 = 0;
        while i < type_(tuple_kind).count {
            let part_size = layout(part(tuple_kind, i)).size;
            self.copy(
                tuple + field_offset(tuple_kind, 0, i) as u32,
                ARGUMENTS[start + i as usize * 2],
                part_size,
            );
            i += 1;
        }
        ARGUMENTS_COUNT = start;
        let at = self.space(16, 8);
        self.address(slot, at);
        let is_consumed = definition(type_(of).subject).name == K_FNONCE;
        if is_consumed {
            self.move_out(slot);
        }
        push_argument(at, type_of(Is::Pointer, 1, slot.kind));
        push_argument(tuple, tuple_kind);
        let first = STACK_COUNT;
        push_parts(of);
        self.call_table(
            new_type(Is::FunctionItem, member, 0, first),
            start,
            to,
            result,
        );
    }

    // Function that calls another one, for what has no address of its own
    unsafe fn shim_code(&mut self, type_id: u32, is_pointer: bool) {
        let signature = finish(function_signature(type_id));
        let result = part(signature, SIGNATURE_RESULT);
        let types = part(signature, SIGNATURE_PARAMETERS);
        let to = self.temporary(result);
        let start = begin_arguments();
        let mut i: u32 = 0;
        while i < type_(types).count {
            let one = part(types, i);
            let is_pointer_self = i == 0 && is_pointer;
            let place = if is_pointer_self {
                self.space(8, 8)
            } else {
                self.temporary(one)
            };
            push_argument(place, one);
            i += 1;
        }
        self.arguments_end = self.top;
        if is_pointer {
            let slot = new_place(true, ARGUMENTS[start], ARGUMENTS[start + 1]);
            let own = self.temporary(slot.kind);
            self.load(&slot, own);
            ARGUMENTS[start] = own;
        }
        self.call_function(type_id, start, to, result);
    }
}
