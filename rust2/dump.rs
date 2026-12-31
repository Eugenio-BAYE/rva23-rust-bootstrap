// Copyright (C) 2026 Eugenio BAYE

// Write the tree for tests/trees.sh: one line for each part that rustc also has,
// with the name that it has there, and its first and last places

// Name of a tree in the text of rustc -Zunpretty=ast-tree
fn rustc_name(kind: Node) -> &'static [u8] {
    match kind {
        Node::Block => b"Block",
        Node::Function => b"Item Fn",
        Node::Constant => b"Item Const",
        Node::Static => b"Item Static",
        Node::TypeAlias => b"Item TyAlias",
        Node::Struct => b"Item Struct",
        Node::Union => b"Item Union",
        Node::Enum => b"Item Enum",
        Node::Trait => b"Item Trait",
        Node::TraitAlias => b"Item TraitAlias",
        Node::Impl => b"Item Impl",
        Node::Module => b"Item Mod",
        Node::ExternBlock => b"Item ForeignMod",
        Node::ExternCrate => b"Item ExternCrate",
        Node::Use => b"Item Use",
        Node::MacroRules => b"Item MacroDef",
        Node::Macro => b"Item MacroDef",
        Node::MacroItem => b"Item MacCall",
        Node::TypePath => b"Ty Path",
        Node::TypeReference => b"Ty Ref",
        Node::TypePointer => b"Ty Ptr",
        Node::TypeSlice => b"Ty Slice",
        Node::TypeArray => b"Ty Array",
        Node::TypeTuple => b"Ty Tup",
        Node::TypeParen => b"Ty Paren",
        Node::TypeFunction => b"Ty FnPtr",
        Node::TypeNever => b"Ty Never",
        Node::TypeImpl => b"Ty ImplTrait",
        Node::TypeDyn => b"Ty TraitObject",
        Node::TypeMacro => b"Ty MacCall",
        Node::TypeBinder => b"Ty UnsafeBinder",
        Node::TypeVariadic => b"Ty CVarArgs",
        Node::PatternAny => b"Pat Wild",
        Node::PatternName => b"Pat Ident",
        Node::PatternPath => b"Pat Path",
        Node::PatternStruct => b"Pat Struct",
        Node::PatternTupleStruct => b"Pat TupleStruct",
        Node::PatternTuple => b"Pat Tuple",
        Node::PatternParen => b"Pat Paren",
        Node::PatternSlice => b"Pat Slice",
        Node::PatternReference => b"Pat Ref",
        Node::PatternBox => b"Pat Box",
        Node::PatternOr => b"Pat Or",
        Node::PatternValue => b"Pat Expr",
        Node::PatternRange => b"Pat Range",
        Node::PatternRest => b"Pat Rest",
        Node::PatternNever => b"Pat Never",
        Node::PatternMacro => b"Pat MacCall",
        Node::Let => b"Stmt Let",
        Node::StatementItem => b"Stmt Item",
        Node::StatementValue => b"Stmt Expr",
        Node::StatementSemicolon => b"Stmt Semi",
        Node::StatementMacro => b"Stmt MacCall",
        Node::StatementEmpty => b"Stmt Empty",
        Node::Literal => b"Expr Lit",
        Node::ValuePath => b"Expr Path",
        Node::Binary => b"Expr Binary",
        Node::Assign => b"Expr Assign",
        Node::AssignOperator => b"Expr AssignOp",
        Node::Unary => b"Expr Unary",
        Node::Reference => b"Expr AddrOf",
        Node::Cast => b"Expr Cast",
        Node::Range => b"Expr Range",
        Node::Call => b"Expr Call",
        Node::MethodCall => b"Expr MethodCall",
        Node::FieldValue => b"Expr Field",
        Node::TupleField => b"Expr Field",
        Node::Index => b"Expr Index",
        Node::Try => b"Expr Try",
        Node::Await => b"Expr Await",
        Node::Paren => b"Expr Paren",
        Node::Tuple => b"Expr Tup",
        Node::Array => b"Expr Array",
        Node::Repeat => b"Expr Repeat",
        Node::StructValue => b"Expr Struct",
        Node::BlockValue => b"Expr Block",
        Node::ConstBlock => b"Expr ConstBlock",
        Node::AsyncBlock => b"Expr Gen",
        Node::TryBlock => b"Expr TryBlock",
        Node::If => b"Expr If",
        Node::LetCondition => b"Expr Let",
        Node::While => b"Expr While",
        Node::For => b"Expr ForLoop",
        Node::Loop => b"Expr Loop",
        Node::Match => b"Expr Match",
        Node::Closure => b"Expr Closure",
        Node::Return => b"Expr Ret",
        Node::Break => b"Expr Break",
        Node::Continue => b"Expr Continue",
        Node::Yield => b"Expr Yield",
        Node::Yeet => b"Expr Yeet",
        Node::Become => b"Expr Become",
        Node::AnyPlace => b"Expr Underscore",
        Node::MacroValue => b"Expr MacCall",
        _ => b"",
    }
}

