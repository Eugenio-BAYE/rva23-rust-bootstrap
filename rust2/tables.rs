// Copyright (C) 2026 Eugenio BAYE

// The tables for dyn Trait, and the calls that use them
//
// With &dyn Trait, the real type of the value is not known when the program is compiled. So the
// reference has two addresses: the value, and the table of its type. The table has words of 8
// bytes. For a type S and a trait Trait: Other with two functions, they are:
//
//     0: the function that drops S, or 0 if there is nothing to do
//     1: the size of S
//     2: the alignment of S
//     3: the first function of Trait, for S
//     4: the second one
//     5: the table of S for Other

const TABLE_DROP_WORD: u32 = 0;
const TABLE_SIZE_WORD: u32 = 1;
const TABLE_ALIGN_WORD: u32 = 2;
const TABLE_FUNCTIONS: u32 = 3;
const DEEPEST_TRAIT: u32 = 20;

// By TraitUse whose first part is the type: the address of the table, 0 if it is not made
static mut TABLES: *mut u64 = 0 as *mut u64;

// Main trait of dyn Trait for a type. The definition is 0 if there is none
unsafe fn main_trait(meaning: u32, type_id: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(type_id);
    let mut i: u32 = 0;
    while i < type_(meaning).count {
        let bound = type_part(meaning, i);
        let is_main =
            type_(bound).kind == TypeKind::TraitUse && !is_auto_trait(type_(bound).subject);
        if is_main {
            push_parts(bound);
            return new_type(TypeKind::TraitUse, type_(bound).subject, 0, start);
        }
        i += 1;
    }
    return new_type(TypeKind::TraitUse, 0, 0, start);
}

// Number of a function in its trait, or the count of functions if function is 0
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
        let is_deeper = tree(member).kind == Node::Items && is_inside_items(member, function);
        let is_inside = member == function || is_deeper;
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

unsafe fn functions_count(trait_definition: u32) -> u32 {
    if trait_definition == 0 {
        return 0;
    }
    return function_number(definition(trait_definition).tree, 0, 0);
}

unsafe fn set_table_word(table_words: *mut u64, word: u32, value: u64) {
    *table_words.add(word as usize) = value;
}

// Write the functions of a trait in a table. Gives the number of the next word
unsafe fn fill_table(trait_use_id: u32, tree_id: u32, words: *mut u64, first: u32) -> u32 {
    let mut number = first;
    let mut member = tree(tree_id).first;
    while member != 0 {
        if tree(member).kind == Node::Items {
            number = fill_table(trait_use_id, member, words, number);
        }
        if tree(member).kind == Node::Function {
            if is_in_table(member) {
                let start = STACK_COUNT;
                push_parts(trait_use_id);
                let method = new_type(TypeKind::FunctionItem, member, 0, start);
                set_table_word(words, number, address_of(table_function(method)));
            }
            number += 1;
        }
        member = tree(member).next;
    }
    return number;
}

// The function to call when only the address of self is known
unsafe fn table_function(type_id: u32) -> u32 {
    let function = type_(type_id).subject;
    let own = parameter_type(first_parameter(function), function);
    // With self, and not &self, the function needs the value and not its address
    let takes_value = type_(own).kind == TypeKind::Parameter && type_(own).subject == 0;
    if takes_value {
        return instance(POINTER_SHIM, type_id, UNIT);
    }
    choose_function(type_id);
    return found_instance(type_id);
}

// The trait n that a trait needs, or 0 after the last one
unsafe fn needed_trait(trait_use_id: u32, number: u32) -> u32 {
    if type_(trait_use_id).subject == 0 {
        return 0;
    }
    let list = trait_conditions(type_(trait_use_id).subject);
    let first = list.first;
    let count = list.count;
    let mut left = number;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        let is_trait_of_parameter = condition.right == 0
            && type_(type_part(condition.left, USE_SELF)).kind == TypeKind::Parameter
            && definition(type_(condition.left).subject).name != K_SIZED;
        if is_trait_of_parameter {
            if left == 0 {
                return finish_type(replace_parameters(condition.left, trait_use_id));
            }
            left -= 1;
        }
        i += 1;
    }
    return 0;
}

unsafe fn needed_count(trait_use_id: u32) -> u32 {
    let mut count: u32 = 0;
    while needed_trait(trait_use_id, count) != 0 {
        count += 1;
    }
    return count;
}

// The address of the table of a type for a trait. It is made once
unsafe fn table(trait_use_id: u32) -> u64 {
    let known_address = TABLES.add(trait_use_id as usize);
    if *known_address != 0 {
        return *known_address;
    }
    let used_trait = type_(trait_use_id).subject;
    let type_id = type_part(trait_use_id, USE_SELF);
    let first_needed = TABLE_FUNCTIONS + functions_count(used_trait);
    let needed = needed_count(trait_use_id);
    let words = new_memory((first_needed + needed) as u64 * 8, 8) as *mut u64;
    // Before the other tables, because a function can need this one
    *known_address = words as u64;
    let own_layout = layout_of(type_id);
    set_table_word(words, TABLE_SIZE_WORD, own_layout.size);
    set_table_word(words, TABLE_ALIGN_WORD, own_layout.align);
    if needs_drop(type_id) {
        let drop_function = address_of(instance(DROP, type_id, UNIT));
        set_table_word(words, TABLE_DROP_WORD, drop_function);
    }
    if used_trait != 0 {
        let trait_tree = definition(used_trait).tree;
        fill_table(trait_use_id, trait_tree, words, TABLE_FUNCTIONS);
    }
    let mut i: u32 = 0;
    while i < needed {
        let needed_table = table(needed_trait(trait_use_id, i));
        set_table_word(words, first_needed + i, needed_table);
        i += 1;
    }
    return *known_address;
}

