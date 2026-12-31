// Copyright (C) 2026 Eugenio BAYE

// Type of each value and pattern in the functions
//
// The source gives few types: in "let a = 1; let b: u8 = a;" the type of a is only known
// after the second let. So each value is read once, from top to bottom, and a type that
// is not known is a variable (see variables.rs). Here 1 is a number of any size, and the
// second let makes it a u8. A number that never needs another type is an i32, or an f64.
//
// infer_value(value_tree, wanted_type) reads the value and gives its type. wanted_type is the type
// that the code around hopes for, or 0. It is only a help: the type of the result can be
// another one.
// infer_value_as(value_tree, type_id) is for a value that must get this type. Rust can
// change some values without a cast, like &[u8; 4] to &[u8], or &Box<T> to &T: can_become says if
// it is possible.
//
// Some questions have no answer yet, like T: Add when T is a variable. They wait in WAITS,
// and answer_waiting_questions() asks them again until nothing changes.
//
// The results for lower.rs are in tables by tree, like TREE_TYPES (type of each value)
// and DEREFS (count of * that the source does not write)

struct AnyLoop {
    tree: u32,
    label: u32,
    // Type of the values after break, 0 if there is none
    result: u32,
    // Variable for the final type
    cell: u32,
    has_break: bool,
}

static mut LOOPS: *mut AnyLoop = 0 as *mut AnyLoop;
static mut LOOPS_COUNT: usize = 0;

unsafe fn loop_with_number<'a>(number: usize) -> &'a mut AnyLoop {
    return &mut *LOOPS.add(number);
}

// The code after the last value is never run
static mut IS_LOST: bool = false;

struct FoundMember {
    // 0 if there is none
    number: u32,
    answer: u32,
}

struct Body {
    item: u32,
    module: u32,
    // Type of return, 0 in a constant
    result: u32,
    // In a try block without a type: the type of its last value. Or 0
    try_output: u32,
}

unsafe fn init_infer() {
    MEMBERS = reserve_memory() as *mut Member;
    MEMBER_FIRST = reserve_memory() as *mut u32;
    TREE_TYPES = reserve_memory() as *mut u32;
    VARIABLE_TYPES = reserve_memory() as *mut u32;
    USED_ITEMS = reserve_memory() as *mut u32;
    init_captures();
    VARIABLE_CLOSURE = reserve_memory() as *mut u32;
    CLOSURE_OUTSIDE = reserve_memory() as *mut u32;
    LOOPS = reserve_memory() as *mut AnyLoop;
    DEREFS = reserve_memory();
    BORROW = reserve_memory() as *mut u32;
    CHANGE = reserve_memory() as *mut u32;
    CHANGES = reserve_memory() as *mut Wait;
    CASTS = reserve_memory() as *mut Wait;
    WAITS = reserve_memory() as *mut Wait;
    KEPT_TYPES = reserve_memory() as *mut u64;
    ITEM_LISTS = reserve_memory() as *mut List;
}

fn is_number_kind(type_kind: TypeKind) -> bool {
    return type_kind == TypeKind::Primitive || type_kind == TypeKind::Variable;
}

unsafe fn is_numeric(type_id: u32) -> bool {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Variable {
        return type_info.detail != ANY;
    }
    return type_info.kind == TypeKind::Primitive
        && (is_integer_name(type_info.subject) || is_float_name(type_info.subject));
}

unsafe fn is_primitive(type_id: u32, name: u32) -> bool {
    return type_(type_id).kind == TypeKind::Primitive && type_(type_id).subject == name;
}

unsafe fn has_size(type_id: u32) -> bool {
    return type_(type_id).kind != TypeKind::Slice
        && type_(type_id).kind != TypeKind::Dyn
        && !is_primitive(type_id, K_STR);
}

impl Body {
    unsafe fn save(&self, tree_id: u32, known_type: u32) -> u32 {
        keep_type(TREE_TYPES.add(tree_id as usize), known_type);
        return known_type;
    }

    unsafe fn type_in(&self, tree_id: u32) -> u32 {
        let written = type_from(tree_id, self.item);
        return without_trait_names(with_new_variables(written));
    }

