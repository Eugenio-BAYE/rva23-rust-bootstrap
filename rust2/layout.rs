// Copyright (C) 2026 Eugenio BAYE

// Size of the types without parameters, and place of their fields
//
// The rules are the ones of rustc, so that the sizes are the same. An address must be a
// multiple of the alignment of its type: a u32 is at 0, 4, 8... So the order of the fields
// matters: u8, u32, u8 takes 12 bytes, but u32, u8, u8 only takes 8. Without repr(C), the
// fields are placed in the order that loses less space.
//
// An enum needs a number that says which variant it is: the tag. Sometimes there is no
// need for one: a reference is never 0, so Option<&u8> uses 0 for None and has the size of
// a reference. These values that a field never has are its free values

struct Layout {
    // 0 not known, 1 now in progress, 2 known
    state: u8,
    // The size is unknown before the program runs: the size here is up to the last field
    is_unsized: bool,
    // No value of this type can exist
    is_void: bool,
    // A shared reference can change this type
    has_cell: bool,
    size: u64,
    align: u64,
    // Place in SHAPES. There is one for a struct, and one for each variant of an enum
    shapes: u32,
    count: u32,
    // The number that says the variant. The size is 0 if there is none
    tag_offset: u64,
    tag_size: u64,
    // Variant with data that uses the free values of one of its fields for the other
    // variants, NO_VARIANT if each variant has its tag. With a tag of size 0, it is the
    // only variant
    data_variant: u32,
    // The free values are for tag_count variants from tag_variant
    first_tag: u64,
    tag_variant: u32,
    tag_count: u32,
    // Values of a field that the type never has: free_count from free_first
    free_offset: u64,
    free_size: u64,
    free_first: u64,
    free_count: u64,
}

const NO_VARIANT: u32 = 0xffffffff;

struct Shape {
    // Place of the fields in FIELD_OFFSETS and in FIELD_TYPES
    fields: u32,
    count: u32,
    // Number of the variant in the source, and value of the tag
    discriminant: u64,
}

// By type
static mut LAYOUTS: *mut Layout = 0 as *mut Layout;
static mut LAYOUTS_COUNT: u32 = 0;
// By type: its place in LAYOUTS, 0 if there is none
static mut LAYOUT_PLACES: *mut u32 = 0 as *mut u32;
static mut SHAPES: *mut Shape = 0 as *mut Shape;
static mut SHAPES_COUNT: u32 = 0;
static mut FIELD_OFFSETS: *mut u64 = 0 as *mut u64;
static mut FIELD_TYPES: *mut u32 = 0 as *mut u32;
static mut FIELDS_COUNT: u32 = 0;

unsafe fn shape_with_number<'a>(number: u32) -> &'a mut Shape {
    return &mut *SHAPES.add(number as usize);
}

unsafe fn init_layout() {
    LAYOUTS = reserve_memory() as *mut Layout;
    LAYOUT_PLACES = reserve_memory() as *mut u32;
    SHAPES = reserve_memory() as *mut Shape;
    FIELD_OFFSETS = reserve_memory() as *mut u64;
    FIELD_TYPES = reserve_memory() as *mut u32;
}

fn round_up(number: u64, align: u64) -> u64 {
    return (number + align - 1) / align * align;
}

unsafe fn primitive_size(name: u32) -> u64 {
    return match name {
        K_BOOL | K_U8 | K_I8 => 1,
        K_U16 | K_I16 | K_F16 => 2,
        K_U32 | K_I32 | K_F32 | K_CHAR => 4,
        K_U64 | K_I64 | K_F64 | K_USIZE | K_ISIZE => 8,
        K_U128 | K_I128 | K_F128 => 16,
        _ => 0,
    };
}

const THIN: u32 = 0;
const LENGTH: u32 = 1;
const TABLE: u32 = 2;

