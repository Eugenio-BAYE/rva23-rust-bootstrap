// Copyright (C) 2026 Eugenio BAYE

// Types of the calls, the paths and the methods
//
// For v.name(a), the first question is which function "name" is. search_method tries the type
// of v, then &v and &mut v, then the same with *v, until a type has a method with this name.
// find_member looks first in the impls without trait and in the traits that the conditions
// give, like T: Clone. Then it looks in the traits that the module can see.

// If a condition like I: Iterator<Item = u8> can be true for these arguments
unsafe fn can_be_equal(condition: &Condition, arguments: u32) -> bool {
    let left = simplest_type(replace_parameters(condition.left, arguments));
    let right = simplest_type(replace_parameters(condition.right, arguments));
    return can_be_any_type(left) || can_be_any_type(right) || make_types_equal(left, right);
}

// If a function of an impl without trait can be used in this module
unsafe fn can_see_member(member: &Member, module: u32) -> bool {
    let own_module = tree(member.owner).other;
    let is_known = own_module != 0 && module != 0;
    return !is_known || is_visible(visibility_module(member.tree, own_module), module);
}

// The constructor of a variant of an enum, 0 if there is none
unsafe fn variant_named(type_id: u32, name: u32) -> u32 {
    if !is_named(type_(type_id), Def::Enum) {
        return 0;
    }
    let binding = find_binding(type_(type_id).subject, VALUES, name);
    return if binding == 0 {
        0
    } else {
        bound_definition(binding)
    };
}

