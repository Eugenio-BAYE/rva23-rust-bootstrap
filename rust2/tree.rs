// Copyright (C) 2026 Eugenio BAYE

// The tree of a program. All the nodes have the same shape: a kind, a value,
// flags, and a list of children. The comments give the children in order. A child
// that is missing is a node Nothing, and "..." is a list at the end
//
// Example: a + 2 is one node Binary with the operator + as its value, and with two
// children: a ValuePath for a, and a Literal for 2. A tree is always used by its number,
// so tree(t).first is the number of the first child of t, and tree(t).next is the number
// of the child after t in the same list. The number 0 is no tree

#[derive(Clone, Copy, PartialEq)]
enum Node {
    Nothing,
    File, // items...

    // Items. The value is the name, and the first child is Visibility or Nothing
    Function,    // visibility, Generics, Parameters, type of the result, Where, Block
    Constant,    // visibility, Generics, type, value, Where
    Static,      // visibility, type, value
    TypeAlias,   // visibility, Generics, Bounds, type, Where, Where after the type
    Struct,      // visibility, Generics, Where, Fields
    Union,       // the same
    Enum,        // visibility, Generics, Where, Variant...
    Trait,       // visibility, Generics, Bounds, Where, items...
    TraitAlias,  // visibility, Generics, Bounds, Where
    Impl,        // visibility, Generics, TraitName, type, Where, items...
    Module,      // visibility, items... FLAG_OUTSIDE if they are in another file
    ExternBlock, // visibility, items...
    ExternCrate, // visibility. The value is the name of the crate, other the new one
    Use,         // visibility, UseTree
    MacroRules,  // visibility. other is the token that opens the rules
    MacroItem,   // visibility, Path. other is the token that opens the arguments
    Macro,       // visibility. macro name, other is the first token after the name
    Items,       // items that a macro made
    // visibility, Path. #[derive(path)] of a macro program. other is the type
    LaterDerive,
    Assembly, // AssemblyOperand...
    // value... The value is the word at the start, or 0 for the text. other is the
    // token that opens the register or the options, rest is the name
    AssemblyOperand,

    Visibility,        // Path or nothing for pub(crate), pub(in a::b). None for pub
    UseTree,           // Path, UseTree... Flags STAR and LIST, other is the name after as
    Fields,            // Field... Flags PAREN and BRACE
    Field,             // visibility, type, default value. rest is the type around
    Variant,           // visibility, Fields, number
    Generics,          // LifetimeParameter, TypeParameter or ConstParameter...
    LifetimeParameter, // Bounds
    TypeParameter,     // Bounds, default type
    ConstParameter,    // type, default value
    Where,             // Predicate...
    Predicate,         // Generics after for, type or Lifetime, Bounds
    Bounds,            // TraitBound, Lifetime or UseBound...
    TraitBound,        // Generics after for, Path
    UseBound,          // GenericArguments
    Lifetime,
    Parameters,    // SelfParameter first, Parameter...
    SelfParameter, // Lifetime, type
    Parameter,     // pattern, type
    TraitName,     // the path of the trait of an impl: Path or QualifiedPath
    Attribute,     // other is its first token after [, FLAG_INNER for #![

    // Paths
    Path,             // Segment...
    Segment,          // GenericArguments, ParenArguments or Nothing
    QualifiedPath,    // type, Path. The value is the count of segments of the trait
    GenericArguments, // Lifetime, type, value or Constraint...
    ParenArguments,   // Parameters with types only, type of the result
    Constraint,       // arguments of the name, Bounds, or type or value after =

    // Types
    TypePath,      // Path or QualifiedPath
    TypeReference, // Lifetime, type
    TypePointer,   // type
    TypeSlice,     // type
    TypeArray,     // type, length
    TypeTuple,     // types...
    TypeParen,     // type
    TypeFunction,  // Generics after for, Parameters, type of the result
    TypeNever,
    TypeInfer,
    TypeImpl,   // Bounds
    TypeDyn,    // Bounds
    TypeMacro,  // Path
    TypeBinder, // Generics, type
    TypeVariadic,
    TypePattern, // type, pattern. pattern_type!(u32 is 1..)

