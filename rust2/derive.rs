// Copyright (C) 2026 Eugenio BAYE

// #[derive( )]: write the source of an impl, then read it like any other

struct Derive {
    item: u32,
    // Name of the trait
    name: u32,
    module: u32,
    is_packed: bool,
    is_constant: bool,
}

// Files with the new impls, for resolve_crate
static mut DERIVED: *mut Later = 0 as *mut Later;
static mut DERIVED_COUNT: usize = 0;

unsafe fn emit_many(first: &[u8], count: u32) {
    let start = write_source(first);
    let before = TOKENS_COUNT;
    // A name with a number, like a0
    add_number_token(count as u64, 0);
    TOKENS_COUNT = before;
    // Without the space that add_number_token writes
    let end = (*FILES).size as u32 - 1;
    let text = &file_text(0)[start as usize..end as usize];
    add_token(Token {
        kind: TokenKind::Name,
        symbol: 0,
        file: 0,
        context: 0,
        start,
        end,
        value: name_number(text),
    });
}

// Copy a part of the source. A hidden bracket is only copied with its pair
unsafe fn emit_tree(tree_id: u32) {
    emit_range(
        tree(tree_id).token as usize,
        tree(tree_id).token_end as usize,
    );
}

unsafe fn emit_range(from: usize, to: usize) {
    let mut token_id = from;
    while token_id < to {
        let token_info = token(token_id);
        let is_bracket = token_info.kind == TokenKind::Open || token_info.kind == TokenKind::Close;
        let is_kept =
            !is_bracket || token_info.value as usize >= from && (token_info.value as usize) < to;
        if is_kept {
            add_token_copy(token_id);
        }
        token_id += 1;
    }
}

fn derive_path(name: u32) -> &'static [u8] {
    match name {
        K_DERIVE_CLONE => b"$crate::clone::Clone",
        K_DERIVE_COPY => b"$crate::marker::Copy",
        K_DERIVE_DEBUG => b"$crate::fmt::Debug",
        K_DERIVE_DEFAULT => b"$crate::default::Default",
        K_DERIVE_PARTIAL_EQ => b"$crate::cmp::PartialEq",
        K_DERIVE_EQ => b"$crate::cmp::Eq",
        K_DERIVE_PARTIAL_ORD => b"$crate::cmp::PartialOrd",
        K_DERIVE_ORD => b"$crate::cmp::Ord",
        K_DERIVE_HASH => b"$crate::hash::Hash",
        K_CONSTPARAMTY => b"$crate::marker::ConstParamTy_",
        _ => b"",
    }
}

// The token = in T = u8, or the end of a parameter that has no default value
unsafe fn end_before_default(parameter: u32) -> usize {
    let default = tree(parameter).last;
    let has_no_default =
        tree(parameter).kind == Node::LifetimeParameter || tree(default).kind == Node::Nothing;
    if has_no_default {
        return tree(parameter).token_end as usize;
    }
    // A hidden bracket can be between = and the default value, if a macro wrote it
    let mut token_id = tree(default).token as usize - 1;
    while !is_symbol(token_id, b'=') {
        token_id -= 1;
    }
    return token_id;
}

unsafe fn variant_has_fields(variant_tree: u32) -> bool {
    return tree(variant_fields(variant_tree)).first != 0;
}

impl Derive {
    // T::Item: Clone is also needed, if a field has this type
    unsafe fn emit_field_bounds(&self, tree_id: u32) {
        let is_plain_path =
            tree(tree_id).kind == Node::TypePath && tree(tree(tree_id).first).kind == Node::Path;
        if is_plain_path {
            let path = tree(tree_id).first;
            let first = tree(path).first;
            let starts_with_parameter =
                tree(first).next != 0 && self.is_parameter(tree(first).value);
            if starts_with_parameter {
                emit_tree(tree_id);
                emit(b":");
                emit(derive_path(self.name));
                emit(b",");
                return;
            }
        }
        let mut current = tree(tree_id).first;
        while current != 0 {
            self.emit_field_bounds(current);
            current = tree(current).next;
        }
    }