// Line and column of a place, from 1. The places are given in any order, so the
// start of each line is noted before
static mut LINES: *mut u32 = 0 as *mut u32;
static mut LINES_COUNT: usize = 0;

unsafe fn find_lines(text: &[u8]) {
    LINES_COUNT = 1;
    *LINES = 0;
    let mut i: usize = 0;
    while i < text.len() {
        if text[i] == b'\n' {
            *LINES.add(LINES_COUNT) = i as u32 + 1;
            LINES_COUNT += 1;
        }
        i += 1;
    }
}

unsafe fn put_place(place: u32, text: &[u8]) {
    let mut first: usize = 0;
    let mut end = LINES_COUNT;
    while end - first > 1 {
        let middle = (first + end) / 2;
        if *LINES.add(middle) <= place {
            first = middle;
        } else {
            end = middle;
        }
    }
    let mut column: u64 = 1;
    let mut i = *LINES.add(first) as usize;
    while i < place as usize {
        // Only the first byte of a character counts
        if text[i] & 0xC0 != 0x80 {
            column += 1;
        }
        i += 1;
    }
    put(b" ");
    put_number(first as u64 + 1);
    put(b":");
    put_number(column);
}

unsafe fn put_parts(tree_id: u32, text: &[u8]) {
    let name = rustc_name(tree(tree_id).kind);
    if name.len() > 0 {
        put(name);
        put_place(tree(tree_id).start, text);
        put_place(end_of_tree(tree_id), text);
        put(b"\n");
    }
    if tree(tree_id).kind == Node::ConstBlock {
        // For rustc, there is a BlockValue inside
        put(b"Expr Block");
        put_place(tree(tree(tree_id).first).start, text);
        put_place(end_of_tree(tree_id), text);
        put(b"\n");
    }
    let mut child = tree(tree_id).first;
    while child != 0 {
        put_parts(child, text);
        child = tree(child).next;
    }
}

unsafe fn put_tree(tree_id: u32, file: u16) {
    let text = file_text(file);
    if LINES as u64 == 0 {
        LINES = reserve_memory() as *mut u32;
    }
    find_lines(text);
    put_parts(tree_id, text);
}

// Write a tree without places, to compare it with what rustc writes after the
// macros. The ( ) are not the same there, so they are not written

fn is_silent(kind: Node) -> bool {
    return match kind {
        Node::Paren
        | Node::TypeParen
        | Node::PatternParen
        | Node::Items
        | Node::Nothing
        | Node::StatementEmpty => true,
        _ => false,
    };
}

fn has_operator(kind: Node) -> bool {
    return match kind {
        Node::Binary | Node::AssignOperator | Node::Unary | Node::Range | Node::PatternRange => {
            true
        }
        _ => false,
    };
}

