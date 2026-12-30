// Copyright (C) 2026 Eugenio BAYE

// Code for match and for the patterns
//
// write_pattern(pattern, slot, other) tests the value in slot and writes the variables of the
// pattern. If the value does not match, the code jumps to the label "other". In a let, "other"
// is 0 because the value always matches.

// If the program must know which side of A | B matched, to drop the parts that did not move
unsafe fn has_side_to_drop(place: &Slot) -> bool {
    return place.path != 0 && needs_drop(place.type_id);
}

// By A | B pattern: the number of the only side to test now, from 1, or ALL_SIDES
static mut SIDES: *mut u32 = 0 as *mut u32;
const ALL_SIDES: u32 = 0;

unsafe fn side_to_test(pattern_tree: u32) -> u32 {
    return *SIDES.add(pattern_tree as usize);
}

unsafe fn set_side_to_test(pattern_tree: u32, value: u32) {
    *SIDES.add(pattern_tree as usize) = value;
}

unsafe fn has_name(pattern: u32) -> bool {
    if tree(pattern).kind == Node::PatternName {
        return true;
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_name_inside = is_pattern(tree(current).kind) && has_name(current);
        if has_name_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

// If the variables of a pattern can have different values with the sides of A | B
unsafe fn has_choice(pattern: u32) -> bool {
    if tree(pattern).kind == Node::PatternOr {
        return has_name(pattern);
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_choice_inside = is_pattern(tree(current).kind) && has_choice(current);
        if has_choice_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

unsafe fn start_choices(pattern: u32, side: u32) {
    let must_note_side = tree(pattern).kind == Node::PatternOr && has_name(pattern);
    if must_note_side {
        set_side_to_test(pattern, side);
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        if is_pattern(tree(current).kind) {
            start_choices(current, side);
        }
        current = tree(current).next;
    }
}

// Go to the next choice of sides, like a counter where each A | B is a digit and the last
// one changes first. False after the last choice
unsafe fn next_choice(pattern: u32) -> bool {
    if next_choice_in(tree(pattern).first) {
        return true;
    }
    let side = SIDES.add(pattern as usize);
    if *side == ALL_SIDES {
        return false;
    }
    if *side < children_count(pattern) {
        *side += 1;
        return true;
    }
    *side = 1;
    return false;
}

unsafe fn next_choice_in(first: u32) -> bool {
    if first == 0 {
        return false;
    }
    return next_choice_in(tree(first).next) || is_pattern(tree(first).kind) && next_choice(first);
}

unsafe fn condition_has_let(condition: u32) -> bool {
    let node = tree(condition);
    if node.kind == Node::LetCondition {
        return true;
    }
    if node.kind == Node::Paren {
        return condition_has_let(node.first);
    }
    let is_and = node.kind == Node::Binary && node.value == operator_made_of(b'&', b'&', 0);
    return is_and
        && (condition_has_let(node.first) || condition_has_let(child(condition, RIGHT_VALUE)));
}

// A | B if let c = d: each choice has its own c, so it needs its own copy of the arm
unsafe fn needs_an_arm_for_each_choice(arm: u32) -> bool {
    return has_choice(tree(arm).first) && condition_has_let(child(arm, ARM_CONDITION));
}

impl Builder {
    // Go to next if the value is not for this arm. In A | B if c, the condition is tested
    // again with B if it is false with A
    unsafe fn arm_test(&mut self, arm: u32, slot: &Slot, next: u32) {
        let pattern = tree(arm).first;
        let guard = child(arm, ARM_CONDITION);
        let has_guard = tree(guard).kind != Node::Nothing;
        let is_simple = !has_guard || !has_choice(pattern) || needs_an_arm_for_each_choice(arm);
        if is_simple {
            self.write_pattern(pattern, slot, next);
            if has_guard {
                self.write_condition(guard, next);
            }
            return;
        }
        // The variables have the same place for all the choices
        self.make_variables(pattern, false);
        let good = self.new_label();
        start_choices(pattern, 1);
        loop {
            let wrong = self.new_label();
            self.has_variables = true;
            self.write_pattern(pattern, slot, wrong);
            self.has_variables = false;
            self.write_condition(guard, wrong);
            self.write_jump(good);
            self.place_label(wrong);
            if !next_choice(pattern) {
                break;
            }
        }
        start_choices(pattern, ALL_SIDES);
        self.write_jump(next);
        self.place_label(good);
    }

    // If the code after start can go to this label
    unsafe fn has_jump_to(&self, label: u32, start: usize) -> bool {
        let mut i = start;
        while i < self.count {
            let instruction = &*self.code.add(i);
            let is_jump = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
            let goes_to_label = is_jump && instruction.target == label;
            if goes_to_label {
                return true;
            }
            i += 1;
        }
        return false;
    }

    // Returns the new label of the end of the match
    unsafe fn write_arm(
        &mut self,
        arm: u32,
        slot: &Slot,
        next: u32,
        target_place: u32,
        end: u32,
    ) -> u32 {
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.arm_test(arm, slot, next);
        self.bind_pattern(tree(arm).first, slot);
        let has_value = tree(child(arm, ARM_VALUE)).kind != Node::Nothing;
        if has_value {
            self.write_value(child(arm, ARM_VALUE), target_place);
        }
        let new_end = self.end_branch(mark, end);
        self.depths = outside;
        return new_end;
    }

    unsafe fn write_match(&mut self, value_tree: u32, target_place: u32) {
        let first = tree(value_tree).first;
        let mut arm = tree(first).next;
        let mut is_mut = false;
        while arm != 0 {
            let has_mut_binding = pattern_changes(tree(arm).first);
            if has_mut_binding {
                is_mut = true;
            }
            arm = tree(arm).next;
        }
        let slot = self.changed_place(first, is_mut);
        // The place of the value stays until the end of the statement
        let top = self.top;
        let mut end = self.new_label();
        arm = tree(first).next;
        let mut is_new_arm = true;
        while arm != 0 {
            let pattern = tree(arm).first;
            let has_copies = needs_an_arm_for_each_choice(arm);
            let starts_copies = has_copies && is_new_arm;
            if starts_copies {
                start_choices(pattern, 1);
            }
            let before = self.top;
            let next = self.new_label();
            let mark = self.owned_count;
            let start = self.count;
            end = self.write_arm(arm, &slot, next, target_place, end);
            let always_matches = !self.has_jump_to(next, start);
            if always_matches {
                start_choices(pattern, ALL_SIDES);
                // The next arms are never used
                self.place_label(end);
                self.free_frame_after(top);
                return;
            }
            self.place_label(next);
            self.mark_as_absent(mark);
            self.free_frame_after(before);
            is_new_arm = !has_copies || !next_choice(pattern);
            if is_new_arm {
                start_choices(pattern, ALL_SIDES);
                arm = tree(arm).next;
            }
        }
        self.stop_here(b"no arm of match for this value");
        self.place_label(end);
        self.free_frame_after(top);
    }

    // Patterns

    // Jump to other if the variant is not this one
    unsafe fn test_variant(&mut self, slot: &Slot, variant: u32, other: u32) {
        let own_layout = layout_of(slot.type_id);
        let always_matches = other == 0 || self.is_binding;
        if always_matches {
            return;
        }
        if own_layout.tag_size == 0 {
            // Only one variant can exist
            let is_other_variant =
                own_layout.data_variant != NO_VARIANT && own_layout.data_variant != variant;
            if is_other_variant {
                self.write_jump(other);
            }
            return;
        }
        let tag = slot_at(
            slot,
            own_layout.tag_offset as u32,
            size_type(own_layout.tag_size),
        );
        let size = own_layout.tag_size;
        let frame_place = self.reserve_for_type(tag.type_id);
        self.write_load(&tag, frame_place);
        let answer_place = self.reserve_in_frame(1, 1);
        let expected = self.reserve_in_frame(size, size);
        let has_other_tag = own_layout.data_variant != NO_VARIANT
            && own_layout.data_variant != variant
            && variant - own_layout.tag_variant >= own_layout.tag_count;
        if has_other_tag {
            self.write_jump(other);
            return;
        }
        if own_layout.data_variant != variant {
            self.write_number_at(expected, tag_of(slot.type_id, variant), size);
            self.emit_instruction(Op::Equal, size, 0, answer_place, frame_place, expected);
        } else {
            // All the values but the ones of the other variants
            self.write_number_at(expected, own_layout.first_tag, size);
            self.emit_instruction(Op::Sub, size, 0, frame_place, frame_place, expected);
            self.write_number_at(expected, own_layout.tag_count as u64, size);
            self.emit_instruction(Op::LessEqual, size, 0, answer_place, expected, frame_place);
        }
        self.jump_if_zero(answer_place, other);
    }

    // Test a pattern and give a value to its variables. It always matches if other is 0
    unsafe fn write_pattern(&mut self, pattern: u32, given: &Slot, other: u32) {
        let node = tree(pattern);
        let mut place = Slot {
            is_address: given.is_address,
            frame_place: given.frame_place,
            offset: given.offset,
            extra: given.extra,
            type_id: given.type_id,
            path: given.path,
            is_virtual: given.is_virtual,
        };
        let mut derefs = derefs_count_of(pattern);
        let is_mut = derefs > 0 && pattern_mode(pattern) == BY_MUT;
        while derefs > 0 {
            place = self.pointed_place(&place, is_mut);
            derefs -= 1;
        }
        match node.kind {
            Node::PatternName => self.write_name_pattern(pattern, other, &place),
            Node::PatternParen => self.write_pattern(node.first, &place, other),
            Node::PatternAny | Node::PatternRest | Node::PatternNever => {}
            Node::PatternOr if self.is_binding => self.bind_sides(pattern, &place),
            Node::PatternPath | Node::PatternValue | Node::PatternRange if self.is_binding => {}
            Node::PatternOr => self.write_or_pattern(pattern, other, &place),
            Node::PatternReference | Node::PatternBox => {
                let inside = self.pointed_place(&place, false);
                self.write_pattern(node.first, &inside, other);
            }
            Node::PatternTuple => self.pattern_list(pattern, &place, 0, node.first, other),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.write_variant_pattern(pattern, other, &place)
            }
            Node::PatternPath => self.write_path_pattern(pattern, other, &place),
            Node::PatternValue => self.write_value_pattern(pattern, other, &place),
            Node::PatternRange => self.write_range_pattern(pattern, other, &place),
            Node::PatternSlice => self.pattern_slice(pattern, &place, other),
            _ => self.fail(pattern, b"this pattern is not done"),
        }
    }

    // Copy the value to the variable, or its address with ref
    unsafe fn write_name_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let borrow = borrow_type_of(pattern);
        let variable = node.other;
        if self.is_binding {
            if tree(node.first).kind != Node::Nothing {
                self.write_pattern(node.first, place, 0);
            }
            if borrow != 0 {
                return;
            }
            self.move_matched(place);
            if variable == pattern {
                let own = new_place(
                    false,
                    *self.variables.add(pattern as usize) - 1,
                    place.type_id,
                );
                self.drop_with_scope(pattern, &own, Role::Variable);
            }
            return;
        }
        let mut frame_place = *self.variables.add(variable as usize);
        let is_own_variable = frame_place == 0 || variable == pattern && !self.has_variables;
        if is_own_variable {
            let type_id = self.concrete_type(type_of_variable(variable));
            frame_place = self.reserve_for_type(type_id) + 1;
            self.set_variable_place(variable, frame_place - 1);
        }
        if tree(node.first).kind != Node::Nothing {
            self.write_pattern(node.first, place, other);
        }
        if borrow != 0 {
            self.write_address(place, frame_place - 1);
        } else {
            self.write_load(place, frame_place - 1);
        }
    }

    // Try each side of A | B, or only the chosen one
    unsafe fn write_or_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let first = tree(pattern).first;
        if !self.has_variables {
            self.make_variables(first, false);
        }
        let must_note_side = has_side_to_drop(place);
        let mut side_place = *self.variables.add(pattern as usize);
        let needs_place = must_note_side && (side_place == 0 || !self.has_variables);
        if needs_place {
            side_place = self.reserve_in_frame(4, 4) + 1;
            self.set_variable_place(pattern, side_place - 1);
        }
        let chosen = side_to_test(pattern);
        let done = self.new_label();
        let mut number: u32 = 0;
        let mut current = first;
        while current != 0 {
            number += 1;
            let is_chosen = chosen == ALL_SIDES || chosen == number;
            let is_last = chosen != ALL_SIDES || tree(current).next == 0;
            if is_chosen {
                let next = if is_last { other } else { self.new_label() };
                self.write_pattern(current, place, next);
                if must_note_side {
                    self.write_number_at(side_place - 1, number as u64, 4);
                }
                if !is_last {
                    self.write_jump(done);
                    self.place_label(next);
                }
            }
            current = tree(current).next;
        }
        self.place_label(done);
    }

    // Only the side of A | B that matched moves its parts
    unsafe fn bind_sides(&mut self, pattern: u32, place: &Slot) {
        let first = tree(pattern).first;
        if !has_side_to_drop(place) {
            self.bind_all(first, place);
            return;
        }
        let outside = self.matched;
        let side = *self.variables.add(pattern as usize) - 1;
        let mut number: u64 = 1;
        let mut current = first;
        while current != 0 {
            let this_side = self.reserve_in_frame(4, 4);
            let match_answer_place = self.reserve_in_frame(1, 1);
            let end = self.new_label();
            self.write_number_at(match_answer_place, 0, 1);
            if outside != NO_PLACE {
                self.jump_if_zero(outside, end);
            }
            self.write_number_at(this_side, number, 4);
            self.emit_instruction(Op::Equal, 4, 0, match_answer_place, side, this_side);
            self.place_label(end);
            self.matched = match_answer_place;
            self.write_pattern(current, place, 0);
            number += 1;
            current = tree(current).next;
        }
        self.matched = outside;
    }

    // Move a part to a variable, if its side of A | B matched
    unsafe fn move_matched(&mut self, place: &Slot) {
        if self.matched == NO_PLACE {
            self.move_out(place);
            return;
        }
        let end = self.new_label();
        self.jump_if_zero(self.matched, end);
        self.move_out(place);
        self.place_label(end);
    }

    unsafe fn write_variant_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let fields = used_by_tree(pattern);
        let variant = variant_number(place.type_id, fields);
        self.test_variant(place, variant, other);
        if node.kind == Node::PatternTupleStruct {
            self.pattern_list(pattern, place, variant, tree(node.first).next, other);
            return;
        }
        let mut current = tree(node.first).next;
        while current != 0 {
            if tree(current).kind == Node::PatternField {
                let number = field_place_number(fields, tree(current).value);
                let inside = self.field_place(place, variant, number);
                self.write_pattern(tree(current).first, &inside, other);
            }
            current = tree(current).next;
        }
    }

    unsafe fn write_path_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let used = self.concrete_type(used_by_tree(pattern));
        if type_(used).detail == 1 {
            let variant = variant_number(place.type_id, fields_of(type_(used).subject));
            self.test_variant(place, variant, other);
            return;
        }
        let frame_place = self.reserve_for_type(place.type_id);
        self.use_item(used, frame_place, place.type_id);
        self.test_equal(place, frame_place, other);
    }

    unsafe fn write_value_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let type_id = self.type_after_changes(node.first);
        let frame_place = self.new_value(node.first);
        let has_other_target = type_(type_id).kind == TypeKind::Reference
            && type_(place.type_id).kind == TypeKind::Reference
            && type_part(type_id, INSIDE_TYPE) != type_part(place.type_id, INSIDE_TYPE);
        if has_other_target {
            // b"text" for a slice
            let own = self.reserve_for_type(place.type_id);
            self.write_changed_value(frame_place, type_id, own, place.type_id);
            self.test_equal(place, own, other);
        } else {
            self.test_equal(place, frame_place, other);
        }
    }

    unsafe fn write_range_pattern(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let value = self.reserve_for_type(place.type_id);
        self.write_load(place, value);
        let answer_place = self.reserve_in_frame(1, 1);
        let size = layout_of(place.type_id).size;
        let flag = flag_of(place.type_id);
        if tree(node.first).kind != Node::Nothing {
            let frame_place = self.new_value(node.first);
            self.emit_instruction(Op::LessEqual, size, flag, answer_place, frame_place, value);
            self.jump_if_zero(answer_place, other);
        }
        let last = child(pattern, RANGE_LAST);
        if tree(last).kind != Node::Nothing {
            let frame_place = self.new_value(last);
            let comparison = if node.value == TWO_DOTS {
                Op::Less
            } else {
                Op::LessEqual
            };
            self.emit_instruction(comparison, size, flag, answer_place, value, frame_place);
            self.jump_if_zero(answer_place, other);
        }
    }

    // Only one of the patterns matches, but the other ones move other parts
    unsafe fn bind_all(&mut self, first: u32, place: &Slot) {
        let mut current = first;
        while current != 0 {
            self.write_pattern(current, place, 0);
            current = tree(current).next;
        }
    }

    unsafe fn test_equal(&mut self, slot: &Slot, frame_place: u32, other: u32) {
        let answer_place = self.reserve_in_frame(1, 1);
        if is_simple_number(slot.type_id) {
            let value = self.reserve_for_type(slot.type_id);
            self.write_load(slot, value);
            self.emit_instruction(
                Op::Equal,
                layout_of(slot.type_id).size,
                flag_of(slot.type_id),
                answer_place,
                value,
                frame_place,
            );
        } else {
            let second = new_place(false, frame_place, slot.type_id);
            self.write_compare(operator_made_of(b'=', b'=', 0), slot, &second, answer_place);
        }
        if other != 0 {
            self.jump_if_zero(answer_place, other);
        }
    }

    // Patterns for the fields in their order, with .. somewhere
    unsafe fn pattern_list(
        &mut self,
        pattern: u32,
        place: &Slot,
        variant: u32,
        first: u32,
        other: u32,
    ) {
        let total = shape_of(place.type_id, variant).count;
        let count = patterns_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                let inside = self.field_place(place, variant, index);
                self.write_pattern(current, &inside, other);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // Go to other if the slice has the wrong length for count items
    unsafe fn check_slice_length(&mut self, length: u32, count: u64, has_rest: bool, other: u32) {
        let expected = self.new_number(count);
        let answer_place = self.reserve_in_frame(1, 1);
        let comparison = if has_rest { Op::LessEqual } else { Op::Equal };
        self.emit_instruction(comparison, 8, 0, answer_place, expected, length);
        self.jump_if_zero(answer_place, other);
    }

    // The place of the item length - distance
    unsafe fn slot_from_end(&mut self, place: &Slot, one: u32, length: u32, distance: u64) -> Slot {
        let index = self.new_number(distance);
        self.emit_instruction(Op::Sub, 8, 0, index, length, index);
        let start = slot_at(place, 0, one);
        return self.element(&start, one, index);
    }

    // [a, b, .., c]: the items after .. are counted from the end
    unsafe fn pattern_slice(&mut self, pattern: u32, place: &Slot, other: u32) {
        let first = tree(pattern).first;
        let count = patterns_count(first) as u64;
        if self.is_binding {
            if type_(place.type_id).kind == TypeKind::Array {
                self.bind_array(first, place, count as u32);
            }
            return;
        }
        let one = type_part(place.type_id, INSIDE_TYPE);
        let size = layout_of(one).size as u32;
        let is_slice = type_(place.type_id).kind == TypeKind::Slice;
        let length = if is_slice {
            place.extra
        } else {
            self.new_number(constant_number(type_part(place.type_id, ARRAY_COUNT)))
        };
        let checks_length = is_slice && other != 0;
        if checks_length {
            self.check_slice_length(length, count, has_rest(first), other);
        }
        let mut number: u32 = 0;
        let mut is_after = false;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                // The part between, that has length - count values
                is_after = true;
                if tree(current).kind == Node::PatternName {
                    self.pattern_rest(current, place, number * size, count);
                }
            } else {
                let inside = if is_after {
                    self.slot_from_end(place, one, length, count - number as u64)
                } else {
                    slot_at(place, number * size, one)
                };
                self.write_pattern(current, &inside, other);
                number += 1;
            }
            current = tree(current).next;
        }
    }

    // rest in [a, rest @ ..] takes the items from first to end, if it is not a reference
    unsafe fn bind_rest(&mut self, pattern: u32, place: &Slot, first: u32, end: u32) {
        let is_moved = tree(pattern).kind == Node::PatternName && borrow_type_of(pattern) == 0;
        if !is_moved {
            return;
        }
        let mut index = first;
        while index < end {
            let one = self.array_part(place, index);
            self.move_matched(&one);
            index += 1;
        }
        let type_id = self.concrete_type(type_of_variable(pattern));
        let own = new_place(false, *self.variables.add(pattern as usize) - 1, type_id);
        self.drop_with_scope(pattern, &own, Role::Variable);
    }

    unsafe fn bind_array(&mut self, first: u32, place: &Slot, count: u32) {
        let total = constant_number(type_part(place.type_id, ARRAY_COUNT)) as u32;
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                let end = total - (count - index);
                self.bind_rest(current, place, index, end);
                index = end;
            } else {
                let one = self.array_part(place, index);
                self.write_pattern(current, &one, 0);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // name @ .. in a slice or an array
    unsafe fn pattern_rest(&mut self, elements: u32, place: &Slot, offset: u32, count: u64) {
        let variable_type = type_of_variable(tree(elements).other);
        let type_id = self.concrete_type(variable_type);
        let mut inside = slot_at(place, offset, type_id);
        if borrow_type_of(elements) != 0 {
            inside.type_id = type_part(type_id, INSIDE_TYPE);
        }
        if type_(place.type_id).kind == TypeKind::Slice {
            let length = self.new_number(count);
            self.emit_instruction(Op::Sub, 8, 0, length, place.extra, length);
            inside.extra = length;
        }
        let frame_place = self.reserve_for_type(type_id);
        self.set_variable_place(tree(elements).other, frame_place);
        if borrow_type_of(elements) != 0 {
            self.write_address(&inside, frame_place);
        } else {
            self.write_load(&inside, frame_place);
        }
    }
}