    unsafe fn is_parameter(&self, name: u32) -> bool {
        let mut parameter = tree(child(self.item, ITEM_GENERICS)).first;
        while parameter != 0 {
            let is_found =
                tree(parameter).kind == Node::TypeParameter && tree(parameter).value == name;
            if is_found {
                return true;
            }
            parameter = tree(parameter).next;
        }
        return false;
    }

    // impl<T: Clone> Clone for S<T> where ... {
    unsafe fn emit_start(&self, path: &[u8], with_bounds: bool) {
        let generics = child(self.item, ITEM_GENERICS);
        emit(b"#[automatically_derived] impl <");
        let mut parameter = tree(generics).first;
        while parameter != 0 {
            let kind = tree(parameter).kind;
            emit_range(
                tree(parameter).token as usize,
                end_before_default(parameter),
            );
            let is_type_with_bounds = kind == Node::TypeParameter && with_bounds;
            if is_type_with_bounds {
                let has_no_bound = tree(tree(parameter).first).kind == Node::Nothing;
                emit(if has_no_bound { b":" } else { b"+" });
                emit(derive_path(self.name));
            }
            emit(b",");
            parameter = tree(parameter).next;
        }
        emit(b">");
        if self.is_constant {
            emit(b"const");
        }
        emit(path);
        emit(b"for");
        self.emit_type();
        let condition = child(self.item, TYPE_WHERE);
        emit(b"where");
        if tree(condition).kind != Node::Nothing {
            let mut current = tree(condition).first;
            while current != 0 {
                emit_tree(current);
                emit(b",");
                current = tree(current).next;
            }
        }
        if with_bounds {
            if tree(self.item).kind == Node::Enum {
                let mut variant_tree = child(self.item, FIRST_VARIANT);
                while variant_tree != 0 {
                    self.emit_field_bounds(child(variant_tree, VARIANT_FIELDS));
                    variant_tree = tree(variant_tree).next;
                }
            } else {
                self.emit_field_bounds(child(self.item, STRUCT_FIELDS));
            }
        }
        emit(b"{");
    }

    // S<'a, T, N>
    unsafe fn emit_type(&self) {
        copy_name(self.item);
        emit(b"<");
        let mut parameter = tree(child(self.item, ITEM_GENERICS)).first;
        while parameter != 0 {
            if tree(parameter).kind == Node::LifetimeParameter {
                add_token_copy(tree(parameter).token as usize);
            } else {
                copy_name(parameter);
            }
            emit(b",");
            parameter = tree(parameter).next;
        }
        emit(b">");
    }

    // Self { a: ref x0, 1: ref x1 } for a pattern. For a struct, variant_tree is the item
    unsafe fn emit_pattern(&self, variant_tree: u32, letter: &[u8]) {
        self.emit_variant(variant_tree);
        emit(b"{");
        let mut field = tree(variant_fields(variant_tree)).first;
        let mut index: u32 = 0;
        while field != 0 {
            emit_field_name(variant_tree, field, index);
            emit(if self.is_packed { b":" } else { b": ref" });
            emit_many(letter, index);
            emit(b",");
            field = tree(field).next;
            index += 1;
        }
        emit(b"}");
    }

    unsafe fn emit_variant(&self, variant_tree: u32) {
        emit(b"Self");
        if variant_tree == self.item {
            return;
        }
        emit(b"::");
        copy_name(variant_tree);
    }

    // x0 is a reference to the field, except in a packed struct
    unsafe fn emit_field(&self, letter: &[u8], field_number: u32) {
        if !self.is_packed {
            emit_many(letter, field_number);
            return;
        }
        emit(b"(&");
        emit_many(letter, field_number);
        emit(b")");
    }

    unsafe fn first_variant(&self) -> u32 {
        return if tree(self.item).kind == Node::Enum {
            child(self.item, FIRST_VARIANT)
        } else {
            self.item
        };
    }

    unsafe fn next_variant(&self, variant_tree: u32) -> u32 {
        return if variant_tree == self.item {
            0
        } else {
            tree(variant_tree).next
        };
    }

