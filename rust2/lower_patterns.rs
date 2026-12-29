// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Code for match and for the patterns
//
// pattern_code(pattern, slot, other) tests the value in slot and writes the variables of the
// pattern. If the value does not match, the code jumps to the label "other". In a let, "other"
// is 0 because the value always matches.

// If the program must know which side of A | B matched, to drop the parts that did not move
unsafe fn has_side_to_drop(place: &Slot) -> bool {
    return place.path != 0 && needs_drop(place.kind);
}

// By A | B pattern: the number of the only side to test now, from 1, or ALL_SIDES
static mut SIDES: *mut u32 = 0 as *mut u32;
const ALL_SIDES: u32 = 0;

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
        *SIDES.add(pattern as usize) = side;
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
    let is_and = node.kind == Node::Binary && node.value == op(b'&', b'&', 0);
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
            self.pattern_code(pattern, slot, next);
            if has_guard {
                self.condition(guard, next);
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
            self.pattern_code(pattern, slot, wrong);
            self.has_variables = false;
            self.condition(guard, wrong);
            self.jump(good);
            self.label(wrong);
            if !next_choice(pattern) {
                break;
            }
        }
        start_choices(pattern, ALL_SIDES);
        self.jump(next);
        self.label(good);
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
    unsafe fn arm_code(&mut self, arm: u32, slot: &Slot, next: u32, to: u32, end: u32) -> u32 {
        let mark = self.owned_count;
        let outside = self.enter_scope();
        self.arm_test(arm, slot, next);
        self.bind(tree(arm).first, slot);
        let has_value = tree(child(arm, ARM_VALUE)).kind != Node::Nothing;
        if has_value {
            self.value(child(arm, ARM_VALUE), to);
        }
        let new_end = self.end_branch(mark, end);
        self.depths = outside;
        return new_end;
    }

    unsafe fn match_code(&mut self, v: u32, to: u32) {
        let first = tree(v).first;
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
            if has_copies && is_new_arm {
                start_choices(pattern, 1);
            }
            let before = self.top;
            let next = self.new_label();
            let mark = self.owned_count;
            let start = self.count;
            end = self.arm_code(arm, &slot, next, to, end);
            let always_matches = !self.has_jump_to(next, start);
            if always_matches {
                start_choices(pattern, ALL_SIDES);
                // The next arms are never used
                self.label(end);
                self.release(top);
                return;
            }
            self.label(next);
            self.mark_as_absent(mark);
            self.release(before);
            is_new_arm = !has_copies || !next_choice(pattern);
            if is_new_arm {
                start_choices(pattern, ALL_SIDES);
                arm = tree(arm).next;
            }
        }
        self.stop_here(b"no arm of match for this value");
        self.label(end);
        self.release(top);
    }

    // Patterns

    // Jump to other if the variant is not this one
    unsafe fn test_variant(&mut self, slot: &Slot, variant: u32, other: u32) {
        let own_layout = layout(slot.kind);
        let always_matches = other == 0 || self.is_binding;
        if always_matches {
            return;
        }
        if own_layout.tag_size == 0 {
            // Only one variant can exist
            let is_other_variant =
                own_layout.data_variant != NO_VARIANT && own_layout.data_variant != variant;
            if is_other_variant {
                self.jump(other);
            }
            return;
        }
        let tag = Slot {
            is_address: slot.is_address,
            at: slot.at,
            offset: slot.offset + own_layout.tag_offset as u32,
            extra: NO_PLACE,
            kind: size_type(own_layout.tag_size),
            path: 0,
            is_virtual: false,
        };
        let size = own_layout.tag_size;
        let at = self.temporary(tag.kind);
        self.load(&tag, at);
        let is_right = self.space(1, 1);
        let expected = self.space(size, size);
        let has_other_tag = own_layout.data_variant != NO_VARIANT
            && own_layout.data_variant != variant
            && variant - own_layout.tag_variant >= own_layout.tag_count;
        if has_other_tag {
            self.jump(other);
            return;
        }
        if own_layout.data_variant != variant {
            self.number(expected, tag_of(slot.kind, variant), size);
            self.emit(Op::Equal, size, 0, is_right, at, expected);
        } else {
            // All the values but the ones of the other variants
            self.number(expected, own_layout.first_tag, size);
            self.emit(Op::Sub, size, 0, at, at, expected);
            self.number(expected, own_layout.tag_count as u64, size);
            self.emit(Op::LessEqual, size, 0, is_right, expected, at);
        }
        self.jump_if_zero(is_right, other);
    }

    // Test a pattern and give a value to its variables. It always matches if other is 0
    unsafe fn pattern_code(&mut self, pattern: u32, given: &Slot, other: u32) {
        let node = tree(pattern);
        let mut place = Slot {
            is_address: given.is_address,
            at: given.at,
            offset: given.offset,
            extra: given.extra,
            kind: given.kind,
            path: given.path,
            is_virtual: given.is_virtual,
        };
        let mut derefs = *DEREFS.add(pattern as usize);
        let is_mut = derefs > 0 && pattern_mode(pattern) == BY_MUT;
        while derefs > 0 {
            place = self.behind(&place, is_mut);
            derefs -= 1;
        }
        match node.kind {
            Node::PatternName => self.name_pattern_code(pattern, other, &place),
            Node::PatternParen => self.pattern_code(node.first, &place, other),
            Node::PatternAny | Node::PatternRest | Node::PatternNever => {}
            Node::PatternOr if self.is_binding => self.bind_sides(pattern, &place),
            Node::PatternPath | Node::PatternValue | Node::PatternRange if self.is_binding => {}
            Node::PatternOr => self.or_pattern_code(pattern, other, &place),
            Node::PatternReference | Node::PatternBox => {
                let inside = self.behind(&place, false);
                self.pattern_code(node.first, &inside, other);
            }
            Node::PatternTuple => self.pattern_list(pattern, &place, 0, node.first, other),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.variant_pattern_code(pattern, other, &place)
            }
            Node::PatternPath => self.path_pattern_code(pattern, other, &place),
            Node::PatternValue => self.value_pattern_code(pattern, other, &place),
            Node::PatternRange => self.range_pattern_code(pattern, other, &place),
            Node::PatternSlice => self.pattern_slice(pattern, &place, other),
            _ => self.fail(pattern, b"this pattern is not done"),
        }
    }

    // Copy the value to the variable, or its address with ref
    unsafe fn name_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let borrow = *BORROW.add(pattern as usize);
        let variable = node.other;
        if self.is_binding {
            if tree(node.first).kind != Node::Nothing {
                self.pattern_code(node.first, place, 0);
            }
            if borrow != 0 {
                return;
            }
            self.move_matched(place);
            if variable == pattern {
                let own = new_place(false, *self.variables.add(pattern as usize) - 1, place.kind);
                self.own(pattern, &own, Role::Variable);
            }
            return;
        }
        let mut at = *self.variables.add(variable as usize);
        let is_own_variable = at == 0 || variable == pattern && !self.has_variables;
        if is_own_variable {
            let kind = self.concrete_type(*VARIABLE_TYPES.add(variable as usize));
            at = self.temporary(kind) + 1;
            self.set_variable_place(variable, at - 1);
        }
        if tree(node.first).kind != Node::Nothing {
            self.pattern_code(node.first, place, other);
        }
        if borrow != 0 {
            self.address(place, at - 1);
        } else {
            self.load(place, at - 1);
        }
    }

    // Try each side of A | B, or only the chosen one
    unsafe fn or_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let first = tree(pattern).first;
        if !self.has_variables {
            self.make_variables(first, false);
        }
        let must_note_side = has_side_to_drop(place);
        let mut side_place = *self.variables.add(pattern as usize);
        let needs_place = must_note_side && (side_place == 0 || !self.has_variables);
        if needs_place {
            side_place = self.space(4, 4) + 1;
            self.set_variable_place(pattern, side_place - 1);
        }
        let chosen = *SIDES.add(pattern as usize);
        let done = self.new_label();
        let mut number: u32 = 0;
        let mut current = first;
        while current != 0 {
            number += 1;
            let is_chosen = chosen == ALL_SIDES || chosen == number;
            let is_last = chosen != ALL_SIDES || tree(current).next == 0;
            if is_chosen {
                let next = if is_last { other } else { self.new_label() };
                self.pattern_code(current, place, next);
                if must_note_side {
                    self.number(side_place - 1, number as u64, 4);
                }
                if !is_last {
                    self.jump(done);
                    self.label(next);
                }
            }
            current = tree(current).next;
        }
        self.label(done);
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
            let this_side = self.space(4, 4);
            let is_matched = self.space(1, 1);
            let end = self.new_label();
            self.number(is_matched, 0, 1);
            if outside != NO_PLACE {
                self.jump_if_zero(outside, end);
            }
            self.number(this_side, number, 4);
            self.emit(Op::Equal, 4, 0, is_matched, side, this_side);
            self.label(end);
            self.matched = is_matched;
            self.pattern_code(current, place, 0);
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
        self.label(end);
    }

    unsafe fn variant_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let fields = *CALLS.add(pattern as usize);
        let variant = variant_number(place.kind, fields);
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
                self.pattern_code(tree(current).first, &inside, other);
            }
            current = tree(current).next;
        }
    }

    unsafe fn path_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let used = self.concrete_type(*CALLS.add(pattern as usize));
        if type_(used).detail == 1 {
            let variant = variant_number(place.kind, fields_of(type_(used).subject));
            self.test_variant(place, variant, other);
            return;
        }
        let at = self.temporary(place.kind);
        self.use_item(used, at, place.kind);
        self.test_equal(place, at, other);
    }

    unsafe fn value_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let kind = self.final_kind(node.first);
        let at = self.new_value(node.first);
        let has_other_target = type_(kind).is == Is::Reference
            && type_(place.kind).is == Is::Reference
            && part(kind, INSIDE_TYPE) != part(place.kind, INSIDE_TYPE);
        if has_other_target {
            // b"text" for a slice
            let own = self.temporary(place.kind);
            self.change(at, kind, own, place.kind);
            self.test_equal(place, own, other);
        } else {
            self.test_equal(place, at, other);
        }
    }

    unsafe fn range_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let value = self.temporary(place.kind);
        self.load(place, value);
        let is_right = self.space(1, 1);
        let size = layout(place.kind).size;
        let flag = flag_of(place.kind);
        if tree(node.first).kind != Node::Nothing {
            let at = self.new_value(node.first);
            self.emit(Op::LessEqual, size, flag, is_right, at, value);
            self.jump_if_zero(is_right, other);
        }
        let last = child(pattern, RANGE_LAST);
        if tree(last).kind != Node::Nothing {
            let at = self.new_value(last);
            self.emit(
                if node.value == TWO_DOTS {
                    Op::Less
                } else {
                    Op::LessEqual
                },
                size,
                flag,
                is_right,
                value,
                at,
            );
            self.jump_if_zero(is_right, other);
        }
    }

    // Only one of the patterns matches, but the other ones move other parts
    unsafe fn bind_all(&mut self, first: u32, place: &Slot) {
        let mut current = first;
        while current != 0 {
            self.pattern_code(current, place, 0);
            current = tree(current).next;
        }
    }

    unsafe fn test_equal(&mut self, slot: &Slot, at: u32, other: u32) {
        let is_right = self.space(1, 1);
        if is_simple_number(slot.kind) {
            let value = self.temporary(slot.kind);
            self.load(slot, value);
            self.emit(
                Op::Equal,
                layout(slot.kind).size,
                flag_of(slot.kind),
                is_right,
                value,
                at,
            );
        } else {
            let second = new_place(false, at, slot.kind);
            self.compare(op(b'=', b'=', 0), slot, &second, is_right);
        }
        if other != 0 {
            self.jump_if_zero(is_right, other);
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
        let total = shape_of(place.kind, variant).count;
        let count = patterns_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                let inside = self.field_place(place, variant, index);
                self.pattern_code(current, &inside, other);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // [a, b, .., c]: the items after .. are counted from the end
    unsafe fn pattern_slice(&mut self, pattern: u32, place: &Slot, other: u32) {
        let first = tree(pattern).first;
        let count = patterns_count(first) as u64;
        let mut has_rest = false;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                has_rest = true;
            }
            current = tree(current).next;
        }
        if self.is_binding {
            if type_(place.kind).is == Is::Array {
                self.bind_array(first, place, count as u32);
            }
            return;
        }
        let one = part(place.kind, INSIDE_TYPE);
        let size = layout(one).size as u32;
        let is_slice = type_(place.kind).is == Is::Slice;
        let length = if is_slice {
            place.extra
        } else {
            self.new_number(constant_number(part(place.kind, ARRAY_COUNT)))
        };
        let checks_length = is_slice && other != 0;
        if checks_length {
            let expected = self.new_number(count);
            let is_right = self.space(1, 1);
            self.emit(
                if has_rest { Op::LessEqual } else { Op::Equal },
                8,
                0,
                is_right,
                expected,
                length,
            );
            self.jump_if_zero(is_right, other);
        }
        let mut number: u32 = 0;
        let mut is_after = false;
        current = first;
        while current != 0 {
            if is_rest(current) {
                // The part between, that has length - count values
                is_after = true;
                if tree(current).kind == Node::PatternName {
                    self.pattern_rest(current, place, number * size, count);
                }
            } else {
                let mut inside = Slot {
                    is_address: place.is_address,
                    at: place.at,
                    offset: place.offset + number * size,
                    extra: NO_PLACE,
                    kind: one,
                    path: 0,
                    is_virtual: false,
                };
                if is_after {
                    let index = self.new_number(count - number as u64);
                    self.emit(Op::Sub, 8, 0, index, length, index);
                    let start = Slot {
                        is_address: place.is_address,
                        at: place.at,
                        offset: place.offset,
                        extra: NO_PLACE,
                        kind: one,
                        path: 0,
                        is_virtual: false,
                    };
                    inside = self.element(&start, one, index);
                }
                self.pattern_code(current, &inside, other);
                number += 1;
            }
            current = tree(current).next;
        }
    }

    // rest in [a, rest @ ..] takes the items from first to end, if it is not a reference
    unsafe fn bind_rest(&mut self, pattern: u32, place: &Slot, first: u32, end: u32) {
        let is_moved =
            tree(pattern).kind == Node::PatternName && *BORROW.add(pattern as usize) == 0;
        if !is_moved {
            return;
        }
        let mut index = first;
        while index < end {
            let one = self.array_part(place, index);
            self.move_matched(&one);
            index += 1;
        }
        let kind = self.concrete_type(*VARIABLE_TYPES.add(pattern as usize));
        let own = new_place(false, *self.variables.add(pattern as usize) - 1, kind);
        self.own(pattern, &own, Role::Variable);
    }

    unsafe fn bind_array(&mut self, first: u32, place: &Slot, count: u32) {
        let total = constant_number(part(place.kind, ARRAY_COUNT)) as u32;
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                let end = total - (count - index);
                self.bind_rest(current, place, index, end);
                index = end;
            } else {
                let one = self.array_part(place, index);
                self.pattern_code(current, &one, 0);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // name @ .. in a slice or an array
    unsafe fn pattern_rest(&mut self, elements: u32, place: &Slot, offset: u32, count: u64) {
        let variable_type = *VARIABLE_TYPES.add(tree(elements).other as usize);
        let kind = self.concrete_type(variable_type);
        let mut inside = Slot {
            is_address: place.is_address,
            at: place.at,
            offset: place.offset + offset,
            extra: NO_PLACE,
            kind,
            path: 0,
            is_virtual: false,
        };
        if *BORROW.add(elements as usize) != 0 {
            inside.kind = part(kind, INSIDE_TYPE);
        }
        if type_(place.kind).is == Is::Slice {
            let length = self.new_number(count);
            self.emit(Op::Sub, 8, 0, length, place.extra, length);
            inside.extra = length;
        }
        let at = self.temporary(kind);
        self.set_variable_place(tree(elements).other, at);
        if *BORROW.add(elements as usize) != 0 {
            self.address(&inside, at);
        } else {
            self.load(&inside, at);
        }
    }
}