unsafe fn is_assembly_call(tree_id: u32) -> bool {
    if tree(tree_id).kind == Node::Assembly {
        return true;
    }
    if tree(tree_id).kind != Node::MacroValue {
        return false;
    }
    let last_segment = tree(tree(tree_id).first).last;
    let name = tree(last_segment).value;
    return name == K_ASM || name == K_NAKED_ASM;
}

// The code of #[automatically_derived] is written too
static mut SHOWS_DERIVED: bool = false;

// What the derives of macro programs gave, that is not in the tree of the crate
unsafe fn put_derived() {
    SHOWS_DERIVED = true;
    let mut i: usize = 0;
    while i < DERIVED_COUNT {
        let file = (*DERIVED.add(i)).item;
        if tree(file).other != 0 {
            put_shape(file, 0);
        }
        i += 1;
    }
    SHOWS_DERIVED = false;
}

// Write the tree after the macros, to compare it with the one of rustc
unsafe fn put_shape(tree_id: u32, depth: u32) {
    let node = tree(tree_id);
    let mut inside = depth;
    if node.kind == Node::TypeMacro {
        node.kind = Node::TypePattern;
    }
    let is_macro = node.kind == Node::MacroValue
        || node.kind == Node::StatementMacro
        || node.kind == Node::MacroItem;
    if is_macro {
        // The ones that rustc also keeps
        let name = tree(
            tree(if node.kind == Node::MacroItem {
                child(tree_id, MACRO_ITEM_PATH)
            } else {
                node.first
            })
            .last,
        )
        .value;
        let is_format =
            name == K_FORMAT_ARGS || name == K_FORMAT_ARGS_NL || name == K_CONST_FORMAT_ARGS;
        let is_builtin_kept =
            is_format || name == K_ASM || name == K_NAKED_ASM || name == K_GLOBAL_ASM;
        if is_builtin_kept {
            node.kind = if is_format {
                Node::FormatArguments
            } else {
                Node::Assembly
            };
        }
    }
    let is_crate_name = node.kind == Node::Segment && node.value == K_DOLLAR_CRATE;
    if is_crate_name {
        let owner = token(node.token as usize).end;
        node.value = if owner == CRATES_COUNT {
            K_CRATE
        } else {
            crate_(owner).name
        };
    }
    // Not the same code as rustc, or added by rustc
    let is_derived_impl = !SHOWS_DERIVED
        && node.kind == Node::StatementItem
        && tree(node.first).kind == Node::Impl
        && find_attribute(node.first, K_AUTOMATICALLY_DERIVED) != 0;
    if is_derived_impl {
        return;
    }
    let is_derived = !SHOWS_DERIVED
        && node.kind == Node::Impl
        && find_attribute(tree_id, K_AUTOMATICALLY_DERIVED) != 0;
    if is_derived {
        return;
    }
    let is_added_by_compiler = node.kind == Node::Use
        && find_attribute(tree_id, K_PRELUDE_IMPORT) != 0
        || node.kind == Node::ExternCrate;
    if is_added_by_compiler {
        return;
    }
    let is_statement = node.kind == Node::StatementValue || node.kind == Node::StatementSemicolon;
    let is_assembly = is_statement && is_assembly_call(node.first);
    let is_written = !is_silent(node.kind) && !is_assembly;
    if is_written {
        put_number(depth as u64);
        put(b" ");
        put_number(node.kind as u64);
        put(b" ");
        let has_name = node.value != 0
            && node.value <= NAMES_COUNT
            && node.kind != Node::TupleField
            && node.kind != Node::QualifiedPath
            && !has_operator(node.kind);
        if node.kind == Node::Literal {
            let label = token(node.value as usize);
            if label.kind == TokenKind::Integer {
                let number_info = integer_value(token_text(label));
                put_number(number_info.high);
                put(b":");
                put_number(number_info.low);
                put(&token_text(label)[number_info.suffix..]);
            } else if label.kind == TokenKind::Text {
                let start = TEXTS_SIZE;
                let written = token_text(label);
                put_text(text_value(label.kind, written));
                TEXTS_SIZE = start;
            } else {
                put(token_text(label));
            }
        } else if has_name {
            put(name_text(node.value));
        } else if node.kind != Node::TupleField {
            put_number(node.value as u64);
        }
        put(b"\n");
        inside += 1;
    }
    let has_no_children = node.kind == Node::FormatArguments
        || node.kind == Node::Assembly
        || node.kind == Node::TypePattern;
    if has_no_children {
        return;
    }
    let mut current = node.first;
    while current != 0 {
        put_shape(current, inside);
        current = tree(current).next;
    }
}

