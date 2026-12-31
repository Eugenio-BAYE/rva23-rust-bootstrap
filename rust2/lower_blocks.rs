// Copyright (C) 2026 Eugenio BAYE

// Code for the blocks and their statements

// The statement that gives the value of a block, or 0
unsafe fn last_value(block_tree: u32) -> u32 {
    let mut last: u32 = 0;
    let mut statement = tree(block_tree).first;
    while statement != 0 {
        let kind = tree(statement).kind;
        let has_no_code =
            kind == Node::StatementItem || kind == Node::Items || kind == Node::Nothing;
        if kind == Node::StatementValue {
            last = statement;
        } else if !has_no_code {
            last = 0;
        }
        statement = tree(statement).next;
    }
    return last;
}

// If the pattern of a let is only the name of a variable
unsafe fn is_plain_name(pattern: u32) -> bool {
    return tree(pattern).kind == Node::PatternName
        && tree(tree(pattern).first).kind == Node::Nothing;
}

unsafe fn is_super_let(statement: u32) -> bool {
    return tree(statement).kind == Node::Let && tree(statement).flags & FLAG_SUPER != 0;
}

impl Builder {
    unsafe fn write_block_value(&mut self, block: u32, target_place: u32) {
        self.write_any_block(block, target_place, false);
    }

    // With the old editions, the temporary values at the end of a block that is only a
    // value live as long as the ones around
    unsafe fn keep_block(&mut self, block: u32, target_place: u32) {
        self.write_any_block(block, target_place, keeps_temporary(block));
    }

    // The type of a block can change too, like the one of any value
    unsafe fn write_any_block(&mut self, block: u32, target_place: u32, keeps: bool) {
        let is_plain_block = changed_type_of(block) == 0 && borrow_type_of(block) == 0;
        if is_plain_block {
            self.write_block(block, target_place, keeps);
            return;
        }
        let type_id = self.type_before_changes(block);
        let source_place = self.reserve_for_type(type_id);
        self.write_block(block, source_place, keeps);
        let mut current_type = type_id;
        let mut current_place = source_place;
        if borrow_type_of(block) != 0 {
            let slot = new_place(false, source_place, type_id);
            let inside = self.follow_derefs(&slot, derefs_count_of(block), false);
            current_type = self.concrete_type(borrow_type_of(block));
            current_place = self.reserve_for_type(current_type);
            self.write_address(&inside, current_place);
        }
        if changed_type_of(block) != 0 {
            let new_type = self.concrete_type(changed_type_of(block));
            self.write_changed_value(current_place, current_type, target_place, new_type);
        } else {
            let size = layout_of(current_type).size;
            self.write_copy(target_place, current_place, size);
        }
    }

    // With keeps, the temporaries of the last value live as long as the ones around the block
    unsafe fn write_block(&mut self, block_tree: u32, target_place: u32, keeps: bool) {
        // The variables of super let live longer than the block, so they are before its scope
        let first = self.write_super_lets(block_tree);
        let top = self.top;
        let mark = self.owned_count;
        let outside = self.enter_scope();
        let last = last_value(block_tree);
        let mut last_mark = NO_MARK;
        let mut statement = first;
        while statement != 0 {
            if statement != last {
                self.write_statement(statement);
                statement = tree(statement).next;
                continue;
            }
            last_mark = self.owned_count;
            if keeps {
                self.depths.temporaries = outside.temporaries;
            }
            self.write_value(tree(statement).first, target_place);
            statement = tree(statement).next;
        }
        self.depths = outside;
        if last_mark == NO_MARK {
            self.end_scope(mark);
            self.free_frame_after(top);
            return;
        }
        if !keeps {
            self.end_inside_let(last_mark);
        }
        self.drop_range(mark, last_mark);
        self.forget_owned(mark, last_mark);
        if !keeps {
            self.free_frame_after(top);
        }
    }

    // The super let at the start of a block: pin!(v) is { super let p = v; &mut p }, and p
    // lives as long as the value of the block. Returns the next statement
    unsafe fn write_super_lets(&mut self, block_tree: u32) -> u32 {
        let mut statement = tree(block_tree).first;
        while is_super_let(statement) {
            let variable = tree(statement).first;
            let value_tree = child(statement, LET_VALUE);
            let is_done = is_plain_name(variable) && tree(value_tree).kind != Node::Nothing;
            if !is_done {
                self.stop_here(b"super let with a pattern is not done");
                return 0;
            }
            let mark = self.owned_count;
            extend_life(value_tree);
            let type_id = self.type_after_changes(value_tree);
            let frame_place = self.reserve_for_type(type_id);
            self.write_value(value_tree, frame_place);
            let is_in_let = has_extended_life(block_tree);
            set_has_extended_life(variable, is_in_let);
            if !is_in_let {
                self.end_with_statement(mark);
            }
            self.set_variable_place(variable, frame_place);
            self.temporary_place(variable, frame_place, type_id);
            statement = tree(statement).next;
        }
        return statement;
    }

