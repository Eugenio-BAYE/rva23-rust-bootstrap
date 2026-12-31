// Copyright (C) 2026 Eugenio BAYE

// Types of the calls: the arguments must have the types of the parameters

// A dyn Trait, or a struct that ends with one like RefCell<dyn Trait>, is only behind a
// pointer
unsafe fn can_be_argument(type_id: u32) -> bool {
    let known_type = resolve_variable(type_id);
    let is_struct = is_named(type_(known_type), Def::Struct);
    return has_size(known_type) && (!is_struct || metadata_type(known_type) == UNIT);
}

impl Body {
    unsafe fn infer_call(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let callee_tree = tree(value_tree).first;
        let mut type_id = known_after_work(self.infer_value(callee_tree, 0));
        let arguments = tree(callee_tree).next;
        let mut steps: u32 = 0;
        while type_id != 0 && steps < 12 {
            let type_kind = type_(type_id).kind;
            let can_be_called = type_kind == TypeKind::FunctionItem
                || type_kind == TypeKind::FunctionPointer
                || type_kind == TypeKind::Closure;
            if can_be_called {
                set_derefs_count_of(callee_tree, steps as u8);
                let signature = without_trait_names(function_signature(type_id));
                return self.infer_arguments(arguments, signature, 0, wanted_type);
            }
            if type_kind != TypeKind::Reference {
                let start = STACK_COUNT;
                let mut argument = arguments;
                while argument != 0 {
                    push_type(new_variable(ANY));
                    argument = tree(argument).next;
                }
                let types = new_type(TypeKind::Tuple, 0, 0, start);
                let can_be_called = is_true(use_of(CORE[C_FN_ONCE], type_id, types));
                if can_be_called {
                    NEEDS_CAPTURES = true;
                    set_derefs_count_of(callee_tree, steps as u8);
                    push_type(types);
                    push_type(name_type(C_FN_ONCE, b"Output", type_id, types));
                    return self.infer_arguments(
                        arguments,
                        new_type(TypeKind::Tuple, 0, 0, start),
                        0,
                        wanted_type,
                    );
                }
            }
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        wrong_type(callee_tree, type_id, 0);
        let mut argument = arguments;
        while argument != 0 {
            self.infer_value(argument, 0);
            argument = tree(argument).next;
        }
        return new_variable(ANY);
    }

    // An argument whose parameter has the type type_id. hoped is this type, if the
    // result is the wanted one
    unsafe fn infer_argument(&mut self, value_tree: u32, type_id: u32, hoped: u32) {
        // The arguments before can give the type T of this one, like in f(&1u8, b"ab") for
        // fn f<W: Write>(to: &W, text: &W::Text)
        find_variables_inside(type_id);
        let mut hope = self.solid_want(hoped);
        let is_hope_unsized = hope != 0 && !can_be_argument(hope);
        // In Box<dyn Fn(u8)> = Box::new(|x| ...), the closure is not the dyn, but its
        // parameters are the same
        let is_hint_for_closure = is_hope_unsized && tree(value_tree).kind == Node::Closure;
        let wanted = if is_hint_for_closure { hope } else { type_id };
        if is_hope_unsized {
            hope = 0;
        }
        let own = self.infer_value(value_tree, if hope == 0 { wanted } else { hope });
        find_variables_inside(own);
        let before = TRAIL_COUNT;
        let does_not_fit = hope == 0 || !can_become(own, hope) || !make_types_equal(hope, type_id);
        if does_not_fit {
            go_back(before);
            self.become_type(value_tree, own, type_id);
        } else {
            note_wanted_type(value_tree, own, hope);
        }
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
        // If the result is the wanted one, what are the arguments?
        let mut hopes = types;
        let wants_known_type =
            wanted_type != 0 && type_(resolve_variable(wanted_type)).kind != TypeKind::Variable;
        if wants_known_type {
            let before = TRAIL_COUNT;
            if make_types_equal(result, wanted_type) {
                hopes = resolve_all_variables(types);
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
                    answer_waiting_questions();
                }
                let has_parameter = number < type_(types).count;
                let has_known_type = is_turn && has_parameter;
                if has_known_type {
                    self.infer_argument(
                        argument,
                        type_part(types, number),
                        type_part(hopes, number),
                    );
                } else if is_turn {
                    self.infer_value(argument, 0);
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
            }
            add_waits_of_item(owner, arguments);
            owner = outside_item(owner);
        }
    }
}