// Without spaces, because rustc writes the ones of assert!() in another way
unsafe fn put_text(text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() {
        let is_visible_byte = text[i] != b'\n' && text[i] != b' ';
        if is_visible_byte {
            put_byte(text[i]);
        }
        i += 1;
    }
}

static mut LAST_CRATE_TREE: u32 = 0;

// What each path of the last crate means: place, names and meaning
unsafe fn put_names() {
    let mut i = LAST_CRATE_TREE;
    while i < TREES_COUNT {
        let node = tree(i);
        let has_meaning = node.kind == Node::Path
            && node.value != MEANS_NOTHING
            && token(node.token as usize).file != 0;
        if has_meaning {
            put_name(i);
        }
        i += 1;
    }
}

// Write a path of the source and what it means
unsafe fn put_name(path: u32) {
    let node = tree(path);
    let is_builtin_name = token(tree(node.first).token as usize).kind == TokenKind::Text;
    if is_builtin_name {
        put(b"text");
    } else {
        // $crate starts at $
        let is_dollar = tree(node.first).value == K_DOLLAR_CRATE;
        put_file_place(node.token, node.start - is_dollar as u32);
    }
    put(b"\t");
    let mut count: u32 = 0;
    let mut step = node.first;
    while step != 0 {
        count += 1;
        step = tree(step).next;
    }
    step = node.first;
    while count > node.rest {
        if step != node.first {
            put(b"::");
        }
        if tree(step).value == K_DOLLAR_CRATE {
            put(b"$crate");
        } else {
            put(tree_name(step));
        }
        step = tree(step).next;
        count -= 1;
    }
    put(b"\t");
    let other = tree(node.other);
    if node.value == MEANS_DEFINITION {
        let meaning = definition(node.other);
        put(if meaning.kind == Def::Constructor {
            b"value "
        } else if meaning.kind == Def::Primitive {
            b"primitive "
        } else {
            b"item "
        });
        put_definition(node.other);
    } else if node.value == MEANS_SELF {
        put(b"Self");
    } else {
        put(b"local ");
        let start = if other.kind == Node::TypeParameter {
            token(other.token as usize).start
        } else {
            other.start
        };
        // The place is the one of ref or mut, that can be in another file
        let before = other.kind == Node::PatternName && other.flags & (FLAG_REF | FLAG_MUT) != 0;
        put_file_place(other.token - before as u32, start);
    }
    put(b"\n");
}

unsafe fn put_file_place(token_id: u32, start: u32) {
    let file_info = file_with_number(token(token_id as usize).file);
    put(bytes(file_info.path, length(file_info.path)));
    put(b" ");
    put_number(start as u64);
}

unsafe fn put_definition(meaning: u32) {
    let info = definition(meaning);
    if info.kind == Def::Constructor {
        put_definition(info.parent);
        return;
    }
    if info.parent == 0 {
        put(if info.kind == Def::Primitive {
            name_text(info.name)
        } else {
            name_text(crate_(info.owner).name)
        });
        return;
    }
    put_definition(info.parent);
    put(b"::");
    if info.kind == Def::Block {
        put(b"*");
    } else {
        put(name_text(info.name));
    }
}

// Types, in a short way: only the last name of a path, and no lifetimes

