// Copyright (C) 2026 Eugenio BAYE

// Code for the calls
//
// For "y = add(x, 2)", x and 2 have a place in the frame of the caller. push_argument notes these
// places, then pass makes the list of the call: the place of y, the place of x, the place of 2.
// The call instruction copies x and 2 into the frame of add, after the space for its result. When
// add ends, its result is copied to y.

unsafe fn count_parameters(function: u32) -> u32 {
    let mut count: u32 = 0;
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        count += 1;
        parameter = tree(parameter).next;
    }
    return count;
}

// If the last parameter is ...
unsafe fn is_variadic(function: u32) -> bool {
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let is_dots = tree(child(parameter, PARAMETER_TYPE)).kind == Node::TypeVariadic;
        if is_dots {
            return true;
        }
        parameter = tree(parameter).next;
    }
    return false;
}

impl Builder {
    unsafe fn call_instance(
        &mut self,
        instance: u32,
        start: usize,
        target_place: u32,
        result: u32,
    ) {
        let called = instance_with_number(instance);
        let needs_location = called.kind == PLAIN && is_tracked(called.item);
        if needs_location {
            let location_place = self.place_of_location(called.item);
            push_argument(location_place, primitive_type(K_USIZE));
        }
        let passed = pass(start, target_place, result);
        self.emit_instruction(Op::Call, 0, 0, instance, passed, 0);
    }

    // A function with #[track_caller] has one more argument: the address of the Location of its
    // call, for the message of a panic. If the caller has this argument too, it gives its own one
    unsafe fn place_of_location(&mut self, function: u32) -> u32 {
        if self.own_site != NO_PLACE {
            return self.own_site;
        }
        let call_tree = if self.site == 0 { function } else { self.site };
        let location_place = self.reserve_in_frame(8, 8);
        self.memory_address(location_place, call_location(call_tree));
        return location_place;
    }

    // Call a function of core::panicking::panic_const, that has the message
    unsafe fn call_panic(&mut self, name: &[u8]) {
        let module = core_item(b"panicking", b"panic_const");
        let binding = find_binding(module, VALUES, name_number(name));
        let start = begin_arguments();
        let nothing = self.reserve_in_frame(0, 1);
        let function = definition(bound_definition(binding)).tree;
        let function_instance = instance(PLAIN, function, UNIT);
        self.call_instance(function_instance, start, nothing, NEVER);
    }

    unsafe fn call_core(&mut self, module: &[u8], name: &[u8], start: usize) {
        let nothing = self.reserve_in_frame(0, 1);
        let function_instance = instance(PLAIN, core_function(module, name), UNIT);
        self.call_instance(function_instance, start, nothing, NEVER);
    }

    // The method of a trait. trait_use_id is the trait with its arguments
    unsafe fn call_method(
        &mut self,
        trait_use_id: u32,
        name: &[u8],
        start: usize,
        target_place: u32,
        result: u32,
    ) {
        let trait_tree = definition(type_(trait_use_id).subject).tree;
        let function = impl_member(trait_tree, Node::Function, name_number(name));
        if function == 0 {
            fail_type(b"method not found in ", trait_use_id);
        }
        let first = STACK_COUNT;
        push_parts(trait_use_id);
        let function_type = new_type(TypeKind::FunctionItem, function, 0, first);
        self.call_function(function_type, start, target_place, result);
    }

    // Call a function whose type is known, with the arguments from start
    unsafe fn call_function(&mut self, type_id: u32, start: usize, target_place: u32, result: u32) {
        let type_info = type_(type_id);
        if is_constructor(type_info) {
            let variant = variant_number(result, fields_of(type_info.subject));
            self.fill_fields(start, target_place, result, variant);
            self.set_variant(target_place, result, variant);
            return;
        }
        choose_function(type_id);
        let function = CALLED_ITEM;
        let arguments = CALLED_ARGUMENTS;
        match CALL_KIND {
            WRITTEN_FUNCTION => {
                let function_instance = instance(PLAIN, function, arguments);
                self.call_instance(function_instance, start, target_place, result);
            }
            INTRINSIC => self.intrinsic(function, arguments, start, target_place, result),
            FUNCTION_TRAIT => self.call_function_trait(start, target_place, result),
            CLONE => {
                let slot = new_place(true, argument_at(start).place, result);
                forget_arguments(start);
                self.write_clone(&slot, target_place);
            }
            FOREIGN => self.call_foreign(function, start, target_place, result),
            SAME_ADDRESS => {
                self.write_copy(target_place, argument_at(start).place, 8);
                forget_arguments(start);
            }
            _ => self.call_table(type_id, start, target_place, result),
        }
    }