    // Patterns
    PatternAny,
    PatternName,        // pattern after @. Flags REF and MUT
    PatternPath,        // Path or QualifiedPath
    PatternStruct,      // Path, PatternField... FLAG_REST for ..
    PatternField,       // pattern. FLAG_SHORT if the name is also the variable
    PatternTupleStruct, // Path, patterns...
    PatternTuple,       // patterns...
    PatternParen,       // pattern
    PatternSlice,       // patterns...
    PatternReference,   // pattern
    PatternBox,         // pattern
    PatternOr,          // patterns...
    PatternValue,       // value
    PatternRange,       // first value, last value. The value is the operator
    PatternRest,
    PatternNever,
    PatternMacro, // Path

    // Statements
    Block,              // statements...
    Let,                // pattern, type, value, Block after else
    StatementItem,      // item
    StatementValue,     // value, without ;
    StatementSemicolon, // value
    StatementMacro,     // Path
    StatementEmpty,

    // Values
    Literal,        // the value is its token
    ValuePath,      // Path or QualifiedPath
    Binary,         // left, right. The value is the operator
    Assign,         // place, value
    AssignOperator, // place, value. The value is the operator with =
    Unary,          // value. The value is the operator: - ! *
    Reference,      // value. Flags MUT, RAW
    Cast,           // value, type
    Range,          // first, last. The value is the operator
    Call,           // function, arguments...
    MethodCall,     // value, Segment, arguments...
    FieldValue,     // value. The value is the name
    TupleField,     // value. The value is the token of the number, other is 0 or, for
    // the parts of 0.1, 1 or 2
    Index,           // value, index
    Try,             // value
    Await,           // value
    Paren,           // value
    Tuple,           // values...
    Array,           // values...
    Repeat,          // value, count
    StructValue,     // Path, StructField..., base after .. at the end with FLAG_REST
    StructField,     // value. FLAG_SHORT if the name is also the variable
    BlockValue,      // Block. Flag UNSAFE, and the value is the label
    ConstBlock,      // Block
    AsyncBlock,      // Block. Flags MOVE, ASYNC and GEN
    TryBlock,        // Block, type
    If,              // condition, Block, value after else
    LetCondition,    // pattern, value
    While,           // condition, Block. For the loops, the value is the label
    For,             // pattern, value, Block
    Loop,            // Block
    Match,           // value, Arm...
    Arm,             // pattern, condition, value
    Closure,         // Generics after for, Parameters, type of the result, value
    Return,          // value
    Break,           // value. The value is the label
    Continue,        // the value is the label
    Yield,           // value
    Yeet,            // value
    Become,          // value
    AnyPlace,        // _ = value
    MacroValue,      // Path. other is the token that opens the arguments
    FormatArguments, // text, values... StructField if they have a name
    BuiltinValue,    // builtin # name( ). The value is the name, other the token that opens
}

