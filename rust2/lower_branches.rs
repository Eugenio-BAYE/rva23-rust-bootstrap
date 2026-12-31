// Copyright (C) 2026 Eugenio BAYE

// Code for the conditions, if and the loops

impl Builder {
    // Jump to other if the condition is false
    unsafe fn write_condition(&mut self, value_tree: u32, other: u32) {
        let outside = self.condition_mark;
        self.condition_mark = self.owned_count;
        self.write_condition_part(value_tree, other);
        self.condition_mark = outside;
    }

    // The code goes on if the condition is true, and jumps to other if not. && and || need
    // no value: they are only jumps
    unsafe fn write_condition_part(&mut self, value_tree: u32, other: u32) {
        let node = tree(value_tree);
        if node.kind == Node::Paren {
            self.write_condition_part(node.first, other);
            return;
        }
        let is_and = node.kind == Node::Binary && node.value == operator_made_of(b'&', b'&', 0);
        if is_and {
            self.write_condition_part(node.first, other);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), other);
            return;
        }
        let is_or = node.kind == Node::Binary && node.value == operator_made_of(b'|', b'|', 0);
        if is_or {
            let second = self.new_label();
            let true_label = self.new_label();
            self.write_condition(node.first, second);
            self.write_jump(true_label);
            self.place_label(second);
            self.write_condition_part(child(value_tree, RIGHT_VALUE), other);
            self.place_label(true_label);
            return;
        }
        let mark = self.owned_count;
        if node.kind == Node::LetCondition {
            let value = child(value_tree, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(node.first));
            if self.owned_count == self.condition_mark {
                self.write_pattern(node.first, &slot, other);
            } else {
                let wrong = self.new_label();
                let good = self.new_label();
                self.write_pattern(node.first, &slot, wrong);
                self.write_jump(good);
                self.place_label(wrong);
                self.drop_from(self.condition_mark);
                self.write_jump(other);
                self.place_label(good);
            }
            self.bind_pattern(node.first, &slot);
            return;
        }
        let frame_place = self.reserve_in_frame(1, 1);
        self.write_value(value_tree, frame_place);
        self.end_scope(mark);
        if self.owned_count == self.condition_mark {
            self.jump_if_zero(frame_place, other);
            return;
        }
        // Values of the let before are dropped too
        let good = self.new_label();
        let wrong = self.new_label();
        self.jump_if_zero(frame_place, wrong);
        self.write_jump(good);
        self.place_label(wrong);
        self.drop_from(self.condition_mark);
        self.write_jump(other);
        self.place_label(good);
    }

    unsafe fn write_condition_value(&mut self, value_tree: u32, target_place: u32) {
        let other = self.new_label();
        let end = self.new_label();
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.write_condition(value_tree, other);
        self.end_scope(mark);
        self.depths = outside;
        self.write_number_at(target_place, 1, 1);
        self.write_jump(end);
        self.place_label(other);
        self.write_number_at(target_place, 0, 1);
        self.place_label(end);
    }

    unsafe fn write_if(&mut self, value_tree: u32, target_place: u32) {
        let node = tree(value_tree);
        let condition = node.first;
        let other = self.new_label();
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
            self.write_pattern(pattern, &slot, other);
            self.bind_pattern(pattern, &slot);
        } else {
            outside = self.enter_scope();
            self.write_condition(condition, other);
        }
        self.keep_block(child(value_tree, IF_BLOCK), target_place);
        end = self.end_branch(mark, end);
        self.depths = outside;
        self.place_label(other);
        self.mark_as_absent(mark);
        self.free_frame_after(top);
        let other_mark = self.owned_count;
        let has_else = tree(child(value_tree, IF_ELSE)).kind != Node::Nothing;
        self.enter_scope();
        if has_else {
            self.write_value(child(value_tree, IF_ELSE), target_place);
        }
        end = self.end_branch(other_mark, end);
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

    // for x in v { } becomes loop { match iterator.next() { Some(x) => { }, None => break
    // } }
    unsafe fn write_for(&mut self, value_tree: u32) {
        let value = child(value_tree, FOR_VALUE);
        let type_id = self.type_after_changes(value);
        let source_place = self.new_value(value);
        let iterator = finish_type(name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0));
        let frame_place = self.reserve_for_type(iterator);
        let whole = new_place(false, frame_place, iterator);
        let start = begin_arguments();
        push_argument(source_place, type_id);
        self.call_method(
            trait_use_of(CORE[C_INTO_ITERATOR], type_id, 0),
            b"into_iter",
            start,
            frame_place,
            iterator,
        );
        self.drop_with_scope(value_tree, &whole, Role::Temporary);
        let own = type_of(TypeKind::Reference, 1, iterator);
        let address = self.reserve_for_type(own);
        let size = layout_of(iterator).size as u32;
        self.emit_instruction(Op::Address, 8, 0, address, frame_place, size);
        let item = finish_type(name_type(C_ITERATOR, b"Item", iterator, 0));
        let option = named_type(core_item(b"option", b"Option"), item);
        let one = self.reserve_for_type(option);
        let next = self.new_label();
        let end = self.new_label();
        self.place_label(next);
        push_argument(address, own);
        self.call_method(
            trait_use_of(CORE[C_ITERATOR], iterator, 0),
            b"next",
            start,
            one,
            option,
        );
        let slot = new_place(false, one, option);
        self.test_variant(&slot, 1, end);
        let mut inside = self.field_place(&slot, 1, 0);
        let nothing = self.reserve_in_frame(0, 1);
        self.open_exit(value_tree, next, end, nothing);
        let mark = self.owned_count;
        let outside = self.enter_scope();
        inside.path = self.drop_with_scope(child(value_tree, FOR_BLOCK), &inside, Role::Variable);
        self.write_pattern(tree(value_tree).first, &inside, 0);
        self.bind_pattern(tree(value_tree).first, &inside);
        self.keep_block(child(value_tree, FOR_BLOCK), nothing);
        self.end_scope(mark);
        self.depths = outside;
        self.exits_count -= 1;
        self.write_jump(next);
        self.place_label(end);
    }

    unsafe fn write_break(&mut self, value_tree: u32) {
        let node = tree(value_tree);
        let exit = self.find_exit(node.value);
        let place = (*self.exits.add(exit)).to;
        let end = (*self.exits.add(exit)).end;
        if tree(node.first).kind != Node::Nothing {
            self.write_value(node.first, place);
        }
        self.leave_scopes((*self.exits.add(exit)).mark);
        self.write_jump(end);
    }

    unsafe fn open_exit(&mut self, value_tree: u32, next: u32, end: u32, target_place: u32) {
        *self.exits.add(self.exits_count) = Exit {
            tree: value_tree,
            label: tree(value_tree).value,
            next,
            end,
            to: target_place,
            mark: self.owned_count,
        };
        self.exits_count += 1;
    }

    unsafe fn find_exit(&self, label: u32) -> usize {
        let mut i = self.exits_count;
        while i > 0 {
            i -= 1;
            let exit = &*self.exits.add(i);
            let is_wanted_exit = label == 0 && tree(exit.tree).kind != Node::BlockValue
                || label != 0 && exit.label == label;
            if is_wanted_exit {
                return i;
            }
        }
        stop_with_message(b"break without a loop");
        return 0;
    }
}