    // False for enum Color { Red, Green }
    unsafe fn has_fields(&self) -> bool {
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            if variant_has_fields(variant_tree) {
                return true;
            }
            variant_tree = self.next_variant(variant_tree);
        }
        return false;
    }

    unsafe fn has_many(&self) -> bool {
        let first = self.first_variant();
        return first != 0 && self.next_variant(first) != 0;
    }

    // match *self { Name { a: ref x0 } => Name { a: Clone::clone(x0) } }
    unsafe fn emit_clone(&self) {
        emit(b"#[inline] fn clone(&self) -> Self {");
        if tree(self.item).kind == Node::Union {
            emit(b"*self }");
            return;
        }
        if self.has_many() && !self.has_fields() {
            // Only a number: no need to look for the variant. *self needs Copy
            emit(b"unsafe { $crate::ptr::read(self) } }");
            return;
        }
        emit(b"match *self {");
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            self.emit_pattern(variant_tree, b"x");
            emit(b"=>");
            self.emit_variant(variant_tree);
            emit(b"{");
            let mut field = tree(variant_fields(variant_tree)).first;
            let mut index: u32 = 0;
            while field != 0 {
                emit_field_name(variant_tree, field, index);
                emit(b": $crate::clone::Clone::clone(");
                self.emit_field(b"x", index);
                emit(b"),");
                field = tree(field).next;
                index += 1;
            }
            emit(b"},");
            variant_tree = self.next_variant(variant_tree);
        }
        emit(b"} }");
    }

    unsafe fn emit_default(&self) {
        emit(b"#[inline] fn default() -> Self {");
        let mut variant_tree = self.first_variant();
        while variant_tree != self.item
            && variant_tree != 0
            && find_attribute(variant_tree, K_DEFAULT) == 0
        {
            variant_tree = self.next_variant(variant_tree);
        }
        if variant_tree == 0 {
            fail_at(
                tree_file(self.item),
                tree(self.item).start as usize,
                b"no default variant",
            );
        }
        self.emit_variant(variant_tree);
        emit(b"{");
        let mut field = tree(variant_fields(variant_tree)).first;
        let mut index: u32 = 0;
        let mut has_default_value = false;
        while field != 0 {
            if constant_value(field) == 0 {
                emit_field_name(variant_tree, field, index);
                emit(b": $crate::default::Default::default(),");
            } else {
                has_default_value = true;
            }
            field = tree(field).next;
            index += 1;
        }
        if has_default_value {
            emit(b"..");
        }
        emit(b"} }");
    }

    // match *self { Name { a: ref x0 } => f.debug_struct("Name").field("a", &x0).finish()
    // }
    unsafe fn emit_debug(&self) {
        emit(b"fn fmt(&self, f: &mut $crate::fmt::Formatter<'_>) -> $crate::fmt::Result { match *self {");
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            let fields = variant_fields(variant_tree);
            self.emit_pattern(variant_tree, b"x");
            let with_names = tree(fields).flags & FLAG_BRACE != 0;
            let is_empty = tree(fields).first == 0;
            emit(if is_empty {
                b"=> $crate::fmt::Formatter::write_str(f,"
            } else if with_names {
                b"=> $crate::fmt::Formatter::debug_struct(f,"
            } else {
                b"=> $crate::fmt::Formatter::debug_tuple(f,"
            });
            add_text_token(TokenKind::Text, tree_name(variant_tree));
            emit(b")");
            let mut field = tree(fields).first;
            let mut index: u32 = 0;
            while field != 0 {
                emit(b".field(");
                if with_names {
                    add_text_token(TokenKind::Text, tree_name(field));
                    emit(b",");
                }
                emit(b"&");
                self.emit_field(b"x", index);
                emit(b")");
                field = tree(field).next;
                index += 1;
            }
            emit(if is_empty { b"," } else { b".finish()," });
            variant_tree = self.next_variant(variant_tree);
        }
        emit(b"} }");
    }

    unsafe fn emit_hash(&self) {
        emit(b"fn hash<__H: $crate::hash::Hasher>(&self, state: &mut __H) {");
        if self.has_many() {
            emit(
                b"$crate::hash::Hash::hash(&$crate::intrinsics::discriminant_value(self), state);",
            );
            if !self.has_fields() {
                emit(b"}");
                return;
            }
        }
        emit(b"match *self {");
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            self.emit_pattern(variant_tree, b"x");
            emit(b"=> {");
            let mut field = tree(variant_fields(variant_tree)).first;
            let mut index: u32 = 0;
            while field != 0 {
                emit(b"$crate::hash::Hash::hash(");
                self.emit_field(b"x", index);
                emit(b", state);");
                field = tree(field).next;
                index += 1;
            }
            emit(b"}");
            variant_tree = self.next_variant(variant_tree);
        }
        emit(b"} }");
    }

    unsafe fn emit_field_compare(&self, index: u32) {
        let is_partial = self.name == K_DERIVE_PARTIAL_ORD;
        if self.name == K_DERIVE_PARTIAL_EQ {
            emit(b"*");
            self.emit_field(b"x", index);
            emit(b"== *");
            self.emit_field(b"y", index);
            emit(b"&&");
            return;
        }
        emit(if is_partial {
            b"match $crate::cmp::PartialOrd::partial_cmp("
        } else {
            b"match $crate::cmp::Ord::cmp("
        });
        self.emit_field(b"x", index);
        emit(b",");
        self.emit_field(b"y", index);
        emit(if is_partial {
            b") { $crate::option::Option::Some($crate::cmp::Ordering::Equal) =>"
        } else {
            b") { $crate::cmp::Ordering::Equal =>"
        });
    }

    // PartialEq, PartialOrd and Ord: compare the fields in their order. For
    // enum Shape { Point, Line, Circle(u32) }, eq is
    //     discriminant_value(self) == discriminant_value(other) && match *self {
    //         Self::Circle { 0: ref x0 } => match *other {
    //             Self::Circle { 0: ref y0 } => *x0 == *y0 && true,
    //             _ => false,
    //         },
    //         _ => true,
    //     }
    // A variant without fields has no line of its own: a match tries its lines one after the
    // other, and that is slow for an enum with 100 variants
    unsafe fn emit_compare(&self) {
        let is_equal = self.name == K_DERIVE_PARTIAL_EQ;
        emit(if is_equal {
            b"#[inline] fn eq(&self, other: &Self) -> bool {"
        } else if self.name == K_DERIVE_PARTIAL_ORD {
            b"#[inline] fn partial_cmp(&self, other: &Self) -> $crate::option::Option<$crate::cmp::Ordering> {"
        } else {
            b"#[inline] fn cmp(&self, other: &Self) -> $crate::cmp::Ordering {"
        });
        let has_many = self.has_many();
        let only_has_names = has_many && !self.has_fields();
        if is_equal && has_many {
            emit(b"$crate::intrinsics::discriminant_value(self) == $crate::intrinsics::discriminant_value(other)");
        }
        if only_has_names {
            if !is_equal {
                self.emit_discriminant_compare();
            }
            emit(b"}");
            return;
        }
        emit(if is_equal && has_many {
            b"&& match *self {"
        } else {
            b"match *self {"
        });
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            let has_no_line = has_many && !variant_has_fields(variant_tree);
            if !has_no_line {
                self.emit_variant_compare(variant_tree);
            }
            variant_tree = self.next_variant(variant_tree);
        }
        if has_many {
            emit(if is_equal { b"_ => true" } else { b"_ =>" });
            if !is_equal {
                self.emit_discriminant_compare();
            }
        }
        emit(b"} }");
    }

    // The line of emit_compare for one variant
    unsafe fn emit_variant_compare(&self, variant_tree: u32) {
        let is_equal = self.name == K_DERIVE_PARTIAL_EQ;
        self.emit_pattern(variant_tree, b"x");
        emit(b"=> match *other {");
        self.emit_pattern(variant_tree, b"y");
        emit(b"=>");
        let mut field = tree(variant_fields(variant_tree)).first;
        let mut index: u32 = 0;
        while field != 0 {
            self.emit_field_compare(index);
            field = tree(field).next;
            index += 1;
        }
        emit(if is_equal {
            b"true"
        } else if self.name == K_DERIVE_PARTIAL_ORD {
            b"$crate::option::Option::Some($crate::cmp::Ordering::Equal)"
        } else {
            b"$crate::cmp::Ordering::Equal"
        });
        while index > 0 && !is_equal {
            emit(b", result => result }");
            index -= 1;
        }
        emit(b",");
        if self.has_many() {
            emit(if is_equal { b"_ => false" } else { b"_ =>" });
            if !is_equal {
                self.emit_discriminant_compare();
            }
        }
        emit(b"},");
    }

    // For PartialOrd and Ord, a variant is less than the ones after it
    unsafe fn emit_discriminant_compare(&self) {
        emit(if self.name == K_DERIVE_PARTIAL_ORD {
            b"$crate::cmp::PartialOrd::partial_cmp(&$crate::intrinsics::discriminant_value(self), &$crate::intrinsics::discriminant_value(other))"
        } else {
            b"$crate::cmp::Ord::cmp(&$crate::intrinsics::discriminant_value(self), &$crate::intrinsics::discriminant_value(other))"
        });
    }

    unsafe fn add(&self) {
        let first = TOKENS_COUNT;
        if self.name == K_DERIVE_PARTIAL_EQ {
            self.emit_start(b"$crate::marker::StructuralPartialEq", false);
            emit(b"}");
        }
        self.emit_start(derive_path(self.name), true);
        match self.name {
            K_DERIVE_CLONE => self.emit_clone(),
            K_DERIVE_DEFAULT => self.emit_default(),
            K_DERIVE_DEBUG => self.emit_debug(),
            K_DERIVE_HASH => self.emit_hash(),
            K_DERIVE_PARTIAL_EQ | K_DERIVE_PARTIAL_ORD | K_DERIVE_ORD => self.emit_compare(),
            _ => {}
        }
        emit(b"}");
        read_items(first, self.module);
    }
}

