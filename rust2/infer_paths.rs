// Copyright (C) 2026 Eugenio BAYE

// Types of the paths that are used as values: x, f::<u8>, Vec::new, <T as Trait>::NAME

// The constructor of a variant of an enum, 0 if there is none
unsafe fn variant_named(type_id: u32, name: u32) -> u32 {
    if !is_named(type_(type_id), Def::Enum) {
        return 0;
    }
    let binding = find_binding(type_(type_id).subject, VALUES, name);
    if binding == 0 {
        return 0;
    }
    return bound_definition(binding);
}

// The function that makes a struct, 0 if there is none
unsafe fn constructor_of(meaning: u32) -> u32 {
    // It is defined just after the struct
    let next = meaning + 1;
    let is_constructor = next <= DEFINITIONS_COUNT
        && definition(next).kind == Def::Constructor
        && definition(next).parent == meaning;
    if is_constructor {
        return next;
    }
    return 0;
}

unsafe fn step_before(first: u32, last: u32) -> u32 {
    let mut step = first;
    while tree(step).next != last {
        step = tree(step).next;
    }
    return step;
}

impl Body {
    // Type of a function with its own arguments. The ones of the impl or of the trait
    // are in outside
    unsafe fn function_type(&self, function: u32, outside: u32, segment: u32) -> u32 {
        let start = STACK_COUNT;
        if outside != 0 {
            push_parts(outside);
        }
        self.push_value_arguments(function, segment, start);
        // impl Trait in a parameter is one more argument, that the path cannot write
        while ((STACK_COUNT - start) as u32) < parameters_count(function) {
            push_type(UNKNOWN);
        }
        let function_type = new_type(TypeKind::FunctionItem, function, 0, start);
        let type_id = without_trait_names(with_new_variables(function_type));
        self.add_waits(function, type_id);
        return type_id;
    }

