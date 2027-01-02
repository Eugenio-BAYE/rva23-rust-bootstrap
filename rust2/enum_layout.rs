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
    if low < 0x100000000 {
        return 4;
    }
    return 8;
}

// What the layout of an enum needs to know about all its variants
unsafe fn variants_summary(type_id: u32, repr: &Repr) -> VariantsSummary {
    let item = type_tree(type_id);
    // The signs are changed for an order without signs
    let flip: u64 = if is_unsigned_repr(repr) { 0 } else { 1 << 63 };
    let mut summary = VariantsSummary {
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
        summary.align = higher_of(summary.align, variant_align(variant_tree, type_id));
        next = discriminant_of(variant_tree, item, next);
        if !is_absent(variant_tree, type_id) {
            summary.real_count += 1;
            summary.real_variant = summary.count;
        }
        let can_exist = repr.is_c || !is_void_variant(variant_tree, type_id);
        if can_exist {
            summary.is_void = false;
            summary.lowest = lower_of(summary.lowest, next ^ flip);
            summary.highest = higher_of(summary.highest, next ^ flip);
        }
        next += 1;
        summary.count += 1;
        variant_tree = tree(variant_tree).next;
    }
    let has_no_variant = summary.lowest > summary.highest;
    if has_no_variant {
        summary.lowest = flip;
        summary.highest = flip;
    }
    summary.lowest = summary.lowest ^ flip;
    summary.highest = summary.highest ^ flip;
    return summary;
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

/// Chooses the layout of an enum: the smaller of two.
///
/// The first one has no tag. It uses the values that a field cannot have: in `Option<&u8>`, the
/// address 0 is `None`. The second one has a tag before the fields: `Option<u8>` takes 2 bytes.
unsafe fn enum_layout(own_layout: &mut Layout, type_id: u32, repr: &Repr) {
    let summary = variants_summary(type_id, repr);
    let list = first_variant(type_tree(type_id));
    own_layout.count = summary.count;
    own_layout.shapes = SHAPES_COUNT + 1;
    own_layout.is_void = summary.is_void;
    if summary.count == 0 {
        return;
    }
    let is_normal = repr.integer == 0 && !repr.is_c;
    let has_one_variant = is_normal && summary.real_count < 2;
    if has_one_variant {
        own_layout.data_variant = summary.real_variant;
        one_variant_layout(own_layout, list, type_id, repr);
        own_layout.is_void = summary.is_void;
        return;
    }
    // The shapes of a layout stay in SHAPES, so each try starts at the same place, and the first
    // layout is made again if it is better
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let has_free = is_normal && summary.count > 1 && free_layout(own_layout, list, type_id, repr);
    let free_size = own_layout.size;
    let free_count = own_layout.free.count;
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    tag_layout(own_layout, list, type_id, repr, &summary);
    let is_as_good = own_layout.size == free_size && own_layout.free.count >= free_count;
    let is_tag_better = own_layout.size < free_size || is_as_good;
    let is_free_layout_better = has_free && !is_tag_better;
    if is_free_layout_better {
        SHAPES_COUNT = shapes;
        FIELDS_COUNT = fields;
        free_layout(own_layout, list, type_id, repr);
    }
    own_layout.is_void = summary.is_void;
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

unsafe fn smallest_tag(repr: &Repr, summary: &VariantsSummary) -> u64 {
    if repr.integer != 0 {
        return primitive_size(repr.integer);
    }
    if repr.is_c {
        return 4;
    }
    let is_never_negative = is_unsigned_repr(repr) || (summary.lowest as i64) >= 0;
    if is_never_negative {
        return number_size(summary.highest);
    }
    // One bit more, for the sign
    return number_size(higher_of(!summary.lowest * 2, summary.highest * 2));
}

// The layout with a tag: a number before the fields says which variant it is
unsafe fn tag_layout(
    own_layout: &mut Layout,
    list: u32,
    type_id: u32,
    repr: &Repr,
    summary: &VariantsSummary,
) {
    let mut tag = smallest_tag(repr, summary);
    // In C, all the variants start at the same place
    let start_of_fields = if repr.is_c {
        higher_of(tag, summary.align)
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
        let placed = place_variant(own_layout, variant_tree, type_id, start_of_fields, 0, repr);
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
        set_valid(own_layout, tag, summary.lowest, summary.highest);
        return;
    }
    own_layout.free = FreeValues {
        offset: 0,
        size: tag,
        first: summary.highest + 1,
        count: summary.lowest - summary.highest - 1,
    };
}

// If one of its fields can have no value
unsafe fn is_void_variant(variant_tree: u32, type_id: u32) -> bool {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    let mut answer = false;
    let mut i = start;
    while i < STACK_COUNT {
        answer |= layout_of(*STACK.add(i)).is_void;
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
        answer &= layout_of(*STACK.add(i)).size == 0;
        i += 1;
    }
    STACK_COUNT = start;
    return answer;
}

// The fields start after the tag, and all of them go forward by some bytes
unsafe fn place_variant(
    own_layout: &mut Layout,
    variant_tree: u32,
    type_id: u32,
    tag_size: u64,
    forward: u64,
    repr: &Repr,
) -> Placed {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    add_shape(0);
    let mut placed = place_fields(own_layout, start, tag_size, repr, false);
    placed.align = higher_of(placed.align, repr.align);
    placed.size = round_up(placed.size, placed.align);
    let shape = shape_with_number(SHAPES_COUNT);
    let mut i: u32 = 0;
    while i < shape.count {
        *FIELD_OFFSETS.add((shape.fields + i) as usize) += forward;
        i += 1;
    }
    shape.discriminant = discriminant_in_enum(variant_tree, type_tree(type_id));
    return placed;
}

// Without a number in the source, the discriminant is the one of the variant before + 1
unsafe fn discriminant_in_enum(variant_tree: u32, item: u32) -> u64 {
    let mut current = first_variant(item);
    let mut discriminant = discriminant_of(current, item, 0);
    while current != variant_tree {
        current = tree(current).next;
        discriminant = discriminant_of(current, item, discriminant + 1);
    }
    return discriminant;
}

// The other variants use count of the free values. first_tag is the first one that they use
unsafe fn take_free_values(own_layout: &mut Layout, count: u64) {
    let largest = largest_number(own_layout.free.size);
    let first_valid = (own_layout.free.first + own_layout.free.count) & largest;
    let last_valid = (own_layout.free.first - 1) & largest;
    // The free values just before the valid ones, or just after. This is the choice of rustc: 0 is
    // used first if it is free
    let mut takes_values_before = false;
    let is_one_range = first_valid <= last_valid;
    if is_one_range {
        let is_near_zero = first_valid <= largest - last_valid;
        if is_near_zero {
            takes_values_before = count <= first_valid;
        } else {
            let new_last = (last_valid + count) & largest;
            takes_values_before = 1 <= new_last && new_last <= last_valid;
        }
    }
    own_layout.free.count -= count;
    if takes_values_before {
        own_layout.first_tag = (first_valid - count) & largest;
    } else {
        own_layout.first_tag = own_layout.free.first;
        own_layout.free.first = (own_layout.free.first + count) & largest;
    }
}

// Place the variants again. The small ones go after the free values if they would cover them. data
// is the number of the largest variant. False if there is not enough space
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
            // Forget the first try
            FIELDS_COUNT -= shape_with_number(SHAPES_COUNT).count;
            SHAPES_COUNT -= 1;
            place_variant(own_layout, variant_tree, type_id, NO_TAG, forward, repr);
        }
        index += 1;
        variant_tree = tree(variant_tree).next;
    }
    return true;
}

