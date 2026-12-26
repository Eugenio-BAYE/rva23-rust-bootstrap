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
    // Tag of the first variant without data
    first_tag: u64,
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
    if x.is == Is::Slice || is_primitive(t, K_STR) { return LENGTH; }
    if x.is == Is::Dyn { return TABLE; }
    if x.is == Is::Named && definition(x.a).kind == Def::Struct {
        let last = tree(child(type_tree(t), 3)).last;
        if last != 0 { return extra_of(concrete(type_from(child(last, 1), type_tree(t)), t)); }
    }
    if x.is == Is::Tuple && x.count > 0 { return extra_of(part(t, x.count - 1)); }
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
    let mut r = Repr { is_c: false, integer: 0, packed: 0, align: 1 };
    let mut a = tree(item).attributes;
    while a != 0 {
        if meta_name(a) == K_REPR {
            let mut i = tree(a).other as usize + 2;
            while token(i).kind == Kind::Name || is_symbol(i, b',') {
                let word = token(i).value;
                let has_number = is_open(i + 1, b'(');
                let n = if has_number { integer_value(token_text(token(i + 2))).low } else { 1 };
                if word == K_PACKED { r.packed = n; }
                if word == K_ALIGN && n > r.align { r.align = n; }
                if is_integer_name(word) { r.integer = word; }
                if token(i).kind == Kind::Name && same_text(token_text(token(i)), b"C") { r.is_c = true; }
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
    *SHAPES.add(SHAPES_COUNT as usize) = Shape { fields: FIELDS_COUNT, count: 0, discriminant };
}

// Give a place to the fields whose types are on STACK from start, after the bytes that
// are used. l receives the size, the alignment and the free values. If the size
// depends on the last field, it is last in memory too
unsafe fn place_fields(l: &mut Layout, start: usize, used: u64, r: &Repr, keep_last: bool) {
    let count = STACK_COUNT - start;
    let first = FIELDS_COUNT as usize;
    // The layouts inside can add fields too
    let mut i: usize = 0;
    while i < count {
        layout(*STACK.add(start + i));
        i += 1;
    }
    let fields = FIELDS_COUNT as usize;
    (*SHAPES.add(SHAPES_COUNT as usize)).fields = fields as u32;
    (*SHAPES.add(SHAPES_COUNT as usize)).count = count as u32;
    FIELDS_COUNT += count as u32;
    let is_ordered = r.is_c || r.packed != 0;
    let mut offset = used;
    // From the largest alignment to the smallest one, 1 << 63 for the last field
    let mut align: u64 = if is_ordered { 0 } else { 4096 };
    loop {
        i = 0;
        while i < count {
            let t = *STACK.add(start + i);
            let f = layout(t);
            let is_last = keep_last && i + 1 == count;
            let is_turn = if is_ordered { true } else { if is_last { align == 0 } else { f.align == align || align == 4096 && f.align > align } };
            if is_turn {
                let own = if r.packed != 0 && f.align > r.packed { r.packed } else { f.align };
                offset = round_up(offset, own);
                *FIELD_OFFSETS.add(fields + i) = offset;
                *FIELD_TYPES.add(fields + i) = t;
                if own > l.align { l.align = own; }
                if f.is_unsized { l.is_unsized = true; }
                if f.is_void { l.is_void = true; }
                if f.has_cell { l.has_cell = true; }
                if f.free_count > l.free_count {
                    l.free_offset = offset + f.free_offset;
                    l.free_size = f.free_size;
                    l.free_first = f.free_first;
                    l.free_count = f.free_count;
                }
                offset += f.size;
            }
            i += 1;
        }
        if align == 0 { break; }
        align = align / 2;
    }
    STACK_COUNT = start;
    if offset > l.size { l.size = offset; }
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
    let mask: u64 = if size == 8 { 0xffffffffffffffff } else { (1 << size * 8) - 1 };
    l.free_size = size;
    l.free_offset = 0;
    l.free_first = last + 1 & mask;
    l.free_count = first - last - 1 & mask;
}

// Layout of a type

unsafe fn layout<'a>(t: u32) -> &'a mut Layout {
    let l = &mut *LAYOUTS.add(t as usize);
    if l.state == 2 { return l; }
    if l.state == 1 { stop(b"a type has itself inside"); }
    l.state = 1;
    l.align = 1;
    l.data_variant = NO_VARIANT;
    let x = type_(t);
    let start = STACK_COUNT;
    let plain = Repr { is_c: false, integer: 0, packed: 0, align: 1 };
    match x.is {
        Is::Primitive => {
            l.size = primitive_size(x.a);
            if l.size != 0 { l.align = l.size; }
            l.is_unsized = x.a == K_STR;
            if x.a == K_BOOL { set_valid(l, 1, 0, 1); }
            if x.a == K_CHAR { set_valid(l, 4, 0, 0x10ffff); }
        }
        Is::Reference | Is::Pointer => {
            l.size = if extra_of(part(t, 0)) == THIN { 8 } else { 16 };
            l.align = 8;
            if x.is == Is::Reference { set_valid(l, 8, 1, 0xffffffffffffffff); }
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
        }
        Is::Slice => {
            l.align = layout(part(t, 0)).align;
            l.is_unsized = true;
        }
        Is::Dyn => l.is_unsized = true,
        Is::Tuple | Is::Closure => {
            if x.is == Is::Closure { push_captures(t); } else { push_parts(t); }
            one_shape(l, start);
            place_fields(l, start, 0, &plain, false);
            l.size = round_up(l.size, l.align);
        }
        Is::Pattern => {
            let inside = layout(part(t, 0));
            l.size = inside.size;
            l.align = inside.align;
            set_pattern(l, child(x.a, 1), inside.size);
        }
        Is::Named => named_layout(l, t),
        Is::Never => l.is_void = true,
        Is::FunctionItem => { }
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
        let one = concrete(place_type(*VARIABLE_TYPES.add(c.variable as usize), c.steps, c.steps_count), arguments);
        push(if c.mode == BY_COPY { one } else { type_of(Is::Reference, (c.mode == BY_MUT) as u32, one) });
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
    if type_(k).is != Is::Number { fail_type(b"this constant is not computed: ", k); }
    return number_value(k);
}

// !null, or u32 is 1.., or i32 is ..0 | 1..
unsafe fn set_pattern(l: &mut Layout, p: u32, size: u64) {
    let last: u64 = if size >= 8 { 0xffffffffffffffff } else { (1 << size * 8) - 1 };
    if tree(p).kind == Node::PatternOr {
        // The free values are between the two ranges
        let one = tree(p).first;
        set_valid(l, size, pattern_number(tree(tree(one).next).first), pattern_number(child(one, 1)) - 1 & last);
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
        if to == NOT_READY { return; }
        if tree(p).value == TWO_DOTS { to -= 1; }
    }
    set_valid(l, size, pattern_number(tree(p).first), to);
}

const NOT_READY: u64 = 0xfffffffffffffffe;

unsafe fn pattern_number(v: u32) -> u64 {
    let x = tree(v);
    if x.kind == Node::Unary { return 0 - pattern_number(x.first); }
    if x.kind == Node::Literal && token(x.value as usize).kind == Kind::Character { return character_value(token_text(token(x.value as usize)), 1).value as u64; }
    let c = constant_from(v, 0);
    if type_(c).is == Is::Number { return number_value(c); }
    // This type has fewer free values than with rustc, but it is still right
    return NOT_READY;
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
                let own = if r.packed != 0 && f.align > r.packed { r.packed } else { f.align };
                if own > l.align { l.align = own; }
                if f.size > l.size { l.size = f.size; }
                *FIELD_OFFSETS.add(FIELDS_COUNT as usize) = 0;
                *FIELD_TYPES.add(FIELDS_COUNT as usize) = part(types, i as u32);
                FIELDS_COUNT += 1;
                i += 1;
            }
        } else {
            place_fields(l, start, 0, &r, has_unsized_parameter(item));
        }
        if is_core_type(d, b"UnsafeCell") { l.has_cell = true; }
        if is_core_type(d, b"UnsafeCell") || kind == Def::Union { l.free_count = 0; }
    }
    if r.align > l.align { l.align = r.align; }
    if !l.is_unsized { l.size = round_up(l.size, l.align); }
}

