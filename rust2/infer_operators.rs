// Copyright (C) 2026 Eugenio BAYE

// Types of the operators: a + b is the Output of a trait, or a number

// The type that the right value of an operator must have, 0 if the trait does not say it.
// String + &String: there is only one impl, so the right value becomes &str. In the same way,
// Some(b"") becomes an Option<&[u8]> when it is compared with one, and a &&T becomes a &T
unsafe fn wanted_right_type(operator_trait: u32, left: u32, is_compare: bool) -> u32 {
    let variable = new_variable(ANY);
    let before = TRAIL_COUNT;
    if solve(trait_use_of(operator_trait, left, variable)) == NO {
        go_back(before);
    }
    let wanted = resolve_all_variables(variable);
    let is_reference = type_(wanted).kind == TypeKind::Reference;
    let is_known = type_(wanted).has & HAS_VARIABLE == 0;
    let is_struct_or_enum = type_(wanted).kind == TypeKind::Named;
    let is_useful = if is_compare {
        is_known && (is_struct_or_enum || is_reference)
    } else {
        is_reference
    };
    if is_useful {
        return wanted;
    }
    return 0;
}

// A number, a bool or a char: their operators do not need a trait
unsafe fn is_simple_value(type_id: u32) -> bool {
    return is_numeric(type_id) || is_primitive(type_id, K_BOOL) || is_primitive(type_id, K_CHAR);
}

impl Body {
    unsafe fn infer_binary(&mut self, value_tree: u32) -> u32 {
        let operator = tree(value_tree).value;
        let left = tree(value_tree).first;
        let right = child(value_tree, RIGHT_VALUE);
        let boolean = primitive_type(K_BOOL);
        let is_and_or_or = operator == operator_made_of(b'&', b'&', 0)
            || operator == operator_made_of(b'|', b'|', 0);
        if is_and_or_or {
            self.infer_value_as(left, boolean);
            let was_lost = IS_LOST;
            self.infer_value_as(right, boolean);
            // The right value is not always run
            IS_LOST = was_lost;
            return boolean;
        }
        let left_type = self.infer_value(left, 0);
        return self.infer_operator(value_tree, left_type, right, C_ADD);
    }

    // a == b or a < b, when they are not two simple values
    unsafe fn infer_comparison(
        &mut self,
        right: u32,
        left_type: u32,
        right_type: u32,
        trait_number: usize,
    ) {
        // A pointer is only compared with the same type, that &value can become
        let are_addresses =
            type_(left_type).kind == TypeKind::Pointer && is_address(type_(right_type));
        if are_addresses {
            self.become_type(right, right_type, left_type);
            return;
        }
        let is_same_type =
            type_(left_type).kind == TypeKind::Variable && make_types_equal(left_type, right_type);
        if is_same_type {
            return;
        }
        wait(trait_use_of(CORE[trait_number], left_type, right_type), 0);
    }

    // first_trait is C_ADD for a + b, or C_ADD_ASSIGN for a += b
    unsafe fn infer_operator(
        &mut self,
        value_tree: u32,
        given_left_type: u32,
        right: u32,
        first_trait: usize,
    ) -> u32 {
        let left_type = known_after_work(given_left_type);
        let is_assign = first_trait != C_ADD;
        let mut operator = tree(value_tree).value;
        if is_assign {
            operator = without_equal(operator);
        }
        let trait_number = operator_trait(operator);
        let is_shift = trait_number == C_SHL || trait_number == C_SHR;
        let is_compare = trait_number == C_PARTIAL_EQ || trait_number == C_PARTIAL_ORD;
        let is_left_simple = is_simple_value(left_type);
        let mut wanted = 0;
        let asks_the_trait = !is_left_simple && type_(left_type).kind != TypeKind::Variable;
        if asks_the_trait {
            wanted = wanted_right_type(CORE[trait_number + first_trait], left_type, is_compare);
        }
        let has_same_types = is_left_simple && !is_shift;
        let hope = if has_same_types { left_type } else { wanted };
        let mut right_type = known_after_work(self.infer_value(right, hope));
        if wanted != 0 {
            self.become_type(right, right_type, wanted);
            right_type = resolve_variable(wanted);
        }
        let result = if is_compare {
            primitive_type(K_BOOL)
        } else {
            left_type
        };
        let is_simple_operation = is_left_simple && is_simple_value(right_type);
        if is_simple_operation {
            let is_right_accepted = is_shift || make_types_equal(left_type, right_type);
            if is_right_accepted {
                return result;
            }
        }
        if is_compare {
            self.infer_comparison(right, left_type, right_type, trait_number);
            return result;
        }
        // 1 << &x and &x + 1 have the type of the number: core has these operators for one &
        let left_number = without_reference(left_type);
        let right_number = without_reference(right_type);
        let are_numbers = is_numeric(left_number) && is_numeric(right_number);
        if are_numbers {
            let is_right_accepted = is_shift || make_types_equal(left_number, right_number);
            let is_result_known = is_right_accepted && !is_assign;
            if is_result_known {
                return left_number;
            }
        }
        // Also 1 + x.into(): the impls say later what x becomes
        let trait_use_id = trait_use_of(CORE[trait_number + first_trait], left_type, right_type);
        if is_assign {
            wait(trait_use_id, 0);
            return UNIT;
        }
        return name_type(trait_number, b"Output", left_type, right_type);
    }