    // Copy the arguments from start into the fields of a struct, of a variant or of a tuple
    unsafe fn fill_fields(&mut self, start: usize, whole_place: u32, type_id: u32, variant: u32) {
        let mut i = start;
        let mut number: u32 = 0;
        while i < ARGUMENTS_COUNT {
            let argument = argument_at(i);
            let field_place = whole_place + field_offset(type_id, variant, number) as u32;
            let size = layout_of(argument.type_id).size;
            self.write_copy(field_place, argument.place, size);
            number += 1;
            i += 1;
        }
        forget_arguments(start);
    }

    // In C, open(path, flags, ...) can have more arguments. The Rust function with the code
    // has all of them, as numbers of 64 bits. The ones that the call does not give are 0
    unsafe fn complete_arguments(&mut self, declared: u32, function: u32, start: usize) {
        // The ... counts as a parameter
        let fixed_count = count_parameters(declared) as usize - 1;
        let number_type = primitive_type(K_I64);
        let mut i = start + fixed_count;
        let end = start + count_parameters(function) as usize;
        while i < end {
            let number_place = self.reserve_in_frame(8, 8);
            let is_given = i < ARGUMENTS_COUNT;
            if is_given {
                let argument = argument_at(i);
                self.write_cast(argument.place, argument.type_id, number_place, number_type);
                set_argument(i, number_place, number_type);
            } else {
                self.write_number_at(number_place, 0, 8);
                push_argument(number_place, number_type);
            }
            i += 1;
        }
    }

    // A function of another language, or of another crate
    unsafe fn call_foreign(&mut self, function: u32, start: usize, target_place: u32, result: u32) {
        let function_with_code = find_symbol(function);
        if function_with_code != 0 {
            if is_variadic(function) {
                self.complete_arguments(function, function_with_code, start);
            }
            let function_instance = instance(PLAIN, function_with_code, UNIT);
            self.call_instance(function_instance, start, target_place, result);
            return;
        }
        // The functions that only an instruction can do
        let name = tree_name(function);
        let numbers = self.arguments_side_by_side(start);
        if same_text(name, b"linux_call") {
            self.emit_instruction(Op::LinuxCall, 8, 0, target_place, numbers, 0);
        } else if same_text(name, b"new_thread") {
            self.emit_instruction(Op::NewThread, 8, 0, target_place, numbers, 0);
        } else if same_text(name, b"thread_pointer") {
            self.emit_instruction(Op::ThreadPointer, 8, 0, target_place, 0, 0);
        } else if !same_text(name, b"__rust_no_alloc_shim_is_unstable_v2") {
            self.stop_here(name);
        }
    }