unsafe fn put_types(type_id: u32, first: u32, end: u32) {
    let mut i = first;
    while i < end {
        if i > first {
            put(b", ");
        }
        put_type(type_part(type_id, i));
        i += 1;
    }
}

unsafe fn put_arguments(type_id: u32) {
    if type_(type_id).count == 0 {
        return;
    }
    put(b"<");
    put_types(type_id, 0, type_(type_id).count);
    put(b">");
}

unsafe fn put_type(type_id: u32) {
    let type_info = type_(type_id);
    match type_info.kind {
        TypeKind::Unknown => put(b"_"),
        TypeKind::Primitive => put(name_text(type_info.subject)),
        TypeKind::Never => put(b"!"),
        TypeKind::Named | TypeKind::TraitUse | TypeKind::Projection => {
            put(definition_name(type_info.subject));
            put_arguments(type_id);
        }
        TypeKind::Reference => {
            put(if type_info.subject != 0 {
                b"&mut "
            } else {
                b"&"
            });
            put_type(type_part(type_id, INSIDE_TYPE));
        }
        TypeKind::Pointer => {
            put(if type_info.subject != 0 {
                b"*mut "
            } else {
                b"*const "
            });
            put_type(type_part(type_id, INSIDE_TYPE));
        }
        TypeKind::Slice => {
            put(b"[");
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b"]");
        }
        TypeKind::Array => {
            put(b"[");
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b"; ");
            put_type(type_part(type_id, ARRAY_COUNT));
            put(b"]");
        }
        TypeKind::Tuple => {
            put(b"(");
            put_types(type_id, 0, type_info.count);
            put(b")");
        }
        TypeKind::FunctionPointer => {
            put(b"fn(");
            put_types(type_id, 0, type_info.count - 1);
            put(b") -> ");
            put_type(type_part(type_id, type_info.count - 1));
        }
        TypeKind::FunctionItem => {
            put(b"fn ");
            put(name_text(if is_constructor(type_info) {
                definition(type_info.subject).name
            } else {
                tree(type_info.subject).value
            }));
            put_arguments(type_id);
        }
        TypeKind::Closure => put(b"closure"),
        TypeKind::Dyn => {
            put(b"dyn");
            let mut i: u32 = 0;
            while i < type_info.count {
                put(b" ");
                put_type(type_part(type_id, i));
                i += 1;
            }
        }
        TypeKind::Parameter => put(name_text(type_info.detail)),
        TypeKind::Opaque => put(b"opaque"),
        TypeKind::Pattern => {
            put_type(type_part(type_id, INSIDE_TYPE));
            put(b" is");
        }
        TypeKind::Equal => {
            put(definition_name(type_info.subject));
            put(b"=");
            put_type(type_part(type_id, EQUAL_TYPE));
        }
        TypeKind::Number => put_number(number_value(type_id)),
        TypeKind::Computation => put(b"?"),
        TypeKind::Variable => put(b"_"),
    }
}

