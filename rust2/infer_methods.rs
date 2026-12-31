// Copyright (C) 2026 Eugenio BAYE

// Types of the calls of methods. For v.name(a), search_method tries the type of v, then &v and
// &mut v, then the same with *v, until a type has a method with this name

// How self changes for the method that was found
static mut METHOD_BORROW: u32 = 0;
static mut METHOD_CHANGE: u32 = 0;
// Type of the value as the method takes it
static mut METHOD_SELF: u32 = 0;
// The same arguments, then the ones of the method
static mut METHOD_ARGUMENTS: u32 = 0;

impl Body {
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