// Items whose tokens start at first
unsafe fn read_items(first: usize, module: u32) {
    finish_tokens(first);
    read_items_of(first, module, 2021, 0);
}

// made_by is the procedural macro that gave the tokens, 0 for the derives of rust2
unsafe fn read_items_of(first: usize, module: u32, edition: u32, made_by: u32) {
    let mut parser = new_parser(first, edition);
    let file = parser.read_file();
    tree(file).other = made_by;
    collect_items(file, module);
    *DERIVED.add(DERIVED_COUNT) = Later {
        item: file,
        module,
        scope: 0,
    };
    DERIVED_COUNT += 1;
}

// #[global_allocator]: functions that call the static for the crate alloc
unsafe fn add_allocator(item: u32, module: u32) {
    let first = TOKENS_COUNT;
    let start: [&[u8]; 4] = [
        b"const _: () = { #[rustc_std_internal_symbol] unsafe fn __rust_alloc(size: usize, align: $crate::mem::Alignment) -> *mut u8 { $crate::alloc::GlobalAlloc::alloc(&",
        b"#[rustc_std_internal_symbol] unsafe fn __rust_dealloc(ptr: *mut u8, size: usize, align: $crate::mem::Alignment) -> () { $crate::alloc::GlobalAlloc::dealloc(&",
        b"#[rustc_std_internal_symbol] unsafe fn __rust_realloc(ptr: *mut u8, size: usize, align: $crate::mem::Alignment, new_size: usize) -> *mut u8 { $crate::alloc::GlobalAlloc::realloc(&",
        b"#[rustc_std_internal_symbol] unsafe fn __rust_alloc_zeroed(size: usize, align: $crate::mem::Alignment) -> *mut u8 { $crate::alloc::GlobalAlloc::alloc_zeroed(&",
    ];
    let end: [&[u8]; 4] = [
        b", $crate::alloc::Layout::from_size_align_unchecked(size, $crate::mem::transmute::<$crate::mem::Alignment, usize>(align))) }",
        b", ptr, $crate::alloc::Layout::from_size_align_unchecked(size, $crate::mem::transmute::<$crate::mem::Alignment, usize>(align))) }",
        b", ptr, $crate::alloc::Layout::from_size_align_unchecked(size, $crate::mem::transmute::<$crate::mem::Alignment, usize>(align)), new_size) }",
        b", $crate::alloc::Layout::from_size_align_unchecked(size, $crate::mem::transmute::<$crate::mem::Alignment, usize>(align))) } };",
    ];
    let mut i: usize = 0;
    while i < 4 {
        emit(start[i]);
        copy_name(item);
        emit(end[i]);
        i += 1;
    }
    read_items(first, module);
}

