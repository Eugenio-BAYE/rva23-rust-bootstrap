// Copyright (C) 2026 Eugenio BAYE

// Code for the conditions, if and the loops

fn is_and(node: &Tree) -> bool {
    return node.kind == Node::Binary && node.value == operator_made_of(b'&', b'&', 0);
}

fn is_or(node: &Tree) -> bool {
    return node.kind == Node::Binary && node.value == operator_made_of(b'|', b'|', 0);
}

unsafe fn is_exit_for(exit: &Exit, label: u32) -> bool {
    if label != 0 {
        return exit.label == label;
    }
    // Without a label, break leaves a loop but not a block
    return tree(exit.tree).kind != Node::BlockValue;
}

impl Builder {
    /// Writes the code of a condition: it goes on if it is true, and jumps to `if_false` if not.
    ///
    /// `a && b` needs no value, only jumps: if a is false, go to `if_false`. If b is false, go to
    /// `if_false`.
    unsafe fn write_condition(&mut self, value_tree: u32, if_false: u32) {
        let old_mark = self.condition_mark;
        self.condition_mark = self.owned_count;
        self.write_condition_part(value_tree, if_false);
        self.condition_mark = old_mark;
    }

    unsafe fn write_condition_part(&mut self, value_tree: u32, if_false: u32) {
        let node = tree(value_tree);
        if node.kind == Node::Paren {
            self.write_condition_part(node.first, if_false);
            return;
        }
        if is_and(node) {
            self.write_condition_part(node.first, if_false);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), if_false);
            return;
        }
        if is_or(node) {
            let second = self.new_label();
            let if_true = self.new_label();
            self.write_condition(node.first, second);
            self.write_jump(if_true);
            self.place_label(second);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), if_false);
            self.place_label(if_true);
            return;
        }
        if node.kind == Node::LetCondition {
            self.write_let_condition(value_tree, if_false);
            return;
        }
        let mark = self.owned_count;
        let answer_place = self.reserve_in_frame(1, 1);
        self.write_value(value_tree, answer_place);
        self.end_scope(mark);
        if self.owned_count == self.condition_mark {
            self.jump_if_zero(answer_place, if_false);
            return;
        }
        let wrong = self.new_label();
        self.jump_if_zero(answer_place, wrong);
        self.drop_if_wrong(wrong, if_false);
    }

    // let Some(x) = v
    unsafe fn write_let_condition(&mut self, value_tree: u32, if_false: u32) {
        let pattern = tree(value_tree).first;
        let value = child(value_tree, LET_CONDITION_VALUE);
        let slot = self.changed_place(value, pattern_changes(pattern));
        if self.owned_count == self.condition_mark {
            self.write_pattern(pattern, &slot, if_false);
        } else {
            let wrong = self.new_label();
            self.write_pattern(pattern, &slot, wrong);
            self.drop_if_wrong(wrong, if_false);
        }
        self.bind_pattern(pattern, &slot);
    }

    // In "let Some(x) = f() && x > 2", the value of f() must be dropped if x > 2 is false. So the
    // test jumps to wrong, that drops it, then goes to if_false
    unsafe fn drop_if_wrong(&mut self, wrong: u32, if_false: u32) {
        let good = self.new_label();
        self.write_jump(good);
        self.place_label(wrong);
        self.drop_from(self.condition_mark);
        self.write_jump(if_false);
        self.place_label(good);
    }

    // A condition whose value is used, like let c = a && b
    unsafe fn write_condition_value(&mut self, value_tree: u32, target_place: u32) {
        let if_false = self.new_label();
        let end = self.new_label();
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.write_condition(value_tree, if_false);
        self.end_scope(mark);
        self.depths = outside;
        self.write_number_at(target_place, 1, 1);
        self.write_jump(end);
        self.place_label(if_false);
        self.write_number_at(target_place, 0, 1);
        self.place_label(end);
    }

    unsafe fn write_if(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let condition = node.first;
        let if_false = self.new_label();
        let mut end = self.new_label();
        // With the old editions, the value of if let lives until the end of the statement
        let keeps_value = tree(condition).kind == Node::LetCondition && keeps_temporary(value_tree);
        let mut top = self.top;
        let mut mark = self.owned_count;
        let mut outside = self.depths;
        if keeps_value {
            let pattern = tree(condition).first;
            let value = child(condition, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(pattern));
            top = self.top;
            mark = self.owned_count;
            outside = self.enter_scope();
            self.write_pattern(pattern, &slot, if_false);
            self.bind_pattern(pattern, &slot);
        } else {
            outside = self.enter_scope();
            self.write_condition(condition, if_false);
        }
        self.keep_block(child(value_tree, IF_BLOCK), target_place);
        end = self.end_branch(mark, end);
        self.depths = outside;
        self.place_label(if_false);
        self.mark_as_absent(mark);
        self.free_frame_after(top);
        let else_mark = self.owned_count;
        let has_else = tree(child(value_tree, IF_ELSE)).kind != Node::Nothing;
        self.enter_scope();
        if has_else {
            self.write_value(child(value_tree, IF_ELSE), target_place);
        }
        end = self.end_branch(else_mark, end);
        self.depths = outside;
        self.place_label(end);
        self.free_frame_after(top);
    }

    unsafe fn write_while(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.place_label(next);
        self.open_exit(value_tree, next, end, target_place);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.write_condition(node.first, end);
        let nothing = self.reserve_in_frame(0, 1);
        self.keep_block(child(value_tree, WHILE_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
        self.top = top;
    }

    unsafe fn write_loop(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.place_label(next);
        self.open_exit(value_tree, next, end, target_place);
        let nothing = self.reserve_in_frame(0, 1);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.keep_block(node.first, nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
        self.top = top;
    }

    /// Writes a loop `for x in v { }`.
    ///
    /// ```text
    /// let mut iterator = v.into_iter();
    /// loop {
    ///     match iterator.next() {
    ///         Some(x) => { }
    ///         None => break,
    ///     }
    /// }
    /// ```
    unsafe fn write_for(&mut self, value_tree: u32) {
        let pattern = tree(value_tree).first;
        let block = child(value_tree, FOR_BLOCK);
        let iterator = self.write_iterator(value_tree);
        let own = type_of(TypeKind::Reference, 1, iterator.type_id);
        let iterator_address = self.reserve_for_type(own);
        self.write_address(&iterator, iterator_address);
        let item = finish_type(name_type(C_ITERATOR, b"Item", iterator.type_id, 0));
        let option = named_type(core_item(b"option", b"Option"), item);
        let option_place = self.reserve_for_type(option);
        let next = self.new_label();
        let end = self.new_label();

        self.place_label(next);
        let start = begin_arguments();
        push_argument(iterator_address, own);
        let trait_use_id = trait_use_of(CORE[C_ITERATOR], iterator.type_id, 0);
        self.call_method(trait_use_id, b"next", start, option_place, option);
        let answer = new_place(false, option_place, option);
        let some = 1;
        self.test_variant(&answer, some, end);

        let mut item_slot = self.field_place(&answer, some, 0);
        let nothing = self.reserve_in_frame(0, 1);
        self.open_exit(value_tree, next, end, nothing);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        item_slot.path = self.drop_with_scope(block, &item_slot, Role::Variable);
        self.write_pattern(pattern, &item_slot, ALWAYS_MATCHES);
        self.bind_pattern(pattern, &item_slot);
        self.keep_block(block, nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
    }

    // v.into_iter()
    unsafe fn write_iterator(&mut self, value_tree: u32) -> Slot {
        let value = child(value_tree, FOR_VALUE);
        let type_id = self.type_after_changes(value);
        let value_place = self.new_value(value);
        let iterator = finish_type(name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0));
        let slot = new_place(false, self.reserve_for_type(iterator), iterator);
        let start = begin_arguments();
        push_argument(value_place, type_id);
        let trait_use_id = trait_use_of(CORE[C_INTO_ITERATOR], type_id, 0);
        self.call_method(
            trait_use_id,
            b"into_iter",
            start,
            slot.frame_place,
            iterator,
        );
        self.drop_with_scope(value_tree, &slot, Role::Temporary);
        return slot;
    }

    unsafe fn write_break(&mut self, value_tree: u32) {
        let node = tree(value_tree);
        let exit = self.find_exit(node.value);
        if tree(node.first).kind != Node::Nothing {
            self.write_value(node.first, exit.target_place);
        }
        self.leave_scopes(exit.mark);
        self.write_jump(exit.end);
    }

    unsafe fn open_exit(&mut self, value_tree: u32, next: u32, end: u32, target_place: u32) {
        *self.exits.add(self.exits_count) = Exit {
            tree: value_tree,
            label: tree(value_tree).value,
            next,
            end,
            target_place,
            mark: self.owned_count,
        };
        self.exits_count += 1;
    }

    // The loop or the block that break or continue leaves. label is 0 if there is none
    unsafe fn find_exit(&self, label: u32) -> Exit {
        let mut i = self.exits_count;
        let mut is_found = false;
        while !is_found {
            if i == 0 {
                stop_with_message(b"break without a loop");
            }
            i -= 1;
            is_found = is_exit_for(&*self.exits.add(i), label);
        }
        return *self.exits.add(i);
    }
}
