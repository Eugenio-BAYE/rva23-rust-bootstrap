// Copyright (C) 2026 Eugenio BAYE

// Types of the closures. In v.iter().map(|x| x + 1), the condition of map gives the type of x

impl Body {
    // The tuple of the types of the parameters. signature is what the call around hopes for, or 0
    unsafe fn infer_closure_parameters(&mut self, parameters: u32, signature: u32) -> u32 {
        let start = STACK_COUNT;
        let mut parameter = tree(parameters).first;
        let mut index: u32 = 0;
        while parameter != 0 {
            let mut type_id: u32 = 0;
            let has_written_type = tree(child(parameter, PARAMETER_TYPE)).kind != Node::Nothing;
            if has_written_type {
                type_id = self.type_in(child(parameter, PARAMETER_TYPE));
            }
            let hope = wanted_parameter(signature, index);
            if hope != 0 {
                if type_id == 0 {
                    type_id = hope;
                } else {
                    make_types_equal(type_id, hope);
                }
            }
            push_type(if type_id == 0 {
                new_variable(ANY)
            } else {
                type_id
            });
            index += 1;
            parameter = tree(parameter).next;
        }
        return new_type(TypeKind::Tuple, 0, 0, start);
    }

    // The types of the parameters come from the source, or from the type that the call
    // around hopes for. In v.iter().map(|x| x + 1), the bound of map gives the type of x
    unsafe fn infer_closure(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        NEEDS_CAPTURES = true;
        set_item_of_value(value_tree, self.item);
        let parameters = child(value_tree, CLOSURE_PARAMETERS);
        let written = child(value_tree, CLOSURE_RESULT);
        let body = child(value_tree, CLOSURE_BODY);
        let signature = if wanted_type == 0 {
            0
        } else {
            self.wanted_signature(resolve_variable(wanted_type))
        };
        let types = self.infer_closure_parameters(parameters, signature);
        let mut result: u32 = 0;
        if tree(written).kind != Node::Nothing {
            result = self.type_in(written);
        }
        let gives_result =
            result == 0 && signature != 0 && type_part(signature, SIGNATURE_RESULT) != UNKNOWN;
        if gives_result {
            result = type_part(signature, SIGNATURE_RESULT);
        }
        if result == 0 {
            result = new_variable(ANY);
        }
        let start = STACK_COUNT;
        push_type(types);
        push_type(result);
        push_own_parameters(self.item);
        let type_id = new_type(TypeKind::Closure, value_tree, 0, start);
        // The trait can now say more, but only after the body for the result
        let mut parameter = tree(parameters).first;
        let mut index: u32 = 0;
        while parameter != 0 {
            self.infer_pattern(tree(parameter).first, type_part(types, index), BY_VALUE);
            index += 1;
            parameter = tree(parameter).next;
        }
        let was_lost = IS_LOST;
        let loops = LOOPS_COUNT;
        let outside = self.result;
        let try_output = self.try_output;
        self.try_output = 0;
        if tree(value_tree).flags & (FLAG_ASYNC | FLAG_GEN) == 0 {
            self.result = result;
            self.infer_value_as(body, result);
        }
        self.result = outside;
        self.try_output = try_output;
        LOOPS_COUNT = loops;
        IS_LOST = was_lost;
        return type_id;
    }

    // What a closure must be: (tuple of parameters, result), 0 if nothing says it
    unsafe fn wanted_signature(&self, wanted_type: u32) -> u32 {
        let found = match type_(wanted_type).kind {
            TypeKind::FunctionPointer => return function_signature(wanted_type),
            TypeKind::Dyn => dyn_signature(wanted_type),
            TypeKind::Variable => variable_signature(wanted_type),
            TypeKind::Opaque => opaque_signature(wanted_type),
            _ => return 0,
        };
        if found.parameters == 0 {
            return 0;
        }
        let start = STACK_COUNT;
        push_type(without_trait_names(found.parameters));
        push_type(if found.result == UNKNOWN {
            UNKNOWN
        } else {
            without_trait_names(found.result)
        });
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
}