    // The arguments of a path in a value: the ones that are not written are unknown
    unsafe fn push_value_arguments(&self, item: u32, segment: u32, start: usize) {
        IN_VALUE = true;
        push_arguments(item, segment, start, false, self.item);
        IN_VALUE = false;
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
            let constructor = constructor_of(type_(type_id).subject);
            return self.constructor_value(constructor, type_id);
        }
        if node.rest > 0 {
            return self.member_of_path(value_tree);
        }
        let meaning = definition(node.other);
        match meaning.kind {
            Def::Function => {
                if tree(meaning.tree).kind == Node::Function {
                    return self.function_type(meaning.tree, 0, segment);
                }
                return new_variable(ANY);
            }
            Def::Constant => {
                PATH_USE = simple_type(TypeKind::FunctionItem, meaning.tree, 0);
                let written = type_from(child(meaning.tree, CONSTANT_TYPE), meaning.tree);
                return without_trait_names(written);
            }
            Def::Static => {
                let written = type_from(child(meaning.tree, STATIC_TYPE), meaning.tree);
                return without_trait_names(written);
            }
            Def::Constructor => return self.constructor_path(value_tree),
            Def::TraitFunction | Def::TraitConstant => return self.trait_member_path(value_tree),
            _ => return new_variable(ANY),
        }
    }

    // <T>::name or <T as Trait>::name
    unsafe fn infer_qualified_path(&mut self, value_tree: u32) -> u32 {
        let qualified_path = tree(value_tree).first;
        let module = tree(value_tree).other;
        let node = tree(qualified_path);
        let path = tree(node.last);
        let type_id = self.type_in(node.first);
        let name = path.last;
        // How many steps of the path are for the trait
        let trait_steps = node.value;
        let has_trait = trait_steps != 0;
        let has_type_before_name = if has_trait {
            path.rest != 0
        } else {
            path.first != name
        };
        if has_type_before_name {
            // <T as Trait>::Name::function or <T>::Name::function
            let type_before = self.type_before_last_step(node.last, qualified_path);
            return self.member_value(type_before, name, module);
        }
        if !has_trait {
            return self.member_value(type_id, name, module);
        }
        let mut trait_step = path.first;
        let mut steps_left = trait_steps;
        while steps_left > 1 {
            trait_step = tree(trait_step).next;
            steps_left -= 1;
        }
        let member = definition(path.other);
        let trait_tree = definition(member.parent).tree;
        let start = STACK_COUNT;
        push_type(type_id);
        push_arguments(trait_tree, trait_step, start, false, self.item);
        let trait_arguments = new_type(TypeKind::Tuple, 0, 0, start);
        let outside = without_trait_names(with_new_variables(trait_arguments));
        return self.member_type(member.tree, outside, name);
    }

    // For A::B::name, the type A::B. path has the steps, and whole_path is the same tree, or the
    // <T as Trait> around it. The last step is only removed for a moment
    unsafe fn type_before_last_step(&self, path: u32, whole_path: u32) -> u32 {
        let node = tree(path);
        let name = node.last;
        let step = step_before(node.first, name);
        tree(step).next = 0;
        node.last = step;
        node.rest -= 1;
        let type_id = self.settled_path(whole_path);
        tree(step).next = name;
        node.last = name;
        node.rest += 1;
        return type_id;
    }

    // Type::name, where only the first steps of the path are resolved
    unsafe fn member_of_path(&mut self, value_tree: u32) -> u32 {
        let path = tree(value_tree).first;
        let node = tree(path);
        let name = node.last;
        if node.rest == 1 {
            let fields = self.struct_path(path);
            let type_id = STRUCT_TYPE;
            // Self::Variant
            let mut variant: u32 = 0;
            if fields != 0 {
                variant = variant_named(type_id, tree(name).value);
            }
            if variant != 0 {
                return self.constructor_value(variant, type_id);
            }
        }
        IN_VALUE = true;
        let type_id = self.type_before_last_step(path, path);
        IN_VALUE = false;
        return self.member_value(type_id, name, tree(value_tree).other);
    }

    // Some, or Point for struct Point(u8, u8)
    unsafe fn constructor_path(&mut self, value_tree: u32) -> u32 {
        let path = tree(value_tree).first;
        let constructor = tree(path).other;
        let owner = definition(constructor).parent;
        let owner_info = definition(owner);
        if owner_info.kind == Def::Variant {
            let enum_type = self.variant_type(path, owner_info.parent);
            return self.constructor_value(constructor, enum_type);
        }
        let start = STACK_COUNT;
        self.push_value_arguments(owner_info.tree, tree(path).last, start);
        let named = new_type(TypeKind::Named, owner, 0, start);
        let struct_type = without_trait_names(with_new_variables(named));
        return self.constructor_value(constructor, struct_type);
    }

    // Trait::name, where the type is not written: it is a new variable
    unsafe fn trait_member_path(&mut self, value_tree: u32) -> u32 {
        let node = tree(tree(value_tree).first);
        let name = node.last;
        let member = definition(node.other);
        let trait_step = step_before(node.first, name);
        let start = STACK_COUNT;
        push_type(UNKNOWN);
        self.push_value_arguments(definition(member.parent).tree, trait_step, start);
        let trait_arguments = new_type(TypeKind::Tuple, 0, 0, start);
        let outside = without_trait_names(with_new_variables(trait_arguments));
        return self.member_type(member.tree, outside, name);
    }

    // The type that a path means, with new variables for what is not written
    unsafe fn settled_path(&self, path: u32) -> u32 {
        let written = path_type(path, self.item);
        return without_trait_names(with_new_variables(written));
    }

    // Some is a function, and None is a value. meaning is 0 if there is no constructor
    unsafe fn constructor_value(&self, meaning: u32, type_id: u32) -> u32 {
        if meaning == 0 {
            return type_id;
        }
        self.add_waits(constructor_item(meaning), type_id);
        let start = STACK_COUNT;
        push_parts(type_id);
        PATH_USE = new_type(TypeKind::FunctionItem, meaning, CONSTRUCTOR, start);
        let is_function = tree(fields_of(meaning)).flags & FLAG_PAREN != 0;
        if is_function {
            return PATH_USE;
        }
        return type_id;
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
        let name = tree(segment).value;
        let variant = variant_named(known_type, name);
        if variant != 0 {
            return self.constructor_value(variant, known_type);
        }
        // For <_>::name, only a trait can have the name
        let mut found = if is_unknown(known_type) {
            self.member_of_any_type(known_type, name, module)
        } else {
            self.find_member(known_type, name, module, false)
        };
        if found == 0 {
            ALLOWS_UNSTABLE = true;
            found = self.find_member(known_type, name, module, false);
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
}
