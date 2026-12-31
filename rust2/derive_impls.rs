// Copyright (C) 2026 Eugenio BAYE

// The source of the impls that #[derive(Clone, Debug)] makes

struct Derive {
    item: u32,
    // Name of the trait
    name: u32,
    module: u32,
    is_packed: bool,
    is_constant: bool,
}

// A name with a number, like x0
unsafe fn emit_numbered_name(letter: &[u8], number: u32) {
    let start = write_source(letter);
    let tokens_before = TOKENS_COUNT;
    add_number_token(number as u64);
    TOKENS_COUNT = tokens_before;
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
        let pair = token_info.value as usize;
        let is_kept = !is_bracket || from <= pair && pair < to;
        if is_kept {
            add_token_copy(token_id);
        }
        token_id += 1;
    }
}

// The token = in T = u8, or the end of a parameter that has no default value
unsafe fn end_before_default(parameter: u32) -> usize {
    let default = tree(parameter).last;
    let has_no_default = tree(parameter).kind == Node::LifetimeParameter || !is_written(default);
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
        add_number_token(number as u64);
    }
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

    // T: Clone, const N: usize
    unsafe fn emit_parameters(&self, with_bounds: bool) {
        let mut parameter = tree(child(self.item, ITEM_GENERICS)).first;
        while parameter != 0 {
            let kind = tree(parameter).kind;
            emit_range(
                tree(parameter).token as usize,
                end_before_default(parameter),
            );
            let is_type_with_bounds = kind == Node::TypeParameter && with_bounds;
            if is_type_with_bounds {
                let has_no_bound = !is_written(tree(parameter).first);
                if has_no_bound {
                    emit(b":");
                } else {
                    emit(b"+");
                }
                emit(derive_path(self.name));
            }
            emit(b",");
            parameter = tree(parameter).next;
        }
    }

    // What is after where: the conditions of the type, and the ones for its fields
    unsafe fn emit_conditions(&self, with_bounds: bool) {
        // Without a where, this tree has no child
        let mut condition = tree(child(self.item, TYPE_WHERE)).first;
        while condition != 0 {
            emit_tree(condition);
            emit(b",");
            condition = tree(condition).next;
        }
        if with_bounds {
            let mut variant_tree = self.first_variant();
            while variant_tree != 0 {
                self.emit_field_bounds(variant_fields(variant_tree));
                variant_tree = self.next_variant(variant_tree);
            }
        }
    }

    // impl<T: Clone> Clone for S<T> where ... {
    unsafe fn emit_start(&self, path: &[u8], with_bounds: bool) {
        emit(b"#[automatically_derived] impl <");
        self.emit_parameters(with_bounds);
        emit(b">");
        if self.is_constant {
            emit(b"const");
        }
        emit(path);
        emit(b"for");
        self.emit_type();
        emit(b"where");
        self.emit_conditions(with_bounds);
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
            if self.is_packed {
                emit(b":");
            } else {
                emit(b": ref");
            }
            emit_numbered_name(letter, index);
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
            emit_numbered_name(letter, field_number);
            return;
        }
        emit(b"(&");
        emit_numbered_name(letter, field_number);
        emit(b")");
    }

    // A struct is read like an enum with one variant, which is the struct itself
    unsafe fn first_variant(&self) -> u32 {
        if tree(self.item).kind == Node::Enum {
            return child(self.item, FIRST_VARIANT);
        }
        return self.item;
    }

    unsafe fn next_variant(&self, variant_tree: u32) -> u32 {
        if variant_tree == self.item {
            return 0;
        }
        return tree(variant_tree).next;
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

    unsafe fn has_many_variants(&self) -> bool {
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
        if self.has_many_variants() && !self.has_fields() {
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

    // Name { a: Default::default(), .. }. The .. is for the fields like a: u8 = 1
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
            let place = tree(self.item).start as usize;
            fail_at(tree_file(self.item), place, b"no default variant");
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
            if is_empty {
                emit(b"=> $crate::fmt::Formatter::write_str(f,");
            } else if with_names {
                emit(b"=> $crate::fmt::Formatter::debug_struct(f,");
            } else {
                emit(b"=> $crate::fmt::Formatter::debug_tuple(f,");
            }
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
            if is_empty {
                emit(b",");
            } else {
                emit(b".finish(),");
            }
            variant_tree = self.next_variant(variant_tree);
        }
        emit(b"} }");
    }

    // The number of the variant, then each field
    unsafe fn emit_hash(&self) {
        emit(b"fn hash<__H: $crate::hash::Hasher>(&self, state: &mut __H) {");
        if self.has_many_variants() {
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

    // Compare one field. For Ord, the next fields are inside this match
    unsafe fn emit_field_compare(&self, index: u32) {
        let is_partial = self.name == K_DERIVE_PARTIAL_ORD;
        if self.name == K_DERIVE_PARTIAL_EQ {
            // *x0 == *y0 &&
            emit(b"*");
            self.emit_field(b"x", index);
            emit(b"== *");
            self.emit_field(b"y", index);
            emit(b"&&");
            return;
        }
        if is_partial {
            emit(b"match $crate::cmp::PartialOrd::partial_cmp(");
        } else {
            emit(b"match $crate::cmp::Ord::cmp(");
        }
        self.emit_field(b"x", index);
        emit(b",");
        self.emit_field(b"y", index);
        if is_partial {
            emit(b") { $crate::option::Option::Some($crate::cmp::Ordering::Equal) =>");
        } else {
            emit(b") { $crate::cmp::Ordering::Equal =>");
        }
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
        if is_equal {
            emit(b"#[inline] fn eq(&self, other: &Self) -> bool {");
        } else if self.name == K_DERIVE_PARTIAL_ORD {
            emit(b"#[inline] fn partial_cmp(&self, other: &Self) -> $crate::option::Option<$crate::cmp::Ordering> {");
        } else {
            emit(b"#[inline] fn cmp(&self, other: &Self) -> $crate::cmp::Ordering {");
        }
        let has_many = self.has_many_variants();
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
        if is_equal && has_many {
            emit(b"&& match *self {");
        } else {
            emit(b"match *self {");
        }
        let mut variant_tree = self.first_variant();
        while variant_tree != 0 {
            let has_no_line = has_many && !variant_has_fields(variant_tree);
            if !has_no_line {
                self.emit_variant_compare(variant_tree);
            }
            variant_tree = self.next_variant(variant_tree);
        }
        if has_many {
            if is_equal {
                emit(b"_ => true");
            } else {
                emit(b"_ =>");
            }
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
        if is_equal {
            emit(b"true");
        } else if self.name == K_DERIVE_PARTIAL_ORD {
            emit(b"$crate::option::Option::Some($crate::cmp::Ordering::Equal)");
        } else {
            emit(b"$crate::cmp::Ordering::Equal");
        }
        while index > 0 && !is_equal {
            emit(b", result => result }");
            index -= 1;
        }
        emit(b",");
        if self.has_many_variants() {
            if is_equal {
                emit(b"_ => false");
            } else {
                emit(b"_ =>");
            }
            if !is_equal {
                self.emit_discriminant_compare();
            }
        }
        emit(b"},");
    }

    // For PartialOrd and Ord, a variant is less than the ones after it
    unsafe fn emit_discriminant_compare(&self) {
        if self.name == K_DERIVE_PARTIAL_ORD {
            emit(b"$crate::cmp::PartialOrd::partial_cmp(&$crate::intrinsics::discriminant_value(self), &$crate::intrinsics::discriminant_value(other))");
        } else {
            emit(b"$crate::cmp::Ord::cmp(&$crate::intrinsics::discriminant_value(self), &$crate::intrinsics::discriminant_value(other))");
        }
    }

    // Write the impl, and read it like the other items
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