// The name of a struct, a variant or a parameter, with its context
unsafe fn copy_name(tree_id: u32) {
    let mut place = tree(tree_id).token as usize;
    while token(place).kind != TokenKind::Name && token(place).kind != TokenKind::RawName
        || token(place).value != tree(tree_id).value
    {
        place += 1;
    }
    add_token_copy(place);
}

unsafe fn variant_fields(variant_tree: u32) -> u32 {
    let number = if tree(variant_tree).kind == Node::Variant {
        VARIANT_FIELDS
    } else {
        STRUCT_FIELDS
    };
    return child(variant_tree, number);
}

unsafe fn emit_field_name(variant_tree: u32, field: u32, number: u32) {
    if tree(variant_fields(variant_tree)).flags & FLAG_BRACE != 0 {
        emit_name(tree(field).value);
    } else {
        add_number_token(number as u64, 0);
    }
}

unsafe fn is_packed(item: u32) -> bool {
    let open = find_attribute(item, K_REPR);
    if open == 0 {
        return false;
    }
    let mut token_id = open;
    while token_id < token(open).value as usize {
        let is_packed_word =
            token(token_id).value == K_PACKED && token(token_id).kind == TokenKind::Name;
        if is_packed_word {
            return true;
        }
        token_id += 1;
    }
    return false;
}

