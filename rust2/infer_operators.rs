// Copyright (C) 2026 Eugenio BAYE

// Types of the operators: a + b is the Output of a trait, or a number

// The type that the right value of an operator must have, 0 if the trait does not say it.
// String + &String: there is only one impl, so the right value becomes &str. In the same way,
// Some(b"") becomes an Option<&[u8]> when it is compared with one, and a &&T becomes a &T
unsafe fn wanted_right_type(operator_trait: u32, left: u32, is_compare: bool) -> u32 {
    let variable = new_variable(ANY);
    let before = TRAIL_COUNT;
    let has_no_operator = solve(use_of(operator_trait, left, variable)) == NO;
    if has_no_operator {
        go_back(before);
    }
    let wanted = resolve_all_variables(variable);
    let is_reference = type_(wanted).kind == TypeKind::Reference;
    let is_known_name =
        type_(wanted).kind == TypeKind::Named && type_(wanted).has & HAS_VARIABLE == 0;
    let is_known_reference = is_reference && type_(wanted).has & HAS_VARIABLE == 0;
    let is_useful = if is_compare {
        is_known_name || is_known_reference
    } else {
        is_reference
    };
    return if is_useful { wanted } else { 0 };
}

impl Body {
    unsafe fn infer_binary(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let operator = tree(value_tree).value;
        let boolean = primitive_type(K_BOOL);
        let is_and_or_or = operator == operator_made_of(b'&', b'&', 0)
            || operator == operator_made_of(b'|', b'|', 0);
        if is_and_or_or {
            self.infer_value_as(tree(value_tree).first, boolean);
            let was_lost = IS_LOST;
            self.infer_value_as(child(value_tree, RIGHT_VALUE), boolean);
            IS_LOST = was_lost;
            return boolean;
        }
        let left = self.infer_value(tree(value_tree).first, 0);
        return self.infer_operator(value_tree, left, child(value_tree, RIGHT_VALUE), C_ADD);
    }

    // a == b or a < b, when they are not two simple values
    unsafe fn infer_comparison(
        &mut self,
        right: u32,
        left: u32,
        right_type: u32,
        trait_number: usize,
    ) {
        // A pointer is only compared with the same type, that &value can become
        let has_two_addresses = type_(left).kind == TypeKind::Pointer
            && (type_(right_type).kind == TypeKind::Pointer
                || type_(right_type).kind == TypeKind::Reference);
        if has_two_addresses {
            self.become_type(right, right_type, left);
            return;
        }
        let is_same_type =
            type_(left).kind == TypeKind::Variable && make_types_equal(left, right_type);
        if is_same_type {
            return;
        }
        wait(use_of(CORE[trait_number], left, right_type), 0);
    }

    // first is C_ADD or C_ADD_ASSIGN
    unsafe fn infer_operator(
        &mut self,
        value_tree: u32,
        left_type: u32,
        right: u32,
        first: usize,
    ) -> u32 {
        let left = known_after_work(left_type);
        let symbol = tree(value_tree).value;
        let is_assign = first != C_ADD;
        let trait_number = operator_trait(if is_assign {
            without_equal(symbol)
        } else {
            symbol
        });
        let is_shift = trait_number == C_SHL || trait_number == C_SHR;
        let is_compare = trait_number == C_PARTIAL_EQ || trait_number == C_PARTIAL_ORD;
        let is_simple =
            is_numeric(left) || is_primitive(left, K_BOOL) || is_primitive(left, K_CHAR);
        let mut wanted = 0;
        let is_right_free = !is_simple && type_(left).kind != TypeKind::Variable;
        if is_right_free {
            wanted = wanted_right_type(CORE[trait_number + first], left, is_compare);
        }
        let mut right_type = known_after_work(
            self.infer_value(right, if is_simple && !is_shift { left } else { wanted }),
        );
        if wanted != 0 {
            self.become_type(right, right_type, wanted);
            right_type = resolve_variable(wanted);
        }
        let answer = if is_compare {
            primitive_type(K_BOOL)
        } else {
            left
        };
        let is_plain_operation = is_simple
            && (is_numeric(right_type)
                || is_primitive(right_type, K_BOOL)
                || is_primitive(right_type, K_CHAR));
        if is_plain_operation {
            let is_right_accepted = is_shift || make_types_equal(left, right_type);
            if is_right_accepted {
                return answer;
            }
        }
        if is_compare {
            self.infer_comparison(right, left, right_type, trait_number);
            return answer;
        }
        // 1 << &x and &x + 1 have the type of the number: core has these operators for one &
        let left_number = without_reference(left);
        let right_number = without_reference(right_type);
        let is_with_numbers = is_numeric(left_number) && is_numeric(right_number);
        if is_with_numbers {
            let is_right_accepted = is_shift || make_types_equal(left_number, right_number);
            let has_result = is_right_accepted && !is_assign;
            if has_result {
                return left_number;
            }
        }
        // Also 1 + x.into(): the impls say later what x becomes
        let trait_use_id = use_of(CORE[trait_number + first], left, right_type);
        if is_assign {
            wait(trait_use_id, 0);
            return UNIT;
        }
        return name_type(trait_number, b"Output", left, right_type);
    }

