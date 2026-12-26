// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Size of the types without parameters, and place of their fields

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
    if x.is == Is::Slice || is_primitive(t, K_STR) {
        return LENGTH;
    }
    if x.is == Is::Dyn {
        return TABLE;
    }
    if x.is == Is::Named && definition(x.a).kind == Def::Struct {
        let last = tree(child(type_tree(t), 3)).last;
        if last != 0 {
            return extra_of(concrete(type_from(child(last, 1), type_tree(t)), t));
        }
    }
    if x.is == Is::Tuple && x.count > 0 {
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
                if word == K_ALIGN && n > r.align {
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
        push(concrete(type_from(child(f, 1), type_tree(t)), t));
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
unsafe fn place_ordered(start: usize, count: usize, ordered: usize, o: &Order) {
    let fields = FIELDS_COUNT as usize;
    let order = STACK_COUNT;
    let mut i: usize = 0;
    while i < count {
        push(i as u32);
        let mut k = i;
        while i < ordered
            && k > 0
            && is_before(
                layout(*STACK.add(start + i)),
                layout(*STACK.add(start + *STACK.add(order + k - 1) as usize)),
                o,
            )
        {
            *STACK.add(order + k) = *STACK.add(order + k - 1);
            k -= 1;
        }
        *STACK.add(order + k) = i as u32;
        i += 1;
    }
    let mut offset = o.used;
    PLACED_ALIGN = if o.used == 0 { 1 } else { o.used };
    PLACED_FREE_COUNT = 0;
    PLACED_FIRST_ALIGN = NO_FIRST;
    i = 0;
    while i < count {
        let n = *STACK.add(order + i) as usize;
        let t = *STACK.add(start + n);
        let f = layout(t);
        let own = if o.packed != 0 {
            lower_of(f.align, o.packed)
        } else {
            f.align
        };
        offset = round_up(offset, own);
        *FIELD_OFFSETS.add(fields + n) = offset;
        *FIELD_TYPES.add(fields + n) = t;
        PLACED_ALIGN = higher_of(PLACED_ALIGN, own);
        if PLACED_FIRST_ALIGN == NO_FIRST && (f.size != 0 || f.align != 1) {
            PLACED_FIRST_ALIGN = f.align;
        }
        if f.free_count > PLACED_FREE_COUNT
            || o.is_end && f.free_count != 0 && f.free_count == PLACED_FREE_COUNT
        {
            PLACED_FREE_OFFSET = offset + f.free_offset;
            PLACED_FREE_SIZE = f.free_size;
            PLACED_FREE_FIRST = f.free_first;
            PLACED_FREE_COUNT = f.free_count;
        }
        offset += f.size;
        i += 1;
    }
    PLACED_SIZE = round_up(offset, PLACED_ALIGN);
    STACK_COUNT = order;
}

// Give a place to the fields whose types are on STACK from start, after the bytes that
// are used, and write what is found in PLACED_SIZE... If the size depends on the last
// field, it is last in memory too
unsafe fn place_fields(l: &mut Layout, start: usize, used: u64, r: &Repr, keep_last: bool) {
    let count = STACK_COUNT - start;
    let mut o = Order {
        used,
        packed: r.packed,
        is_end: false,
        most_align: 1,
        most_free: 0,
    };
    let mut ordered = if r.is_c || r.integer != 0 { 0 } else { count };
    if keep_last && ordered != 0 {
        ordered -= 1;
    }
    // The layouts inside can add fields too
    let mut i: usize = 0;
    while i < count {
        let f = layout(*STACK.add(start + i));
        if i < ordered || !keep_last {
            o.most_align = higher_of(o.most_align, f.align);
            o.most_free = higher_of(o.most_free, f.free_count);
        }
        if f.is_unsized {
            l.is_unsized = true;
        }
        if f.is_void {
            l.is_void = true;
        }
        if f.has_cell {
            l.has_cell = true;
        }
        i += 1;
    }
    (*SHAPES.add(SHAPES_COUNT as usize)).fields = FIELDS_COUNT;
    (*SHAPES.add(SHAPES_COUNT as usize)).count = count as u32;
    place_ordered(start, count, ordered, &o);
    let before = PLACED_FREE_OFFSET;
    if !keep_last && PLACED_FREE_COUNT != 0 && count > 1 && before != 0 {
        let after = PLACED_SIZE - before - PLACED_FREE_SIZE;
        if after > 0 {
            o.is_end = true;
            place_ordered(start, count, ordered, &o);
            if PLACED_FREE_OFFSET <= before || PLACED_FREE_OFFSET <= after {
                o.is_end = false;
                place_ordered(start, count, ordered, &o);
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
    let l = &mut *LAYOUTS.add(t as usize);
    if l.state == 2 {
        return l;
    }
    if l.state == 1 {
        stop(b"a type has itself inside");
    }
    l.state = 1;
    l.align = 1;
    l.data_variant = NO_VARIANT;
    let x = type_(t);
    let start = STACK_COUNT;
    let plain = Repr {
        is_c: false,
        integer: 0,
        packed: 0,
        align: 1,
    };
    match x.is {
        Is::Primitive => {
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
        Is::Reference | Is::Pointer => {
            l.size = if extra_of(part(t, 0)) == THIN { 8 } else { 16 };
            l.align = 8;
            if x.is == Is::Reference {
                set_valid(l, 8, 1, 0xffffffffffffffff);
            }
            // The address of a table of methods is never 0
            if x.is == Is::Pointer && extra_of(part(t, 0)) == TABLE {
                set_valid(l, 8, 1, 0xffffffffffffffff);
                l.free_offset = 8;
            }
        }
        Is::FunctionPointer => {
            l.size = 8;
            l.align = 8;
            set_valid(l, 8, 1, 0xffffffffffffffff);
        }
        Is::Array => {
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
        Is::Slice => {
            l.align = layout(part(t, 0)).align;
            l.is_unsized = true;
        }
        Is::Dyn => l.is_unsized = true,
        Is::Tuple | Is::Closure => {
            if x.is == Is::Closure {
                push_captures(t);
            } else {
                push_parts(t);
            }
            one_shape(l, start);
            place_fields(l, start, 0, &plain, x.is == Is::Tuple);
            use_placed(l);
        }
        Is::Pattern => {
            let inside = layout(part(t, 0));
            l.size = inside.size;
            l.align = inside.align;
            set_pattern(l, child(x.a, 1), inside.size);
        }
        Is::Named => named_layout(l, t),
        Is::Never => l.is_void = true,
        Is::FunctionItem => {}
        _ => fail_type(b"this type has no size: ", t),
    }
    l.state = 2;
    return l;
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
            pattern_number(child(one, 1)) - 1 & last,
        );
        return;
    }
    if tree(p).kind != Node::PatternRange {
        set_valid(l, 8, 1, last);
        return;
    }
    let end = child(p, 1);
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
    if x.kind == Node::Literal && token(x.value as usize).kind == Kind::Character {
        return character_value(token_text(token(x.value as usize)), 1).value as u64;
    }
    return constant_number(constant_from(v, 0));
}

unsafe fn is_core_type(d: u32, name: &[u8]) -> bool {
    return is_core_trait(d) && same_text(name_text(definition(d).name), name);
}

unsafe fn named_layout(l: &mut Layout, t: u32) {
    let d = type_(t).a;
    let item = type_tree(t);
    let start = STACK_COUNT;
    let r = repr_of(item);
    let kind = definition(d).kind;
    if kind == Def::ForeignType {
        l.is_unsized = true;
        return;
    }
    if kind == Def::Enum {
        enum_layout(l, t, &r);
    } else {
        push_field_types(child(item, 3), t);
        one_shape(l, start);
        if kind == Def::Union {
            let count = STACK_COUNT - start;
            let types = new_type(Is::Tuple, 0, 0, start);
            (*SHAPES.add(SHAPES_COUNT as usize)).count = count as u32;
            let mut i: usize = 0;
            while i < count {
                let f = layout(part(types, i as u32));
                let own = if r.packed != 0 && f.align > r.packed {
                    r.packed
                } else {
                    f.align
                };
                if own > l.align {
                    l.align = own;
                }
                if f.size > l.size {
                    l.size = f.size;
                }
                *FIELD_OFFSETS.add(FIELDS_COUNT as usize) = 0;
                *FIELD_TYPES.add(FIELDS_COUNT as usize) = part(types, i as u32);
                FIELDS_COUNT += 1;
                i += 1;
            }
        } else {
            place_fields(l, start, 0, &r, has_unsized_parameter(item));
            use_placed(l);
        }
        if is_core_type(d, b"UnsafeCell") {
            l.has_cell = true;
        }
        if is_core_type(d, b"UnsafeCell") || kind == Def::Union {
            l.free_count = 0;
        }
    }
    if r.align > l.align {
        l.align = r.align;
    }
    if !l.is_unsized {
        l.size = round_up(l.size, l.align);
    }
}

// S<[T; 3]> can become S<[T]>, so the fields must have the same places
unsafe fn has_unsized_parameter(item: u32) -> bool {
    let last = tree(child(item, 3)).last;
    if last == 0 {
        return false;
    }
    let is = type_(type_from(child(last, 1), item)).is;
    if is == Is::Slice || is == Is::Dyn {
        return true;
    }
    let mut p = tree(child(item, 1)).first;
    while p != 0 {
        if tree(p).kind == Node::TypeParameter {
            let mut b = tree(tree(p).first).first;
            while b != 0 {
                if can_lack_size(b) {
                    return true;
                }
                b = tree(b).next;
            }
        }
        p = tree(p).next;
    }
    let mut w = tree(item).first;
    while w != 0 {
        if tree(w).kind == Node::Where {
            p = tree(w).first;
            while p != 0 {
                let mut b = tree(child(p, 2)).first;
                while b != 0 {
                    if can_lack_size(b) {
                        return true;
                    }
                    b = tree(b).next;
                }
                p = tree(p).next;
            }
        }
        w = tree(w).next;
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

unsafe fn enum_layout(l: &mut Layout, t: u32, r: &Repr) {
    let item = type_tree(t);
    let list = first_variant(item);
    let is_unsigned = r.integer != 0 && name_text(r.integer)[0] == b'u';
    // The signs are changed for an order without signs
    let flip: u64 = if is_unsigned { 0 } else { 1 << 63 };
    let mut lowest: u64 = 0xffffffffffffffff;
    let mut highest: u64 = 0;
    let mut next: u64 = 0;
    let mut count: u32 = 0;
    // Variants that can have a value, or that have data
    let mut real_count: u32 = 0;
    let mut real_variant: u32 = 0;
    let mut is_void = true;
    let mut align: u64 = 1;
    let mut v = list;
    while v != 0 {
        let start = STACK_COUNT;
        push_field_types(child(v, 1), t);
        next = discriminant_of(v, item, next);
        let mut i = start;
        while i < STACK_COUNT {
            align = higher_of(align, layout(*STACK.add(i)).align);
            i += 1;
        }
        STACK_COUNT = start;
        if !is_absent(v, t) {
            real_count += 1;
            real_variant = count;
        }
        if r.is_c || !is_void_variant(v, t) {
            is_void = false;
            if next ^ flip < lowest {
                lowest = next ^ flip;
            }
            if next ^ flip > highest {
                highest = next ^ flip;
            }
        }
        next += 1;
        count += 1;
        v = tree(v).next;
    }
    l.count = count;
    l.shapes = SHAPES_COUNT + 1;
    l.is_void = is_void;
    if count == 0 {
        return;
    }
    if lowest > highest {
        lowest = flip;
        highest = flip;
    }
    lowest = lowest ^ flip;
    highest = highest ^ flip;
    let is_normal = r.integer == 0 && !r.is_c;
    if is_normal && real_count < 2 {
        l.data_variant = if real_count == 0 { 0 } else { real_variant };
        // The other variants have no place, but their fields have one
        let mut n: u32 = 0;
        v = list;
        while v != 0 {
            place_variant(l, v, t, 0, 0, r);
            if n == l.data_variant {
                use_placed(l);
            }
            n += 1;
            v = tree(v).next;
        }
        l.is_void = is_void;
        return;
    }
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let mut has_free = is_normal && count > 1 && free_layout(l, list, t, r);
    let free_size = l.size;
    let free_count = l.free_count;
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    let last_value = if is_unsigned || (lowest as i64) >= 0 {
        highest
    } else {
        higher_of(!lowest * 2, highest * 2)
    };
    let mut tag: u64 = if r.integer != 0 {
        primitive_size(r.integer)
    } else if r.is_c {
        4
    } else {
        number_size(last_value)
    };
    let used = if r.is_c { higher_of(tag, align) } else { tag };
    let mut first_align: u64 = NO_FIRST;
    l.data_variant = NO_VARIANT;
    l.tag_offset = 0;
    l.size = 0;
    l.align = 1;
    v = list;
    while v != 0 {
        place_variant(l, v, t, used, 0, r);
        first_align = lower_of(first_align, PLACED_FIRST_ALIGN);
        l.size = higher_of(l.size, PLACED_SIZE);
        l.align = higher_of(l.align, PLACED_ALIGN);
        v = tree(v).next;
    }
    // The tag goes up to the first field
    if is_normal && first_align <= 16 && first_align > tag {
        tag = first_align;
    }
    l.size = round_up(higher_of(l.size, tag), l.align);
    l.tag_size = tag;
    l.free_count = 0;
    if tag > 8 {
        l.free_size = tag;
        l.free_offset = 0;
        l.free_first = highest + 1;
        l.free_count = lowest - highest - 1;
    } else {
        set_valid(l, tag, lowest, highest);
    }
    if has_free && (l.size < free_size || l.size == free_size && l.free_count >= free_count) {
        has_free = false;
    }
    if has_free {
        SHAPES_COUNT = shapes;
        FIELDS_COUNT = fields;
        free_layout(l, list, t, r);
    }
    l.is_void = is_void;
}

unsafe fn is_void_variant(v: u32, t: u32) -> bool {
    let start = STACK_COUNT;
    push_field_types(child(v, 1), t);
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
    push_field_types(child(v, 1), t);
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
    push_field_types(child(v, 1), t);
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
unsafe fn free_layout(l: &mut Layout, list: u32, t: u32, r: &Repr) -> bool {
    let shapes = SHAPES_COUNT;
    let fields = FIELDS_COUNT;
    let mut data: u32 = 0;
    let mut n: u32 = 0;
    let mut align: u64 = 1;
    l.size = 0;
    let mut v = list;
    while v != 0 {
        place_variant(l, v, t, 0, 0, r);
        align = higher_of(align, PLACED_ALIGN);
        if PLACED_SIZE >= l.size {
            data = n;
            use_placed(l);
        }
        n += 1;
        v = tree(v).next;
    }
    SHAPES_COUNT = shapes;
    FIELDS_COUNT = fields;
    let mut first = NO_VARIANT;
    let mut last: u32 = 0;
    n = 0;
    v = list;
    while v != 0 {
        if n != data && !is_absent(v, t) {
            if first == NO_VARIANT {
                first = n;
            }
            last = n;
        }
        n += 1;
        v = tree(v).next;
    }
    let count = (last - first + 1) as u64;
    if count > l.free_count {
        return false;
    }
    l.align = align;
    l.size = round_up(l.size, align);
    n = 0;
    v = list;
    while v != 0 {
        place_variant(l, v, t, 0, 0, r);
        if n != data && PLACED_SIZE > l.free_offset {
            let forward = round_up(l.free_offset + l.free_size, PLACED_ALIGN);
            if forward + PLACED_SIZE > l.size {
                return false;
            }
            SHAPES_COUNT -= 1;
            FIELDS_COUNT -= (*SHAPES.add(SHAPES_COUNT as usize + 1)).count;
            place_variant(l, v, t, 0, forward, r);
        }
        n += 1;
        v = tree(v).next;
    }
    l.data_variant = data;
    l.tag_offset = l.free_offset;
    l.tag_size = l.free_size;
    l.tag_variant = first;
    l.tag_count = count as u32;
    // Valid values now, from start to end
    let mask: u64 = if l.free_size >= 8 {
        0xffffffffffffffff
    } else {
        (1 << l.free_size * 8) - 1
    };
    let start = l.free_first + l.free_count & mask;
    let end = l.free_first - 1 & mask;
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
    l.free_count -= count;
    if is_before_start {
        l.first_tag = start - count & mask;
    } else {
        l.first_tag = l.free_first;
        l.free_first = l.free_first + count & mask;
    }
    return true;
}

unsafe fn discriminant_of(v: u32, item: u32, next: u64) -> u64 {
    let written = child(v, 2);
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