    // A let, or a value that is not used
    unsafe fn write_statement(&mut self, statement: u32) {
        let kind = tree(statement).kind;
        if is_super_let(statement) {
            self.stop_here(b"super let after another statement is not done");
            return;
        }
        if kind == Node::Let {
            let old_top = self.kept_top;
            let old_depth = self.depths.extended;
            self.depths.extended = self.depths.variables;
            self.write_let(statement);
            self.depths.extended = old_depth;
            self.kept_top = old_top;
            return;
        }
        let has_value = kind == Node::StatementSemicolon || kind == Node::StatementValue;
        if !has_value {
            return;
        }
        let top = self.top;
        let mark = self.owned_count;
        let value_tree = tree(statement).first;
        let result = self.type_after_changes(value_tree);
        let slot = new_place(false, self.reserve_for_type(result), result);
        self.write_value(value_tree, slot.frame_place);
        self.drop_place(&slot);
        self.end_scope(mark);
        self.top = top;
    }

    unsafe fn write_let(&mut self, statement: u32) {
        let pattern = tree(statement).first;
        let value_tree = child(statement, LET_VALUE);
        let else_block = child(statement, LET_ELSE);
        let mark = self.owned_count;
        let has_no_value = tree(value_tree).kind == Node::Nothing;
        if has_no_value {
            self.make_variables(pattern, true);
            return;
        }
        extend_life(value_tree);
        let takes_whole_value = is_plain_name(pattern) && borrow_type_of(pattern) == 0;
        if takes_whole_value {
            self.write_simple_let(pattern, value_tree);
            self.end_temporary(mark);
            return;
        }
        if has_reference(pattern) {
            extend_place(value_tree);
        }
        let slot = self.changed_place(value_tree, pattern_changes(pattern));
        let has_else = tree(else_block).kind != Node::Nothing;
        if has_else {
            self.write_let_else(pattern, &slot, else_block, mark);
        } else {
            self.write_pattern(pattern, &slot, ALWAYS_MATCHES);
        }
        self.bind_pattern(pattern, &slot);
        self.end_temporary(mark);
    }

    // let x = v: the value is computed at the place of x, so there is no copy
    unsafe fn write_simple_let(&mut self, variable: u32, value_tree: u32) {
        let type_id = self.type_after_changes(value_tree);
        let frame_place = self.reserve_for_type(type_id);
        self.write_value(value_tree, frame_place);
        self.set_variable_place(variable, frame_place);
        let slot = new_place(false, frame_place, type_id);
        self.drop_with_scope(variable, &slot, Role::Variable);
    }

    // let Some(x) = v else { return }: the block after else never goes on to the next statement
    unsafe fn write_let_else(&mut self, pattern: u32, slot: &Slot, else_block: u32, mark: usize) {
        let wrong = self.new_label();
        let good = self.new_label();
        self.write_pattern(pattern, slot, wrong);
        self.write_jump(good);
        self.place_label(wrong);
        self.drop_from(mark);
        self.mark_as_absent(mark);
        let nothing = self.reserve_in_frame(0, 1);
        self.write_block_value(else_block, nothing);
        self.place_label(good);
    }

    // Give a place to the variables of a pattern. With is_empty, they have no value yet: let x;
    unsafe fn make_variables(&mut self, pattern: u32, is_empty: bool) {
        let is_first_use =
            tree(pattern).kind == Node::PatternName && tree(pattern).other == pattern;
        if is_first_use {
            let type_id = self.concrete_type(type_of_variable(pattern));
            let frame_place = self.reserve_for_type(type_id);
            self.set_variable_place(pattern, frame_place);
            let needs_a_flag = is_empty && needs_drop(type_id);
            if needs_a_flag {
                // Like a value that is moved
                let place = new_place(false, frame_place, type_id);
                let path = self.drop_with_scope(pattern, &place, Role::Variable);
                let flag = self.path_with_number(path).flag;
                self.write_number_at(flag, MOVED, 1);
            }
        }
        if tree(pattern).kind == Node::PatternOr {
            // write_or_pattern gives a new place to the number of the side that matched
            self.forget_place(pattern);
        }
        let mut current = tree(pattern).first;
        while current != 0 {
            if is_pattern(tree(current).kind) {
                self.make_variables(current, is_empty);
            }
            current = tree(current).next;
        }
    }
}