// Find the largest variant, and give its size and its free values to the enum. Gives its number
unsafe fn use_largest_variant(
    own_layout: &mut Layout,
    list: u32,
    type_id: u32,
    repr: &Repr,
) -> u32 {
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let mut largest: u32 = 0;
    let mut align: u64 = 1;
    let mut number: u32 = 0;
    let mut variant_tree = list;
    own_layout.size = 0;
    while variant_tree != 0 {
        let placed = place_variant(own_layout, variant_tree, type_id, NO_TAG, 0, repr);
        align = higher_of(align, placed.align);
        if placed.size >= own_layout.size {
            largest = number;
            use_placed(own_layout, &placed);
        }
        number += 1;
        variant_tree = tree(variant_tree).next;
    }
    own_layout.align = align;
    own_layout.size = round_up(own_layout.size, align);
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    return largest;
}

// The numbers of the variants that need a free value, from first to last
struct OtherVariants {
    first: u32,
    last: u32,
}

unsafe fn other_variants(list: u32, data: u32, type_id: u32) -> OtherVariants {
    let mut others = OtherVariants {
        first: NO_VARIANT,
        last: 0,
    };
    let mut number: u32 = 0;
    let mut variant_tree = list;
    while variant_tree != 0 {
        let needs_value = number != data && !is_absent(variant_tree, type_id);
        if needs_value {
            if others.first == NO_VARIANT {
                others.first = number;
            }
            others.last = number;
        }
        number += 1;
        variant_tree = tree(variant_tree).next;
    }
    return others;
}

// The layout without a tag: the largest variant keeps its place, and its free values say which
// other variant it is. False if this is not possible
unsafe fn free_layout(own_layout: &mut Layout, list: u32, type_id: u32, repr: &Repr) -> bool {
    let data = use_largest_variant(own_layout, list, type_id, repr);
    let others = other_variants(list, data, type_id);
    let count = (others.last - others.first + 1) as u64;
    if count > own_layout.free.count {
        return false;
    }
    if !place_around_free_values(own_layout, list, data, type_id, repr) {
        return false;
    }
    own_layout.data_variant = data;
    own_layout.tag_offset = own_layout.free.offset;
    own_layout.tag_size = own_layout.free.size;
    own_layout.tag_variant = others.first;
    own_layout.tag_count = count as u32;
    take_free_values(own_layout, count);
    return true;
}

// The number that the source gives to a variant, or next if there is none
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
    let constant = finish_type(constant_from(written, item, primitive_type(name)));
    let value = constant_number(constant);
    let upper_bits = upper_value(constant);
    let is_small_negative =
        !is_unsigned_repr(&repr) && upper_bits == ALL_BITS && (value as i64) < 0;
    let fits_in_64_bits = upper_bits == 0 || is_small_negative;
    if !fits_in_64_bits {
        let message = b"rust2 cannot use a variant number above 64 bits";
        fail_at(tree_file(written), tree(written).start as usize, message);
    }
    if is_unsigned_repr(&repr) {
        return value;
    }
    return with_sign(value, primitive_size(name));
}