// A dyn Trait, or a struct that ends with one like RefCell<dyn Trait>, is only behind a
// pointer
unsafe fn can_be_argument(type_id: u32) -> bool {
    let known_type = resolve_variable(type_id);
    let is_struct = is_named(type_(known_type), Def::Struct);
    return has_size(known_type) && (!is_struct || metadata_type(known_type) == UNIT);
}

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

    // Calls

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

    // Type of a function with its own arguments. The ones of the impl or of the trait
    // are in outside
    unsafe fn function_type(&self, function: u32, outside: u32, segment: u32) -> u32 {
        let start = STACK_COUNT;
        if outside != 0 {
            push_parts(outside);
        }
        IN_VALUE = true;
        push_arguments(function, segment, start, false, self.item);
        IN_VALUE = false;
        // impl Trait in the parameters
        while ((STACK_COUNT - start) as u32) < parameters_count(function) {
            push_type(UNKNOWN);
        }
        let function_type = new_type(TypeKind::FunctionItem, function, 0, start);
        let type_id = without_trait_names(with_new_variables(function_type));
        self.add_waits(function, type_id);
        return type_id;
    }

    // Type of a path, and note in the tree user what it is
    unsafe fn path_use(&mut self, value_tree: u32, user: u32) -> u32 {
        PATH_USE = 0;
        let type_id = self.infer_path(value_tree);
        keep_type(USED_ITEMS.add(user as usize), PATH_USE);
        return type_id;
    }

    // The type of a name or of a path that is used as a value
    unsafe fn infer_path(&mut self, value_tree: u32) -> u32 {
        let path = tree(value_tree).first;
        let node = tree(path);
        let segment = node.last;
        if node.kind == Node::QualifiedPath {
            return self.infer_qualified_path(value_tree);
        }
        if node.value == MEANS_VARIABLE {
            return type_of_variable(node.other);
        }
        let is_constant_parameter = node.value == MEANS_PARAMETER && node.rest == 0;
        if is_constant_parameter {
            return type_from(tree(node.other).first, self.item);
        }
        let is_self_constructor = node.value == MEANS_SELF && node.rest == 0;
        if is_self_constructor {
            // Self is the function that makes a struct
            let type_id = self.settled_path(path);
            if type_(type_id).kind != TypeKind::Named {
                return new_variable(ANY);
            }
            let constructor = self.constructor_of(type_(type_id).subject);
            return self.constructor_value(constructor, type_id);
        }
        if node.rest > 0 {
            return self.member_of_path(value_tree);
        }
        let meaning = definition(node.other);
        match meaning.kind {
            Def::Function => {
                return if type_or_extern(meaning.tree) {
                    self.function_type(meaning.tree, 0, segment)
                } else {
                    new_variable(ANY)
                }
            }
            Def::Constant => {
                PATH_USE = simple_type(TypeKind::FunctionItem, meaning.tree, 0);
                let written = type_from(child(meaning.tree, CONSTANT_TYPE), meaning.tree);
                return without_trait_names(written);
            }
            Def::Static => {
                return without_trait_names(type_from(
                    child(meaning.tree, STATIC_TYPE),
                    meaning.tree,
                ))
            }
            Def::Constructor => return self.constructor_path(value_tree),
            Def::TraitFunction | Def::TraitConstant => return self.trait_member_path(value_tree),
            _ => return new_variable(ANY),
        }
    }

    // <T>::name or <T as Trait>::name
    unsafe fn infer_qualified_path(&mut self, value_tree: u32) -> u32 {
        let trait_path = tree(value_tree).first;
        let node = tree(trait_path);
        let path = tree(node.last);
        let base = self.type_in(node.first);
        let name = path.last;
        let has_trait = node.value != 0;
        let has_type_before_name = if has_trait {
            path.rest != 0
        } else {
            path.first != name
        };
        if has_type_before_name {
            // <T as Trait>::Name::function or <T>::Name::function
            let mut step = path.first;
            while tree(step).next != name {
                step = tree(step).next;
            }
            tree(step).next = 0;
            path.rest -= 1;
            path.last = step;
            let type_id = self.settled_path(trait_path);
            tree(step).next = name;
            path.rest += 1;
            path.last = name;
            return self.member_value(type_id, name, tree(value_tree).other);
        }
        if !has_trait {
            return self.member_value(base, name, tree(value_tree).other);
        }
        let mut step = path.first;
        let mut segments = node.value;
        while segments > 1 {
            step = tree(step).next;
            segments -= 1;
        }
        let meaning = definition(path.other);
        let start = STACK_COUNT;
        push_type(base);
        push_arguments(
            definition(meaning.parent).tree,
            step,
            start,
            false,
            self.item,
        );
        let arguments_type = new_type(TypeKind::Tuple, 0, 0, start);
        let outside = without_trait_names(with_new_variables(arguments_type));
        return self.member_type(meaning.tree, outside, name);
    }

    // Type::name, where only the first steps of the path are resolved
    unsafe fn member_of_path(&mut self, value_tree: u32) -> u32 {
        let path = tree(value_tree).first;
        let node = tree(path);
        let segment = node.last;
        if node.rest == 1 {
            let fields = self.struct_path(path);
            // Self::Variant
            let type_id = STRUCT_TYPE;
            let variant = if fields != 0 {
                variant_named(type_id, tree(segment).value)
            } else {
                0
            };
            if variant != 0 {
                return self.constructor_value(variant, type_id);
            }
        }
        let mut step = node.first;
        while tree(step).next != segment {
            step = tree(step).next;
        }
        tree(step).next = 0;
        tree(path).last = step;
        tree(path).rest -= 1;
        IN_VALUE = true;
        let type_id = self.settled_path(path);
        IN_VALUE = false;
        tree(step).next = segment;
        tree(path).last = segment;
        tree(path).rest += 1;
        return self.member_value(type_id, segment, tree(value_tree).other);
    }

    unsafe fn constructor_path(&mut self, value_tree: u32) -> u32 {
        let own_path = tree(value_tree).first;
        let node = tree(own_path);
        let segment = node.last;
        let path = tree(node.last);
        let name = path.last;
        let type_id = self.settled_path(own_path);
        let meaning = definition(node.other);
        let start = STACK_COUNT;
        let parent = definition(meaning.parent);
        let mut type_id: u32 = 0;
        if parent.kind == Def::Variant {
            type_id = self.variant_type(own_path, parent.parent);
        } else {
            let start = STACK_COUNT;
            IN_VALUE = true;
            // The name can be an alias of the struct
            push_arguments(parent.tree, segment, start, false, self.item);
            IN_VALUE = false;
            let named = new_type(TypeKind::Named, meaning.parent, 0, start);
            type_id = without_trait_names(with_new_variables(named));
        }
        return self.constructor_value(node.other, type_id);
    }

    // Trait::name, where the type is not written: it is a new variable
    unsafe fn trait_member_path(&mut self, value_tree: u32) -> u32 {
        let path = tree(value_tree).first;
        let node = tree(path);
        let segment = node.last;
        let meaning = definition(node.other);
        let start = STACK_COUNT;
        let arguments_type = new_type(TypeKind::Tuple, 0, 0, start);
        let outside = without_trait_names(with_new_variables(arguments_type));
        // Trait::function: the type is not known
        let mut step = node.first;
        while tree(step).next != segment {
            step = tree(step).next;
        }
        let start = STACK_COUNT;
        push_type(UNKNOWN);
        IN_VALUE = true;
        push_arguments(
            definition(meaning.parent).tree,
            step,
            start,
            false,
            self.item,
        );
        IN_VALUE = false;
        let outside =
            without_trait_names(with_new_variables(new_type(TypeKind::Tuple, 0, 0, start)));
        return self.member_type(meaning.tree, outside, segment);
    }

    unsafe fn settled_path(&self, path: u32) -> u32 {
        let written = path_type(path, self.item);
        return without_trait_names(with_new_variables(written));
    }

    unsafe fn constructor_of(&self, meaning: u32) -> u32 {
        let mut i = meaning + 1;
        // It is defined just after the struct
        let is_constructor = i <= DEFINITIONS_COUNT
            && definition(i).kind == Def::Constructor
            && definition(i).parent == meaning;
        if is_constructor {
            return i;
        }
        i = 0;
        return i;
    }

    unsafe fn constructor_value(&self, meaning: u32, type_id: u32) -> u32 {
        if meaning == 0 {
            return type_id;
        }
        self.add_waits(constructor_item(meaning), type_id);
        let start = STACK_COUNT;
        push_parts(type_id);
        PATH_USE = new_type(TypeKind::FunctionItem, meaning, CONSTRUCTOR, start);
        let has_no_fields = tree(fields_of(meaning)).flags & FLAG_PAREN == 0;
        return if has_no_fields { type_id } else { PATH_USE };
    }

    // Function or constant of an impl or of a trait
    unsafe fn member_type(&self, member: u32, outside: u32, segment: u32) -> u32 {
        if tree(member).kind == Node::Function {
            return self.function_type(member, outside, segment);
        }
        self.add_waits(member, outside);
        let start = STACK_COUNT;
        push_parts(outside);
        PATH_USE = new_type(TypeKind::FunctionItem, member, 0, start);
        let written = type_from(child(member, CONSTANT_TYPE), member);
        return without_trait_names(replace_parameters(written, outside));
    }

    // Type::name
    unsafe fn member_value(&mut self, type_id: u32, segment: u32, module: u32) -> u32 {
        let known_type = known_after_work(type_id);
        let variant = variant_named(known_type, tree(segment).value);
        if variant != 0 {
            return self.constructor_value(variant, known_type);
        }
        // For <_>::name, only a trait can have the name
        let mut found = if is_unknown(known_type) {
            self.member_of_any_type(known_type, tree(segment).value, module)
        } else {
            self.find_member(known_type, tree(segment).value, module, false)
        };
        if found == 0 {
            ALLOWS_UNSTABLE = true;
            found = self.find_member(known_type, tree(segment).value, module, false);
            ALLOWS_UNSTABLE = false;
        }
        if found == 0 {
            wrong_type(segment, type_id, 0);
            return new_variable(ANY);
        }
        return self.member_type(found, MEMBER_ARGUMENTS, segment);
    }

    // <_>::default(): only the trait is known, and the type will be known later
    unsafe fn member_of_any_type(&self, type_id: u32, name: u32, module: u32) -> u32 {
        let mut number = first_member_with_name(name);
        while number != 0 {
            let member = member_with_number(number);
            let is_in_trait = tree(member.owner).kind == Node::Trait
                && self.is_in_scope(tree(member.owner).other, module);
            if is_in_trait {
                self.unify_member(member.owner, member.tree, type_id, false);
                return member.tree;
            }
            number = member.next;
        }
        return 0;
    }

    // If a member can be used in this pass of find_member
    unsafe fn is_in_pass(&self, member: &Member, pass: u32, type_id: u32, module: u32) -> bool {
        let is_trait = tree(member.owner).kind == Node::Trait;
        if pass == 0 {
            return if is_trait {
                has_rigid(type_id)
            } else {
                can_see_member(member, module)
            };
        }
        return is_trait && self.is_in_scope(tree(member.owner).other, module);
    }

    // Try all the members with this name in one pass. The first sure answer is better than
    // the ones that are only possible
    unsafe fn best_member(
        &self,
        type_id: u32,
        name: u32,
        module: u32,
        is_method: bool,
        pass: u32,
    ) -> FoundMember {
        let before = TRAIL_COUNT;
        let mut best = FoundMember {
            number: 0,
            answer: NO,
        };
        let mut number = first_member_with_name(name);
        while number != 0 {
            let member = member_with_number(number);
            let is_trait = tree(member.owner).kind == Node::Trait;
            let has_self = tree(member.tree).kind == Node::Function
                && tree(first_parameter(member.tree)).kind == Node::SelfParameter;
            let can_use = !is_method || has_self;
            let is_stable = ALLOWS_UNSTABLE || is_stable_for(member.tree, crate_of(module).root);
            let is_tried_now =
                can_use && is_stable && self.is_in_pass(member, pass, type_id, module);
            if is_tried_now {
                let waits = WAITS_COUNT;
                let answer = self.try_member(member.owner, member.tree, type_id, is_method);
                WAITS_COUNT = waits;
                let is_bound = is_trait && FOUND_BOUND && is_rigid(MEMBER_SELF);
                go_back(before);
                let is_possible = answer != NO && (pass > 0 || !is_trait || is_bound);
                let is_better =
                    is_possible && (best.number == 0 || best.answer == MAYBE && answer == YES);
                if is_better {
                    best.number = number;
                    best.answer = answer;
                }
            }
            number = member.next;
        }
        return best;
    }

    // Function or constant that a type has. For a method, type_id is the type of self. The
    // arguments of the impl or of the trait are in MEMBER_ARGUMENTS
    unsafe fn find_member(&self, type_id: u32, name: u32, module: u32, is_method: bool) -> u32 {
        let before = TRAIL_COUNT;
        // First the impls without trait, and the traits in the conditions
        let mut pass: u32 = 0;
        while pass < 2 {
            let best = self.best_member(type_id, name, module, is_method, pass);
            if best.number != 0 {
                let member = member_with_number(best.number);
                self.try_member(member.owner, member.tree, type_id, is_method);
                let is_only_type_sure =
                    best.answer == MAYBE && tree(member.owner).kind == Node::Trait;
                if is_only_type_sure {
                    // Only the type is sure, not the arguments of the trait
                    go_back(before);
                    self.unify_member(member.owner, member.tree, type_id, is_method);
                }
                return member.tree;
            }
            pass += 1;
        }
        return 0;
    }

    unsafe fn unify_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> bool {
        let own = self_type(owner);
        let written = if is_method {
            self_parameter_type(first_parameter(member), member)
        } else {
            own
        };
        // Most members with this name are for other types. This says it without new variables
        if !may_match(written, type_id) {
            return false;
        }
        let arguments = new_arguments(parameters_count(owner));
        MEMBER_ARGUMENTS = arguments;
        MEMBER_SELF = without_trait_names(replace_parameters(own, arguments));
        if !is_method {
            return make_types_equal(MEMBER_SELF, type_id);
        }
        // The type of self can have parameters of the function
        let all = parameters_count(member);
        let start = STACK_COUNT;
        push_parts(arguments);
        while ((STACK_COUNT - start) as u32) < all {
            push_type(new_variable(ANY));
        }
        let with_own = new_type(TypeKind::Tuple, 0, 0, start);
        METHOD_ARGUMENTS = with_own;
        return make_types_equal(
            without_trait_names(replace_parameters(written, with_own)),
            type_id,
        );
    }

    // If a member is for this type: YES, NO, or MAYBE
    unsafe fn try_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> u32 {
        FOUND_BOUND = false;
        if !self.unify_member(owner, member, type_id, is_method) {
            return NO;
        }
        let arguments = MEMBER_ARGUMENTS;
        let method_arguments = METHOD_ARGUMENTS;
        let own = MEMBER_SELF;
        if tree(owner).kind == Node::Trait {
            let is_self_unknown = is_unknown(resolve_variable(own));
            if is_self_unknown {
                return NO;
            }
            let start = STACK_COUNT;
            push_parts(arguments);
            let trait_use_id = new_type(TypeKind::TraitUse, tree(owner).other, 0, start);
            return solve(trait_use_id);
        }
        let list = &mut *ITEM_LISTS.add(owner as usize);
        if !list.is_ready {
            list.is_ready = true;
            list.first = CONDITIONS_COUNT;
            add_conditions(owner);
            list.count = CONDITIONS_COUNT - list.first;
        }
        let first = list.first;
        let count = list.count;
        let mut i: u32 = 0;
        while i < count {
            let condition = condition_with_number(first + i);
            let is_condition_false = if condition.right == 0 {
                solve(replace_parameters(condition.left, arguments)) == NO
            } else {
                !can_be_equal(condition, arguments)
            };
            if is_condition_false {
                return NO;
            }
            i += 1;
        }
        let has_no_result = is_method && !self.can_have_result(member, method_arguments);
        return if has_no_result { NO } else { YES };
    }

    // A method of an impl without trait is not used if its result has no meaning, like
    // <&List<T> as IntoIterator>::IntoIter when List<T> is only a list for T: Copy. rustc
    // does the same, and then tries the methods of the type behind
    unsafe fn can_have_result(&self, method: u32, arguments: u32) -> bool {
        let result = result_from(child(method, FUNCTION_RESULT), method);
        return can_have_meaning(replace_parameters(result, arguments));
    }

    // If the module can use the methods of a trait: the trait has a name there, in a block
    // around or in the prelude, or it is the trait of the item or of the impl around it
    unsafe fn is_in_scope(&self, meaning: u32, module: u32) -> bool {
        let mut owner = outside_item(self.item);
        if owner == 0 {
            owner = definition(module).impl_around;
        }
        if owner != 0 {
            let is_own_trait = tree(owner).kind == Node::Trait && tree(owner).other == meaning;
            if is_own_trait {
                return true;
            }
            let trait_use_id = if tree(owner).kind == Node::Impl {
                impl_trait(owner)
            } else {
                0
            };
            let is_trait_of_impl = trait_use_id != 0 && type_(trait_use_id).subject == meaning;
            if is_trait_of_impl {
                return true;
            }
        }
        let mut around = module;
        while around != 0 {
            let mut inside = first_binding_inside(around);
            while inside != 0 {
                let binding_info = binding_with_number(inside);
                if binding_info.definition == meaning {
                    return true;
                }
                inside = binding_info.after;
            }
            let mut unnamed = first_unnamed_import_of(around);
            while unnamed != 0 {
                let import_info = import_with_number(unnamed);
                if import_info.definition == meaning {
                    return true;
                }
                unnamed = import_info.after;
            }
            if definition(around).kind == Def::Module {
                break;
            }
            around = definition(around).parent;
        }
        let prelude = crate_of(module).prelude;
        if prelude == 0 {
            return false;
        }
        let inside = find_binding(prelude, TYPES, definition(meaning).name);
        return inside != 0 && bound_definition(inside) == meaning;
    }

    // The method for a value of this type, or for what it gives with *
    unsafe fn search_method(&mut self, first: u32, own: u32, name: u32, module: u32) -> u32 {
        let mut type_id = own;
        let mut steps: u32 = 0;
        let mut last = type_id;
        while type_id != 0 && steps < 20 {
            let found = self.find_method(type_id, name, module);
            if found != 0 {
                set_derefs_count_of(first, steps as u8);
                return found;
            }
            last = type_id;
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        // [T; 3] has the methods of [T]
        if type_(last).kind == TypeKind::Array {
            let slice_type = type_of(TypeKind::Slice, 0, type_part(last, INSIDE_TYPE));
            let found = self.find_method(slice_type, name, module);
            if found != 0 {
                set_derefs_count_of(first, (steps - 1) as u8);
                if METHOD_BORROW != 0 {
                    METHOD_CHANGE = METHOD_BORROW;
                    METHOD_BORROW =
                        type_of(TypeKind::Reference, type_(METHOD_BORROW).subject, last);
                }
                return found;
            }
        }
        return 0;
    }

    unsafe fn infer_method_call(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let first = tree(value_tree).first;
        let segment = tree(first).next;
        let name = tree(segment).value;
        let module = tree(value_tree).other;
        let own = self.infer_value(first, 0);
        find_variables_inside(own);
        let mut found = self.search_method(first, resolve_variable(own), name, module);
        if found == 0 {
            ALLOWS_UNSTABLE = true;
            found = self.search_method(first, resolve_variable(own), name, module);
            ALLOWS_UNSTABLE = false;
        }
        if found != 0 {
            return self.use_method(value_tree, found, segment, wanted_type);
        }
        wrong_type(segment, own, 0);
        let mut argument = tree(segment).next;
        while argument != 0 {
            self.infer_value(argument, 0);
            argument = tree(argument).next;
        }
        return new_variable(ANY);
    }

    // self is T, &T, &mut T, or *const T for *mut T
    unsafe fn find_method_of(&self, type_id: u32, name: u32, module: u32) -> u32 {
        METHOD_SELF = type_id;
        return self.find_member(type_id, name, module, true);
    }

    // Try the type itself, then & and &mut of it. A *mut T also has the methods of *const
    // T
    unsafe fn find_method(&self, type_id: u32, name: u32, module: u32) -> u32 {
        if is_unknown(type_id) {
            return 0;
        }
        METHOD_BORROW = 0;
        METHOD_CHANGE = 0;
        let mut found = self.find_method_of(type_id, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = type_of(TypeKind::Reference, 0, type_id);
        found = self.find_method_of(METHOD_BORROW, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = type_of(TypeKind::Reference, FLAG_MUT, type_id);
        found = self.find_method_of(METHOD_BORROW, name, module);
        if found != 0 {
            return found;
        }
        METHOD_BORROW = 0;
        let is_mut_pointer =
            type_(type_id).kind == TypeKind::Pointer && type_(type_id).subject != 0;
        if is_mut_pointer {
            METHOD_CHANGE = type_of(TypeKind::Pointer, 0, type_part(type_id, INSIDE_TYPE));
            found = self.find_method_of(METHOD_CHANGE, name, module);
        }
        return found;
    }

    unsafe fn use_method(
        &mut self,
        value_tree: u32,
        function: u32,
        segment: u32,
        wanted_type: u32,
    ) -> u32 {
        keep_type(BORROW.add(tree(value_tree).first as usize), METHOD_BORROW);
        keep_type(CHANGE.add(tree(value_tree).first as usize), METHOD_CHANGE);
        let type_id = self.function_type(function, MEMBER_ARGUMENTS, segment);
        keep_type(USED_ITEMS.add(value_tree as usize), type_id);
        let signature = without_trait_names(function_signature(type_id));
        // self: Box<Self, A> gives A
        let before = TRAIL_COUNT;
        let own_parameter = type_part(type_part(signature, SIGNATURE_PARAMETERS), FIRST_ARGUMENT);
        if !make_types_equal(own_parameter, METHOD_SELF) {
            go_back(before);
        }
        return self.infer_arguments(tree(segment).next, signature, 1, wanted_type);
    }
}

// If a name is in #![feature(...)]
unsafe fn has_feature(attribute: u32, name: &[u8]) -> bool {
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        let text = token_text(token(i));
        if same_text(text, name) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_stable_for(member: u32, root: u32) -> bool {
    let place = find_attribute(member, K_UNSTABLE);
    // The functions of the crate itself
    let owner = definition(root).owner;
    let is_in_crate = member > crate_(owner).trees
        && (owner == CRATES_COUNT || member <= crate_(owner + 1).trees);
    if is_in_crate {
        return true;
    }
    let is_always_stable = place == 0 || token(place + 1).value != K_FEATURE;
    if is_always_stable {
        return true;
    }
    let name = text_value(token(place + 3).kind, token_text(token(place + 3)));
    let mut attribute = attributes_of(definition(root).tree);
    while attribute != 0 {
        let is_allowed = meta_name(attribute) == K_FEATURE && has_feature(attribute, name);
        if is_allowed {
            return true;
        }
        attribute = tree(attribute).next;
    }
    return false;
}