// What a pointer to this type has more than an address
unsafe fn extra_of(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let has_length = type_info.kind == TypeKind::Slice || is_primitive(type_id, K_STR);
    if has_length {
        return LENGTH;
    }
    if type_info.kind == TypeKind::Dyn {
        return TABLE;
    }
    if is_named(type_info, Def::Struct) {
        let last = tree(child(type_tree(type_id), STRUCT_FIELDS)).last;
        if last != 0 {
            let written = type_from(child(last, FIELD_TYPE), type_tree(type_id));
            return extra_of(concrete(written, type_id));
        }
    }
    let has_last_part = type_info.kind == TypeKind::Tuple && type_info.count > 0;
    if has_last_part {
        return extra_of(type_part(type_id, type_info.count - 1));
    }
    return THIN;
}

// A type of an item with the arguments of a copy, without names of traits
unsafe fn concrete(type_id: u32, arguments: u32) -> u32 {
    return finish_type(replace_parameters(type_id, arguments));
}

// #[repr]

struct Repr {
    is_c: bool,
    // 0 if there is none
    integer: u32,
    packed: u64,
    align: u64,
}

// The words in #[repr(...)]
unsafe fn read_repr(attribute: u32, found_repr: &mut Repr) {
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        let word = token(i).value;
        let has_number = is_open(i + 1, b'(');
        let number_info = if has_number {
            integer_value(token_text(token(i + 2))).low
        } else {
            1
        };
        if word == K_PACKED {
            found_repr.packed = number_info;
        }
        let is_larger_align = word == K_ALIGN && number_info > found_repr.align;
        if is_larger_align {
            found_repr.align = number_info;
        }
        if is_integer_name(word) {
            found_repr.integer = word;
        }
        let is_word_c = token(i).kind == TokenKind::Name && same_text(token_text(token(i)), b"C");
        if is_word_c {
            found_repr.is_c = true;
        }
        i += if has_number { 4 } else { 1 };
    }
}

unsafe fn repr_of(item: u32) -> Repr {
    let mut found_repr = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    let mut attribute = attributes_of(item);
    while attribute != 0 {
        if meta_name(attribute) == K_REPR {
            read_repr(attribute, &mut found_repr);
        }
        attribute = tree(attribute).next;
    }
    return found_repr;
}

// Fields

unsafe fn push_field_types(fields: u32, type_id: u32) {
    let mut field = tree(fields).first;
    while field != 0 {
        let written = type_from(child(field, FIELD_TYPE), type_tree(type_id));
        push_type(concrete(written, type_id));
        field = tree(field).next;
    }
}

unsafe fn add_shape(discriminant: u64) {
    SHAPES_COUNT += 1;
    *shape_with_number(SHAPES_COUNT) = Shape {
        fields: FIELDS_COUNT,
        count: 0,
        discriminant,
    };
}

// The fields of the last struct or variant that got their places
// There is no field with a size: larger than all the alignments
const NO_FIRST: u64 = 256;
const LARGEST_TAG: u64 = 16;
const LAST_CHARACTER: u64 = 0x10ffff;
static mut PLACED_SIZE: u64 = 0;
static mut PLACED_ALIGN: u64 = 1;
static mut PLACED_FREE_OFFSET: u64 = 0;
static mut PLACED_FREE_SIZE: u64 = 0;
static mut PLACED_FREE_FIRST: u64 = 0;
static mut PLACED_FREE_COUNT: u64 = 0;
// Alignment of its first field in memory, 256 if there is none
static mut PLACED_FIRST_ALIGN: u64 = 0;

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

// Free values of a number from first to last. The values can go after the largest one
// and continue at 0
fn set_valid(own_layout: &mut Layout, size: u64, first: u64, last: u64) {
    if size > 8 {
        // Only the 0 of NonZero<u128> is used
        if first == 1 {
            own_layout.free_size = size;
            own_layout.free_offset = 0;
            own_layout.free_first = 0;
            own_layout.free_count = 1;
        }
        return;
    }
    let mask: u64 = if size == 8 {
        0xffffffffffffffff
    } else {
        (1 << size * 8) - 1
    };
    own_layout.free_size = size;
    own_layout.free_offset = 0;
    own_layout.free_first = last + 1 & mask;
    own_layout.free_count = first - last - 1 & mask;
}