    // The value must have this type, or can become it
    unsafe fn infer_value_as(&mut self, value_tree: u32, wanted_type: u32) {
        find_variables_inside(wanted_type);
        let type_id = self.infer_value(value_tree, wanted_type);
        self.become_type(value_tree, type_id, wanted_type);
    }

    unsafe fn become_type(&self, value_tree: u32, type_id: u32, wanted_type: u32) {
        note_wanted_type(value_tree, type_id, wanted_type);
        if resolve_variable(type_id) == NEVER {
            mark_lost(wanted_type);
        }
        find_variables_inside(type_id);
        let before = TRAIL_COUNT;
        if can_become(type_id, wanted_type) {
            return;
        }
        go_back(before);
        // Perhaps more is known now
        answer_waiting_questions();
        if can_become(type_id, wanted_type) {
            return;
        }
        go_back(before);
        wrong_type(value_tree, type_id, wanted_type);
    }
}

const BY_VALUE: u32 = 0;
const BY_REFERENCE: u32 = 1;
const BY_MUT: u32 = 2;

// Second answers of some functions
static mut STRUCT_TYPE: u32 = 0;
static mut PATH_USE: u32 = 0;
// How self changes for the method that was found
static mut METHOD_BORROW: u32 = 0;
static mut METHOD_CHANGE: u32 = 0;
// Type of the value as the method takes it
static mut METHOD_SELF: u32 = 0;
static mut MEMBER_ARGUMENTS: u32 = 0;
static mut MEMBER_SELF: u32 = 0;
// The same arguments, then the ones of the method
static mut METHOD_ARGUMENTS: u32 = 0;

// Another crate must write #![feature(a)] to use a function with #[unstable(feature = "a")]. Such a
// function is only used if there is no other one
static mut ALLOWS_UNSTABLE: bool = false;

// If the type after as is useful for the value
unsafe fn is_soft(value_tree: u32) -> bool {
    let node = tree(value_tree);
    let is_around_value =
        node.kind == Node::Paren || node.kind == Node::Unary && node.value != b'*' as u32;
    if is_around_value {
        return is_soft(node.first);
    }
    return node.kind == Node::Literal || node.kind == Node::Closure;
}

unsafe fn float_suffix(text: &[u8]) -> u32 {
    let mut i: usize = 1;
    while i < text.len() {
        if text[i] == b'f' {
            let mut start = i;
            while text[start - 1] == b'_' {
                start -= 1;
            }
            return name_number(&text[i..]);
        }
        i += 1;
    }
    return 0;
}

unsafe fn type_or_extern(tree_id: u32) -> bool {
    return tree(tree_id).kind == Node::Function;
}

// If a bound can be about this type or one of its parts
unsafe fn has_rigid(type_id: u32) -> bool {
    if is_rigid(type_id) {
        return true;
    }
    let known_type = resolve_variable(type_id);
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        if has_rigid(type_part(known_type, i)) {
            return true;
        }
        i += 1;
    }
    return false;
}

// A type that only has the traits of its conditions
unsafe fn is_rigid(type_id: u32) -> bool {
    let type_kind = type_(resolve_variable(type_id)).kind;
    return type_kind == TypeKind::Parameter
        || type_kind == TypeKind::Projection
        || type_kind == TypeKind::Opaque
        || type_kind == TypeKind::Dyn;
}

unsafe fn type_tree(type_id: u32) -> u32 {
    return definition(type_(type_id).subject).tree;
}

// Types of all the values of a function, a constant or a static
unsafe fn infer_item(item: u32) {
    let constant = constant_value(item);
    let is_function = constant == 0;
    let mut value_tree = constant;
    let mut module = tree(item).other;
    if is_function {
        value_tree = child(item, FUNCTION_BODY);
        module = tree(value_tree).rest;
    }
    let mut item_with_conditions = item;
    if tree(item).kind == Node::Field {
        // The default value of a field: its struct has the conditions
        item_with_conditions = tree(item).rest;
    }
    start_inference(item_with_conditions, item);
    if is_function {
        infer_function(item, module);
    } else {
        let mut body = Body {
            item,
            module,
            result: 0,
            try_output: 0,
        };
        let constant_type = body.type_in(written_type(item));
        body.infer_value_as(constant, constant_type);
    }
    end_variables(crate_of(module).edition);
    find_captures(value_tree);
    DEFINING_FUNCTION = 0;
    check_types(item);
    forget_variables();
}