// #[derive(a::First, Second)]
unsafe fn expand_derive(item: u32, module: u32, attribute: u32, is_constant: bool) {
    let open = derive_place(attribute) + 1;
    let mut parser = new_parser(open + 1, 2021);
    while !parser.next_is(b')') {
        let path = parser.read_path(Style::Plain);
        add_derive(item, module, path, is_constant);
        parser.accept(b',');
    }
}

unsafe fn add_derive(item: u32, module: u32, path: u32, is_constant: bool) {
    let name = tree(tree(path).last).value;
    let is_unknown_derive = derive_path(name).len() == 0;
    if is_unknown_derive {
        add_outside_derive(item, module, path);
        return;
    }
    let derive = Derive {
        item,
        name,
        module,
        is_packed: is_packed(item),
        is_constant,
    };
    derive.add();
}

// A derive that is not in core is in a macro program
unsafe fn add_outside_derive(item: u32, module: u32, path: u32) {
    if expand_outside_derive(item, path, module) {
        return;
    }
    let later = tree_from(Node::LaterDerive, path);
    add_child(later, new_tree(Node::Nothing, 0));
    add_child(later, path);
    tree(later).other = item;
    add_later(later, module);
}

// The last name of the path in #[derive(Clone)] or #[::core::prelude::v1::derive(Clone)]
unsafe fn derive_place(attribute: u32) -> usize {
    let mut place = tree(attribute).other as usize;
    loop {
        let is_in_path = is_symbol(place, b':') || is_symbol(place + 1, b':');
        if !is_in_path {
            return place;
        }
        place += 1;
    }
}

unsafe fn derive_name(attribute: u32) -> u32 {
    let last = token(derive_place(attribute));
    return if last.kind == TokenKind::Name {
        last.value
    } else {
        0
    };
}

unsafe fn expand_derives(item: u32, module: u32) {
    let mut attribute = attributes_of(item);
    while attribute != 0 {
        let word = derive_name(attribute);
        let is_derive = word == K_DERIVE || word == K_DERIVE_CONST;
        if is_derive {
            expand_derive(item, module, attribute, word == K_DERIVE_CONST);
        }
        attribute = tree(attribute).next;
    }
}
