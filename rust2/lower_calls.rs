// Copyright (C) 2026 Eugenio BAYE

// Code for the calls
//
// push_argument notes where each argument is in the frame of the caller.
// pass(start, target_place, type_id) makes the list for one call: the place of the result, then
// the arguments. The call copies the arguments into the frame of the called
// function, after the space for its result. At the end, the result is copied to target_place.

unsafe fn parameters_of(function: u32) -> u32 {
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
        let instance_info = instance_with_number(instance);
        let needs_call_place = instance_info.kind == PLAIN && is_tracked(instance_info.item);
        if needs_call_place {
            // The last argument is the address of the place
            let mut frame_place = self.own_site;
            if frame_place == NO_PLACE {
                frame_place = self.reserve_in_frame(8, 8);
                self.memory_address(
                    frame_place,
                    call_location(if self.site == 0 {
                        instance_info.item
                    } else {
                        self.site
                    }),
                );
            }
            push_argument(frame_place, primitive_type(K_USIZE));
        }
        let passed = pass(start, target_place, result);
        self.emit_instruction(Op::Call, 0, 0, instance, passed, 0);
    }

    // Call a function of core::panicking::panic_const, that has the message
    unsafe fn call_panic(&mut self, name: &[u8]) {
        let binding = find_binding(
            core_item(b"panicking", b"panic_const"),
            VALUES,
            name_number(name),
        );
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
        let mut function = impl_member(trait_tree, Node::Function, name_number(name));
        if function == 0 {
            fail_type(b"method not found in ", trait_use_id);
        }
        let first = STACK_COUNT;
        push_parts(trait_use_id);
        self.call_function(
            new_type(TypeKind::FunctionItem, function, 0, first),
            start,
            target_place,
            result,
        );
    }

    // Call a function whose type is known, with the arguments from start
    unsafe fn call_function(&mut self, type_id: u32, start: usize, target_place: u32, result: u32) {
        let type_info = type_(type_id);
        if type_info.detail == 1 {
            // Make a struct or a variant
            let variant = variant_number(result, fields_of(type_info.subject));
            let mut i = start;
            let mut index: u32 = 0;
            while i < ARGUMENTS_COUNT {
                self.write_copy(
                    target_place + field_offset(result, variant, index) as u32,
                    ARGUMENTS[i],
                    layout_of(ARGUMENTS[i + 1]).size,
                );
                index += 1;
                i += 2;
            }
            ARGUMENTS_COUNT = start;
            self.set_variant(target_place, result, variant);
            return;
        }
        choose_function(type_id);
        let function = CALLED_ITEM;
        let arguments = CALLED_ARGUMENTS;
        match CALL_KIND {
            WRITTEN_FUNCTION => self.call_instance(
                instance(PLAIN, function, arguments),
                start,
                target_place,
                result,
            ),
            INTRINSIC => self.intrinsic(function, arguments, start, target_place, result),
            FUNCTION_TRAIT => self.call_function_trait(start, target_place, result),
            CLONE => {
                let slot = new_place(true, ARGUMENTS[start], result);
                ARGUMENTS_COUNT = start;
                self.write_clone(&slot, target_place);
            }
            FOREIGN => self.call_foreign(function, start, target_place, result),
            SAME_ADDRESS => {
                ARGUMENTS_COUNT = start;
                self.write_copy(target_place, ARGUMENTS[start], 8);
            }
            _ => self.call_table(type_id, start, target_place, result),
        }
    }

    // In C, open(path, flags, ...) can have more arguments. The Rust function with the code
    // has all of them, as numbers of 64 bits. The ones that the call does not give are 0
    unsafe fn fix_arguments(&mut self, declared: u32, found: u32, start: usize) {
        let mut i = start + (parameters_of(declared) as usize - 1) * 2;
        let end = start + parameters_of(found) as usize * 2;
        while i < end {
            let number = self.reserve_in_frame(8, 8);
            if i < ARGUMENTS_COUNT {
                self.write_cast(
                    ARGUMENTS[i],
                    ARGUMENTS[i + 1],
                    number,
                    primitive_type(K_I64),
                );
            } else {
                self.write_number_at(number, 0, 8);
                ARGUMENTS_COUNT += 2;
            }
            ARGUMENTS[i] = number;
            ARGUMENTS[i + 1] = primitive_type(K_I64);
            i += 2;
        }
    }

    unsafe fn call_foreign(&mut self, function: u32, start: usize, target_place: u32, result: u32) {
        let found = find_symbol(function);
        if found != 0 {
            if is_variadic(function) {
                self.fix_arguments(function, found, start);
            }
            self.call_instance(instance(PLAIN, found, UNIT), start, target_place, result);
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

    // The place of the arguments from start, in 8 bytes each
    unsafe fn arguments_side_by_side(&mut self, start: usize) -> u32 {
        let numbers = self.reserve_in_frame((ARGUMENTS_COUNT - start) as u64 * 4, 8);
        let mut target_place = numbers;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            let size = layout_of(ARGUMENTS[i + 1]).size;
            if size <= 8 {
                self.write_copy(target_place, ARGUMENTS[i], size);
            }
            target_place += 8;
            i += 2;
        }
        ARGUMENTS_COUNT = start;
        return numbers;
    }

    // Clone of a tuple, an array, a closure or a function
    unsafe fn write_clone(&mut self, slot: &Slot, target_place: u32) {
        let type_info = type_(slot.type_id);
        let is_simple_copy = is_copy(slot.type_id) || type_info.kind == TypeKind::FunctionItem;
        if is_simple_copy {
            self.write_load(slot, target_place);
            return;
        }
        let has_parts = type_info.kind == TypeKind::Tuple || type_info.kind == TypeKind::Closure;
        if has_parts {
            let count = shape_of(slot.type_id, 0).count;
            let mut i: u32 = 0;
            while i < count {
                let one = self.field_place(slot, 0, i);
                let own = type_of(TypeKind::Reference, 0, one.type_id);
                let argument = self.reserve_for_type(own);
                self.write_address(&one, argument);
                let start = begin_arguments();
                push_argument(argument, own);
                let trait_use_id = trait_use_of(core_item(b"clone", b"Clone"), one.type_id, 0);
                self.call_method(
                    trait_use_id,
                    b"clone",
                    start,
                    target_place + field_offset(slot.type_id, 0, i) as u32,
                    one.type_id,
                );
                i += 1;
            }
            return;
        }
        fail_type(b"clone that is not done: ", slot.type_id);
    }

    // f.call((a, b)): the arguments are self, or its address, and a tuple
    unsafe fn call_function_trait(&mut self, start: usize, target_place: u32, result: u32) {
        let own = ARGUMENTS[start];
        let own_type = ARGUMENTS[start + 1];
        let tuple = ARGUMENTS[start + 2];
        let tuple_type = ARGUMENTS[start + 3];
        ARGUMENTS_COUNT = start;
        let callee = new_place(false, own, own_type);
        self.push_tuple(tuple, tuple_type);
        self.call_place(&callee, start, target_place, result);
        // call_once takes the value
        let is_callee_left =
            type_(own_type).kind != TypeKind::Closure || !runs_only_once(type_(own_type).subject);
        if is_callee_left {
            self.drop_place(&callee);
        }
    }

    // Call a value: a function, a pointer or a closure, maybe behind references
    unsafe fn call_place(&mut self, callee: &Slot, start: usize, target_place: u32, result: u32) {
        let mut slot = Slot {
            is_address: callee.is_address,
            frame_place: callee.frame_place,
            offset: callee.offset,
            extra: callee.extra,
            type_id: callee.type_id,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        while type_(slot.type_id).kind == TypeKind::Reference || is_box(type_(slot.type_id)) {
            slot = self.pointed_place(&slot, false);
        }
        let type_kind = type_(slot.type_id).kind;
        if type_kind == TypeKind::FunctionItem {
            self.call_function(slot.type_id, start, target_place, result);
            return;
        }
        if type_kind == TypeKind::FunctionPointer {
            let frame_place = self.reserve_in_frame(8, 8);
            self.write_load(&slot, frame_place);
            let passed = pass(start, target_place, result);
            self.emit_instruction(Op::CallPointer, 0, 0, frame_place, passed, 0);
            return;
        }
        if type_kind == TypeKind::Closure {
            let frame_place = self.reserve_in_frame(8, 8);
            self.write_address(&slot, frame_place);
            let can_run_once = runs_only_once(type_(slot.type_id).subject);
            if can_run_once {
                self.move_out(&slot);
            }
            // The address of the closure is the first argument
            push_argument(0, 0);
            let mut i = ARGUMENTS_COUNT - 2;
            while i > start {
                ARGUMENTS[i] = ARGUMENTS[i - 2];
                ARGUMENTS[i + 1] = ARGUMENTS[i - 1];
                i -= 2;
            }
            ARGUMENTS[start] = frame_place;
            ARGUMENTS[start + 1] = primitive_type(K_USIZE);
            let closure_instance = instance(
                CLOSURE,
                type_(slot.type_id).subject,
                closure_arguments(slot.type_id),
            );
            self.call_instance(closure_instance, start, target_place, result);
            return;
        }
        if type_kind == TypeKind::Dyn {
            self.call_dyn(&slot, start, target_place, result);
            return;
        }
        self.call_own_impl(callee, start, target_place, result);
    }

    // Call a value whose type has its own impl of FnMut or of FnOnce
    unsafe fn call_own_impl(
        &mut self,
        callee: &Slot,
        start: usize,
        target_place: u32,
        result: u32,
    ) {
        let first = STACK_COUNT;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            push_type(ARGUMENTS[i + 1]);
            i += 2;
        }
        let tuple = new_type(TypeKind::Tuple, 0, 0, first);
        let all = self.reserve_for_type(tuple);
        let mut index: u32 = 0;
        while (index as usize) < (ARGUMENTS_COUNT - start) / 2 {
            let from = start + index as usize * 2;
            self.write_copy(
                all + field_offset(tuple, 0, index) as u32,
                ARGUMENTS[from],
                layout_of(ARGUMENTS[from + 1]).size,
            );
            index += 1;
        }
        ARGUMENTS_COUNT = start;
        let mut slot = Slot {
            is_address: callee.is_address,
            frame_place: callee.frame_place,
            offset: callee.offset,
            extra: callee.extra,
            type_id: callee.type_id,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        loop {
            let trait_use_id = trait_use_of(core_item(b"ops", b"FnMut"), slot.type_id, tuple);
            if solve(trait_use_id) == YES {
                let own = type_of(TypeKind::Reference, 1, slot.type_id);
                let frame_place = self.reserve_for_type(own);
                self.write_address(&slot, frame_place);
                push_argument(frame_place, own);
                push_argument(all, tuple);
                self.call_method(trait_use_id, b"call_mut", start, target_place, result);
                return;
            }
            let once = trait_use_of(core_item(b"ops", b"FnOnce"), slot.type_id, tuple);
            if solve(once) == YES {
                let frame_place = self.reserve_for_type(slot.type_id);
                self.write_load(&slot, frame_place);
                self.move_out(&slot);
                push_argument(frame_place, slot.type_id);
                push_argument(all, tuple);
                self.call_method(once, b"call_once", start, target_place, result);
                return;
            }
            let type_kind = type_(slot.type_id).kind;
            let is_unknown_function = type_kind != TypeKind::Reference
                && !(type_kind == TypeKind::Named && is_box_type(type_(slot.type_id).subject));
            if is_unknown_function {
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
        self.call_place(
            &callee,
            start,
            target_place,
            self.type_before_changes(value_tree),
        );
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
        self.call_function(
            called,
            start,
            target_place,
            self.type_before_changes(value_tree),
        );
    }
}
