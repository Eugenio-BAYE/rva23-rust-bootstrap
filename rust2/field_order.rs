// Copyright (C) 2026 Eugenio BAYE

// The order of the fields of a struct or of a variant in memory, and their places
//
// For struct S { a: u8, b: u32, c: u8 }, the order is b, a, c: b is at 0, a at 4 and c at 5. The
// size must be a multiple of 4, so S takes 8 bytes. In the order of the source, it would take 12.

// How the fields are put in order
struct Order {
    // For a variant, size of the tag before the fields
    tag_size: u64,
    packed: u64,
    // The free values are near the end, and not near the start
    is_free_at_end: bool,
    most_align: u64,
    most_free: u64,
}

// What the places of the fields give for the whole struct or variant
#[derive(Clone, Copy)]
struct Placed {
    size: u64,
    align: u64,
    // The best free values among all the fields
    free: FreeValues,
    // Alignment of the first field in memory, NO_FIRST if no field has a size
    first_align: u64,
}

// Larger than all the alignments
const NO_FIRST: u64 = 256;

fn higher_of(left: u64, right: u64) -> u64 {
    if left > right {
        return left;
    }
    return right;
}

fn lower_of(left: u64, right: u64) -> u64 {
    if left < right {
        return left;
    }
    return right;
}

// 3 for 8, that is 1000 in binary
fn zeros_after(number: u64) -> u64 {
    if number == 0 {
        return 64;
    }
    let mut left = number;
    let mut count: u64 = 0;
    while left & 1 == 0 {
        left = left >> 1;
        count += 1;
    }
    return count;
}

fn alignment_group(field: &Layout, order: &Order) -> u64 {
    if order.packed != 0 {
        return lower_of(field.align, order.packed);
    }
    let group = zeros_after(higher_of(field.align, field.size));
    if order.most_free == 0 {
        return group;
    }
    if !order.is_free_at_end {
        return lower_of(zeros_after(order.most_align), group);
    }
    if field.free.count == order.most_free {
        return zeros_after(field.align);
    }
    return group;
}

fn bytes_after_free_values(field: &Layout) -> u64 {
    return field.size - field.free.size - field.free.offset;
}

// The order of rustc, so that the types have the same size
fn is_before(left: &Layout, right: &Layout, order: &Order) -> bool {
    let left_group = alignment_group(left, order);
    let right_group = alignment_group(right, order);
    let is_after_tag = order.tag_size != 0;
    if is_after_tag {
        // The small fields can fill the space between the tag and the large ones
        if left_group != right_group {
            return left_group < right_group;
        }
        return left.free.count < right.free.count;
    }
    if left_group != right_group {
        return left_group > right_group;
    }
    if left.free.count != right.free.count {
        let has_more_free = left.free.count > right.free.count;
        return has_more_free != order.is_free_at_end;
    }
    if left.free.count == 0 {
        return false;
    }
    if order.is_free_at_end {
        return bytes_after_free_values(left) > bytes_after_free_values(right);
    }
    return left.free.offset < right.free.offset;
}

// Put the numbers of the fields on STACK, in their order in memory. Only the first ones, up to
// movable_count, can change their order. Gives the start of the list
unsafe fn sort_fields(start: usize, count: usize, movable_count: usize, order: &Order) -> usize {
    let sorted = STACK_COUNT;
    let mut i: usize = 0;
    while i < count {
        push_type(i as u32);
        let mut place = i;
        // Move the fields that must be after this one
        while i < movable_count && place > 0 {
            let number_before = *STACK.add(sorted + place - 1);
            let field = layout_of(*STACK.add(start + i));
            let field_before = layout_of(*STACK.add(start + number_before as usize));
            if !is_before(field, field_before, order) {
                break;
            }
            *STACK.add(sorted + place) = number_before;
            place -= 1;
        }
        *STACK.add(sorted + place) = i as u32;
        i += 1;
    }
    return sorted;
}

unsafe fn set_field_place(field: u32, offset: u64, type_id: u32) {
    *FIELD_OFFSETS.add(field as usize) = offset;
    *FIELD_TYPES.add(field as usize) = type_id;
}

