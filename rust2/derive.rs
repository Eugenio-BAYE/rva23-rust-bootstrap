// Copyright (C) 2026 Eugenio BAYE

// #[derive( )]: write the source of an impl, then read it like any other

// Files with the new impls, for resolve_crate
static mut DERIVED: *mut Later = 0 as *mut Later;
static mut DERIVED_COUNT: usize = 0;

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