// Number of a child in its list, for child(t, n). The first child is tree(t).first
const ITEM_GENERICS: u32 = 1;
const AFTER_GENERICS: u32 = 2;
const FUNCTION_PARAMETERS: u32 = 2;
const FUNCTION_RESULT: u32 = 3;
const FUNCTION_WHERE: u32 = 4;
const FUNCTION_BODY: u32 = 5;
const CONSTANT_TYPE: u32 = 2;
const CONSTANT_VALUE: u32 = 3;
const STATIC_TYPE: u32 = 1;
const STATIC_VALUE: u32 = 2;
const ALIAS_BOUNDS: u32 = 2;
const ALIAS_TYPE: u32 = 3;
const TYPE_WHERE: u32 = 2;
const STRUCT_FIELDS: u32 = 3;
const FIRST_VARIANT: u32 = 3;
const TRAIT_BOUNDS: u32 = 2;
const TRAIT_WHERE: u32 = 3;
const IMPL_TRAIT: u32 = 2;
const IMPL_TYPE: u32 = 3;
const MACRO_ITEM_PATH: u32 = 1;
const FIELD_TYPE: u32 = 1;
const FIELD_DEFAULT: u32 = 2;
const VARIANT_FIELDS: u32 = 1;
const VARIANT_NUMBER: u32 = 2;
const PARAMETER_DEFAULT: u32 = 1;
const PREDICATE_TYPE: u32 = 1;
const PREDICATE_BOUNDS: u32 = 2;
const BOUND_PATH: u32 = 1;
const PARAMETER_TYPE: u32 = 1;
const PARENTHESES_RESULT: u32 = 1;
const CONSTRAINT_VALUE: u32 = 1;
const REFERENCE_TARGET: u32 = 1;
const ARRAY_LENGTH: u32 = 1;
const POINTER_PARAMETERS: u32 = 1;
const BINDER_TYPE: u32 = 1;
const TYPE_PATTERN: u32 = 1;
const RANGE_LAST: u32 = 1;
const LET_TYPE: u32 = 1;
const LET_VALUE: u32 = 2;
const LET_ELSE: u32 = 3;
const RIGHT_VALUE: u32 = 1;
const CAST_TYPE: u32 = 1;
const METHOD_SEGMENT: u32 = 1;
const INDEX_NUMBER: u32 = 1;
const REPEAT_COUNT: u32 = 1;
const IF_BLOCK: u32 = 1;
const IF_ELSE: u32 = 2;
const LET_CONDITION_VALUE: u32 = 1;
const WHILE_BLOCK: u32 = 1;
const FOR_VALUE: u32 = 1;
const FOR_BLOCK: u32 = 2;
const ARM_CONDITION: u32 = 1;
const ARM_VALUE: u32 = 2;
const CLOSURE_PARAMETERS: u32 = 1;
const CLOSURE_RESULT: u32 = 2;
const CLOSURE_BODY: u32 = 3;
const ASCRIBED_TYPE: u32 = 1;

const FLAG_MUT: u32 = 1;
const FLAG_REF: u32 = 2;
const FLAG_CONST: u32 = 4;
const FLAG_ASYNC: u32 = 8;
const FLAG_UNSAFE: u32 = 0x10;
const FLAG_SAFE: u32 = 0x20;
// For a function, other is the token of the ABI after extern, or 0
const FLAG_EXTERN: u32 = 0x40;
const FLAG_MOVE: u32 = 0x80;
const FLAG_STATIC: u32 = 0x100;
const FLAG_GEN: u32 = 0x200;
const FLAG_AUTO: u32 = 0x400;
const FLAG_DEFAULT: u32 = 0x800;
// !Trait, ?Trait and [const] Trait
const FLAG_NOT: u32 = 0x1000;
const FLAG_MAYBE: u32 = 0x2000;
const FLAG_MAYBE_CONST: u32 = 0x4000;
// Path that starts with ::
const FLAG_GLOBAL: u32 = 0x8000;
const FLAG_PAREN: u32 = 0x10000;
const FLAG_BRACE: u32 = 0x20000;
const FLAG_REST: u32 = 0x40000;
const FLAG_SHORT: u32 = 0x80000;
const FLAG_RAW: u32 = 0x100000;
// use a::*, or format_args_nl!()
const FLAG_STAR: u32 = 0x200000;
const FLAG_LIST: u32 = 0x400000;
const FLAG_OUTSIDE: u32 = 0x800000;
const FLAG_INNER: u32 = 0x1000000;
const FLAG_FINAL: u32 = 0x2000000;
// super let: the value lives as long as the block around
const FLAG_SUPER: u32 = 0x4000000;
const FLAG_SEMICOLON: u32 = 0x8000000;

#[derive(Clone, Copy)]
struct Tree {
    kind: Node,
    // First token. For a name, it says which macro wrote it
    token: u32,
    // Token after the last one
    token_end: u32,
    // Place in the file. See also end_of_tree
    start: u32,
    value: u32,
    other: u32,
    flags: u32,
    // Children, and next child of the same parent. 0 if there is none
    first: u32,
    last: u32,
    next: u32,
    // For a Path, see resolve.rs
    rest: u32,
}