// Give a place to each field, in this order
unsafe fn place_in_order(start: usize, count: usize, movable: usize, order: &Order) -> Placed {
    let sorted = sort_fields(start, count, movable, order);
    let mut placed = Placed {
        size: 0,
        align: higher_of(order.tag_size, 1),
        free: NO_FREE_VALUES,
        first_align: NO_FIRST,
    };
    let mut offset = order.tag_size;
    let mut i: usize = 0;
    while i < count {
        let number = *STACK.add(sorted + i);
        let type_id = *STACK.add(start + number as usize);
        let field = layout_of(type_id);
        let mut align = field.align;
        if order.packed != 0 {
            align = lower_of(align, order.packed);
        }
        offset = round_up(offset, align);
        set_field_place(FIELDS_COUNT + number, offset, type_id);
        placed.align = higher_of(placed.align, align);
        let has_size = field.size != 0 || field.align != 1;
        let is_first_with_size = placed.first_align == NO_FIRST && has_size;
        if is_first_with_size {
            placed.first_align = field.align;
        }
        let has_as_many_free = field.free.count != 0 && field.free.count == placed.free.count;
        let is_better =
            field.free.count > placed.free.count || (order.is_free_at_end && has_as_many_free);
        if is_better {
            placed.free = field.free;
            placed.free.offset += offset;
        }
        offset += field.size;
        i += 1;
    }
    placed.size = round_up(offset, placed.align);
    STACK_COUNT = sorted;
    return placed;
}

/// Gives a place to the fields whose types are on STACK from `start`, after the tag if there is
/// one.
///
/// With `keep_last`, the last field in the source is the last one in memory too, because the size
/// can depend on it.
unsafe fn place_fields(
    own_layout: &mut Layout,
    start: usize,
    tag_size: u64,
    repr: &Repr,
    keep_last: bool,
) -> Placed {
    let count = STACK_COUNT - start;
    let has_order_of_source = repr.is_c || repr.integer != 0;
    let mut movable_count = if has_order_of_source { 0 } else { count };
    let is_last_fixed = keep_last && movable_count != 0;
    if is_last_fixed {
        movable_count -= 1;
    }
    let mut order = Order {
        tag_size,
        packed: repr.packed,
        is_free_at_end: false,
        most_align: 1,
        most_free: 0,
    };
    let mut i: usize = 0;
    while i < count {
        // It can add fields too, for the types inside, so it is before the use of FIELDS_COUNT
        let field = layout_of(*STACK.add(start + i));
        let can_be_first = i < movable_count || !keep_last;
        if can_be_first {
            order.most_align = higher_of(order.most_align, field.align);
            order.most_free = higher_of(order.most_free, field.free.count);
        }
        own_layout.is_unsized |= field.is_unsized;
        own_layout.is_void |= field.is_void;
        own_layout.has_cell |= field.has_cell;
        i += 1;
    }
    shape_with_number(SHAPES_COUNT).fields = FIELDS_COUNT;
    shape_with_number(SHAPES_COUNT).count = count as u32;
    let mut placed = place_in_order(start, count, movable_count, &order);
    let can_move_free = !keep_last && placed.free.count != 0 && count > 1;
    if can_move_free {
        // The free values are more useful near the start or near the end, so that the fields of the
        // other variants have a large space
        let before = placed.free.offset;
        let after = placed.size - before - placed.free.size;
        let is_in_middle = before != 0 && after > 0;
        if is_in_middle {
            order.is_free_at_end = true;
            placed = place_in_order(start, count, movable_count, &order);
            let is_not_better = placed.free.offset <= before || placed.free.offset <= after;
            if is_not_better {
                order.is_free_at_end = false;
                placed = place_in_order(start, count, movable_count, &order);
            }
        }
    }
    FIELDS_COUNT += count as u32;
    STACK_COUNT = start;
    return placed;
}

fn use_placed(own_layout: &mut Layout, placed: &Placed) {
    own_layout.size = placed.size;
    own_layout.align = placed.align;
    own_layout.free = placed.free;
}