// Layout of a type

// Size, alignment and places of the fields of a type. It is computed once
unsafe fn layout_of<'a>(type_id: u32) -> &'a mut Layout {
    let place = LAYOUT_PLACES.add(type_id as usize);
    if *place == 0 {
        LAYOUTS_COUNT += 1;
        *place = LAYOUTS_COUNT;
    }
    let own_layout = &mut *LAYOUTS.add(*place as usize);
    if own_layout.state == 2 {
        return own_layout;
    }
    if own_layout.state == 1 {
        stop_with_message(b"a type has itself inside");
    }
    own_layout.state = 1;
    own_layout.align = 1;
    own_layout.data_variant = NO_VARIANT;
    let type_info = type_(type_id);
    let start = STACK_COUNT;
    let plain = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    match type_info.kind {
        TypeKind::Primitive => primitive_layout(own_layout, type_id),
        TypeKind::Reference | TypeKind::Pointer => pointer_layout(own_layout, type_id),
        TypeKind::FunctionPointer => {
            own_layout.size = 8;
            own_layout.align = 8;
            set_valid(own_layout, 8, 1, 0xffffffffffffffff);
        }
        TypeKind::Array => array_layout(own_layout, type_id),
        TypeKind::Slice => {
            own_layout.align = layout_of(type_part(type_id, INSIDE_TYPE)).align;
            own_layout.is_unsized = true;
        }
        TypeKind::Dyn => own_layout.is_unsized = true,
        TypeKind::Tuple | TypeKind::Closure => tuple_layout(own_layout, type_id),
        TypeKind::Pattern => {
            let inside = layout_of(type_part(type_id, INSIDE_TYPE));
            own_layout.size = inside.size;
            own_layout.align = inside.align;
            set_pattern(
                own_layout,
                child(type_info.subject, TYPE_PATTERN),
                inside.size,
            );
        }
        TypeKind::Named => named_layout(own_layout, type_id),
        TypeKind::Never => own_layout.is_void = true,
        TypeKind::FunctionItem => {}
        _ => fail_type(b"this type has no size: ", type_id),
    }
    own_layout.state = 2;
    return own_layout;
}

unsafe fn primitive_layout(own_layout: &mut Layout, type_id: u32) {
    let type_info = type_(type_id);
    own_layout.size = primitive_size(type_info.subject);
    if own_layout.size != 0 {
        own_layout.align = own_layout.size;
    }
    own_layout.is_unsized = type_info.subject == K_STR;
    if type_info.subject == K_BOOL {
        set_valid(own_layout, 1, 0, 1);
    }
    if type_info.subject == K_CHAR {
        set_valid(own_layout, 4, 0, LAST_CHARACTER);
    }
}

unsafe fn pointer_layout(own_layout: &mut Layout, type_id: u32) {
    let type_info = type_(type_id);
    own_layout.size = if extra_of(type_part(type_id, INSIDE_TYPE)) == THIN {
        8
    } else {
        16
    };
    own_layout.align = 8;
    if type_info.kind == TypeKind::Reference {
        set_valid(own_layout, 8, 1, 0xffffffffffffffff);
    }
    // The address of a table of methods is never 0
    let has_table =
        type_info.kind == TypeKind::Pointer && extra_of(type_part(type_id, INSIDE_TYPE)) == TABLE;
    if has_table {
        set_valid(own_layout, 8, 1, 0xffffffffffffffff);
        own_layout.free_offset = 8;
    }
}

unsafe fn array_layout(own_layout: &mut Layout, type_id: u32) {
    let one = layout_of(type_part(type_id, INSIDE_TYPE));
    own_layout.size = one.size * array_length(type_id);
    own_layout.align = one.align;
    own_layout.has_cell = one.has_cell;
    if own_layout.size != 0 {
        own_layout.free_offset = one.free_offset;
        own_layout.free_size = one.free_size;
        own_layout.free_first = one.free_first;
        own_layout.free_count = one.free_count;
    }
}