unsafe fn start_inference(item: u32, function: u32) {
    enter_item(item);
    NEEDS_CAPTURES = false;
    DEFINING_FUNCTION = function;
    start_variables();
    LOOPS_COUNT = 0;
    IS_LOST = false;
}

unsafe fn infer_function(function: u32, module: u32) {
    let result = without_projections(written_result(function));
    let mut body = Body {
        item: function,
        module,
        result,
        try_output: 0,
    };
    let mut parameter = first_parameter(function);
    while parameter != 0 {
        let type_id = without_projections(parameter_type(parameter, function));
        if tree(parameter).kind == Node::SelfParameter {
            keep_type(VARIABLE_TYPES.add(parameter as usize), type_id);
        } else {
            body.infer_pattern(tree(parameter).first, type_id, BY_VALUE);
        }
        parameter = tree(parameter).next;
    }
    add_hidden_waits(result);
    add_waits_of_aliases(function);
    body.infer_block_as(child(function, FUNCTION_BODY), result);
}

// type X = impl Trait, if this function gives the real type
unsafe fn add_waits_of_aliases(function: u32) {
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        if definer.function == function {
            let alias_type = child(definer.alias, ALIAS_TYPE);
            add_hidden_waits(type_from(alias_type, definer.alias));
        }
        i += 1;
    }
}

// The value that a function gives for impl Trait must have this trait
unsafe fn add_hidden_waits(type_id: u32) {
    if !is_defining(type_id) {
        let mut i: u32 = 0;
        while i < type_(type_id).count {
            add_hidden_waits(type_part(type_id, i));
            i += 1;
        }
        return;
    }
    let hidden = hidden_type(type_id);
    let impl_tree = type_(type_id).subject;
    let mut i = CONDITIONS_COUNT;
    add_bounds(type_id, tree(impl_tree).first, opaque_item(impl_tree));
    let end = CONDITIONS_COUNT;
    while i < end {
        let condition = condition_with_number(i);
        wait(with_type(condition.left, type_id, hidden), condition.right);
        if condition.right != 0 {
            add_hidden_waits(condition.right);
        }
        i += 1;
    }
}

// The type with replacement at the places of replaced
unsafe fn with_type(type_id: u32, replaced: u32, replacement: u32) -> u32 {
    if type_id == replaced {
        return replacement;
    }
    if type_(type_id).count == 0 {
        return type_id;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(with_type(type_part(type_id, i), replaced, replacement));
        i += 1;
    }
    let type_info = type_(type_id);
    return new_type(type_info.kind, type_info.subject, type_info.detail, start);
}

// Module of the names in a value, or 0
unsafe fn module_inside(value_tree: u32) -> u32 {
    let has_module =
        tree(value_tree).kind == Node::ValuePath || tree(value_tree).kind == Node::MethodCall;
    if has_module {
        return tree(value_tree).other;
    }
    let mut current = tree(value_tree).first;
    while current != 0 {
        let inside = module_inside(current);
        if inside != 0 {
            return inside;
        }
        current = tree(current).next;
    }
    return 0;
}

// Types in a value that is part of a type, like the length of an array
unsafe fn infer_length(value_tree: u32, item: u32) {
    let mut module = module_inside(value_tree);
    if module == 0 {
        module = crate_(CRATES_COUNT).root;
    }
    start_inference(item, 0);
    let mut body = Body {
        item,
        module,
        result: 0,
        try_output: 0,
    };
    let wanted_type = *VALUE_WANTS.add(value_tree as usize);
    let type_id = if tree(value_tree).kind == Node::Block {
        body.infer_block(value_tree, wanted_type)
    } else {
        body.infer_value(value_tree, wanted_type)
    };
    if wanted_type != 0 {
        body.become_type(value_tree, type_id, wanted_type);
    }
    let is_any_integer = type_(resolve_variable(type_id)).kind == TypeKind::Variable;
    if is_any_integer {
        make_types_equal(type_id, primitive_type(K_USIZE));
    }
    end_variables(crate_of(module).edition);
    find_captures(value_tree);
    check_types(value_tree);
    forget_variables();
}
