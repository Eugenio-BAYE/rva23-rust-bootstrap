// Copyright (C) 2026 Eugenio BAYE

// The order of the fields of a struct or of a variant in memory, and their places

// The fields of the last struct or variant that got their places
// There is no field with a size: larger than all the alignments
const NO_FIRST: u64 = 256;
static mut PLACED_SIZE: u64 = 0;
static mut PLACED_ALIGN: u64 = 1;
static mut PLACED_FREE_OFFSET: u64 = 0;
static mut PLACED_FREE_SIZE: u64 = 0;
static mut PLACED_FREE_FIRST: u64 = 0;
static mut PLACED_FREE_COUNT: u64 = 0;
// Alignment of its first field in memory, 256 if there is none
static mut PLACED_FIRST_ALIGN: u64 = 0;
// How the fields of a struct or a variant are put in order
struct Order {
    // For a variant, bytes of the tag before
    used: u64,
    packed: u64,
    // The free values are near the end, and not near the start
    is_end: bool,
    most_align: u64,
    most_free: u64,
}

fn higher_of(left: u64, right: u64) -> u64 {
    return if left > right { left } else { right };
}

fn lower_of(left: u64, right: u64) -> u64 {
    return if left < right { left } else { right };
}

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

fn alignment_group(own_layout: &Layout, order: &Order) -> u64 {
    if order.packed != 0 {
        return lower_of(own_layout.align, order.packed);
    }
    let group = zeros_after(higher_of(own_layout.align, own_layout.size));
    if order.most_free == 0 {
        return group;
    }
    if !order.is_end {
        return lower_of(zeros_after(order.most_align), group);
    }
    return if own_layout.free_count == order.most_free {
        zeros_after(own_layout.align)
    } else {
        group
    };
}

// The order of rustc, so that the types have the same size
fn is_before(left: &Layout, right: &Layout, order: &Order) -> bool {
    let first = alignment_group(left, order);
    let second = alignment_group(right, order);
    if order.used != 0 {
        if first != second {
            return first < second;
        }
        return left.free_count < right.free_count;
    }
    if first != second {
        return first > second;
    }
    if left.free_count != right.free_count {
        return (left.free_count > right.free_count) != order.is_end;
    }
    if left.free_count == 0 {
        return false;
    }
    if !order.is_end {
        return left.free_offset < right.free_offset;
    }
    return left.size - left.free_size - left.free_offset
        > right.size - right.free_size - right.free_offset;
}

// Give a place to the fields whose types are on STACK from start. The first ones, whose
// count is ordered, can change their order
unsafe fn place_ordered(start: usize, count: usize, ordered: usize, rules: &Order) {
    let fields = FIELDS_COUNT as usize;
    let order = STACK_COUNT;
    let mut i: usize = 0;
    while i < count {
        push_type(i as u32);
        let mut place = i;
        // Move the fields that must be after this one
        while i < ordered && place > 0 {
            let before = *STACK.add(order + place - 1);
            let own_layout = layout_of(*STACK.add(start + i));
            let layout_before = layout_of(*STACK.add(start + before as usize));
            if !is_before(own_layout, layout_before, rules) {
                break;
            }
            *STACK.add(order + place) = before;
            place -= 1;
        }
        *STACK.add(order + place) = i as u32;
        i += 1;
    }
    let mut offset = rules.used;
    PLACED_ALIGN = if rules.used == 0 { 1 } else { rules.used };
    PLACED_FREE_COUNT = 0;
    PLACED_FIRST_ALIGN = NO_FIRST;
    i = 0;
    while i < count {
        let field_number = *STACK.add(order + i) as usize;
        let type_id = *STACK.add(start + field_number);
        let field_layout = layout_of(type_id);
        let own = if rules.packed != 0 {
            lower_of(field_layout.align, rules.packed)
        } else {
            field_layout.align
        };
        offset = round_up(offset, own);
        *FIELD_OFFSETS.add(fields + field_number) = offset;
        *FIELD_TYPES.add(fields + field_number) = type_id;
        PLACED_ALIGN = higher_of(PLACED_ALIGN, own);
        let is_first_with_size =
            PLACED_FIRST_ALIGN == NO_FIRST && (field_layout.size != 0 || field_layout.align != 1);
        if is_first_with_size {
            PLACED_FIRST_ALIGN = field_layout.align;
        }
        let is_better_place = field_layout.free_count > PLACED_FREE_COUNT
            || rules.is_end
                && field_layout.free_count != 0
                && field_layout.free_count == PLACED_FREE_COUNT;
        if is_better_place {
            PLACED_FREE_OFFSET = offset + field_layout.free_offset;
            PLACED_FREE_SIZE = field_layout.free_size;
            PLACED_FREE_FIRST = field_layout.free_first;
            PLACED_FREE_COUNT = field_layout.free_count;
        }
        offset += field_layout.size;
        i += 1;
    }
    PLACED_SIZE = round_up(offset, PLACED_ALIGN);
    STACK_COUNT = order;
}

// Give a place to the fields whose types are on STACK from start, after the bytes that
// are used, and write what is found in PLACED_SIZE... If the size depends on the last
// field, it is last in memory too
unsafe fn place_fields(
    own_layout: &mut Layout,
    start: usize,
    used: u64,
    repr: &Repr,
    keep_last: bool,
) {
    let count = STACK_COUNT - start;
    let mut operator = Order {
        used,
        packed: repr.packed,
        is_end: false,
        most_align: 1,
        most_free: 0,
    };
    let has_fixed_tag = repr.is_c || repr.integer != 0;
    let mut ordered = if has_fixed_tag { 0 } else { count };
    let has_unplaced_last = keep_last && ordered != 0;
    if has_unplaced_last {
        ordered -= 1;
    }
    // The layouts inside can add fields too
    let mut i: usize = 0;
    while i < count {
        let field_layout = layout_of(*STACK.add(start + i));
        let can_be_first = i < ordered || !keep_last;
        if can_be_first {
            operator.most_align = higher_of(operator.most_align, field_layout.align);
            operator.most_free = higher_of(operator.most_free, field_layout.free_count);
        }
        if field_layout.is_unsized {
            own_layout.is_unsized = true;
        }
        if field_layout.is_void {
            own_layout.is_void = true;
        }
        if field_layout.has_cell {
            own_layout.has_cell = true;
        }
        i += 1;
    }
    shape_with_number(SHAPES_COUNT).fields = FIELDS_COUNT;
    shape_with_number(SHAPES_COUNT).count = count as u32;
    place_ordered(start, count, ordered, &operator);
    let before = PLACED_FREE_OFFSET;
    let can_move_free_place = !keep_last && PLACED_FREE_COUNT != 0 && count > 1 && before != 0;
    if can_move_free_place {
        let after = PLACED_SIZE - before - PLACED_FREE_SIZE;
        if after > 0 {
            operator.is_end = true;
            place_ordered(start, count, ordered, &operator);
            let is_free_place_good = PLACED_FREE_OFFSET <= before || PLACED_FREE_OFFSET <= after;
            if is_free_place_good {
                operator.is_end = false;
                place_ordered(start, count, ordered, &operator);
            }
        }
    }
    FIELDS_COUNT += count as u32;
    STACK_COUNT = start;
}

unsafe fn use_placed(own_layout: &mut Layout) {
    own_layout.size = PLACED_SIZE;
    own_layout.align = PLACED_ALIGN;
    own_layout.free_offset = PLACED_FREE_OFFSET;
    own_layout.free_size = PLACED_FREE_SIZE;
    own_layout.free_first = PLACED_FREE_FIRST;
    own_layout.free_count = PLACED_FREE_COUNT;
}