// If a trait needs another one, itself or through the traits that it needs
unsafe fn is_needed(trait_use_id: u32, wanted: u32, depth: u32) -> bool {
    if trait_use_id == wanted {
        return true;
    }
    if depth > DEEPEST_TRAIT {
        return false;
    }
    let mut i: u32 = 0;
    loop {
        let needed = needed_trait(trait_use_id, i);
        if needed == 0 {
            return false;
        }
        if is_needed(needed, wanted, depth + 1) {
            return true;
        }
        i += 1;
    }
}

impl Builder {
    // Read a word of a table whose address is in the frame
    unsafe fn read_table_word(&mut self, table_place: u32, word: u32, target_place: u32) {
        let word_address = self.reserve_in_frame(8, 8);
        self.emit_instruction(Op::Move, 8, 0, word_address, table_place, word * 8);
        self.emit_instruction(Op::Load, 0, 0, target_place, word_address, 8);
    }

    // Place in the frame of the table for wanted, from the table for a trait that needs it
    unsafe fn find_table(&mut self, table_place: u32, trait_use_id: u32, wanted: u32) -> u32 {
        if trait_use_id == wanted {
            return table_place;
        }
        let first_needed = TABLE_FUNCTIONS + functions_count(type_(trait_use_id).subject);
        let mut i: u32 = 0;
        loop {
            let needed = needed_trait(trait_use_id, i);
            if needed == 0 {
                fail_type(b"no table for ", wanted);
            }
            if is_needed(needed, wanted, 0) {
                let needed_table = self.reserve_in_frame(8, 8);
                self.read_table_word(table_place, first_needed + i, needed_table);
                return self.find_table(needed_table, needed, wanted);
            }
            i += 1;
        }
    }

    // Call a method of dyn Trait. The first argument has the address of the value, then its table
    unsafe fn call_table(&mut self, type_id: u32, start: usize, target_place: u32, result: u32) {
        let function = type_(type_id).subject;
        let trait_tree = outside_item(function);
        let first = STACK_COUNT;
        let mut i: u32 = 0;
        while i < parameters_count(trait_tree) {
            push_type(type_part(type_id, i));
            i += 1;
        }
        let trait_use_id = new_type(TypeKind::TraitUse, tree(trait_tree).other, 0, first);
        let own = argument_at(start).place;
        let own_type = type_part(type_id, USE_SELF);
        let table_place = self.find_table(own + 8, main_trait(own_type, own_type), trait_use_id);
        let function_address = self.reserve_in_frame(8, 8);
        let word = TABLE_FUNCTIONS + function_number(trait_tree, function, 0);
        self.read_table_word(table_place, word, function_address);
        // The function wants only the address of the value
        set_argument(start, own, primitive_type(K_USIZE));
        let passed = pass(start, target_place, result);
        self.emit_instruction(Op::CallPointer, 0, 0, function_address, passed, 0);
    }

    // Call dyn Fn. The arguments become a tuple
    unsafe fn call_dyn(&mut self, slot: &Slot, start: usize, target_place: u32, result: u32) {
        let trait_use_id = main_trait(slot.type_id, slot.type_id);
        let used_trait = type_(trait_use_id).subject;
        let is_function = used_trait != 0 && is_function_trait(used_trait);
        if !is_function {
            fail_type(b"call that is not done: ", slot.type_id);
        }
        let mut method = tree(definition(used_trait).tree).first;
        while tree(method).kind != Node::Function {
            method = tree(method).next;
        }
        let tuple_type = type_part(trait_use_id, USE_ARGUMENT);
        let tuple = self.reserve_for_type(tuple_type);
        self.fill_fields(start, tuple, tuple_type, 0);
        let frame_place = self.reserve_in_frame(16, 8);
        self.write_address(slot, frame_place);
        let is_consumed = definition(used_trait).name == K_FNONCE;
        if is_consumed {
            self.move_out(slot);
        }
        push_argument(frame_place, type_of(TypeKind::Pointer, 1, slot.type_id));
        push_argument(tuple, tuple_type);
        let first = STACK_COUNT;
        push_parts(trait_use_id);
        let method_type = new_type(TypeKind::FunctionItem, method, 0, first);
        self.call_table(method_type, start, target_place, result);
    }

    // Code of a function that only calls another one. A pointer to a constructor, like Some, needs
    // it because a constructor has no code. With is_pointer, the caller has only the address of
    // self, but the function needs its value
    unsafe fn shim_code(&mut self, type_id: u32, is_pointer: bool) {
        let signature = finish_type(function_signature(type_id));
        let result = type_part(signature, SIGNATURE_RESULT);
        let types = type_part(signature, SIGNATURE_PARAMETERS);
        let target_place = self.reserve_for_type(result);
        let start = begin_arguments();
        let mut i: u32 = 0;
        while i < type_(types).count {
            let parameter_type = type_part(types, i);
            let is_address = i == 0 && is_pointer;
            let place = if is_address {
                self.reserve_in_frame(8, 8)
            } else {
                self.reserve_for_type(parameter_type)
            };
            push_argument(place, parameter_type);
            i += 1;
        }
        self.arguments_end = self.top;
        if is_pointer {
            let argument = argument_at(start);
            let slot = new_place(true, argument.place, argument.type_id);
            let own = self.reserve_for_type(slot.type_id);
            self.write_load(&slot, own);
            set_argument(start, own, argument.type_id);
        }
        self.call_function(type_id, start, target_place, result);
    }
}