    // Copy the arguments from start one after the other, in 8 bytes each. Gives their place
    unsafe fn arguments_side_by_side(&mut self, start: usize) -> u32 {
        let numbers = self.reserve_in_frame((ARGUMENTS_COUNT - start) as u64 * 8, 8);
        let mut target_place = numbers;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            let argument = argument_at(i);
            let size = layout_of(argument.type_id).size;
            if size <= 8 {
                self.write_copy(target_place, argument.place, size);
            }
            target_place += 8;
            i += 1;
        }
        forget_arguments(start);
        return numbers;
    }

    // Clone of a value that has no impl of Clone in the source
    unsafe fn write_clone(&mut self, slot: &Slot, target_place: u32) {
        let type_info = type_(slot.type_id);
        let is_simple_copy = is_copy(slot.type_id) || type_info.kind == TypeKind::FunctionItem;
        if is_simple_copy {
            self.write_load(slot, target_place);
            return;
        }
        let has_parts = type_info.kind == TypeKind::Tuple || type_info.kind == TypeKind::Closure;
        if !has_parts {
            fail_type(b"clone that is not done: ", slot.type_id);
        }
        let count = shape_of(slot.type_id, 0).count;
        let mut i: u32 = 0;
        while i < count {
            let part = self.field_place(slot, 0, i);
            let part_target = target_place + field_offset(slot.type_id, 0, i) as u32;
            self.call_clone(&part, part_target);
            i += 1;
        }
    }

    unsafe fn call_clone(&mut self, slot: &Slot, target_place: u32) {
        let own = type_of(TypeKind::Reference, 0, slot.type_id);
        let argument = self.reserve_for_type(own);
        self.write_address(slot, argument);
        let start = begin_arguments();
        push_argument(argument, own);
        let trait_use_id = trait_use_of(core_item(b"clone", b"Clone"), slot.type_id, 0);
        self.call_method(trait_use_id, b"clone", start, target_place, slot.type_id);
    }

    // f.call((a, b)): the arguments are self, or its address, and a tuple
    unsafe fn call_function_trait(&mut self, start: usize, target_place: u32, result: u32) {
        let own = argument_at(start);
        let tuple = argument_at(start + 1);
        forget_arguments(start);
        let callee = new_place(false, own.place, own.type_id);
        self.push_tuple(tuple.place, tuple.type_id);
        self.call_place(&callee, start, target_place, result);
        // call_once takes the value
        let is_callee_left = type_(own.type_id).kind != TypeKind::Closure
            || !runs_only_once(type_(own.type_id).subject);
        if is_callee_left {
            self.drop_place(&callee);
        }
    }

    // Call a value: a function, a pointer or a closure, maybe behind references
    unsafe fn call_place(&mut self, callee: &Slot, start: usize, target_place: u32, result: u32) {
        let mut slot = *callee;
        while type_(slot.type_id).kind == TypeKind::Reference || is_box(type_(slot.type_id)) {
            slot = self.pointed_place(&slot, false);
        }
        match type_(slot.type_id).kind {
            TypeKind::FunctionItem => {
                self.call_function(slot.type_id, start, target_place, result);
            }
            TypeKind::FunctionPointer => self.call_pointer(&slot, start, target_place, result),
            TypeKind::Closure => self.call_closure(&slot, start, target_place, result),
            TypeKind::Dyn => self.call_dyn(&slot, start, target_place, result),
            _ => self.call_own_impl(callee, start, target_place, result),
        }
    }

    unsafe fn call_pointer(&mut self, slot: &Slot, start: usize, target_place: u32, result: u32) {
        let pointer_place = self.reserve_in_frame(8, 8);
        self.write_load(slot, pointer_place);
        let passed = pass(start, target_place, result);
        self.emit_instruction(Op::CallPointer, 0, 0, pointer_place, passed, 0);
    }

    // The code of a closure is a function. Its first argument is the address of the captures
    unsafe fn call_closure(&mut self, slot: &Slot, start: usize, target_place: u32, result: u32) {
        let closure = type_(slot.type_id).subject;
        let captures_address = self.reserve_in_frame(8, 8);
        self.write_address(slot, captures_address);
        if runs_only_once(closure) {
            self.move_out(slot);
        }
        insert_argument(start, captures_address, primitive_type(K_USIZE));
        let closure_instance = instance(CLOSURE, closure, closure_arguments(slot.type_id));
        self.call_instance(closure_instance, start, target_place, result);
    }

    // Call a value whose type has its own impl of FnMut or of FnOnce. These methods take the
    // arguments in a tuple
    unsafe fn call_own_impl(
        &mut self,
        callee: &Slot,
        start: usize,
        target_place: u32,
        result: u32,
    ) {
        let tuple_type = type_of_arguments(start);
        let tuple = self.reserve_for_type(tuple_type);
        self.fill_fields(start, tuple, tuple_type, 0);
        let mut slot = *callee;
        loop {
            let fn_mut = trait_use_of(core_item(b"ops", b"FnMut"), slot.type_id, tuple_type);
            if solve(fn_mut) == YES {
                let own = type_of(TypeKind::Reference, 1, slot.type_id);
                let address_place = self.reserve_for_type(own);
                self.write_address(&slot, address_place);
                push_argument(address_place, own);
                push_argument(tuple, tuple_type);
                self.call_method(fn_mut, b"call_mut", start, target_place, result);
                return;
            }
            let fn_once = trait_use_of(core_item(b"ops", b"FnOnce"), slot.type_id, tuple_type);
            if solve(fn_once) == YES {
                let value_place = self.reserve_for_type(slot.type_id);
                self.write_load(&slot, value_place);
                self.move_out(&slot);
                push_argument(value_place, slot.type_id);
                push_argument(tuple, tuple_type);
                self.call_method(fn_once, b"call_once", start, target_place, result);
                return;
            }
            // The function can be behind a reference or a Box
            let type_info = type_(slot.type_id);
            let can_go_behind = type_info.kind == TypeKind::Reference || is_box(type_info);
            if !can_go_behind {
                fail_type(b"this type cannot be called: ", slot.type_id);
            }
            slot = self.pointed_place(&slot, false);
        }
    }

    unsafe fn write_call(&mut self, value_tree: u32, target_place: u32) {
        let callee_tree = tree(value_tree).first;
        let type_id = self.type_after_changes(callee_tree);
        let mut callee = new_place(false, 0, type_id);
        if type_(type_id).kind != TypeKind::FunctionItem {
            let mode = call_mode(type_id, tree(callee_tree).next);
            callee = self.changed_place(callee_tree, mode == BY_MUT);
        }
        if type_(type_id).kind == TypeKind::FunctionPointer {
            // The arguments can change the variable that has the pointer
            let frame_place = self.reserve_for_type(type_id);
            self.write_load(&callee, frame_place);
            callee = new_place(false, frame_place, type_id);
        }
        let start = begin_arguments();
        let mark = self.owned_count;
        self.write_arguments(tree(callee_tree).next);
        self.forget_parts(mark);
        let result = self.type_before_changes(value_tree);
        self.call_place(&callee, start, target_place, result);
        let must_end_callee = gives_function_away(value_tree) && callee.path != 0;
        if must_end_callee {
            // Nothing happens if the call itself took the value
            self.drop_tracked(&callee);
            self.move_out(&callee);
        }
    }

    // The arguments are computed first, because they can have calls too
    unsafe fn write_arguments(&mut self, first: u32) {
        let mut argument = first;
        while argument != 0 {
            self.write_argument(argument);
            argument = tree(argument).next;
        }
    }

    unsafe fn write_argument(&mut self, value_tree: u32) {
        let type_id = self.type_after_changes(value_tree);
        if layout_of(type_id).is_unsized {
            // dyn FnOnce takes itself by value: only its address is given
            let slot = self.changed_place(value_tree, true);
            let frame_place = self.reserve_in_frame(16, 8);
            self.write_address(&slot, frame_place);
            self.move_out(&slot);
            push_argument(frame_place, type_of(TypeKind::Pointer, 1, type_id));
            return;
        }
        let frame_place = self.new_value(value_tree);
        self.drop_part_with_scope(value_tree, frame_place, tree(value_tree).next);
        push_argument(frame_place, type_id);
    }

    unsafe fn write_method_call(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let start = begin_arguments();
        let mark = self.owned_count;
        self.write_argument(first);
        let other_arguments = tree(tree(first).next).next;
        self.write_arguments(other_arguments);
        self.forget_parts(mark);
        let called = self.concrete_type(used_by_tree(value_tree));
        let result = self.type_before_changes(value_tree);
        self.call_function(called, start, target_place, result);
    }
}