unsafe fn tuple_layout(own_layout: &mut Layout, type_id: u32) {
    let type_info = type_(type_id);
    let start = STACK_COUNT;
    let plain = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    if type_info.kind == TypeKind::Closure {
        push_captures(type_id);
    } else {
        push_parts(type_id);
    }
    one_shape(own_layout, start);
    place_fields(
        own_layout,
        start,
        0,
        &plain,
        type_info.kind == TypeKind::Tuple,
    );
    use_placed(own_layout);
}

// Types of what a closure keeps
unsafe fn push_captures(type_id: u32) {
    let start = STACK_COUNT;
    push_after(type_id, 2);
    let arguments = new_type(TypeKind::Tuple, 0, 0, start);
    let mut capture_number = first_capture_of(type_(type_id).subject);
    while capture_number != 0 {
        let capture = capture_with_number(capture_number);
        let one = concrete(
            place_type(
                type_of_variable(capture.variable),
                capture.steps,
                capture.steps_count,
            ),
            arguments,
        );
        push_type(if capture.mode == BY_COPY {
            one
        } else {
            type_of(TypeKind::Reference, (capture.mode == BY_MUT) as u32, one)
        });
        capture_number = capture.next;
    }
}

// Shape of a struct or a tuple. Its fields have their layouts first, because the shapes
// of a type are together
unsafe fn one_shape(own_layout: &mut Layout, start: usize) {
    let mut i = start;
    while i < STACK_COUNT {
        layout_of(*STACK.add(i));
        i += 1;
    }
    add_shape(0);
    own_layout.shapes = SHAPES_COUNT;
    own_layout.count = 1;
}

// Size of an array, or value of a parameter
// The number 3 of [u8; 3]
unsafe fn array_length(array_type: u32) -> u64 {
    return constant_number(type_part(array_type, ARRAY_COUNT));
}

unsafe fn constant_number(type_id: u32) -> u64 {
    let constant = finish_type(type_id);
    if type_(constant).kind != TypeKind::Number {
        fail_type(b"this constant is not computed: ", constant);
    }
    return number_value(constant);
}

// !null, or u32 is 1.., or i32 is ..0 | 1..
unsafe fn set_pattern(own_layout: &mut Layout, pattern: u32, size: u64) {
    let last: u64 = if size >= 8 {
        0xffffffffffffffff
    } else {
        (1 << size * 8) - 1
    };
    if tree(pattern).kind == Node::PatternOr {
        // The free values are between the two ranges
        let one = tree(pattern).first;
        let next_start = tree(tree(one).next).first;
        let last_value = child(one, RANGE_LAST);
        set_valid(
            own_layout,
            size,
            pattern_number(next_start),
            pattern_number(last_value) - 1 & last,
        );
        return;
    }
    if tree(pattern).kind != Node::PatternRange {
        set_valid(own_layout, 8, 1, last);
        return;
    }
    let end = child(pattern, RANGE_LAST);
    let mut to = last;
    if tree(end).kind != Node::Nothing {
        to = pattern_number(end);
        if tree(pattern).value == TWO_DOTS {
            to -= 1;
        }
    }
    let valid_start = pattern_number(tree(pattern).first);
    set_valid(own_layout, size, valid_start, to);
}

unsafe fn pattern_number(value_tree: u32) -> u64 {
    let node = tree(value_tree);
    if node.kind == Node::Unary {
        return 0 - pattern_number(node.first);
    }
    let is_character =
        node.kind == Node::Literal && token(node.value as usize).kind == TokenKind::Character;
    if is_character {
        let text = token_text(token(node.value as usize));
        return character_value(text, 1).value as u64;
    }
    return constant_number(constant_from(value_tree, 0, 0));
}