    unsafe fn infer_unary(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let operator = tree(value_tree).value as u8;
        let value = tree(value_tree).first;
        if operator == b'*' {
            let type_id = known_after_work(self.infer_value(value, 0));
            if is_address(type_(type_id)) {
                return type_part(type_id, INSIDE_TYPE);
            }
            return name_type(C_DEREF, b"Target", type_id, 0);
        }
        let type_id = known_after_work(self.infer_value(value, wanted_type));
        let keeps_type = is_numeric(type_id) || is_primitive(type_id, K_BOOL) || type_id == NEVER;
        if keeps_type {
            return type_id;
        }
        let trait_number = if operator == b'!' { C_NOT } else { C_NEG };
        return name_type(trait_number, b"Output", type_id, 0);
    }

    // In map[&key], key can be a reference too: &&K becomes the &K that the only impl of Index
    // for the type wants. Type of the index after this change, or 0
    unsafe fn index_by_reference(&mut self, index: u32, type_id: u32, index_type: u32) -> u32 {
        if type_(index_type).kind != TypeKind::Reference {
            return 0;
        }
        let before = TRAIL_COUNT;
        let wanted = new_variable(ANY);
        let answer = solve(trait_use_of(CORE[C_INDEX], type_id, wanted));
        let can_change =
            answer != NO && !is_unknown(resolve_variable(wanted)) && can_become(index_type, wanted);
        go_back(before);
        if !can_change {
            return 0;
        }
        solve(trait_use_of(CORE[C_INDEX], type_id, wanted));
        self.become_type(index, index_type, wanted);
        return resolve_all_variables(wanted);
    }

    // a[i]. An array or a slice with a number is done here, the other ones use the trait
    // Index. If a has no such impl, try *a
    unsafe fn infer_index(&mut self, value_tree: u32) -> u32 {
        let list = tree(value_tree).first;
        let index = child(value_tree, INDEX_NUMBER);
        let list_type = self.infer_value(list, 0);
        let index_type = known_after_work(self.infer_value(index, 0));
        let mut type_id = known_after_work(list_type);
        let mut derefs: u8 = 0;
        while type_id != 0 && derefs < MOST_DEREFS {
            let item_type = self.type_of_index(index, type_id, index_type);
            if item_type != 0 {
                set_derefs_count_of(list, derefs);
                return item_type;
            }
            type_id = type_after_deref(type_id);
            derefs += 1;
        }
        wrong_type(value_tree, type_id, 0);
        return new_variable(ANY);
    }

    // Type of a[i] for an a of this type, or 0
    unsafe fn type_of_index(&mut self, index: u32, type_id: u32, index_type: u32) -> u32 {
        let type_kind = type_(type_id).kind;
        let is_list = type_kind == TypeKind::Array || type_kind == TypeKind::Slice;
        let can_be_place = is_numeric(index_type) || type_(index_type).kind == TypeKind::Variable;
        let is_item = is_list && can_be_place && try_unify(index_type, primitive_type(K_USIZE));
        if is_item {
            return type_part(type_id, INSIDE_TYPE);
        }
        let before = TRAIL_COUNT;
        let answer = solve(trait_use_of(CORE[C_INDEX], type_id, index_type));
        if answer == NO {
            go_back(before);
        }
        let has_impl = answer != NO && type_kind != TypeKind::Reference;
        if has_impl {
            return name_type(C_INDEX, b"Output", type_id, index_type);
        }
        go_back(before);
        let changed_index = self.index_by_reference(index, type_id, index_type);
        if changed_index != 0 {
            return name_type(C_INDEX, b"Output", type_id, changed_index);
        }
        return 0;
    }
}
