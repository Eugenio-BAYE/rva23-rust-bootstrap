// Copyright (C) 2026 Eugenio BAYE

// Layout of an enum: where its tag is, and where the fields of each variant are

const LARGEST_TAG: u64 = 16;
// What enum_layout needs to know about all the variants
struct VariantsSummary {
    count: u32,
    // Variants that can have a value, or that have data, and the last one of them
    real_count: u32,
    real_variant: u32,
    is_void: bool,
    align: u64,
    // Discriminants of the variants that can have a value
    lowest: u64,
    highest: u64,
}

// First variant of an enum, or 0. The next ones follow it
unsafe fn first_variant(item: u32) -> u32 {
    let mut current = tree(item).first;
    while current != 0 && tree(current).kind != Node::Variant {
        current = tree(current).next;
    }
    return current;
}

fn number_size(low: u64) -> u64 {
    if low < 0x100 {
        return 1;
    }
    if low < 0x10000 {
        return 2;
    }
    return if low < 0x100000000 { 4 } else { 8 };
}

// What the layout of an enum needs to know about all its variants
unsafe fn variants_summary(type_id: u32, repr: &Repr) -> VariantsSummary {
    let item = type_tree(type_id);
    // The signs are changed for an order without signs
    let flip: u64 = if is_unsigned_repr(repr) { 0 } else { 1 << 63 };
    let mut step = VariantsSummary {
        count: 0,
        real_count: 0,
        real_variant: 0,
        is_void: true,
        align: 1,
        lowest: !0,
        highest: 0,
    };
    let mut next: u64 = 0;
    let mut variant_tree = first_variant(item);
    while variant_tree != 0 {
        step.align = higher_of(step.align, variant_align(variant_tree, type_id));
        next = discriminant_of(variant_tree, item, next);
        if !is_absent(variant_tree, type_id) {
            step.real_count += 1;
            step.real_variant = step.count;
        }
        let can_exist = repr.is_c || !is_void_variant(variant_tree, type_id);
        if can_exist {
            step.is_void = false;
            step.lowest = lower_of(step.lowest, next ^ flip);
            step.highest = higher_of(step.highest, next ^ flip);
        }
        next += 1;
        step.count += 1;
        variant_tree = tree(variant_tree).next;
    }
    if step.lowest > step.highest {
        step.lowest = flip;
        step.highest = flip;
    }
    step.lowest = step.lowest ^ flip;
    step.highest = step.highest ^ flip;
    return step;
}

unsafe fn variant_align(variant_tree: u32, type_id: u32) -> u64 {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    let mut align: u64 = 1;
    let mut i = start;
    while i < STACK_COUNT {
        let part_align = layout_of(*STACK.add(i)).align;
        align = higher_of(align, part_align);
        i += 1;
    }
    STACK_COUNT = start;
    return align;
}

// Two layouts are tried, and the smaller one stays. The first one has no tag: it uses the
// values that a field cannot have, like the address 0 for None in Option<&T>. The second
// one has a tag before the fields
unsafe fn enum_layout(own_layout: &mut Layout, type_id: u32, repr: &Repr) {
    let step = variants_summary(type_id, repr);
    let list = first_variant(type_tree(type_id));
    own_layout.count = step.count;
    own_layout.shapes = SHAPES_COUNT + 1;
    own_layout.is_void = step.is_void;
    if step.count == 0 {
        return;
    }
    let is_normal = repr.integer == 0 && !repr.is_c;
    let has_one_variant = is_normal && step.real_count < 2;
    if has_one_variant {
        own_layout.data_variant = step.real_variant;
        one_variant_layout(own_layout, list, type_id, repr);
        own_layout.is_void = step.is_void;
        return;
    }
    // Both layouts are tried, the first one again if it is better
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let has_free = is_normal && step.count > 1 && free_layout(own_layout, list, type_id, repr);
    let free_size = own_layout.size;
    let free_count = own_layout.free.count;
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    tag_layout(own_layout, list, type_id, repr, &step);
    let is_tag_better = own_layout.size < free_size
        || own_layout.size == free_size && own_layout.free.count >= free_count;
    let is_free_layout_better = has_free && !is_tag_better;
    if is_free_layout_better {
        SHAPES_COUNT = shapes;
        FIELDS_COUNT = fields;
        free_layout(own_layout, list, type_id, repr);
    }
    own_layout.is_void = step.is_void;
}

