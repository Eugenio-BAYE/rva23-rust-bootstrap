// Copyright (C) 2026 Eugenio BAYE

// Code for "a = b", and for "(a, _) = b" that gives each part of b to its own place

const NO_PART: u32 = 0xffffffff;

unsafe fn parts_count(type_id: u32) -> u32 {
    return if type_(type_id).kind == TypeKind::Array {
        array_length(type_id) as u32
    } else {
        shape_of(type_id, 0).count
    };
}

unsafe fn first_place(list: u32) -> u32 {
    let has_name = tree(list).kind == Node::Call || tree(list).kind == Node::StructValue;
    return if has_name {
        tree(tree(list).first).next
    } else {
        tree(list).first
    };
}

// The place in x: place, or the place itself
unsafe fn written_place(value_tree: u32) -> u32 {
    return if tree(value_tree).kind == Node::StructField {
        tree(value_tree).first
    } else {
        value_tree
    };
}

// Number of the part that goes to this place of a list. In (a, .., b), b has the last one
unsafe fn part_of_place(list: u32, place: u32, total: u32) -> u32 {
    if tree(place).kind == Node::StructField {
        return field_place_number(used_by_tree(list), tree(place).value);
    }
    let is_no_part = is_rest_place(place) || tree(place).kind == Node::Nothing;
    if is_no_part {
        return NO_PART;
    }
    let mut number: u32 = 0;
    let mut current = first_place(list);
    while current != place {
        if is_rest_place(current) {
            return total - places_count(place);
        }
        number += 1;
        current = tree(current).next;
    }
    return number;
}

// The place for a part, 0 if .. skips it
unsafe fn place_of_part(list: u32, number: u32, total: u32) -> u32 {
    let mut current = first_place(list);
    while current != 0 {
        if part_of_place(list, current, total) == number {
            return written_place(current);
        }
        current = tree(current).next;
    }
    return 0;
}

// (a, b), [a, b], Name(a, b) or Name { x: a } at the left of =
unsafe fn is_place_list(value_tree: u32) -> bool {
    return match tree(value_tree).kind {
        Node::Paren => is_place_list(tree(value_tree).first),
        Node::Tuple | Node::Array | Node::Call | Node::StructValue => true,
        _ => false,
    };
}

impl Builder {
    // left = right. In (a, _) = right, the parts without a place are dropped first
    unsafe fn write_assign(&mut self, left: u32, right: u32) {
        let mark = self.owned_count;
        let source_place = self.new_value(right);
        let type_id = self.type_after_changes(right);
        let is_one_place = !is_place_list(left);
        if is_one_place {
            let parts = self.owned_count;
            self.drop_part_with_scope(right, source_place, left);
            self.write_assign_place(left, source_place, type_id);
            self.forget_parts(parts);
            return;
        }
        self.drop_unused_parts(left, source_place, type_id);
        self.end_temporary(mark);
        self.write_assign_parts(left, source_place, type_id);
    }

    unsafe fn write_assign_place(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        let slot = self.changed_place(value_tree, true);
        self.drop_tracked(&slot);
        self.write_store(&slot, source_place);
        if slot.path != 0 {
            self.reset_flags(slot.path);
        }
    }

    // Field or item of the value at from
    unsafe fn value_part(&self, number: u32, source_place: u32, type_id: u32) -> Slot {
        if type_(type_id).kind == TypeKind::Array {
            let item = type_part(type_id, INSIDE_TYPE);
            let offset = number as u64 * layout_of(item).size;
            return new_place(false, source_place + offset as u32, item);
        }
        let offset = field_offset(type_id, 0, number);
        return new_place(
            false,
            source_place + offset as u32,
            type_of_variant_field(type_id, 0, number),
        );
    }

    // For (a, _) = value: drop the parts for _ and .. because they have no new owner
    unsafe fn drop_unused_parts(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        if tree(value_tree).kind == Node::Paren {
            self.drop_unused_parts(tree(value_tree).first, source_place, type_id);
            return;
        }
        let is_unused = value_tree == 0 || tree(value_tree).kind == Node::AnyPlace;
        if is_unused {
            self.drop_place(&new_place(false, source_place, type_id));
            return;
        }
        if !is_place_list(value_tree) {
            return;
        }
        let total = parts_count(type_id);
        let mut number: u32 = 0;
        while number < total {
            let one = self.value_part(number, source_place, type_id);
            let place = place_of_part(value_tree, number, total);
            self.drop_unused_parts(place, one.frame_place, one.type_id);
            number += 1;
        }
    }

    // Give each part of the value at from to its place at the left of =
    unsafe fn write_assign_parts(&mut self, value_tree: u32, source_place: u32, type_id: u32) {
        if tree(value_tree).kind == Node::AnyPlace {
            return;
        }
        if tree(value_tree).kind == Node::Paren {
            self.write_assign_parts(tree(value_tree).first, source_place, type_id);
            return;
        }
        if !is_place_list(value_tree) {
            self.write_assign_place(value_tree, source_place, type_id);
            return;
        }
        let total = parts_count(type_id);
        let mut current = first_place(value_tree);
        while current != 0 {
            let number = part_of_place(value_tree, current, total);
            if number != NO_PART {
                let one = self.value_part(number, source_place, type_id);
                self.write_assign_parts(written_place(current), one.frame_place, one.type_id);
            }
            current = tree(current).next;
        }
    }
}