// S<[T; 3]> can become S<[T]>, so the fields must have the same places
unsafe fn has_unsized_parameter(item: u32) -> bool {
    let last = tree(child(item, 3)).last;
    if last == 0 { return false; }
    let is = type_(type_from(child(last, 1), item)).is;
    if is == Is::Slice || is == Is::Dyn { return true; }
    let mut p = tree(child(item, 1)).first;
    while p != 0 {
        if tree(p).kind == Node::TypeParameter {
            let mut b = tree(tree(p).first).first;
            while b != 0 {
                if can_lack_size(b) { return true; }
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
                    if can_lack_size(b) { return true; }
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
    while c != 0 && tree(c).kind != Node::Variant { c = tree(c).next; }
    return c;
}

fn number_size(low: u64) -> u64 {
    if low < 0x100 { return 1; }
    if low < 0x10000 { return 2; }
    return if low < 0x100000000 { 4 } else { 8 };
}

unsafe fn enum_layout(l: &mut Layout, t: u32, r: &Repr) {
    let item = type_tree(t);
    let list = first_variant(item);
    // The layouts inside, and the size of each variant alone
    let mut v = list;
    let mut count: u32 = 0;
    let mut largest: u64 = 0;
    let mut data_count: u32 = 0;
    let mut data_variant: u32 = 0;
    let mut align: u64 = 1;
    // The variants that can exist
    let mut real_count: u32 = 0;
    let mut real_variant: u32 = 0;
    let is_unsigned = r.integer != 0 && name_text(r.integer)[0] == b'u';
    // The signs are changed for an order without signs
    let flip: u64 = if is_unsigned { 0 } else { 1 << 63 };
    let mut lowest: u64 = 0xffffffffffffffff;
    let mut highest: u64 = 0;
    let mut next: u64 = 0;
    while v != 0 {
        let start = STACK_COUNT;
        push_field_types(child(v, 1), t);
        let mut has_data = false;
        let mut is_void = false;
        let mut i = start;
        while i < STACK_COUNT {
            let f = layout(*STACK.add(i));
            if f.size != 0 || f.align > 1 { has_data = true; }
            if f.align > align { align = f.align; }
            if f.is_void { is_void = true; }
            i += 1;
        }
        STACK_COUNT = start;
        if has_data {
            data_count += 1;
            data_variant = count;
        }
        if has_data || !is_void {
            real_count += 1;
            real_variant = count;
        }
        next = discriminant_of(v, item, next);
        if next ^ flip < lowest { lowest = next ^ flip; }
        if next ^ flip > highest { highest = next ^ flip; }
        next += 1;
        count += 1;
        v = tree(v).next;
    }
    l.count = count;
    l.shapes = SHAPES_COUNT + 1;
    if real_count == 0 { l.is_void = true; }
    if count == 0 { return; }
    lowest = lowest ^ flip;
    highest = highest ^ flip;
    let last_value = if is_unsigned || (lowest as i64) >= 0 { highest } else { if !lowest * 2 > highest * 2 { !lowest * 2 } else { highest * 2 } };
    // Try with the free values of the data
    let is_normal = r.integer == 0 && !r.is_c;
    let is_free = is_normal && data_count == 1;
    if is_normal && real_count == 1 && count > 1 {
        place_variants(l, list, t, 0, r);
        l.is_void = false;
        l.data_variant = real_variant;
        return;
    }
    let first_field = FIELDS_COUNT;
    if is_free {
        place_variants(l, list, t, 0, r);
        l.is_void = false;
        if l.free_count >= count as u64 - 1 {
            l.data_variant = data_variant;
            l.tag_offset = l.free_offset;
            l.tag_size = l.free_size;
            l.first_tag = l.free_first;
            let mask: u64 = if l.free_size == 8 { 0xffffffffffffffff } else { (1 << l.free_size * 8) - 1 };
            l.free_first = l.free_first + count as u64 - 1 & mask;
            l.free_count -= count as u64 - 1;
            return;
        }
        SHAPES_COUNT = l.shapes - 1;
        FIELDS_COUNT = first_field;
        l.size = 0;
        l.align = 1;
        l.free_count = 0;
    }
    if count > 1 || r.integer != 0 || r.is_c {
        l.tag_size = if r.integer != 0 { primitive_size(r.integer) } else { if r.is_c { 4 } else { number_size(last_value) } };
    }
    let used = if r.is_c { round_up(l.tag_size, align) } else { l.tag_size };
    place_variants(l, list, t, used, r);
    l.is_void = real_count == 0;
    if l.tag_size > l.align { l.align = l.tag_size; }
    if l.size < l.tag_size { l.size = l.tag_size; }
    if l.tag_size != 0 {
        l.free_count = 0;
        set_valid(l, l.tag_size, lowest, highest);
    }
}

unsafe fn place_variants(l: &mut Layout, list: u32, t: u32, used: u64, r: &Repr) {
    let mut v = list;
    let mut next: u64 = 0;
    let item = type_tree(t);
    while v != 0 {
        let start = STACK_COUNT;
        push_field_types(child(v, 1), t);
        next = discriminant_of(v, item, next);
        add_shape(next);
        place_fields(l, start, used, r, false);
        next += 1;
        v = tree(v).next;
    }
}

unsafe fn discriminant_of(v: u32, item: u32, next: u64) -> u64 {
    let written = child(v, 2);
    if tree(written).kind == Node::Nothing { return next; }
    let x = tree(written);
    if x.kind == Node::Unary { return 0 - constant_number(constant_from(x.first, item)); }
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
