// Copyright (C) 2026 Eugenio BAYE

// Types of the calls: the arguments must have the types of the parameters

// A dyn Trait, or a struct that ends with one like RefCell<dyn Trait>, is only behind a
// pointer
unsafe fn can_be_argument(type_id: u32) -> bool {
    let known_type = resolve_variable(type_id);
    let is_struct = is_named(type_(known_type), Def::Struct);
    return has_size(known_type) && (!is_struct || metadata_type(known_type) == UNIT);
}

// A tuple with one unknown type for each argument of a call
unsafe fn unknown_arguments(first_argument: u32) -> u32 {
    let start = STACK_COUNT;
    let mut argument = first_argument;
    while argument != 0 {
        push_type(new_variable(ANY));
        argument = tree(argument).next;
    }
    return new_type(TypeKind::Tuple, 0, 0, start);
}

impl Body {
    // callee(arguments)
    unsafe fn infer_call(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let callee = tree(value_tree).first;
        let first_argument = tree(callee).next;
        let mut type_id = known_after_work(self.infer_value(callee, 0));
        let mut derefs: u8 = 0;
        while type_id != 0 && derefs < MOST_DEREFS {
            let signature = self.signature_of_callee(type_id, first_argument);
            if signature != 0 {
                set_derefs_count_of(callee, derefs);
                return self.infer_arguments(first_argument, signature, 0, wanted_type);
            }
            type_id = type_after_deref(type_id);
            derefs += 1;
        }
        wrong_type(callee, type_id, 0);
        self.infer_values(first_argument);
        return new_variable(ANY);
    }

    // The signature of a value that can be called, or 0. It can be a function, or have the trait
    // FnOnce like Box<dyn Fn(u8)>
    unsafe fn signature_of_callee(&self, type_id: u32, first_argument: u32) -> u32 {
        let type_kind = type_(type_id).kind;
        let is_function = is_one_function(type_id) || type_kind == TypeKind::FunctionPointer;
        if is_function {
            return without_trait_names(function_signature(type_id));
        }
        if type_kind == TypeKind::Reference {
            return 0;
        }
        let parameters = unknown_arguments(first_argument);
        if !is_true(trait_use_of(CORE[C_FN_ONCE], type_id, parameters)) {
            return 0;
        }
        NEEDS_CAPTURES = true;
        let start = STACK_COUNT;
        push_type(parameters);
        push_type(name_type(C_FN_ONCE, b"Output", type_id, parameters));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }

    // An argument whose parameter has the type type_id. hoped is this type, if the
    // result is the wanted one
    unsafe fn infer_argument(&mut self, value_tree: u32, type_id: u32, hoped: u32) {
        // The arguments before can give the type T of this one, like in f(&1u8, b"ab") for
        // fn f<W: Write>(to: &W, text: &W::Text)
        find_variables_inside(type_id);
        let mut hope = self.solid_want(hoped);
        let mut wanted = if hope == 0 { type_id } else { hope };
        let is_hope_unsized = hope != 0 && !can_be_argument(hope);
        if is_hope_unsized {
            // In Box<dyn Fn(u8)> = Box::new(|x| ...), the closure is not the dyn, but its
            // parameters are the same
            let is_closure = tree(value_tree).kind == Node::Closure;
            wanted = if is_closure { hope } else { type_id };
            hope = 0;
        }
        let value_type = self.infer_value(value_tree, wanted);
        find_variables_inside(value_type);
        let before = TRAIL_COUNT;
        let fits_hope =
            hope != 0 && can_become(value_type, hope) && make_types_equal(hope, type_id);
        if fits_hope {
            note_wanted_type(value_tree, value_type, hope);
            return;
        }
        go_back(before);
        self.become_type(value_tree, value_type, type_id);
    }

    // The arguments must have the types of the signature, after the ones to skip
    unsafe fn infer_arguments(
        &mut self,
        first: u32,
        signature: u32,
        skip: u32,
        wanted_type: u32,
    ) -> u32 {
        let types = resolve_variable(type_part(signature, SIGNATURE_PARAMETERS));
        let result = type_part(signature, SIGNATURE_RESULT);
        let hopes = self.hoped_parameters(types, result, wanted_type);
        self.infer_some_arguments(first, types, hopes, skip, false);
        // The other arguments say more about the types of the closures
        self.infer_some_arguments(first, types, hopes, skip, true);
        return result;
    }

    // If the result is the wanted one, what are the parameters?
    unsafe fn hoped_parameters(&self, types: u32, result: u32, wanted_type: u32) -> u32 {
        let wanted = resolve_wanted(wanted_type);
        let is_nothing_wanted = wanted == 0 || type_(wanted).kind == TypeKind::Variable;
        if is_nothing_wanted {
            return types;
        }
        let mut hopes = types;
        let before = TRAIL_COUNT;
        if make_types_equal(result, wanted_type) {
            hopes = resolve_all_variables(types);
        }
        go_back(before);
        return hopes;
    }

    // Only the arguments that are closures, or only the other ones
    unsafe fn infer_some_arguments(
        &mut self,
        first: u32,
        types: u32,
        hopes: u32,
        skip: u32,
        wants_closures: bool,
    ) {
        let mut number = skip;
        let mut argument = first;
        while argument != 0 {
            let is_closure = tree(argument).kind == Node::Closure;
            if is_closure == wants_closures {
                if is_closure {
                    answer_waiting_questions();
                }
                if number < type_(types).count {
                    let type_id = type_part(types, number);
                    self.infer_argument(argument, type_id, type_part(hopes, number));
                } else {
                    self.infer_value(argument, 0);
                }
            }
            number += 1;
            argument = tree(argument).next;
        }
    }

    // Conditions of a function that is used, with its arguments
    unsafe fn add_waits(&self, item: u32, arguments: u32) {
        let mut owner = item;
        while owner != 0 {
            if tree(owner).kind == Node::Trait {
                wait(use_of_trait(owner, arguments), 0);
            }
            add_waits_of_item(owner, arguments);
            owner = outside_item(owner);
        }
    }
}