// The other variants have no place, but their fields have one
unsafe fn one_variant_layout(own_layout: &mut Layout, list: u32, type_id: u32, repr: &Repr) {
    let mut index: u32 = 0;
    let mut variant_tree = list;
    while variant_tree != 0 {
        let placed = place_variant(own_layout, variant_tree, type_id, NO_TAG, 0, repr);
        if index == own_layout.data_variant {
            use_placed(own_layout, &placed);
        }
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
}

unsafe fn smallest_tag(repr: &Repr, statement: &VariantsSummary) -> u64 {
    if repr.integer != 0 {
        return primitive_size(repr.integer);
    }
    if repr.is_c {
        return 4;
    }
    let is_never_negative = is_unsigned_repr(repr) || (statement.lowest as i64) >= 0;
    if is_never_negative {
        return number_size(statement.highest);
    }
    return number_size(higher_of(!statement.lowest * 2, statement.highest * 2));
}

// A number before the fields says which variant it is
unsafe fn tag_layout(
    own_layout: &mut Layout,
    list: u32,
    type_id: u32,
    repr: &Repr,
    statement: &VariantsSummary,
) {
    let mut tag = smallest_tag(repr, statement);
    let used = if repr.is_c {
        higher_of(tag, statement.align)
    } else {
        tag
    };
    let mut first_align: u64 = NO_FIRST;
    own_layout.data_variant = NO_VARIANT;
    own_layout.tag_offset = 0;
    own_layout.size = 0;
    own_layout.align = 1;
    let mut variant_tree = list;
    while variant_tree != 0 {
        let placed = place_variant(own_layout, variant_tree, type_id, used, 0, repr);
        first_align = lower_of(first_align, placed.first_align);
        own_layout.size = higher_of(own_layout.size, placed.size);
        own_layout.align = higher_of(own_layout.align, placed.align);
        variant_tree = tree(variant_tree).next;
    }
    let is_normal = repr.integer == 0 && !repr.is_c;
    let can_grow = is_normal && first_align <= LARGEST_TAG && first_align > tag;
    if can_grow {
        // The tag goes up to the first field
        tag = first_align;
    }
    own_layout.size = round_up(higher_of(own_layout.size, tag), own_layout.align);
    own_layout.tag_size = tag;
    own_layout.free.count = 0;
    if tag <= 8 {
        set_valid(own_layout, tag, statement.lowest, statement.highest);
        return;
    }
    own_layout.free.size = tag;
    own_layout.free.offset = 0;
    own_layout.free.first = statement.highest + 1;
    own_layout.free.count = statement.lowest - statement.highest - 1;
}

unsafe fn is_void_variant(variant_tree: u32, type_id: u32) -> bool {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    let mut answer = false;
    let mut i = start;
    while i < STACK_COUNT {
        let is_part_void = layout_of(*STACK.add(i)).is_void;
        if is_part_void {
            answer = true;
        }
        i += 1;
    }
    STACK_COUNT = start;
    return answer;
}

// If a variant cannot have a value, and has no data
unsafe fn is_absent(variant_tree: u32, type_id: u32) -> bool {
    if !is_void_variant(variant_tree, type_id) {
        return false;
    }
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    let mut answer = true;
    let mut i = start;
    while i < STACK_COUNT {
        let has_part_size = layout_of(*STACK.add(i)).size != 0;
        if has_part_size {
            answer = false;
        }
        i += 1;
    }
    STACK_COUNT = start;
    return answer;
}

// The fields are after the tag, and all of them go forward by some bytes
unsafe fn place_variant(
    own_layout: &mut Layout,
    variant_tree: u32,
    type_id: u32,
    used: u64,
    forward: u64,
    repr: &Repr,
) -> Placed {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    add_shape(0);
    let mut placed = place_fields(own_layout, start, used, repr, false);
    placed.align = higher_of(placed.align, repr.align);
    placed.size = round_up(placed.size, placed.align);
    let step = shape_with_number(SHAPES_COUNT);
    let mut i: usize = 0;
    while i < step.count as usize {
        *FIELD_OFFSETS.add(step.fields as usize + i) += forward;
        i += 1;
    }
    let mut next: u64 = 0;
    let mut one = first_variant(type_tree(type_id));
    loop {
        next = discriminant_of(one, type_tree(type_id), next);
        if one == variant_tree {
            break;
        }
        next += 1;
        one = tree(one).next;
    }
    step.discriminant = next;
    return placed;
}

// The other variants use count of the free values. first_tag is the first one that they use
unsafe fn take_free_values(own_layout: &mut Layout, count: u64) {
    // Valid values now, from start to end
    let mask: u64 = if own_layout.free.size >= 8 {
        0xffffffffffffffff
    } else {
        (1 << own_layout.free.size * 8) - 1
    };
    let start = own_layout.free.first + own_layout.free.count & mask;
    let end = own_layout.free.first - 1 & mask;
    let new_end = end + count & mask;
    // 0 is used first if it is free
    let mut is_before_start = false;
    if start <= end {
        is_before_start = if start <= mask - end {
            count <= start
        } else {
            new_end >= 1 && new_end <= end
        };
    }
    own_layout.free.count -= count;
    if is_before_start {
        own_layout.first_tag = start - count & mask;
    } else {
        own_layout.first_tag = own_layout.free.first;
        own_layout.free.first = own_layout.free.first + count & mask;
    }
}

// Place the variants again, but the small ones after the free values if they would cover them.
// data is the number of the largest one. False if the size is not enough
unsafe fn place_around_free_values(
    own_layout: &mut Layout,
    list: u32,
    data: u32,
    type_id: u32,
    repr: &Repr,
) -> bool {
    let mut index: u32 = 0;
    let mut variant_tree = list;
    while variant_tree != 0 {
        let placed = place_variant(own_layout, variant_tree, type_id, NO_TAG, 0, repr);
        let reaches_free_place = index != data && placed.size > own_layout.free.offset;
        if reaches_free_place {
            let forward = round_up(own_layout.free.offset + own_layout.free.size, placed.align);
            if forward + placed.size > own_layout.size {
                return false;
            }
            SHAPES_COUNT -= 1;
            FIELDS_COUNT -= shape_with_number(SHAPES_COUNT + 1).count;
            place_variant(own_layout, variant_tree, type_id, 0, forward, repr);
        }
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    return true;
}

// The largest variant keeps its place, and its free values say which other variant it
// is. False if the other variants cannot be around these free values
unsafe fn free_layout(own_layout: &mut Layout, list: u32, type_id: u32, repr: &Repr) -> bool {
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let mut data: u32 = 0;
    let mut index: u32 = 0;
    let mut align: u64 = 1;
    own_layout.size = 0;
    let mut variant_tree = list;
    while variant_tree != 0 {
        let placed = place_variant(own_layout, variant_tree, type_id, NO_TAG, 0, repr);
        align = higher_of(align, placed.align);
        if placed.size >= own_layout.size {
            data = index;
            use_placed(own_layout, &placed);
        }
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    let mut first = NO_VARIANT;
    let mut last: u32 = 0;
    index = 0;
    variant_tree = list;
    while variant_tree != 0 {
        let is_other_variant = index != data && !is_absent(variant_tree, type_id);
        if is_other_variant {
            if first == NO_VARIANT {
                first = index;
            }
            last = index;
        }
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    let count = (last - first + 1) as u64;
    if count > own_layout.free.count {
        return false;
    }
    own_layout.align = align;
    own_layout.size = round_up(own_layout.size, align);
    if !place_around_free_values(own_layout, list, data, type_id, repr) {
        return false;
    }
    own_layout.data_variant = data;
    own_layout.tag_offset = own_layout.free.offset;
    own_layout.tag_size = own_layout.free.size;
    own_layout.tag_variant = first;
    own_layout.tag_count = count as u32;
    take_free_values(own_layout, count);
    return true;
}

unsafe fn discriminant_of(variant_tree: u32, item: u32, next: u64) -> u64 {
    let written = child(variant_tree, VARIANT_NUMBER);
    if tree(written).kind == Node::Nothing {
        return next;
    }
    // isize, or the type in #[repr(i8)]
    let repr = repr_of(item);
    let name = if repr.integer == 0 {
        K_ISIZE
    } else {
        repr.integer
    };
    let value = constant_number(constant_from(written, item, primitive_type(name)));
    return if is_unsigned_repr(&repr) {
        value
    } else {
        with_sign(value, primitive_size(name))
    };
}
