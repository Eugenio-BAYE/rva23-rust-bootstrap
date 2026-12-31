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
