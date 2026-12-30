// Copyright (C) 2026 Eugenio BAYE

// Code for the calls
//
// push_argument notes where each argument is in the frame of the caller. pass(start, to, type_id)
// makes the list for one call: the place of the result, then the arguments. The call copies
// the arguments into the frame of the called function, after the space for its result. At the
// end, the result is copied to "to".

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
    unsafe fn call_instance(&mut self, instance: u32, start: usize, to: u32, result: u32) {
        let i = &*INSTANCES.add(instance as usize);
        let needs_call_place = i.kind == PLAIN && is_tracked(i.item);
        if needs_call_place {
            // The last argument is the address of the place
            let mut at = self.own_site;
            if at == NO_PLACE {
                at = self.space(8, 8);
                self.memory_address(
                    at,
                    call_location(if self.site == 0 { i.item } else { self.site }),
                );
            }
            push_argument(at, primitive(K_USIZE));
        }
        let passed = pass(start, to, result);
        self.emit(Op::Call, 0, 0, instance, passed, 0);
    }

    // Call a function of core::panicking::panic_const, that has the message
    unsafe fn call_panic(&mut self, name: &[u8]) {
        let binding = find_binding(
            core_item(b"panicking", b"panic_const"),
            VALUES,
            name_number(name),
        );
        let start = begin_arguments();
        let nothing = self.space(0, 1);
        let function = definition(bound_definition(binding)).tree;
        let function_instance = instance(PLAIN, function, UNIT);
        self.call_instance(function_instance, start, nothing, NEVER);
    }

    unsafe fn call_core(&mut self, module: &[u8], name: &[u8], start: usize) {
        let nothing = self.space(0, 1);
        let function_instance = instance(PLAIN, core_function(module, name), UNIT);
        self.call_instance(function_instance, start, nothing, NEVER);
    }

    // The method of a trait. of is the trait with its arguments
    unsafe fn call_method(&mut self, of: u32, name: &[u8], start: usize, to: u32, result: u32) {
        let trait_tree = definition(type_(of).subject).tree;
        let mut function = impl_member(trait_tree, Node::Function, name_number(name));
        if function == 0 {
            fail_type(b"method not found in ", of);
        }
        let first = STACK_COUNT;
        push_parts(of);
        self.call_function(
            new_type(Is::FunctionItem, function, 0, first),
            start,
            to,
            result,
        );
    }

    // Call a function whose type is known, with the arguments from start
    unsafe fn call_function(&mut self, type_id: u32, start: usize, to: u32, result: u32) {
        let type_info = type_(type_id);
        if type_info.detail == 1 {
            // Make a struct or a variant
            let variant = variant_number(result, fields_of(type_info.subject));
            let mut i = start;
            let mut index: u32 = 0;
            while i < ARGUMENTS_COUNT {
                self.copy(
                    to + field_offset(result, variant, index) as u32,
                    ARGUMENTS[i],
                    layout(ARGUMENTS[i + 1]).size,
                );
                index += 1;
                i += 2;
            }
            ARGUMENTS_COUNT = start;
            self.set_variant(to, result, variant);
            return;
        }
        choose_function(type_id);
        let function = RESOLVED_ITEM;
        let arguments = RESOLVED_ARGUMENTS;
        match RESOLVED {
            FOUND => self.call_instance(instance(PLAIN, function, arguments), start, to, result),
            INTRINSIC => self.intrinsic(function, arguments, start, to, result),
            FUNCTION_TRAIT => self.call_function_trait(start, to, result),
            CLONE => {
                let slot = new_place(true, ARGUMENTS[start], result);
                ARGUMENTS_COUNT = start;
                self.clone_code(&slot, to);
            }
            FOREIGN => self.call_foreign(function, start, to, result),
            SAME_ADDRESS => {
                ARGUMENTS_COUNT = start;
                self.copy(to, ARGUMENTS[start], 8);
            }
            _ => self.call_table(type_id, start, to, result),
        }
    }

    // In C, open(path, flags, ...) can have more arguments. The Rust function with the code
    // has all of them, as numbers of 64 bits. The ones that the call does not give are 0
    unsafe fn fix_arguments(&mut self, declared: u32, found: u32, start: usize) {
        let mut i = start + (parameters_of(declared) as usize - 1) * 2;
        let end = start + parameters_of(found) as usize * 2;
        while i < end {
            let number = self.space(8, 8);
            if i < ARGUMENTS_COUNT {
                self.cast(ARGUMENTS[i], ARGUMENTS[i + 1], number, primitive(K_I64));
            } else {
                self.number(number, 0, 8);
                ARGUMENTS_COUNT += 2;
            }
            ARGUMENTS[i] = number;
            ARGUMENTS[i + 1] = primitive(K_I64);
            i += 2;
        }
    }

    unsafe fn call_foreign(&mut self, function: u32, start: usize, to: u32, result: u32) {
        let found = find_symbol(function);
        if found != 0 {
            if is_variadic(function) {
                self.fix_arguments(function, found, start);
            }
            self.call_instance(instance(PLAIN, found, UNIT), start, to, result);
            return;
        }
        // The functions that only an instruction can do
        let name = tree_name(function);
        let numbers = self.arguments_side_by_side(start);
        if same_text(name, b"linux_call") {
            self.emit(Op::LinuxCall, 8, 0, to, numbers, 0);
        } else if same_text(name, b"new_thread") {
            self.emit(Op::NewThread, 8, 0, to, numbers, 0);
        } else if same_text(name, b"thread_pointer") {
            self.emit(Op::ThreadPointer, 8, 0, to, 0, 0);
        } else if !same_text(name, b"__rust_no_alloc_shim_is_unstable_v2") {
            self.stop_here(name);
        }
    }

    // The place of the arguments from start, in 8 bytes each
    unsafe fn arguments_side_by_side(&mut self, start: usize) -> u32 {
        let numbers = self.space((ARGUMENTS_COUNT - start) as u64 * 4, 8);
        let mut to = numbers;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            let size = layout(ARGUMENTS[i + 1]).size;
            if size <= 8 {
                self.copy(to, ARGUMENTS[i], size);
            }
            to += 8;
            i += 2;
        }
        ARGUMENTS_COUNT = start;
        return numbers;
    }

    // Clone of a tuple, an array, a closure or a function
    unsafe fn clone_code(&mut self, slot: &Slot, to: u32) {
        let type_info = type_(slot.kind);
        let is_simple_copy = is_copy(slot.kind) || type_info.is == Is::FunctionItem;
        if is_simple_copy {
            self.load(slot, to);
            return;
        }
        let has_parts = type_info.is == Is::Tuple || type_info.is == Is::Closure;
        if has_parts {
            let count = shape_of(slot.kind, 0).count;
            let mut i: u32 = 0;
            while i < count {
                let one = self.field_place(slot, 0, i);
                let own = type_of(Is::Reference, 0, one.kind);
                let argument = self.temporary(own);
                self.address(&one, argument);
                let start = begin_arguments();
                push_argument(argument, own);
                let of = trait_use_of(core_item(b"clone", b"Clone"), one.kind, 0);
                self.call_method(
                    of,
                    b"clone",
                    start,
                    to + field_offset(slot.kind, 0, i) as u32,
                    one.kind,
                );
                i += 1;
            }
            return;
        }
        fail_type(b"clone that is not done: ", slot.kind);
    }

    // f.call((a, b)): the arguments are self, or its address, and a tuple
    unsafe fn call_function_trait(&mut self, start: usize, to: u32, result: u32) {
        let own = ARGUMENTS[start];
        let own_kind = ARGUMENTS[start + 1];
        let tuple = ARGUMENTS[start + 2];
        let tuple_kind = ARGUMENTS[start + 3];
        ARGUMENTS_COUNT = start;
        let callee = new_place(false, own, own_kind);
        self.push_tuple(tuple, tuple_kind);
        self.call_place(&callee, start, to, result);
        // call_once takes the value
        let is_callee_left = type_(own_kind).is != Is::Closure
            || *IS_ONCE.add(type_(own_kind).subject as usize) == 0;
        if is_callee_left {
            self.drop_place(&callee);
        }
    }

    // Call a value: a function, a pointer or a closure, maybe behind references
    unsafe fn call_place(&mut self, callee: &Slot, start: usize, to: u32, result: u32) {
        let mut slot = Slot {
            is_address: callee.is_address,
            at: callee.at,
            offset: callee.offset,
            extra: callee.extra,
            kind: callee.kind,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        while type_(slot.kind).is == Is::Reference || is_box(type_(slot.kind)) {
            slot = self.behind(&slot, false);
        }
        let is = type_(slot.kind).is;
        if is == Is::FunctionItem {
            self.call_function(slot.kind, start, to, result);
            return;
        }
        if is == Is::FunctionPointer {
            let at = self.space(8, 8);
            self.load(&slot, at);
            let passed = pass(start, to, result);
            self.emit(Op::CallPointer, 0, 0, at, passed, 0);
            return;
        }
        if is == Is::Closure {
            let at = self.space(8, 8);
            self.address(&slot, at);
            let can_run_once = *IS_ONCE.add(type_(slot.kind).subject as usize) != 0;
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
            ARGUMENTS[start] = at;
            ARGUMENTS[start + 1] = primitive(K_USIZE);
            let closure_instance = instance(
                CLOSURE,
                type_(slot.kind).subject,
                closure_arguments(slot.kind),
            );
            self.call_instance(closure_instance, start, to, result);
            return;
        }
        if is == Is::Dyn {
            self.call_dyn(&slot, start, to, result);
            return;
        }
        self.call_own_impl(callee, start, to, result);
    }

    // Call a value whose type has its own impl of FnMut or of FnOnce
    unsafe fn call_own_impl(&mut self, callee: &Slot, start: usize, to: u32, result: u32) {
        let first = STACK_COUNT;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            push(ARGUMENTS[i + 1]);
            i += 2;
        }
        let tuple = new_type(Is::Tuple, 0, 0, first);
        let all = self.temporary(tuple);
        let mut index: u32 = 0;
        while (index as usize) < (ARGUMENTS_COUNT - start) / 2 {
            let from = start + index as usize * 2;
            self.copy(
                all + field_offset(tuple, 0, index) as u32,
                ARGUMENTS[from],
                layout(ARGUMENTS[from + 1]).size,
            );
            index += 1;
        }
        ARGUMENTS_COUNT = start;
        let mut slot = Slot {
            is_address: callee.is_address,
            at: callee.at,
            offset: callee.offset,
            extra: callee.extra,
            kind: callee.kind,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        loop {
            let of = trait_use_of(core_item(b"ops", b"FnMut"), slot.kind, tuple);
            if solve(of) == YES {
                let own = type_of(Is::Reference, 1, slot.kind);
                let at = self.temporary(own);
                self.address(&slot, at);
                push_argument(at, own);
                push_argument(all, tuple);
                self.call_method(of, b"call_mut", start, to, result);
                return;
            }
            let once = trait_use_of(core_item(b"ops", b"FnOnce"), slot.kind, tuple);
            if solve(once) == YES {
                let at = self.temporary(slot.kind);
                self.load(&slot, at);
                self.move_out(&slot);
                push_argument(at, slot.kind);
                push_argument(all, tuple);
                self.call_method(once, b"call_once", start, to, result);
                return;
            }
            let is = type_(slot.kind).is;
            let is_unknown_function =
                is != Is::Reference && !(is == Is::Named && is_box_type(type_(slot.kind).subject));
            if is_unknown_function {
                fail_type(b"this type cannot be called: ", slot.kind);
            }
            slot = self.behind(&slot, false);
        }
    }

    unsafe fn call(&mut self, value_tree: u32, to: u32) {
        let callee_tree = tree(value_tree).first;
        let kind = self.final_kind(callee_tree);
        let mut callee = new_place(false, 0, kind);
        if type_(kind).is != Is::FunctionItem {
            let mode = call_mode(kind, tree(callee_tree).next);
            callee = self.changed_place(callee_tree, mode == BY_MUT);
        }
        if type_(kind).is == Is::FunctionPointer {
            // The arguments can change the variable that has the pointer
            let at = self.temporary(kind);
            self.load(&callee, at);
            callee = new_place(false, at, kind);
        }
        let start = begin_arguments();
        let mark = self.owned_count;
        self.arguments_code(tree(callee_tree).next);
        self.forget_parts(mark);
        self.call_place(&callee, start, to, self.kind(value_tree));
        let must_end_callee = *GIVES_FUNCTION.add(value_tree as usize) != 0 && callee.path != 0;
        if must_end_callee {
            // Nothing happens if the call itself took the value
            self.drop_tracked(&callee);
            self.move_out(&callee);
        }
    }

    // The arguments are computed first, because they can have calls too
    unsafe fn arguments_code(&mut self, first: u32) {
        let mut argument = first;
        while argument != 0 {
            self.argument(argument);
            argument = tree(argument).next;
        }
    }

    unsafe fn argument(&mut self, value_tree: u32) {
        let kind = self.final_kind(value_tree);
        if layout(kind).is_unsized {
            // dyn FnOnce takes itself by value: only its address is given
            let slot = self.changed_place(value_tree, true);
            let at = self.space(16, 8);
            self.address(&slot, at);
            self.move_out(&slot);
            push_argument(at, type_of(Is::Pointer, 1, kind));
            return;
        }
        let at = self.new_value(value_tree);
        self.own_part(value_tree, at, tree(value_tree).next);
        push_argument(at, kind);
    }

    unsafe fn method_call(&mut self, value_tree: u32, to: u32) {
        let first = tree(value_tree).first;
        let start = begin_arguments();
        let mark = self.owned_count;
        self.argument(first);
        let other_arguments = tree(tree(first).next).next;
        self.arguments_code(other_arguments);
        self.forget_parts(mark);
        let called = self.concrete_type(*CALLS.add(value_tree as usize));
        self.call_function(called, start, to, self.kind(value_tree));
    }
}
