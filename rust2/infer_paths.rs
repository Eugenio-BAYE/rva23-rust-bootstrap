// Copyright (C) 2026 Eugenio BAYE

// Types of the paths that are used as values: x, f::<u8>, Vec::new, <T as Trait>::NAME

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

impl Body {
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
}