    unsafe fn infer_unary(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let character = tree(value_tree).value as u8;
        if character == b'*' {
            let type_id = known_after_work(self.infer_value(tree(value_tree).first, 0));
            let has_target = type_(type_id).kind == TypeKind::Pointer
                || type_(type_id).kind == TypeKind::Reference;
            if has_target {
                return type_part(type_id, INSIDE_TYPE);
            }
            return name_type(C_DEREF, b"Target", type_id, 0);
        }
        let type_id = known_after_work(self.infer_value(tree(value_tree).first, wanted_type));
        let is_own_result =
            is_numeric(type_id) || is_primitive(type_id, K_BOOL) || type_id == NEVER;
        if is_own_result {
            return type_id;
        }
        let trait_name = if character == b'!' { C_NOT } else { C_NEG };
        return name_type(trait_name, b"Output", type_id, 0);
    }

    // In map[&key], key can be a reference too: &&K becomes the &K that the only impl of Index
    // for the type wants. Type of the index after this change, or 0
    unsafe fn index_by_reference(
        &mut self,
        value_tree: u32,
        type_id: u32,
        known_index_type: u32,
    ) -> u32 {
        let is_reference = type_(known_index_type).kind == TypeKind::Reference;
        if !is_reference {
            return 0;
        }
        let before = TRAIL_COUNT;
        let wanted = new_variable(ANY);
        let answer = solve(use_of(CORE[C_INDEX], type_id, wanted));
        let can_change = answer != NO
            && !is_unknown(resolve_variable(wanted))
            && can_become(known_index_type, wanted);
        go_back(before);
        if !can_change {
            return 0;
        }
        solve(use_of(CORE[C_INDEX], type_id, wanted));
        self.become_type(child(value_tree, INDEX_NUMBER), known_index_type, wanted);
        return resolve_all_variables(wanted);
    }

    // a[i]. An array or a slice with a number is done here, the other ones use the trait
    // Index. If a has no such impl, try *a
    unsafe fn infer_index(&mut self, value_tree: u32) -> u32 {
        let base = self.infer_value(tree(value_tree).first, 0);
        let index_type = self.infer_value(child(value_tree, INDEX_NUMBER), 0);
        let known_index_type = known_after_work(index_type);
        let mut type_id = known_after_work(base);
        let mut steps: u32 = 0;
        while type_id != 0 && steps < 12 {
            let type_info = type_(type_id);
            let is_list = type_info.kind == TypeKind::Array || type_info.kind == TypeKind::Slice;
            let is_position = is_list
                && (is_numeric(known_index_type)
                    || type_(known_index_type).kind == TypeKind::Variable);
            let is_item = is_position && try_unify(known_index_type, primitive_type(K_USIZE));
            if is_item {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return type_part(type_id, INSIDE_TYPE);
            }
            let before = TRAIL_COUNT;
            let trait_use_id = use_of(CORE[C_INDEX], type_id, known_index_type);
            let answer = solve(trait_use_id);
            if answer == NO {
                go_back(before);
            }
            let is_found = answer != NO && type_(type_id).kind != TypeKind::Reference;
            if is_found {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return name_type(C_INDEX, b"Output", type_id, known_index_type);
            }
            go_back(before);
            let changed_index = self.index_by_reference(value_tree, type_id, known_index_type);
            if changed_index != 0 {
                set_derefs_count_of(tree(value_tree).first, steps as u8);
                return name_type(C_INDEX, b"Output", type_id, changed_index);
            }
            type_id = type_after_deref(type_id);
            steps += 1;
        }
        wrong_type(value_tree, type_id, 0);
        return new_variable(ANY);
    }
}