unsafe fn is_core_type(meaning: u32, name: &[u8]) -> bool {
    return is_core_trait(meaning) && same_text(definition_name(meaning), name);
}

// The types of the fields are on STACK from start. All the fields begin at 0
unsafe fn union_layout(own_layout: &mut Layout, start: usize, packed: u64) {
    let count = STACK_COUNT - start;
    let types = new_type(TypeKind::Tuple, 0, 0, start);
    shape_with_number(SHAPES_COUNT).count = count as u32;
    let mut i: usize = 0;
    while i < count {
        let field_layout = layout_of(type_part(types, i as u32));
        let is_align_reduced = packed != 0 && field_layout.align > packed;
        let own = if is_align_reduced {
            packed
        } else {
            field_layout.align
        };
        if own > own_layout.align {
            own_layout.align = own;
        }
        if field_layout.size > own_layout.size {
            own_layout.size = field_layout.size;
        }
        *FIELD_OFFSETS.add(FIELDS_COUNT as usize) = 0;
        *FIELD_TYPES.add(FIELDS_COUNT as usize) = type_part(types, i as u32);
        FIELDS_COUNT += 1;
        i += 1;
    }
}

unsafe fn named_layout(own_layout: &mut Layout, type_id: u32) {
    let meaning = type_(type_id).subject;
    let item = type_tree(type_id);
    let start = STACK_COUNT;
    let repr = repr_of(item);
    let kind = definition(meaning).kind;
    if kind == Def::ForeignType {
        own_layout.is_unsized = true;
        return;
    }
    if kind == Def::Enum {
        enum_layout(own_layout, type_id, &repr);
    } else {
        push_field_types(child(item, STRUCT_FIELDS), type_id);
        one_shape(own_layout, start);
        if kind == Def::Union {
            union_layout(own_layout, start, repr.packed);
        } else {
            place_fields(own_layout, start, 0, &repr, has_unsized_parameter(item));
            use_placed(own_layout);
        }
        if is_core_type(meaning, b"UnsafeCell") {
            own_layout.has_cell = true;
        }
        let hides_free_values = is_core_type(meaning, b"UnsafeCell") || kind == Def::Union;
        if hides_free_values {
            own_layout.free_count = 0;
        }
    }
    if repr.align > own_layout.align {
        own_layout.align = repr.align;
    }
    if !own_layout.is_unsized {
        own_layout.size = round_up(own_layout.size, own_layout.align);
    }
}

// ?Sized
unsafe fn has_unsized_bound(bounds: u32) -> bool {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        if can_lack_size(bound) {
            return true;
        }
        bound = tree(bound).next;
    }
    return false;
}

unsafe fn has_unsized_predicate(clause: u32) -> bool {
    let mut predicate = tree(clause).first;
    while predicate != 0 {
        if has_unsized_bound(child(predicate, PREDICATE_BOUNDS)) {
            return true;
        }
        predicate = tree(predicate).next;
    }
    return false;
}

// S<[T; 3]> can become S<[T]>, so the fields must have the same places
unsafe fn has_unsized_parameter(item: u32) -> bool {
    let last = tree(child(item, STRUCT_FIELDS)).last;
    if last == 0 {
        return false;
    }
    let last_type = type_from(child(last, FIELD_TYPE), item);
    let type_kind = type_(last_type).kind;
    let is_unsized_type = type_kind == TypeKind::Slice || type_kind == TypeKind::Dyn;
    if is_unsized_type {
        return true;
    }
    let mut parameter = tree(child(item, ITEM_GENERICS)).first;
    while parameter != 0 {
        let is_unsized =
            tree(parameter).kind == Node::TypeParameter && has_unsized_bound(tree(parameter).first);
        if is_unsized {
            return true;
        }
        parameter = tree(parameter).next;
    }
    let mut clause = tree(item).first;
    while clause != 0 {
        let is_unsized = tree(clause).kind == Node::Where && has_unsized_predicate(clause);
        if is_unsized {
            return true;
        }
        clause = tree(clause).next;
    }
    return false;
}

