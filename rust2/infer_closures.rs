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
            let written = child(parameter, PARAMETER_TYPE);
            if is_written(written) {
                type_id = self.type_in(written);
            }
            let hope = wanted_parameter(signature, index);
            if type_id == 0 {
                type_id = hope;
            } else if hope != 0 {
                make_types_equal(type_id, hope);
            }
            if type_id == 0 {
                type_id = new_variable(ANY);
            }
            push_type(type_id);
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
        let mut signature: u32 = 0;
        if wanted_type != 0 {
            signature = self.wanted_signature(resolve_variable(wanted_type));
        }
        let types = self.infer_closure_parameters(parameters, signature);
        let result = self.closure_result(child(value_tree, CLOSURE_RESULT), signature);
        let start = STACK_COUNT;
        push_type(types);
        push_type(result);
        push_own_parameters(self.item);
        let type_id = new_type(TypeKind::Closure, value_tree, 0, start);
        let mut parameter = tree(parameters).first;
        let mut index: u32 = 0;
        while parameter != 0 {
            self.infer_pattern(tree(parameter).first, type_part(types, index), BY_VALUE);
            index += 1;
            parameter = tree(parameter).next;
        }
        let is_plain = tree(value_tree).flags & (FLAG_ASYNC | FLAG_GEN) == 0;
        if is_plain {
            self.infer_closure_body(child(value_tree, CLOSURE_BODY), result);
        }
        return type_id;
    }

    // The written result, or the one of the signature that the code around wants
    unsafe fn closure_result(&mut self, written: u32, signature: u32) -> u32 {
        if is_written(written) {
            return self.type_in(written);
        }
        let is_wanted = signature != 0 && type_part(signature, SIGNATURE_RESULT) != UNKNOWN;
        if is_wanted {
            return type_part(signature, SIGNATURE_RESULT);
        }
        return new_variable(ANY);
    }

    // return, break and ? in the closure are not for the function around
    unsafe fn infer_closure_body(&mut self, body: u32, result: u32) {
        let was_lost = IS_LOST;
        let loops_around = LOOPS_COUNT;
        let result_around = self.result;
        let output_around = self.try_output;
        self.try_output = 0;
        self.result = result;
        self.infer_value_as(body, result);
        self.result = result_around;
        self.try_output = output_around;
        LOOPS_COUNT = loops_around;
        IS_LOST = was_lost;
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
        let mut result = UNKNOWN;
        if found.result != UNKNOWN {
            result = without_trait_names(found.result);
        }
        push_type(result);
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
}
