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
    free: FreeValues,
}

// Numbers that a field never has: count numbers from first. A bool is 0 or 1, so it has 254 free
// values from 2
#[derive(Clone, Copy)]
struct FreeValues {
    // Place and size of the field
    offset: u64,
    size: u64,
    first: u64,
    count: u64,
}

const NO_FREE_VALUES: FreeValues = FreeValues {
    offset: 0,
    size: 0,
    first: 0,
    count: 0,
};

const NO_VARIANT: u32 = 0xffffffff;
// Size of the tag before the fields, if there is none
const NO_TAG: u64 = 0;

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

const LAST_CHARACTER: u64 = 0x10ffff;

// All the bits of a number of this size are 1
fn largest_number(size: u64) -> u64 {
    if size >= 8 {
        return 0xffffffffffffffff;
    }
    return (1 << (size * 8)) - 1;
}

// The valid numbers are the ones from first to last, and the others are free. first can be after
// last: then the valid numbers go up to the largest one, and continue at 0
fn set_valid(own_layout: &mut Layout, size: u64, first: u64, last: u64) {
    if size > 8 {
        // Only the 0 of NonZero<u128> is used
        if first == 1 {
            own_layout.free = FreeValues {
                offset: 0,
                size,
                first: 0,
                count: 1,
            };
        }
        return;
    }
    let mask = largest_number(size);
    own_layout.free = FreeValues {
        offset: 0,
        size,
        first: (last + 1) & mask,
        count: (first - last - 1) & mask,
    };
}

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
            set_valid(own_layout, 8, 1, largest_number(8));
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
        set_valid(own_layout, 8, 1, largest_number(8));
    }
    // The address of a table of methods is never 0
    let has_table =
        type_info.kind == TypeKind::Pointer && extra_of(type_part(type_id, INSIDE_TYPE)) == TABLE;
    if has_table {
        set_valid(own_layout, 8, 1, largest_number(8));
        own_layout.free.offset = 8;
    }
}

unsafe fn array_layout(own_layout: &mut Layout, type_id: u32) {
    let item = layout_of(type_part(type_id, INSIDE_TYPE));
    own_layout.size = item.size * array_length(type_id);
    own_layout.align = item.align;
    own_layout.has_cell = item.has_cell;
    if own_layout.size != 0 {
        own_layout.free = item.free;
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
    let keep_last = type_info.kind == TypeKind::Tuple;
    let placed = place_fields(own_layout, start, NO_TAG, &plain, keep_last);
    use_placed(own_layout, &placed);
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

// The number 3 of [u8; 3]
unsafe fn array_length(array_type: u32) -> u64 {
    return constant_number(type_part(array_type, ARRAY_COUNT));
}

// Length of an array, or value of a parameter
unsafe fn constant_number(type_id: u32) -> u64 {
    let constant = finish_type(type_id);
    if type_(constant).kind != TypeKind::Number {
        fail_type(b"this constant is not computed: ", constant);
    }
    return number_value(constant);
}

// !null, or u32 is 1.., or i32 is ..0 | 1..
unsafe fn set_pattern(own_layout: &mut Layout, pattern: u32, size: u64) {
    let last = largest_number(size);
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
            let keep_last = has_unsized_parameter(item);
            let placed = place_fields(own_layout, start, NO_TAG, &repr, keep_last);
            use_placed(own_layout, &placed);
        }
        if is_core_type(meaning, b"UnsafeCell") {
            own_layout.has_cell = true;
        }
        let hides_free_values = is_core_type(meaning, b"UnsafeCell") || kind == Def::Union;
        if hides_free_values {
            own_layout.free.count = 0;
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

unsafe fn shape_of<'a>(type_id: u32, variant: u32) -> &'a Shape {
    return shape_with_number(layout_of(type_id).shapes + variant);
}

unsafe fn field_offset(type_id: u32, variant: u32, number: u32) -> u64 {
    return *FIELD_OFFSETS.add((shape_of(type_id, variant).fields + number) as usize);
}

unsafe fn type_of_variant_field(type_id: u32, variant: u32, number: u32) -> u32 {
    return *FIELD_TYPES.add((shape_of(type_id, variant).fields + number) as usize);
}
