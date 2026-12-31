// Copyright (C) 2026 Eugenio BAYE

// Code for match and for the patterns
//
// "match x { Some(n) => n, None => 0 }" becomes:
//
//     if x is not Some, go to A
//     n = the field of x
//     result = n, go to B
//     A: if x is not None, go to C
//     result = 0, go to B
//     C: stop, no arm matches
//     B:
//
// write_pattern makes the tests and gives their values to the variables. Its label no_match is the
// place to go to when the value does not match. It is ALWAYS_MATCHES in a let.
//
// Then bind_pattern reads the pattern again, with is_binding. This time there is no test: it only
// notes which parts of the value moved to a variable, because they must not be dropped twice.

const ALWAYS_MATCHES: u32 = 0;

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

// If an arm has a pattern like Some(ref mut n), that can change the value
unsafe fn has_arm_that_changes(first_arm: u32) -> bool {
    let mut arm = first_arm;
    while arm != 0 {
        if pattern_changes(tree(arm).first) {
            return true;
        }
        arm = tree(arm).next;
    }
    return false;
}

impl Builder {
    // Go to next if the value is not for this arm. In A | B if c, the condition is tested
    // again with B if it is false with A
    unsafe fn test_arm(&mut self, arm: u32, slot: &Slot, next: u32) {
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
            let goes_to_label = is_jump(instruction.op) && instruction.target == label;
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
        self.test_arm(arm, slot, next);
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
        let first_arm = tree(first).next;
        let is_mut = has_arm_that_changes(first_arm);
        let slot = self.changed_place(first, is_mut);
        // The place of the value stays until the end of the statement
        let top = self.top;
        let mut end = self.new_label();
        let mut arm = first_arm;
        let mut is_new_arm = true;
        while arm != 0 {
            let pattern = tree(arm).first;
            let has_copies = needs_an_arm_for_each_choice(arm);
            let starts_copies = has_copies && is_new_arm;
            if starts_copies {
                start_choices(pattern, 1);
            }
            let top_before_arm = self.top;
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
            self.free_frame_after(top_before_arm);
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

    // Go to no_match if the value has another variant
    unsafe fn test_variant(&mut self, slot: &Slot, variant: u32, no_match: u32) {
        let own_layout = layout_of(slot.type_id);
        let needs_no_test = no_match == ALWAYS_MATCHES || self.is_binding;
        if needs_no_test {
            return;
        }
        let is_data_variant = own_layout.data_variant == variant;
        let has_data_variant = own_layout.data_variant != NO_VARIANT;
        if own_layout.tag_size == 0 {
            // Only one variant can exist
            let is_other_variant = has_data_variant && !is_data_variant;
            if is_other_variant {
                self.write_jump(no_match);
            }
            return;
        }
        let size = own_layout.tag_size;
        let tag_type = size_type(size);
        let tag = slot_at(slot, own_layout.tag_offset as u32, tag_type);
        let tag_place = self.reserve_for_type(tag_type);
        self.write_load(&tag, tag_place);
        let answer_place = self.reserve_in_frame(1, 1);
        let expected = self.reserve_in_frame(size, size);
        if is_data_variant {
            // In Option<&u8>, the address 0 is None and all the others are Some. So the test of
            // Some is: tag - first tag of the other variants >= number of the other variants
            self.write_number_at(expected, own_layout.first_tag, size);
            self.emit_instruction(Op::Sub, size, 0, tag_place, tag_place, expected);
            self.write_number_at(expected, own_layout.tag_count as u64, size);
            self.emit_instruction(Op::LessEqual, size, 0, answer_place, expected, tag_place);
            self.jump_if_zero(answer_place, no_match);
            return;
        }
        let can_exist =
            !has_data_variant || variant - own_layout.tag_variant < own_layout.tag_count;
        if !can_exist {
            self.write_jump(no_match);
            return;
        }
        self.write_number_at(expected, tag_of(slot.type_id, variant), size);
        self.emit_instruction(Op::Equal, size, 0, answer_place, tag_place, expected);
        self.jump_if_zero(answer_place, no_match);
    }

    /// Tests a pattern and gives a value to its variables.
    ///
    /// For `Some(n)`, the code goes to `no_match` if the value is not `Some`. Then it copies the
    /// field to `n`.
    unsafe fn write_pattern(&mut self, pattern: u32, given: &Slot, no_match: u32) {
        let node = tree(pattern);
        let mut place = *given;
        let mut derefs = derefs_count_of(pattern);
        let is_mut = derefs > 0 && pattern_mode(pattern) == BY_MUT;
        while derefs > 0 {
            place = self.pointed_place(&place, is_mut);
            derefs -= 1;
        }
        match node.kind {
            Node::PatternName if self.is_binding => self.bind_name(pattern, &place),
            Node::PatternName => self.write_name_pattern(pattern, no_match, &place),
            Node::PatternParen => self.write_pattern(node.first, &place, no_match),
            Node::PatternAny | Node::PatternRest | Node::PatternNever => {}
            Node::PatternOr if self.is_binding => self.bind_sides(pattern, &place),
            Node::PatternPath | Node::PatternValue | Node::PatternRange if self.is_binding => {}
            Node::PatternOr => self.write_or_pattern(pattern, no_match, &place),
            Node::PatternReference | Node::PatternBox => {
                let inside = self.pointed_place(&place, false);
                self.write_pattern(node.first, &inside, no_match);
            }
            Node::PatternTuple => self.pattern_list(pattern, &place, 0, node.first, no_match),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.write_variant_pattern(pattern, no_match, &place)
            }
            Node::PatternPath => self.write_path_pattern(pattern, no_match, &place),
            Node::PatternValue => self.write_value_pattern(pattern, no_match, &place),
            Node::PatternRange => self.write_range_pattern(pattern, no_match, &place),
            Node::PatternSlice => self.pattern_slice(pattern, &place, no_match),
            _ => self.fail(pattern, b"this pattern is not done"),
        }
    }

    // The value moved to the variable, so the variable drops it. With ref, nothing moves
    unsafe fn bind_name(&mut self, pattern: u32, place: &Slot) {
        let inside = tree(pattern).first;
        if tree(inside).kind != Node::Nothing {
            self.write_pattern(inside, place, ALWAYS_MATCHES);
        }
        let is_reference = borrow_type_of(pattern) != 0;
        if is_reference {
            return;
        }
        self.move_matched(place);
        let is_first_use = tree(pattern).other == pattern;
        if is_first_use {
            let variable = new_place(false, self.place_of_variable(pattern), place.type_id);
            self.drop_with_scope(pattern, &variable, Role::Variable);
        }
    }

    // Copy the value to the variable, or its address with ref
    unsafe fn write_name_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
        let node = tree(pattern);
        let variable = node.other;
        let mut frame_place = self.place_of_variable(variable);
        // In A(n) | B(n), the second n uses the place of the first one
        let is_first_use = variable == pattern && !self.has_variables;
        let needs_place = frame_place == NO_PLACE || is_first_use;
        if needs_place {
            let type_id = self.concrete_type(type_of_variable(variable));
            frame_place = self.reserve_for_type(type_id);
            self.set_variable_place(variable, frame_place);
        }
        if tree(node.first).kind != Node::Nothing {
            self.write_pattern(node.first, place, no_match);
        }
        let is_reference = borrow_type_of(pattern) != 0;
        if is_reference {
            self.write_address(place, frame_place);
        } else {
            self.write_load(place, frame_place);
        }
    }

