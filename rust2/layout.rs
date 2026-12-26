// SPDX-License-Identifier: GPL-3.0-or-later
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
static mut SHAPES: *mut Shape = 0 as *mut Shape;
static mut SHAPES_COUNT: u32 = 0;
static mut FIELD_OFFSETS: *mut u64 = 0 as *mut u64;
static mut FIELD_TYPES: *mut u32 = 0 as *mut u32;
static mut FIELDS_COUNT: u32 = 0;

unsafe fn init_layout() {
    LAYOUTS = reserve() as *mut Layout;
    SHAPES = reserve() as *mut Shape;
    FIELD_OFFSETS = reserve() as *mut u64;
    FIELD_TYPES = reserve() as *mut u32;
}

fn round_up(n: u64, align: u64) -> u64 {
    return (n + align - 1) / align * align;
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
unsafe fn extra_of(t: u32) -> u32 {
    let x = type_(t);
    let has_length = x.is == Is::Slice || is_primitive(t, K_STR);
    if has_length {
        return LENGTH;
    }
    if x.is == Is::Dyn {
        return TABLE;
    }
    if is_named(x, Def::Struct) {
        let last = tree(child(type_tree(t), STRUCT_FIELDS)).last;
        if last != 0 {
            return extra_of(concrete(
                type_from(child(last, FIELD_TYPE), type_tree(t)),
                t,
            ));
        }
    }
    let has_last_part = x.is == Is::Tuple && x.count > 0;
    if has_last_part {
        return extra_of(part(t, x.count - 1));
    }
    return THIN;
}

// A type of an item with the arguments of a copy, without names of traits
unsafe fn concrete(t: u32, arguments: u32) -> u32 {
    return finish(replace(t, arguments));
}

// #[repr]

struct Repr {
    is_c: bool,
    // 0 if there is none
    integer: u32,
    packed: u64,
    align: u64,
}

unsafe fn repr_of(item: u32) -> Repr {
    let mut r = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    let mut a = tree(item).attributes;
    while a != 0 {
        if meta_name(a) == K_REPR {
            let mut i = tree(a).other as usize + 2;
            while token(i).kind == Kind::Name || is_symbol(i, b',') {
                let word = token(i).value;
                let has_number = is_open(i + 1, b'(');
                let n = if has_number {
                    integer_value(token_text(token(i + 2))).low
                } else {
                    1
                };
                if word == K_PACKED {
                    r.packed = n;
                }
                let is_larger_align = word == K_ALIGN && n > r.align;
                if is_larger_align {
                    r.align = n;
                }
                if is_integer_name(word) {
                    r.integer = word;
                }
                if token(i).kind == Kind::Name && same_text(token_text(token(i)), b"C") {
                    r.is_c = true;
                }
                i += if has_number { 4 } else { 1 };
            }
        }
        a = tree(a).next;
    }
    return r;
}

// Fields

unsafe fn push_field_types(fields: u32, t: u32) {
    let mut f = tree(fields).first;
    while f != 0 {
        push(concrete(type_from(child(f, FIELD_TYPE), type_tree(t)), t));
        f = tree(f).next;
    }
}

unsafe fn add_shape(discriminant: u64) {
    SHAPES_COUNT += 1;
    *SHAPES.add(SHAPES_COUNT as usize) = Shape {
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

fn higher_of(a: u64, b: u64) -> u64 {
    return if a > b { a } else { b };
}

fn lower_of(a: u64, b: u64) -> u64 {
    return if a < b { a } else { b };
}

fn zeros_after(n: u64) -> u64 {
    if n == 0 {
        return 64;
    }
    let mut left = n;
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

fn alignment_group(f: &Layout, o: &Order) -> u64 {
    if o.packed != 0 {
        return lower_of(f.align, o.packed);
    }
    let group = zeros_after(higher_of(f.align, f.size));
    if o.most_free == 0 {
        return group;
    }
    if !o.is_end {
        return lower_of(zeros_after(o.most_align), group);
    }
    return if f.free_count == o.most_free {
        zeros_after(f.align)
    } else {
        group
    };
}

// The order of rustc, so that the types have the same size
fn is_before(a: &Layout, b: &Layout, o: &Order) -> bool {
    let first = alignment_group(a, o);
    let second = alignment_group(b, o);
    if o.used != 0 {
        if first != second {
            return first < second;
        }
        return a.free_count < b.free_count;
    }
    if first != second {
        return first > second;
    }
    if a.free_count != b.free_count {
        return (a.free_count > b.free_count) != o.is_end;
    }
    if a.free_count == 0 {
        return false;
    }
    if !o.is_end {
        return a.free_offset < b.free_offset;
    }
    return a.size - a.free_size - a.free_offset > b.size - b.free_size - b.free_offset;
}

// Give a place to the fields whose types are on STACK from start. The first ones, whose
// count is ordered, can change their order
unsafe fn place_ordered(start: usize, count: usize, ordered: usize, rules: &Order) {
    let fields = FIELDS_COUNT as usize;
    let order = STACK_COUNT;
    let mut i: usize = 0;
    while i < count {
        push(i as u32);
        let mut place = i;
        while i < ordered
            && place > 0
            && is_before(
                layout(*STACK.add(start + i)),
                layout(*STACK.add(start + *STACK.add(order + place - 1) as usize)),
                rules,
            )
        {
            *STACK.add(order + place) = *STACK.add(order + place - 1);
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
        let t = *STACK.add(start + field_number);
        let field_layout = layout(t);
        let own = if rules.packed != 0 {
            lower_of(field_layout.align, rules.packed)
        } else {
            field_layout.align
        };
        offset = round_up(offset, own);
        *FIELD_OFFSETS.add(fields + field_number) = offset;
        *FIELD_TYPES.add(fields + field_number) = t;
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
    let mut ordered = if repr.is_c || repr.integer != 0 {
        0
    } else {
        count
    };
    let has_unplaced_last = keep_last && ordered != 0;
    if has_unplaced_last {
        ordered -= 1;
    }
    // The layouts inside can add fields too
    let mut i: usize = 0;
    while i < count {
        let field_layout = layout(*STACK.add(start + i));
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
    (*SHAPES.add(SHAPES_COUNT as usize)).fields = FIELDS_COUNT;
    (*SHAPES.add(SHAPES_COUNT as usize)).count = count as u32;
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

unsafe fn use_placed(l: &mut Layout) {
    l.size = PLACED_SIZE;
    l.align = PLACED_ALIGN;
    l.free_offset = PLACED_FREE_OFFSET;
    l.free_size = PLACED_FREE_SIZE;
    l.free_first = PLACED_FREE_FIRST;
    l.free_count = PLACED_FREE_COUNT;
}

// Free values of a number from first to last. The values can go after the largest one
// and continue at 0
fn set_valid(l: &mut Layout, size: u64, first: u64, last: u64) {
    if size > 8 {
        // Only the 0 of NonZero<u128> is used
        if first == 1 {
            l.free_size = size;
            l.free_offset = 0;
            l.free_first = 0;
            l.free_count = 1;
        }
        return;
    }
    let mask: u64 = if size == 8 {
        0xffffffffffffffff
    } else {
        (1 << size * 8) - 1
    };
    l.free_size = size;
    l.free_offset = 0;
    l.free_first = last + 1 & mask;
    l.free_count = first - last - 1 & mask;
}

// Layout of a type

unsafe fn layout<'a>(t: u32) -> &'a mut Layout {
    let own_layout = &mut *LAYOUTS.add(t as usize);
    if own_layout.state == 2 {
        return own_layout;
    }
    if own_layout.state == 1 {
        stop(b"a type has itself inside");
    }
    own_layout.state = 1;
    own_layout.align = 1;
    own_layout.data_variant = NO_VARIANT;
    let type_info = type_(t);
    let start = STACK_COUNT;
    let plain = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    match type_info.is {
        Is::Primitive => primitive_layout(own_layout, t),
        Is::Reference | Is::Pointer => pointer_layout(own_layout, t),
        Is::FunctionPointer => {
            own_layout.size = 8;
            own_layout.align = 8;
            set_valid(own_layout, 8, 1, 0xffffffffffffffff);
        }
        Is::Array => array_layout(own_layout, t),
        Is::Slice => {
            own_layout.align = layout(part(t, 0)).align;
            own_layout.is_unsized = true;
        }
        Is::Dyn => own_layout.is_unsized = true,
        Is::Tuple | Is::Closure => tuple_layout(own_layout, t),
        Is::Pattern => {
            let inside = layout(part(t, 0));
            own_layout.size = inside.size;
            own_layout.align = inside.align;
            set_pattern(own_layout, child(type_info.a, TYPE_PATTERN), inside.size);
        }
        Is::Named => named_layout(own_layout, t),
        Is::Never => own_layout.is_void = true,
        Is::FunctionItem => {}
        _ => fail_type(b"this type has no size: ", t),
    }
    own_layout.state = 2;
    return own_layout;
}

unsafe fn primitive_layout(l: &mut Layout, t: u32) {
    let x = type_(t);
    l.size = primitive_size(x.a);
    if l.size != 0 {
        l.align = l.size;
    }
    l.is_unsized = x.a == K_STR;
    if x.a == K_BOOL {
        set_valid(l, 1, 0, 1);
    }
    if x.a == K_CHAR {
        set_valid(l, 4, 0, LAST_CHARACTER);
    }
}

unsafe fn pointer_layout(l: &mut Layout, t: u32) {
    let x = type_(t);
    l.size = if extra_of(part(t, 0)) == THIN { 8 } else { 16 };
    l.align = 8;
    if x.is == Is::Reference {
        set_valid(l, 8, 1, 0xffffffffffffffff);
    }
    // The address of a table of methods is never 0
    let has_table = x.is == Is::Pointer && extra_of(part(t, 0)) == TABLE;
    if has_table {
        set_valid(l, 8, 1, 0xffffffffffffffff);
        l.free_offset = 8;
    }
}

unsafe fn array_layout(l: &mut Layout, t: u32) {
    let one = layout(part(t, 0));
    l.size = one.size * constant_number(part(t, 1));
    l.align = one.align;
    l.has_cell = one.has_cell;
    if l.size != 0 {
        l.free_offset = one.free_offset;
        l.free_size = one.free_size;
        l.free_first = one.free_first;
        l.free_count = one.free_count;
    }
}

unsafe fn tuple_layout(l: &mut Layout, t: u32) {
    let x = type_(t);
    let start = STACK_COUNT;
    let plain = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    if x.is == Is::Closure {
        push_captures(t);
    } else {
        push_parts(t);
    }
    one_shape(l, start);
    place_fields(l, start, 0, &plain, x.is == Is::Tuple);
    use_placed(l);
}

// Types of what a closure keeps
unsafe fn push_captures(t: u32) {
    let start = STACK_COUNT;
    push_after(t, 2);
    let arguments = new_type(Is::Tuple, 0, 0, start);
    let mut n = *CAPTURE_FIRST.add(type_(t).a as usize);
    while n != 0 {
        let c = &*CAPTURES.add(n as usize);
        let one = concrete(
            place_type(
                *VARIABLE_TYPES.add(c.variable as usize),
                c.steps,
                c.steps_count,
            ),
            arguments,
        );
        push(if c.mode == BY_COPY {
            one
        } else {
            type_of(Is::Reference, (c.mode == BY_MUT) as u32, one)
        });
        n = c.next;
    }
}

// Shape of a struct or a tuple. Its fields have their layouts first, because the shapes
// of a type are together
unsafe fn one_shape(l: &mut Layout, start: usize) {
    let mut i = start;
    while i < STACK_COUNT {
        layout(*STACK.add(i));
        i += 1;
    }
    add_shape(0);
    l.shapes = SHAPES_COUNT;
    l.count = 1;
}

// Size of an array, or value of a parameter
unsafe fn constant_number(t: u32) -> u64 {
    let k = finish(t);
    if type_(k).is != Is::Number {
        fail_type(b"this constant is not computed: ", k);
    }
    return number_value(k);
}

// !null, or u32 is 1.., or i32 is ..0 | 1..
unsafe fn set_pattern(l: &mut Layout, p: u32, size: u64) {
    let last: u64 = if size >= 8 {
        0xffffffffffffffff
    } else {
        (1 << size * 8) - 1
    };
    if tree(p).kind == Node::PatternOr {
        // The free values are between the two ranges
        let one = tree(p).first;
        set_valid(
            l,
            size,
            pattern_number(tree(tree(one).next).first),
            pattern_number(child(one, RANGE_LAST)) - 1 & last,
        );
        return;
    }
    if tree(p).kind != Node::PatternRange {
        set_valid(l, 8, 1, last);
        return;
    }
    let end = child(p, RANGE_LAST);
    let mut to = last;
    if tree(end).kind != Node::Nothing {
        to = pattern_number(end);
        if tree(p).value == TWO_DOTS {
            to -= 1;
        }
    }
    set_valid(l, size, pattern_number(tree(p).first), to);
}

unsafe fn pattern_number(v: u32) -> u64 {
    let x = tree(v);
    if x.kind == Node::Unary {
        return 0 - pattern_number(x.first);
    }
    let is_character = x.kind == Node::Literal && token(x.value as usize).kind == Kind::Character;
    if is_character {
        return character_value(token_text(token(x.value as usize)), 1).value as u64;
    }
    return constant_number(constant_from(v, 0));
}

unsafe fn is_core_type(d: u32, name: &[u8]) -> bool {
    return is_core_trait(d) && same_text(name_text(definition(d).name), name);
}

unsafe fn named_layout(own_layout: &mut Layout, t: u32) {
    let meaning = type_(t).a;
    let item = type_tree(t);
    let start = STACK_COUNT;
    let repr = repr_of(item);
    let kind = definition(meaning).kind;
    if kind == Def::ForeignType {
        own_layout.is_unsized = true;
        return;
    }
    if kind == Def::Enum {
        enum_layout(own_layout, t, &repr);
    } else {
        push_field_types(child(item, STRUCT_FIELDS), t);
        one_shape(own_layout, start);
        if kind == Def::Union {
            let count = STACK_COUNT - start;
            let types = new_type(Is::Tuple, 0, 0, start);
            (*SHAPES.add(SHAPES_COUNT as usize)).count = count as u32;
            let mut i: usize = 0;
            while i < count {
                let field_layout = layout(part(types, i as u32));
                let own = if repr.packed != 0 && field_layout.align > repr.packed {
                    repr.packed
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
                *FIELD_TYPES.add(FIELDS_COUNT as usize) = part(types, i as u32);
                FIELDS_COUNT += 1;
                i += 1;
            }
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

// S<[T; 3]> can become S<[T]>, so the fields must have the same places
unsafe fn has_unsized_parameter(item: u32) -> bool {
    let last = tree(child(item, STRUCT_FIELDS)).last;
    if last == 0 {
        return false;
    }
    let is = type_(type_from(child(last, FIELD_TYPE), item)).is;
    let is_unsized_type = is == Is::Slice || is == Is::Dyn;
    if is_unsized_type {
        return true;
    }
    let mut parameter = tree(child(item, ITEM_GENERICS)).first;
    while parameter != 0 {
        if tree(parameter).kind == Node::TypeParameter {
            if has_unsized_bound(tree(parameter).first) {
                return true;
            }
        }
        parameter = tree(parameter).next;
    }
    let mut clause = tree(item).first;
    while clause != 0 {
        if tree(clause).kind == Node::Where {
            parameter = tree(clause).first;
            while parameter != 0 {
                if has_unsized_bound(child(parameter, PREDICATE_BOUNDS)) {
                    return true;
                }
                parameter = tree(parameter).next;
            }
        }
        clause = tree(clause).next;
    }
    return false;
}

// Enums

// First variant of an enum, or 0. The next ones follow it
unsafe fn first_variant(item: u32) -> u32 {
    let mut c = tree(item).first;
    while c != 0 && tree(c).kind != Node::Variant {
        c = tree(c).next;
    }
    return c;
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

unsafe fn is_unsigned_repr(r: &Repr) -> bool {
    return r.integer != 0 && name_text(r.integer)[0] == b'u';
}

unsafe fn variants_summary(t: u32, r: &Repr) -> VariantsSummary {
    let item = type_tree(t);
    // The signs are changed for an order without signs
    let flip: u64 = if is_unsigned_repr(r) { 0 } else { 1 << 63 };
    let mut s = VariantsSummary {
        count: 0,
        real_count: 0,
        real_variant: 0,
        is_void: true,
        align: 1,
        lowest: !0,
        highest: 0,
    };
    let mut next: u64 = 0;
    let mut v = first_variant(item);
    while v != 0 {
        s.align = higher_of(s.align, variant_align(v, t));
        next = discriminant_of(v, item, next);
        if !is_absent(v, t) {
            s.real_count += 1;
            s.real_variant = s.count;
        }
        let can_exist = r.is_c || !is_void_variant(v, t);
        if can_exist {
            s.is_void = false;
            s.lowest = lower_of(s.lowest, next ^ flip);
            s.highest = higher_of(s.highest, next ^ flip);
        }
        next += 1;
        s.count += 1;
        v = tree(v).next;
    }
    if s.lowest > s.highest {
        s.lowest = flip;
        s.highest = flip;
    }
    s.lowest = s.lowest ^ flip;
    s.highest = s.highest ^ flip;
    return s;
}

unsafe fn variant_align(v: u32, t: u32) -> u64 {
    let start = STACK_COUNT;
    push_field_types(child(v, VARIANT_FIELDS), t);
    let mut align: u64 = 1;
    let mut i = start;
    while i < STACK_COUNT {
        align = higher_of(align, layout(*STACK.add(i)).align);
        i += 1;
    }
    STACK_COUNT = start;
    return align;
}

unsafe fn enum_layout(l: &mut Layout, t: u32, r: &Repr) {
    let s = variants_summary(t, r);
    let list = first_variant(type_tree(t));
    l.count = s.count;
    l.shapes = SHAPES_COUNT + 1;
    l.is_void = s.is_void;
    if s.count == 0 {
        return;
    }
    let is_normal = r.integer == 0 && !r.is_c;
    let has_one_variant = is_normal && s.real_count < 2;
    if has_one_variant {
        l.data_variant = s.real_variant;
        one_variant_layout(l, list, t, r);
        l.is_void = s.is_void;
        return;
    }
    // Both layouts are tried, the first one again if it is better
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let has_free = is_normal && s.count > 1 && free_layout(l, list, t, r);
    let free_size = l.size;
    let free_count = l.free_count;
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    tag_layout(l, list, t, r, &s);
    let is_tag_better = l.size < free_size || l.size == free_size && l.free_count >= free_count;
    let is_free_layout_better = has_free && !is_tag_better;
    if is_free_layout_better {
        SHAPES_COUNT = shapes;
        FIELDS_COUNT = fields;
        free_layout(l, list, t, r);
    }
    l.is_void = s.is_void;
}

// The other variants have no place, but their fields have one
unsafe fn one_variant_layout(l: &mut Layout, list: u32, t: u32, r: &Repr) {
    let mut n: u32 = 0;
    let mut v = list;
    while v != 0 {
        place_variant(l, v, t, 0, 0, r);
        if n == l.data_variant {
            use_placed(l);
        }
        n += 1;
        v = tree(v).next;
    }
}

unsafe fn smallest_tag(r: &Repr, s: &VariantsSummary) -> u64 {
    if r.integer != 0 {
        return primitive_size(r.integer);
    }
    if r.is_c {
        return 4;
    }
    let is_never_negative = is_unsigned_repr(r) || (s.lowest as i64) >= 0;
    if is_never_negative {
        return number_size(s.highest);
    }
    return number_size(higher_of(!s.lowest * 2, s.highest * 2));
}

// A number before the fields says which variant it is
unsafe fn tag_layout(l: &mut Layout, list: u32, t: u32, r: &Repr, s: &VariantsSummary) {
    let mut tag = smallest_tag(r, s);
    let used = if r.is_c { higher_of(tag, s.align) } else { tag };
    let mut first_align: u64 = NO_FIRST;
    l.data_variant = NO_VARIANT;
    l.tag_offset = 0;
    l.size = 0;
    l.align = 1;
    let mut v = list;
    while v != 0 {
        place_variant(l, v, t, used, 0, r);
        first_align = lower_of(first_align, PLACED_FIRST_ALIGN);
        l.size = higher_of(l.size, PLACED_SIZE);
        l.align = higher_of(l.align, PLACED_ALIGN);
        v = tree(v).next;
    }
    let is_normal = r.integer == 0 && !r.is_c;
    let can_grow = is_normal && first_align <= LARGEST_TAG && first_align > tag;
    if can_grow {
        // The tag goes up to the first field
        tag = first_align;
    }
    l.size = round_up(higher_of(l.size, tag), l.align);
    l.tag_size = tag;
    l.free_count = 0;
    if tag <= 8 {
        set_valid(l, tag, s.lowest, s.highest);
        return;
    }
    l.free_size = tag;
    l.free_offset = 0;
    l.free_first = s.highest + 1;
    l.free_count = s.lowest - s.highest - 1;
}

unsafe fn is_void_variant(v: u32, t: u32) -> bool {
    let start = STACK_COUNT;
    push_field_types(child(v, VARIANT_FIELDS), t);
    let mut answer = false;
    let mut i = start;
    while i < STACK_COUNT {
        if layout(*STACK.add(i)).is_void {
            answer = true;
        }
        i += 1;
    }
    STACK_COUNT = start;
    return answer;
}

// If a variant cannot have a value, and has no data
unsafe fn is_absent(v: u32, t: u32) -> bool {
    if !is_void_variant(v, t) {
        return false;
    }
    let start = STACK_COUNT;
    push_field_types(child(v, VARIANT_FIELDS), t);
    let mut answer = true;
    let mut i = start;
    while i < STACK_COUNT {
        if layout(*STACK.add(i)).size != 0 {
            answer = false;
        }
        i += 1;
    }
    STACK_COUNT = start;
    return answer;
}

// The fields are after the tag, and all of them go forward by some bytes
unsafe fn place_variant(l: &mut Layout, v: u32, t: u32, used: u64, forward: u64, r: &Repr) {
    let start = STACK_COUNT;
    push_field_types(child(v, VARIANT_FIELDS), t);
    add_shape(0);
    place_fields(l, start, used, r, false);
    PLACED_ALIGN = higher_of(PLACED_ALIGN, r.align);
    PLACED_SIZE = round_up(PLACED_SIZE, PLACED_ALIGN);
    let s = &mut *SHAPES.add(SHAPES_COUNT as usize);
    let mut i: usize = 0;
    while i < s.count as usize {
        *FIELD_OFFSETS.add(s.fields as usize + i) += forward;
        i += 1;
    }
    let mut next: u64 = 0;
    let mut one = first_variant(type_tree(t));
    loop {
        next = discriminant_of(one, type_tree(t), next);
        if one == v {
            break;
        }
        next += 1;
        one = tree(one).next;
    }
    s.discriminant = next;
}

// The largest variant keeps its place, and its free values say which other variant it
// is. False if the other variants cannot be around these free values
unsafe fn free_layout(own_layout: &mut Layout, list: u32, t: u32, repr: &Repr) -> bool {
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let mut data: u32 = 0;
    let mut index: u32 = 0;
    let mut align: u64 = 1;
    own_layout.size = 0;
    let mut v = list;
    while v != 0 {
        place_variant(own_layout, v, t, 0, 0, repr);
        align = higher_of(align, PLACED_ALIGN);
        if PLACED_SIZE >= own_layout.size {
            data = index;
            use_placed(own_layout);
        }
        index += 1;
        v = tree(v).next;
    }
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    let mut first = NO_VARIANT;
    let mut last: u32 = 0;
    index = 0;
    v = list;
    while v != 0 {
        let is_other_variant = index != data && !is_absent(v, t);
        if is_other_variant {
            if first == NO_VARIANT {
                first = index;
            }
            last = index;
        }
        index += 1;
        v = tree(v).next;
    }
    let count = (last - first + 1) as u64;
    if count > own_layout.free_count {
        return false;
    }
    own_layout.align = align;
    own_layout.size = round_up(own_layout.size, align);
    index = 0;
    v = list;
    while v != 0 {
        place_variant(own_layout, v, t, 0, 0, repr);
        let reaches_free_place = index != data && PLACED_SIZE > own_layout.free_offset;
        if reaches_free_place {
            let forward = round_up(own_layout.free_offset + own_layout.free_size, PLACED_ALIGN);
            if forward + PLACED_SIZE > own_layout.size {
                return false;
            }
            SHAPES_COUNT -= 1;
            FIELDS_COUNT -= (*SHAPES.add(SHAPES_COUNT as usize + 1)).count;
            place_variant(own_layout, v, t, 0, forward, repr);
        }
        index += 1;
        v = tree(v).next;
    }
    own_layout.data_variant = data;
    own_layout.tag_offset = own_layout.free_offset;
    own_layout.tag_size = own_layout.free_size;
    own_layout.tag_variant = first;
    own_layout.tag_count = count as u32;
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
    return true;
}

unsafe fn discriminant_of(v: u32, item: u32, next: u64) -> u64 {
    let written = child(v, VARIANT_NUMBER);
    if tree(written).kind == Node::Nothing {
        return next;
    }
    let x = tree(written);
    if x.kind == Node::Unary {
        return 0 - constant_number(constant_from(x.first, item));
    }
    return constant_number(constant_from(written, item));
}

unsafe fn shape_of<'a>(t: u32, variant: u32) -> &'a Shape {
    return &*SHAPES.add((layout(t).shapes + variant) as usize);
}

unsafe fn field_offset(t: u32, variant: u32, n: u32) -> u64 {
    return *FIELD_OFFSETS.add((shape_of(t, variant).fields + n) as usize);
}

unsafe fn field_kind(t: u32, variant: u32, n: u32) -> u32 {
    return *FIELD_TYPES.add((shape_of(t, variant).fields + n) as usize);
}