static mut TREES: *mut Tree = 0 as *mut Tree;
static mut TREES_COUNT: u32 = 0;

unsafe fn tree<'a>(tree_id: u32) -> &'a mut Tree {
    return &mut *TREES.add(tree_id as usize);
}

unsafe fn new_tree(kind: Node, start: u32) -> u32 {
    if TREES_COUNT as u64 > TABLE_SIZE / 64 {
        stop_with_message(b"too many trees");
    }
    TREES_COUNT += 1;
    *TREES.add(TREES_COUNT as usize) = empty_tree(kind, start);
    return TREES_COUNT;
}

unsafe fn empty_tree(kind: Node, start: u32) -> Tree {
    return Tree {
        kind,
        token: 0,
        token_end: 0,
        start,
        value: 0,
        other: 0,
        flags: 0,
        first: 0,
        last: 0,
        next: 0,
        rest: 0,
    };
}

// A tree that starts at the same place as another one
unsafe fn tree_from(kind: Node, first: u32) -> u32 {
    let tree_id = new_tree(kind, tree(first).start);
    tree(tree_id).token = tree(first).token;
    return tree_id;
}

// Place in the file after the last token
unsafe fn end_of_tree(tree_id: u32) -> u32 {
    let node = tree(tree_id);
    if node.token_end != 0 {
        return token(node.token_end as usize - 1).end;
    }
    // a.0 in a.0.1, where 0.1 is one token
    let ends_at_dot = node.kind == Node::TupleField && node.other == 1;
    if !ends_at_dot {
        return node.start;
    }
    let number = token(node.value as usize);
    let mut dot = number.start;
    while file_text(number.file)[dot as usize] != b'.' {
        dot += 1;
    }
    return dot;
}

// By tree: the first Attribute, or 0. Only a few trees have one, so they are not in Tree
static mut ATTRIBUTES: *mut u32 = 0 as *mut u32;

unsafe fn attributes_of(tree_id: u32) -> u32 {
    return *ATTRIBUTES.add(tree_id as usize);
}

unsafe fn set_attributes(tree_id: u32, first: u32) {
    // Linux gives memory for a 0 that is written
    if attributes_of(tree_id) != first {
        *ATTRIBUTES.add(tree_id as usize) = first;
    }
}

unsafe fn add_child(parent: u32, child: u32) {
    let path = tree(parent);
    if path.first == 0 {
        path.first = child;
    } else {
        tree(path.last).next = child;
    }
    path.last = child;
}

// Edition of the file where a tree is written
unsafe fn tree_edition(tree_id: u32) -> u32 {
    return file_edition(tree_file(tree_id));
}

unsafe fn file_edition(file: u16) -> u32 {
    return file_with_number(file).edition;
}

unsafe fn tree_file(tree_id: u32) -> u16 {
    let first_token = tree(tree_id).token as usize;
    return token(first_token).file;
}

// Text of the name in the value of a tree
unsafe fn tree_name<'a>(tree_id: u32) -> &'a [u8] {
    return name_text(tree(tree_id).value);
}

// The value in name: value, or the value itself
unsafe fn value_without_name(value_tree: u32) -> u32 {
    if tree(value_tree).kind == Node::StructField {
        return tree(value_tree).first;
    }
    return value_tree;
}

// How many trees a list has from this one
unsafe fn count_from(first: u32) -> u32 {
    let mut count: u32 = 0;
    let mut current = first;
    while current != 0 {
        count += 1;
        current = tree(current).next;
    }
    return count;
}

unsafe fn children_count(tree_id: u32) -> u32 {
    return count_from(tree(tree_id).first);
}

// The child with this number, from 0
unsafe fn child(tree_id: u32, number: u32) -> u32 {
    let mut current = tree(tree_id).first;
    let mut i = number;
    while i > 0 {
        current = tree(current).next;
        i -= 1;
    }
    return current;
}

// Make next the child after last, or the first child if last is 0. The ones between are removed
unsafe fn link_after(parent: u32, last: u32, next: u32) {
    if last == 0 {
        tree(parent).first = next;
    } else {
        tree(last).next = next;
    }
}