// rustc writes the type that is hidden in the function
unsafe fn has_opaque(type_id: u32) -> bool {
    if type_(type_id).kind == TypeKind::Opaque {
        return true;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if has_opaque(type_part(type_id, i)) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn put_typed(tree_id: u32, known: u32) {
    if has_opaque(known) {
        return;
    }
    let is_made_by_compiler = tree_file(tree_id) == 0;
    if is_made_by_compiler {
        return;
    }
    put_file_place(tree(tree_id).token, tree(tree_id).start);
    put(b" ");
    put_number(end_of_tree(tree_id) as u64);
    put(b"\t");
    put_type(known);
    put(b"\n");
}

unsafe fn put_signature(function: u32) {
    enter_item(function);
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let is_self = tree(parameter).kind == Node::SelfParameter;
        let written = if is_self {
            parameter
        } else {
            tree(parameter).first
        };
        put_typed(
            written,
            without_projections(parameter_type(parameter, function)),
        );
        parameter = tree(parameter).next;
    }
    let result = without_projections(written_result(function));
    put_typed(child(function, FUNCTION_BODY), result);
}

unsafe fn put_signatures() {
    collect_impls();
    let mut i: u32 = 0;
    while i < FUNCTIONS_COUNT {
        let function = *FUNCTIONS.add(i as usize);
        if function > LAST_CRATE_TREE {
            put_signature(function);
        }
        i += 1;
    }
}

fn is_pattern(kind: Node) -> bool {
    return kind as u32 >= Node::PatternAny as u32 && kind as u32 <= Node::PatternMacro as u32;
}

// Types of the values and of the patterns inside a tree
unsafe fn put_value_types(tree_id: u32) {
    // The function that a method call uses is at its name
    let is_method_found = tree(tree_id).kind == Node::MethodCall && used_by_tree(tree_id) != 0;
    if is_method_found {
        let segment = child(tree_id, METHOD_SEGMENT);
        let name = token(tree(segment).token as usize);
        if name.file != 0 {
            put_file_place(tree(segment).token, name.start);
            put(b" ");
            put_number(name.end as u64);
            put(b"\t");
            let called = used_by_tree(tree_id);
            put_type(simplest_type(called));
            put(b"\n");
        }
    }
    let kind = tree(tree_id).kind;
    let has_no_type = is_item(kind) || kind == Node::Nothing;
    if has_no_type {
        return;
    }
    let found = type_of_tree(tree_id);
    let has_type = found != 0 && kind != Node::Paren && kind != Node::PatternParen;
    if has_type {
        put_typed(tree_id, simplest_type(found));
        // After each change
        let has_deref = derefs_count_of(tree_id) != 0 && !is_pattern(kind);
        if has_deref {
            let mut inside = simplest_type(found);
            let mut i = derefs_count_of(tree_id);
            while i > 0 {
                inside = resolve_all_variables(without_projections(type_after_deref(inside)));
                put_typed(tree_id, inside);
                i -= 1;
            }
        }
        let has_borrow = borrow_type_of(tree_id) != 0 && !is_pattern(kind);
        if has_borrow {
            let borrow = borrow_type_of(tree_id);
            put_typed(tree_id, simplest_type(borrow));
        }
        if changed_type_of(tree_id) != 0 {
            let changed = changed_type_of(tree_id);
            put_typed(tree_id, simplest_type(changed));
        }
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        put_value_types(current);
        current = tree(current).next;
    }
}

unsafe fn put_values() {
    collect_impls();
    find_core();
    let mut i: u32 = 0;
    while i < FUNCTIONS_COUNT {
        let function = *FUNCTIONS.add(i as usize);
        if function > LAST_CRATE_TREE {
            infer_item(function);
            put_value_types(child(function, FUNCTION_PARAMETERS));
            put_value_types(child(function, FUNCTION_BODY));
        }
        i += 1;
    }
    i = 0;
    while i < CONSTANTS_COUNT {
        let constant = *CONSTANTS.add(i as usize);
        if constant > LAST_CRATE_TREE {
            infer_item(constant);
            put_value_types(constant_value(constant));
        }
        i += 1;
    }
}

// Size and alignment of the type X = ... of the last crate
unsafe fn put_sizes() {
    collect_impls();
    find_core();
    init_lower();
    let mut binding = first_binding_inside(crate_(CRATES_COUNT).root);
    while binding != 0 {
        let binding_info = binding_with_number(binding);
        let meaning = definition(binding_info.definition);
        if meaning.kind == Def::TypeAlias {
            let aliased = concrete(aliased_type(meaning.tree), UNIT);
            let own_layout = layout_of(aliased);
            put(name_text(meaning.name));
            put(b" ");
            put_number(own_layout.size);
            put(b" ");
            put_number(own_layout.align);
            put(b"\n");
        }
        binding = binding_info.after;
    }
}