    // Try each side of A | B, or only the chosen one
    unsafe fn write_or_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
        let first = tree(pattern).first;
        if !self.has_variables {
            self.make_variables(first, false);
        }
        let must_note_side = has_side_to_drop(place);
        let mut side_place = self.place_of_variable(pattern);
        let needs_place = must_note_side && (side_place == NO_PLACE || !self.has_variables);
        if needs_place {
            side_place = self.reserve_in_frame(4, 4);
            self.set_variable_place(pattern, side_place);
        }
        let only_side = side_to_test(pattern);
        let done = self.new_label();
        let mut number: u32 = 0;
        let mut current = first;
        while current != 0 {
            number += 1;
            let is_tested = only_side == ALL_SIDES || only_side == number;
            let is_last = only_side != ALL_SIDES || tree(current).next == 0;
            if is_tested {
                let next = if is_last { no_match } else { self.new_label() };
                self.write_pattern(current, place, next);
                if must_note_side {
                    self.write_number_at(side_place, number as u64, 4);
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
        let old_matched = self.matched;
        let side = self.place_of_variable(pattern);
        let mut number: u64 = 1;
        let mut current = first;
        while current != 0 {
            let this_number = self.reserve_in_frame(4, 4);
            let is_this_side = self.reserve_in_frame(1, 1);
            let end = self.new_label();
            self.write_number_at(is_this_side, 0, 1);
            if old_matched != NO_PLACE {
                self.jump_if_zero(old_matched, end);
            }
            self.write_number_at(this_number, number, 4);
            self.emit_instruction(Op::Equal, 4, 0, is_this_side, side, this_number);
            self.place_label(end);
            self.matched = is_this_side;
            self.write_pattern(current, place, ALWAYS_MATCHES);
            number += 1;
            current = tree(current).next;
        }
        self.matched = old_matched;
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

    unsafe fn write_variant_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
        let node = tree(pattern);
        let fields = used_by_tree(pattern);
        let variant = variant_number(place.type_id, fields);
        self.test_variant(place, variant, no_match);
        if node.kind == Node::PatternTupleStruct {
            self.pattern_list(pattern, place, variant, tree(node.first).next, no_match);
            return;
        }
        let mut current = tree(node.first).next;
        while current != 0 {
            if tree(current).kind == Node::PatternField {
                let number = field_place_number(fields, tree(current).value);
                let inside = self.field_place(place, variant, number);
                self.write_pattern(tree(current).first, &inside, no_match);
            }
            current = tree(current).next;
        }
    }

    unsafe fn write_path_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
        let used = self.concrete_type(used_by_tree(pattern));
        if is_constructor(type_(used)) {
            let variant = variant_number(place.type_id, fields_of(type_(used).subject));
            self.test_variant(place, variant, no_match);
            return;
        }
        let frame_place = self.reserve_for_type(place.type_id);
        self.use_item(used, frame_place, place.type_id);
        self.test_equal(place, frame_place, no_match);
    }

    unsafe fn write_value_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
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
            self.test_equal(place, own, no_match);
        } else {
            self.test_equal(place, frame_place, no_match);
        }
    }

    unsafe fn write_range_pattern(&mut self, pattern: u32, no_match: u32, place: &Slot) {
        let node = tree(pattern);
        let value = self.reserve_for_type(place.type_id);
        self.write_load(place, value);
        let answer_place = self.reserve_in_frame(1, 1);
        let size = layout_of(place.type_id).size;
        let flag = flag_of(place.type_id);
        if tree(node.first).kind != Node::Nothing {
            let smallest = self.new_value(node.first);
            self.emit_instruction(Op::LessEqual, size, flag, answer_place, smallest, value);
            self.jump_if_zero(answer_place, no_match);
        }
        let last = child(pattern, RANGE_LAST);
        if tree(last).kind != Node::Nothing {
            let largest = self.new_value(last);
            let comparison = if node.value == TWO_DOTS {
                Op::Less
            } else {
                Op::LessEqual
            };
            self.emit_instruction(comparison, size, flag, answer_place, value, largest);
            self.jump_if_zero(answer_place, no_match);
        }
    }

    // Only one of the patterns matches, but the other ones move other parts
    unsafe fn bind_all(&mut self, first: u32, place: &Slot) {
        let mut current = first;
        while current != 0 {
            self.write_pattern(current, place, ALWAYS_MATCHES);
            current = tree(current).next;
        }
    }

    unsafe fn test_equal(&mut self, slot: &Slot, frame_place: u32, no_match: u32) {
        let answer_place = self.reserve_in_frame(1, 1);
        if is_simple_number(slot.type_id) {
            let value = self.reserve_for_type(slot.type_id);
            self.write_load(slot, value);
            let size = layout_of(slot.type_id).size;
            let flag = flag_of(slot.type_id);
            self.emit_instruction(Op::Equal, size, flag, answer_place, value, frame_place);
        } else {
            let expected = new_place(false, frame_place, slot.type_id);
            let equal = operator_made_of(b'=', b'=', 0);
            self.write_compare(equal, slot, &expected, answer_place);
        }
        if no_match != ALWAYS_MATCHES {
            self.jump_if_zero(answer_place, no_match);
        }
    }

    // Patterns for the fields in their order, with .. somewhere
    unsafe fn pattern_list(
        &mut self,
        pattern: u32,
        place: &Slot,
        variant: u32,
        first: u32,
        no_match: u32,
    ) {
        let total = shape_of(place.type_id, variant).count;
        let count = patterns_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                // In (a, .., z), z is the last field
                index = total - (count - index);
            } else {
                let inside = self.field_place(place, variant, index);
                self.write_pattern(current, &inside, no_match);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // Go to no_match if the slice has the wrong length for count items
    unsafe fn check_slice_length(
        &mut self,
        length: u32,
        count: u64,
        has_rest: bool,
        no_match: u32,
    ) {
        let expected = self.new_number(count);
        let answer_place = self.reserve_in_frame(1, 1);
        let comparison = if has_rest { Op::LessEqual } else { Op::Equal };
        self.emit_instruction(comparison, 8, 0, answer_place, expected, length);
        self.jump_if_zero(answer_place, no_match);
    }

    // The place of the item length - distance
    unsafe fn slot_from_end(
        &mut self,
        place: &Slot,
        item_type: u32,
        length: u32,
        distance: u64,
    ) -> Slot {
        let index = self.new_number(distance);
        self.emit_instruction(Op::Sub, 8, 0, index, length, index);
        let start = slot_at(place, 0, item_type);
        return self.element(&start, item_type, index);
    }

    // [a, b, .., c]: the items after .. are counted from the end
    unsafe fn pattern_slice(&mut self, pattern: u32, place: &Slot, no_match: u32) {
        let first = tree(pattern).first;
        let count = patterns_count(first) as u64;
        if self.is_binding {
            if type_(place.type_id).kind == TypeKind::Array {
                self.bind_array(first, place, count as u32);
            }
            return;
        }
        let item_type = type_part(place.type_id, INSIDE_TYPE);
        let size = layout_of(item_type).size as u32;
        let is_slice = type_(place.type_id).kind == TypeKind::Slice;
        let length = if is_slice {
            place.extra
        } else {
            self.new_number(constant_number(type_part(place.type_id, ARRAY_COUNT)))
        };
        let checks_length = is_slice && no_match != ALWAYS_MATCHES;
        if checks_length {
            self.check_slice_length(length, count, has_rest(first), no_match);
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
                    self.slot_from_end(place, item_type, length, count - number as u64)
                } else {
                    slot_at(place, number * size, item_type)
                };
                self.write_pattern(current, &inside, no_match);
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
            let item = self.array_part(place, index);
            self.move_matched(&item);
            index += 1;
        }
        let type_id = self.concrete_type(type_of_variable(pattern));
        let variable = new_place(false, self.place_of_variable(pattern), type_id);
        self.drop_with_scope(pattern, &variable, Role::Variable);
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
                let item = self.array_part(place, index);
                self.write_pattern(current, &item, ALWAYS_MATCHES);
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
        let is_reference = borrow_type_of(elements) != 0;
        if is_reference {
            inside.type_id = type_part(type_id, INSIDE_TYPE);
        }
        if type_(place.type_id).kind == TypeKind::Slice {
            let length = self.new_number(count);
            self.emit_instruction(Op::Sub, 8, 0, length, place.extra, length);
            inside.extra = length;
        }
        let frame_place = self.reserve_for_type(type_id);
        self.set_variable_place(tree(elements).other, frame_place);
        if is_reference {
            self.write_address(&inside, frame_place);
        } else {
            self.write_load(&inside, frame_place);
        }
    }

    // Moves of a pattern that matches: its variables are now the owners
    unsafe fn bind_pattern(&mut self, pattern: u32, place: &Slot) {
        self.is_binding = true;
        self.write_pattern(pattern, place, 0);
        self.is_binding = false;
    }
}