// Enums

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

unsafe fn is_unsigned_repr(repr: &Repr) -> bool {
    return repr.integer != 0 && name_text(repr.integer)[0] == b'u';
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
    let free_count = own_layout.free_count;
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    tag_layout(own_layout, list, type_id, repr, &step);
    let is_tag_better = own_layout.size < free_size
        || own_layout.size == free_size && own_layout.free_count >= free_count;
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
        place_variant(own_layout, variant_tree, type_id, 0, 0, repr);
        if index == own_layout.data_variant {
            use_placed(own_layout);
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
        place_variant(own_layout, variant_tree, type_id, used, 0, repr);
        first_align = lower_of(first_align, PLACED_FIRST_ALIGN);
        own_layout.size = higher_of(own_layout.size, PLACED_SIZE);
        own_layout.align = higher_of(own_layout.align, PLACED_ALIGN);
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
    own_layout.free_count = 0;
    if tag <= 8 {
        set_valid(own_layout, tag, statement.lowest, statement.highest);
        return;
    }
    own_layout.free_size = tag;
    own_layout.free_offset = 0;
    own_layout.free_first = statement.highest + 1;
    own_layout.free_count = statement.lowest - statement.highest - 1;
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
) {
    let start = STACK_COUNT;
    push_field_types(child(variant_tree, VARIANT_FIELDS), type_id);
    add_shape(0);
    place_fields(own_layout, start, used, repr, false);
    PLACED_ALIGN = higher_of(PLACED_ALIGN, repr.align);
    PLACED_SIZE = round_up(PLACED_SIZE, PLACED_ALIGN);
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
}

// The other variants use count of the free values. first_tag is the first one that they use
unsafe fn take_free_values(own_layout: &mut Layout, count: u64) {
    // Valid values now, from start to end
    let mask: u64 = if own_layout.free_size >= 8 {
        0xffffffffffffffff
    } else {
        (1 << own_layout.free_size * 8) - 1
    };
    let start = own_layout.free_first + own_layout.free_count & mask;
    let end = own_layout.free_first - 1 & mask;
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
    own_layout.free_count -= count;
    if is_before_start {
        own_layout.first_tag = start - count & mask;
    } else {
        own_layout.first_tag = own_layout.free_first;
        own_layout.free_first = own_layout.free_first + count & mask;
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
        place_variant(own_layout, variant_tree, type_id, 0, 0, repr);
        let reaches_free_place = index != data && PLACED_SIZE > own_layout.free_offset;
        if reaches_free_place {
            let forward = round_up(own_layout.free_offset + own_layout.free_size, PLACED_ALIGN);
            if forward + PLACED_SIZE > own_layout.size {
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
        place_variant(own_layout, variant_tree, type_id, 0, 0, repr);
        align = higher_of(align, PLACED_ALIGN);
        if PLACED_SIZE >= own_layout.size {
            data = index;
            use_placed(own_layout);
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
    if count > own_layout.free_count {
        return false;
    }
    own_layout.align = align;
    own_layout.size = round_up(own_layout.size, align);
    if !place_around_free_values(own_layout, list, data, type_id, repr) {
        return false;
    }
    own_layout.data_variant = data;
    own_layout.tag_offset = own_layout.free_offset;
    own_layout.tag_size = own_layout.free_size;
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

unsafe fn shape_of<'a>(type_id: u32, variant: u32) -> &'a Shape {
    return shape_with_number(layout_of(type_id).shapes + variant);
}

unsafe fn field_offset(type_id: u32, variant: u32, number: u32) -> u64 {
    return *FIELD_OFFSETS.add((shape_of(type_id, variant).fields + number) as usize);
}

unsafe fn type_of_variant_field(type_id: u32, variant: u32, number: u32) -> u32 {
    return *FIELD_TYPES.add((shape_of(type_id, variant).fields + number) as usize);
}
