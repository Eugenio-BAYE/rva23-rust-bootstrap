// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Intermediate code of a function, from its tree and the types of its values. Each
// instance has its own code, so all the types are known here
//
// The tree of a function has values inside values. The intermediate code is a flat list
// of small instructions (see code.rs). For "x = a + b * 2", the code is: write 2 in a new
// place, multiply b by this place, add a to the result, and copy the result to x.
//
// An instance is a function with real types. Vec<T>::push for T = u8 and for T = String
// are two instances, with two codes. An instance is made when something uses it.
//
// value(v, to) writes the code that computes the value v at the place "to" of the frame.
// The frame is the part of the stack for one call of the function: a place is a number of
// bytes from its start. place(v) does not read the value: it says where the value is, in a
// Slot, for example to write it or to take its address

const NO_PLACE: u32 = 0xffffffff;

// Where a value is
struct Slot {
    // The place in the frame has the address of the value, or the value itself
    is_address: bool,
    at: u32,
    offset: u32,
    // Slot in the frame of the length or of the table of the methods, or NO_PLACE
    extra: u32,
    kind: u32,
    // See drops.rs. 0 if the value is not from a variable
    path: u32,
    // Part of a variable of the function around, that is larger than what the closure has
    is_virtual: bool,
}

// Loop or block with a label, that break and continue can leave
struct Exit {
    tree: u32,
    label: u32,
    // Labels of the code
    next: u32,
    end: u32,
    // Where the value of break goes
    to: u32,
    // Count of the owned values outside
    mark: usize,
}

const LARGEST_FRAME: u64 = 0x40000000;
const ARGUMENTS_MAX: usize = 4096;

struct Builder {
    // End of the result and of the arguments in the frame
    arguments_end: u32,
    instance: u32,
    // Function, constant or static of the source: the function around for a closure
    item: u32,
    // Tuple of its arguments
    arguments: u32,
    // Tree of the closure, or 0
    closure: u32,
    // Slot in the frame of the address of the closure, or NO_PLACE
    captured: u32,
    result: u32,
    code: *mut Code,
    count: usize,
    top: u32,
    highest: u32,
    // By tree of the variable: its place in the frame + 1
    variables: *mut u32,
    // The variables that have a place
    used: *mut u32,
    used_count: usize,
    // Slot of the instruction of each label
    labels: *mut u32,
    labels_count: u32,
    exits: *mut Exit,
    exits_count: usize,
    // Label and result of the try block around, 0 if there is none
    try_label: u32,
    try_place: u32,
    try_type: u32,
    try_mark: usize,
    // See drops.rs
    paths: *mut Path,
    paths_count: u32,
    // By tree of the variable, or of the value for a temporary place
    roots: *mut u32,
    used_roots: *mut u32,
    used_roots_count: usize,
    owned: *mut Owned,
    owned_count: usize,
    flags_count: u32,
    has_new_flag: bool,
    is_binding: bool,
    is_constant: bool,
    condition_mark: usize,
    // The value that is made, for the place of a panic
    site: u32,
    // Slot of the place that a #[track_caller] function receives, or NO_PLACE
    own_site: u32,
}

// A constant can need another function while a function is made: each level has its
// own memory
const WORKPLACES_MAX: usize = 32;
static mut WORKPLACES: [*mut u8; WORKPLACES_MAX] = [0 as *mut u8; WORKPLACES_MAX];
static mut LEVEL: usize = 0;
static mut ALL_CODE: *mut Code = 0 as *mut Code;
static mut ALL_CODE_COUNT: usize = 0;

// By value, 1 if a function uses the address of its value, that never changes
static mut IS_PROMOTED: *mut u8 = 0 as *mut u8;

// If a value has only constants
unsafe fn is_fixed(v: u32) -> bool {
    let node = tree(v);
    match node.kind {
        Node::Literal => return true,
        Node::ValuePath => {
            let path = tree(node.first);
            if is_variable_path(path) {
                return false;
            }
            let is_parameter = path.kind == Node::Path && path.value == MEANS_PARAMETER;
            if is_parameter {
                return true;
            }
            if is_path_to(path, Def::Static) {
                return false;
            }
            return true;
        }
        Node::Reference => return node.flags & FLAG_MUT == 0 && is_fixed(node.first),
        Node::Paren | Node::Tuple | Node::Array | Node::StructField => {}
        Node::Unary => {
            let is_not_plain = node.value as u8 == b'*'
                || !is_numeric(known(*TREE_TYPES.add(node.first as usize)));
            if is_not_plain {
                return false;
            }
        }
        Node::Binary => {
            let can_stop = node.value == op(b'/', 0, 0) || node.value == op(b'%', 0, 0);
            if can_stop {
                return false;
            }
            let is_not_number = !is_numeric(known(*TREE_TYPES.add(node.first as usize)));
            if is_not_number {
                return false;
            }
        }
        Node::Cast | Node::Repeat => return is_fixed(node.first),
        Node::StructValue => {
            let mut field = tree(node.first).next;
            while field != 0 {
                let can_change =
                    tree(field).kind != Node::StructField || !is_fixed(tree(field).first);
                if can_change {
                    return false;
                }
                field = tree(field).next;
            }
            return true;
        }
        Node::Call => {
            let t = type_(known(*TREE_TYPES.add(node.first as usize)));
            let is_not_constructor = t.is != Is::FunctionItem || t.detail != 1;
            if is_not_constructor {
                return false;
            }
        }
        Node::Range => {
            return (tree(node.first).kind == Node::Nothing || is_fixed(node.first))
                && (tree(child(v, RIGHT_VALUE)).kind == Node::Nothing
                    || is_fixed(child(v, RIGHT_VALUE)));
        }
        _ => return false,
    }
    let mut current = node.first;
    while current != 0 {
        if !is_fixed(current) {
            return false;
        }
        current = tree(current).next;
    }
    return true;
}

// By item, 1 if its types are known
static mut IS_INFERRED: *mut u8 = 0 as *mut u8;

unsafe fn init_lower() {
    init_code();
    init_layout();
    init_drops();
    TABLES = reserve() as *mut u64;
    ALL_CODE = reserve_large() as *mut Code;
    IS_INFERRED = reserve();
    IS_PROMOTED = reserve();
    FINISHED = reserve() as *mut u32;
    VALUES_AT = reserve() as *mut u64;
    SYMBOLS = reserve() as *mut u32;
    collect_symbols(FUNCTIONS, FUNCTIONS_COUNT as usize);
    collect_symbols(CONSTANTS, CONSTANTS_COUNT as usize);
    LAST_TURN += 1;
    CONCRETE_TURN = LAST_TURN;
}

unsafe fn need_types(item: u32) {
    if *IS_INFERRED.add(item as usize) != 0 {
        return;
    }
    *IS_INFERRED.add(item as usize) = 1;
    infer_item(item);
    end_facts();
}

// Without parameters, only the impls are true
unsafe fn end_facts() {
    FACTS_COUNT = 0;
    UNSIZED_COUNT = 0;
    FACTS_TURN = CONCRETE_TURN;
}

// Types without parameters

// By type
static mut FINISHED: *mut u32 = 0 as *mut u32;

// Replace what is left: names of traits, impl Trait, and constants that are not computed
unsafe fn finish(t: u32) -> u32 {
    if type_(t).has & (HAS_PROJECTION | HAS_HIDDEN) == 0 {
        return t;
    }
    let old = *FINISHED.add(t as usize);
    if old != 0 {
        return old;
    }
    let type_info = type_(t);
    let mut answer: u32 = 0;
    if type_info.is == Is::Computation {
        answer = number(compute_length(t));
    } else {
        let start = STACK_COUNT;
        let mut i: u32 = 0;
        while i < type_info.count {
            push(finish(part(t, i)));
            i += 1;
        }
        let rebuilt = new_type(type_info.is, type_info.subject, type_info.detail, start);
        if type_info.is == Is::Projection {
            let simpler = known_all(normal(rebuilt));
            if simpler == rebuilt {
                fail_type(b"no type for ", rebuilt);
            }
            answer = finish(simpler);
        } else if type_info.is == Is::Opaque {
            let item = opaque_item(type_info.subject);
            need_types(item);
            if *HIDDEN.add(type_info.subject as usize) == 0 {
                fail_type(b"unknown type for ", rebuilt);
            }
            answer = finish(replace(
                known_all(*HIDDEN.add(type_info.subject as usize)),
                rebuilt,
            ));
        } else {
            answer = rebuilt;
        }
    }
    *FINISHED.add(t as usize) = answer;
    return answer;
}

// Instance whose code is being made
static mut MAKING: u32 = 0;
// The last value that was looked at in its item
static mut MAKING_TREE: u32 = 0;

unsafe fn fail_type(message: &[u8], t: u32) {
    flush();
    put(message);
    put_type(t);
    if MAKING != 0 {
        put(b" in ");
        put(instance_name(MAKING));
    }
    put(b"\n");
    flush();
    let is_in_function = MAKING != 0 && (*INSTANCES.add(MAKING as usize)).kind == PLAIN;
    if is_in_function {
        let last = tree(MAKING_TREE);
        fail_at(
            token(last.token as usize).file,
            last.start as usize,
            b"this value",
        );
    }
    exit(1);
}

// Constants

// By instance: address of the value, 0 if it is not computed
static mut VALUES_AT: *mut u64 = 0 as *mut u64;

unsafe fn value_type_of(number: u32) -> u32 {
    let i = &*INSTANCES.add(number as usize);
    let node = tree(i.item);
    let is_constant = node.kind == Node::Constant || node.kind == Node::Static;
    if is_constant {
        return concrete(
            type_from(
                child(
                    i.item,
                    if node.kind == Node::Constant {
                        CONSTANT_TYPE
                    } else {
                        STATIC_TYPE
                    },
                ),
                i.item,
            ),
            i.arguments,
        );
    }
    let needs_its_length =
        *VALUE_ITEMS.add(i.item as usize) != 0 && *IS_PROMOTED.add(i.item as usize) == 0;
    if needs_its_length {
        need_length(i.item);
    }
    return concrete(known_all(*TREE_TYPES.add(i.item as usize)), i.arguments);
}

unsafe fn value_address(number: u32) -> u64 {
    let at = VALUES_AT.add(number as usize);
    if *at == 0 {
        let own_layout = layout(value_type_of(number));
        let size = own_layout.size;
        let memory = new_memory(size, own_layout.align);
        *at = memory as u64;
        IN_CONSTANT += 1;
        run(number, memory, size);
        IN_CONSTANT -= 1;
    }
    return *at;
}

// A length that is not a simple number
unsafe fn compute_length(t: u32) -> u64 {
    let start = STACK_COUNT;
    push_parts(t);
    let length_instance = instance(VALUE, type_(t).subject, tuple_type(start));
    let memory = value_address(length_instance) as *mut u8;
    return read_number(memory, layout(value_type_of(length_instance)).size);
}

// A constant in a type
unsafe fn need_length(v: u32) {
    if *IS_INFERRED.add(v as usize) != 0 {
        return;
    }
    *IS_INFERRED.add(v as usize) = 1;
    infer_length(v, *VALUE_ITEMS.add(v as usize));
    end_facts();
}

// Which function

const FOUND: u32 = 0;
// Function that the compiler makes
const INTRINSIC: u32 = 1;
// Fn, FnMut or FnOnce of a function or a closure
const FUNCTION_TRAIT: u32 = 2;
const CLONE: u32 = 3;
const METHOD_OF_TABLE: u32 = 4;
// Function of another language, or that is written in no crate
const FOREIGN: u32 = 5;

// Answers of resolve
static mut RESOLVED: u32 = 0;
static mut RESOLVED_ITEM: u32 = 0;
static mut RESOLVED_ARGUMENTS: u32 = 0;

// The code of a trait function in an impl, or in a more general impl if this one does not
// write it. 0 if only the trait has it
unsafe fn member_of_impl(found: u32, of: u32, function: u32) -> u32 {
    let kind = tree(function).kind;
    let name = tree(function).value;
    let member = impl_member(found, kind, name);
    if member != 0 {
        return member;
    }
    let other = impl_with_member(of, kind, name);
    if other == 0 {
        return 0;
    }
    try_impl(other, of);
    return impl_member((*TRAIT_IMPLS.add(other as usize)).tree, kind, name);
}

unsafe fn choose_function(t: u32) {
    let type_info = type_(t);
    let mut function = type_info.subject;
    let start = STACK_COUNT;
    push_parts(t);
    let mut arguments = new_type(Is::Tuple, 0, 0, start);
    RESOLVED = FOUND;
    let owner = outside_item(function);
    let is_in_trait = owner != 0 && tree(owner).kind == Node::Trait;
    if is_in_trait {
        let count = parameters_count(owner);
        let mut i: u32 = 0;
        while i < count {
            push(part(t, i));
            i += 1;
        }
        let of = new_type(Is::TraitUse, tree(owner).other, 0, start);
        let own = part(t, USE_SELF);
        let used_trait = tree(owner).other;
        let answer = solve(of);
        let found = FOUND_IMPL;
        if found != 0 {
            let member = member_of_impl(found, of, function);
            if member != 0 {
                if is_tracked(function) {
                    *TRACKED.add(member as usize) = 1;
                }
                push_parts(FOUND_ARGUMENTS);
                push_after(t, count);
                arguments = finish(known_all(new_type(Is::Tuple, 0, 0, start)));
                function = member;
            }
        } else if answer == NO {
            fail_type(b"no impl for ", of);
        } else if type_(own).is == Is::Dyn && !has_own_code(function) {
            RESOLVED = METHOD_OF_TABLE;
        } else if is_core_trait(used_trait) {
            let name = definition(used_trait).name;
            if is_function_trait(used_trait) {
                RESOLVED = FUNCTION_TRAIT;
            }
            let is_clone =
                name == K_DERIVE_CLONE && same_text(name_text(tree(function).value), b"clone");
            if is_clone {
                RESOLVED = CLONE;
            }
        }
    }
    let is_plain_function = tree(function).kind == Node::Function && RESOLVED == FOUND;
    if is_plain_function {
        let is_made_here =
            find_attribute(function, K_RUSTC_INTRINSIC) != 0 || is_drop_glue(function);
        let has_body = tree(child(function, FUNCTION_BODY)).kind == Node::Block;
        if is_made_here {
            RESOLVED = INTRINSIC;
        } else if !has_body {
            RESOLVED = FOREIGN;
        }
    }
    RESOLVED_ITEM = function;
    RESOLVED_ARGUMENTS = arguments;
}

// Functions and statics that the other languages see, by name
static mut SYMBOLS: *mut u32 = 0 as *mut u32;

// Text of #[name = "text"], or 0
unsafe fn attribute_text(t: u32, name: u32) -> u32 {
    let place = find_attribute(t, name);
    if place == 0 {
        return 0;
    }
    return name_number(text_value(Kind::Text, token_text(token(place + 1))));
}

unsafe fn collect_symbols(list: *mut u32, count: usize) {
    let mut i: usize = 0;
    while i < count {
        let t = *list.add(i);
        if tree(t).attributes != 0 {
            let name = attribute_text(t, K_EXPORT_NAME);
            if name != 0 {
                *SYMBOLS.add(name as usize) = t;
            }
            let has_symbol = find_attribute(t, K_NO_MANGLE) != 0
                || find_attribute(t, K_RUSTC_STD_INTERNAL_SYMBOL) != 0;
            if has_symbol {
                *SYMBOLS.add(tree(t).value as usize) = t;
            }
            if find_attribute(t, K_PANIC_HANDLER) != 0 {
                *SYMBOLS.add(name_number(b"panic_impl") as usize) = t;
            }
        }
        i += 1;
    }
}

// Tree of a function that is only declared
unsafe fn find_symbol(function: u32) -> u32 {
    let mut name = attribute_text(function, K_LINK_NAME);
    if name == 0 {
        name = tree(function).value;
    }
    if *SYMBOLS.add(name as usize) != 0 {
        return *SYMBOLS.add(name as usize);
    }
    let text = name_text(name);
    if !starts_with(text, b"__rust_") {
        return 0;
    }
    // The functions that std has if the program gives none
    let start = TEXTS_SIZE;
    let first = b"__rdl_";
    let mut i: usize = 0;
    while i < first.len() {
        add_text(first[i]);
        i += 1;
    }
    i = 7;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
    let found = *SYMBOLS.add(name_number(bytes(TEXTS.add(start), TEXTS_SIZE - start)) as usize);
    TEXTS_SIZE = start;
    return found;
}

unsafe fn is_drop_glue(function: u32) -> bool {
    return same_text(name_text(tree(function).value), b"drop_glue") && outside_item(function) == 0;
}

// Function of a trait that dyn Trait does not have in its table: where Self: Sized
unsafe fn has_own_code(function: u32) -> bool {
    return tree(tree(child(function, FUNCTION_PARAMETERS)).first).kind != Node::SelfParameter;
}

unsafe fn impl_with_member(of: u32, kind: Node, name: u32) -> u32 {
    let mut number = *IMPL_FIRST.add(type_(of).subject as usize);
    while number != 0 {
        let impl_info = &mut *TRAIT_IMPLS.add(number as usize);
        let has_member =
            impl_member(impl_info.tree, kind, name) != 0 && may_match(impl_info.of, of);
        if has_member {
            let before = TRAIL_COUNT;
            let answer = try_impl(number, of);
            go_back(before);
            if answer != NO {
                return number;
            }
        }
        number = impl_info.next;
    }
    return 0;
}

// Function of core by its name
unsafe fn core_function(module: &[u8], name: &[u8]) -> u32 {
    let module_binding = find_binding(crate_(find_crate(K_CORE)).root, TYPES, name_number(module));
    let binding = find_binding(
        (*BINDINGS.add(module_binding as usize)).definition,
        VALUES,
        name_number(name),
    );
    return definition((*BINDINGS.add(binding as usize)).definition).tree;
}

// By tree of a method: 1 if its trait has #[track_caller] for it
static mut TRACKED: *mut u8 = 0 as *mut u8;

unsafe fn is_tracked(function: u32) -> bool {
    return tree(function).kind == Node::Function
        && (*TRACKED.add(function as usize) != 0 || find_attribute(function, K_TRACK_CALLER) != 0);
}

// The function when only its address is known: then nothing gives a place to it
unsafe fn found_instance(t: u32) -> u32 {
    let needs_shim = RESOLVED != FOUND || is_tracked(RESOLVED_ITEM);
    if needs_shim {
        return instance(SHIM, t, UNIT);
    }
    return instance(PLAIN, RESOLVED_ITEM, RESOLVED_ARGUMENTS);
}

// By tree: address of its core::panic::Location in the memory of the program
static mut CALL_PLACES: *mut u64 = 0 as *mut u64;
// a[i] that calls a method: its place is the one of [
static mut IS_INDEX_CALL: bool = false;

unsafe fn call_location(t: u32) -> u64 {
    let known = CALL_PLACES.add(t as usize);
    if *known != 0 {
        return *known;
    }
    // For a method, its name
    let at = if tree(t).kind == Node::MethodCall {
        tree(tree(t).first).next
    } else {
        t
    };
    let mut file = token(tree(at).token as usize).file;
    let mut place = tree(at).start;
    let is_index = IS_INDEX_CALL && tree(t).kind == Node::Index;
    if is_index {
        place = token(tree(child(t, INDEX_NUMBER)).token as usize - 1).start;
    }
    let is_made_by_macro = token(tree(at).token as usize).context != 0;
    if is_made_by_macro {
        let call = first_call(tree(at).token);
        file = call.file;
        place = call.start;
    }
    let kind = named(core_item(b"panic", b"Location"), 0);
    let memory = new_memory(layout(kind).size, layout(kind).align);
    let path = (*FILES.add(file as usize)).path;
    let name = FILE_NAMES.add(file as usize);
    if *name == 0 {
        *name = new_text(bytes(path, length(path)));
    }
    let name_at =
        memory.add(field_offset(kind, 0, field_number(kind, name_number(b"filename"))) as usize);
    write_number(name_at, *name, 8);
    write_number(name_at.add(8), length(path) as u64, 8);
    let line = line_of(file, place);
    write_number(
        memory.add(field_offset(kind, 0, field_number(kind, name_number(b"line"))) as usize),
        line as u64,
        4,
    );
    write_number(
        memory.add(field_offset(kind, 0, field_number(kind, name_number(b"col"))) as usize),
        column_of(file, place, line),
        4,
    );
    *known = memory as u64;
    return *known;
}

fn flag_of_name(name: u32) -> u8 {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE => WITH_SIGN,
        K_F16 | K_F32 | K_F64 | K_F128 => WITH_FLOAT,
        _ => 0,
    };
}

unsafe fn flag_of(t: u32) -> u8 {
    return if type_(t).is == Is::Primitive {
        flag_of_name(type_(t).subject)
    } else {
        0
    };
}

unsafe fn is_simple_number(t: u32) -> bool {
    return type_(t).is == Is::Primitive && type_(t).subject != K_STR
        || type_(t).is == Is::Pointer
        || type_(t).is == Is::FunctionPointer;
}

unsafe fn new_place(is_address: bool, at: u32, kind: u32) -> Slot {
    return Slot {
        is_address,
        at,
        offset: 0,
        extra: NO_PLACE,
        kind,
        path: 0,
        is_virtual: false,
    };
}

unsafe fn begin_arguments() -> usize {
    return ARGUMENTS_COUNT;
}

// Arguments of the calls that are in progress
static mut ARGUMENTS: [u32; ARGUMENTS_MAX] = [0; ARGUMENTS_MAX];
static mut ARGUMENTS_COUNT: usize = 0;

// at is in the frame
unsafe fn push_argument(at: u32, kind: u32) {
    if ARGUMENTS_COUNT + 2 > ARGUMENTS_MAX {
        stop(b"too many arguments");
    }
    ARGUMENTS[ARGUMENTS_COUNT] = at;
    ARGUMENTS[ARGUMENTS_COUNT + 1] = kind;
    ARGUMENTS_COUNT += 2;
}

// The arguments from start, after the result, for a call
unsafe fn pass(start: usize, to: u32, result: u32) -> u32 {
    let first = PASSED_COUNT;
    add_passed(to, result);
    let mut i = start;
    while i < ARGUMENTS_COUNT {
        add_passed(ARGUMENTS[i], ARGUMENTS[i + 1]);
        i += 2;
    }
    *PASSED.add(PASSED_COUNT as usize) = Passed {
        place: 0,
        size: 0,
        align: 0,
    };
    PASSED_COUNT += 1;
    ARGUMENTS_COUNT = start;
    return first;
}

unsafe fn add_passed(place: u32, kind: u32) {
    let own_layout = layout(kind);
    *PASSED.add(PASSED_COUNT as usize) = Passed {
        place,
        size: own_layout.size as u32,
        align: own_layout.align as u32,
    };
    PASSED_COUNT += 1;
}

unsafe fn tuple_type(start: usize) -> u32 {
    return new_type(Is::Tuple, 0, 0, start);
}

impl Builder {
    unsafe fn emit(&mut self, op: Op, size: u64, flag: u8, left: u32, second: u32, third: u32) {
        *self.code.add(self.count) = Code {
            op,
            size: size as u8,
            flag,
            target: left,
            source: second,
            other: third,
        };
        self.count += 1;
    }

    // The frame

    unsafe fn space(&mut self, size: u64, align: u64) -> u32 {
        let at = round_up(self.top as u64, align);
        if at + size > LARGEST_FRAME {
            stop(b"too many variables in a function");
        }
        self.top = (at + size) as u32;
        if self.top > self.highest {
            self.highest = self.top;
        }
        return at as u32;
    }

    unsafe fn temporary(&mut self, t: u32) -> u32 {
        let own_layout = layout(t);
        return self.space(own_layout.size, own_layout.align);
    }

    unsafe fn new_label(&mut self) -> u32 {
        self.labels_count += 1;
        return self.labels_count;
    }

    unsafe fn label(&mut self, label_number: u32) {
        *self.labels.add(label_number as usize) = self.count as u32;
    }

    unsafe fn jump(&mut self, label: u32) {
        self.emit(Op::Jump, 0, 0, label, 0, 0);
    }

    unsafe fn jump_if_zero(&mut self, at: u32, label: u32) {
        self.emit(Op::JumpIfZero, 0, 0, label, at, 0);
    }

    unsafe fn number(&mut self, to: u32, value: u64, size: u64) {
        self.emit(Op::Number, size, 0, to, value as u32, (value >> 32) as u32);
    }

    unsafe fn new_number(&mut self, number: u64) -> u32 {
        let at = self.space(8, 8);
        self.number(at, number, 8);
        return at;
    }

    unsafe fn copy(&mut self, to: u32, from: u32, size: u64) {
        let is_needed = size != 0 && to != from;
        if is_needed {
            self.emit(Op::Copy, 0, 0, to, from, size as u32);
        }
    }

    unsafe fn stop_here(&mut self, message: &[u8]) {
        let text_place = message.as_ptr() as u64;
        self.emit(
            Op::Stop,
            0,
            0,
            message.len() as u32,
            text_place as u32,
            (text_place >> 32) as u32,
        );
    }

    // Types

    unsafe fn concrete_type(&self, t: u32) -> u32 {
        return concrete(known_all(t), self.arguments);
    }

    // Type of a value before its changes
    unsafe fn kind(&self, v: u32) -> u32 {
        MAKING_TREE = v;
        return self.concrete_type(*TREE_TYPES.add(v as usize));
    }

    // Type of a value after its changes
    unsafe fn final_kind(&self, v: u32) -> u32 {
        if *CHANGE.add(v as usize) != 0 {
            return self.concrete_type(*CHANGE.add(v as usize));
        }
        if *BORROW.add(v as usize) != 0 {
            return self.concrete_type(*BORROW.add(v as usize));
        }
        let mut t = known_all(*TREE_TYPES.add(v as usize));
        let mut derefs = *DEREFS.add(v as usize);
        t = self.concrete_type(t);
        while derefs > 0 {
            t = finish(deref(t));
            derefs -= 1;
        }
        return t;
    }

    // Places

    // Address of a place, and what is after it for a slice or a dyn Trait
    unsafe fn address(&mut self, slot: &Slot, to: u32) {
        if slot.is_address {
            if slot.offset == 0 {
                self.copy(to, slot.at, 8);
            } else {
                self.emit(Op::Move, 8, 0, to, slot.at, slot.offset);
            }
        } else {
            self.emit(Op::Address, 8, 0, to, slot.at + slot.offset, 0);
        }
        let has_extra = slot.extra != NO_PLACE && extra_of(slot.kind) != THIN;
        if has_extra {
            self.copy(to + 8, slot.extra, 8);
        }
    }

    unsafe fn load(&mut self, slot: &Slot, to: u32) {
        let size = layout(slot.kind).size;
        if size == 0 {
            return;
        }
        if !slot.is_address {
            self.copy(to, slot.at + slot.offset, size);
            return;
        }
        let mut at = slot.at;
        if slot.offset != 0 {
            at = self.space(8, 8);
            self.emit(Op::Move, 8, 0, at, slot.at, slot.offset);
        }
        self.emit(Op::Load, 0, 0, to, at, size as u32);
    }

    unsafe fn store(&mut self, slot: &Slot, from: u32) {
        let size = layout(slot.kind).size;
        if size == 0 {
            return;
        }
        if !slot.is_address {
            self.copy(slot.at + slot.offset, from, size);
            return;
        }
        let mut at = slot.at;
        if slot.offset != 0 {
            at = self.space(8, 8);
            self.emit(Op::Move, 8, 0, at, slot.at, slot.offset);
        }
        self.emit(Op::Store, 0, 0, at, from, size as u32);
    }

    unsafe fn field_place(&mut self, slot: &Slot, variant: u32, number: u32) -> Slot {
        let kind = field_kind(slot.kind, variant, number);
        if slot.is_virtual {
            return self.virtual_place(slot, variant << 16 | number, kind);
        }
        let path = if needs_drop(kind) {
            self.child_path(slot.path, variant << 16 | number)
        } else {
            0
        };
        if extra_of(kind) == TABLE {
            return self.last_field(slot, kind);
        }
        return Slot {
            is_address: slot.is_address,
            at: slot.at,
            offset: slot.offset + field_offset(slot.kind, variant, number) as u32,
            extra: slot.extra,
            kind,
            path,
            is_virtual: false,
        };
    }

    // Field whose place depends on the alignment that its table says
    unsafe fn last_field(&mut self, slot: &Slot, kind: u32) -> Slot {
        let size = self.space(8, 8);
        let align = self.space(8, 8);
        self.value_size(kind, slot.extra, size, align);
        let offset = self.new_number(self.end_before_last(slot.kind));
        self.round_to(offset, align);
        let start = self.space(16, 8);
        self.address(slot, start);
        let at = self.space(8, 8);
        self.emit(Op::Add, 8, 0, at, start, offset);
        return Slot {
            is_address: true,
            at,
            offset: 0,
            extra: slot.extra,
            kind,
            path: 0,
            is_virtual: false,
        };
    }

    // The place that a reference, a pointer or a Box shows
    unsafe fn behind(&mut self, slot: &Slot, is_mut: bool) -> Slot {
        let type_info = type_(slot.kind);
        let is_box = is_box(type_info);
        let has_address = type_info.is == Is::Reference || type_info.is == Is::Pointer || is_box;
        if has_address {
            let inside = part(slot.kind, INSIDE_TYPE);
            if slot.is_virtual {
                return self.virtual_place(slot, BOX_INSIDE, inside);
            }
            let mut at = slot.at + slot.offset;
            let has_extra = extra_of(inside) != THIN;
            if slot.is_address {
                at = self.space(if has_extra { 16 } else { 8 }, 8);
                let pointer = Slot {
                    is_address: true,
                    at: slot.at,
                    offset: slot.offset,
                    extra: NO_PLACE,
                    kind: type_of(Is::Pointer, 0, inside),
                    path: 0,
                    is_virtual: false,
                };
                self.load(&pointer, at);
            }
            let has_inside_to_drop = is_box && needs_drop(inside);
            let path = if has_inside_to_drop {
                self.child_path(slot.path, BOX_INSIDE)
            } else {
                0
            };
            return Slot {
                is_address: true,
                at,
                offset: 0,
                extra: if has_extra { at + 8 } else { NO_PLACE },
                kind: inside,
                path,
                is_virtual: false,
            };
        }
        // Deref and DerefMut
        let own = type_of(Is::Reference, is_mut as u32, slot.kind);
        let argument = self.temporary(own);
        self.address(slot, argument);
        let target = finish(deref(slot.kind));
        let result = type_of(Is::Reference, is_mut as u32, target);
        let to = self.temporary(result);
        let start = begin_arguments();
        push_argument(argument, own);
        let of = if is_mut {
            trait_use_of(core_item(b"ops", b"DerefMut"), slot.kind, 0)
        } else {
            trait_use_of(CORE[C_DEREF], slot.kind, 0)
        };
        self.call_method(
            of,
            if is_mut { b"deref_mut" } else { b"deref" },
            start,
            to,
            result,
        );
        return Slot {
            is_address: true,
            at: to,
            offset: 0,
            extra: if extra_of(target) != THIN {
                to + 8
            } else {
                NO_PLACE
            },
            kind: target,
            path: 0,
            is_virtual: false,
        };
    }

    unsafe fn forget_variables(&mut self) {
        while self.used_count > 0 {
            self.used_count -= 1;
            *self.variables.add(*self.used.add(self.used_count) as usize) = 0;
        }
    }

    unsafe fn set_variable_place(&mut self, variable: u32, at: u32) {
        *self.variables.add(variable as usize) = at + 1;
        *self.used.add(self.used_count) = variable;
        self.used_count += 1;
    }

    unsafe fn variable_place(&mut self, variable: u32) -> Slot {
        let at = *self.variables.add(variable as usize);
        let kind = self.concrete_type(*VARIABLE_TYPES.add(variable as usize));
        let root = if needs_drop(kind) {
            *self.roots.add(variable as usize)
        } else {
            0
        };
        if at != 0 {
            return Slot {
                is_address: false,
                at: at - 1,
                offset: 0,
                extra: NO_PLACE,
                kind,
                path: root,
                is_virtual: false,
            };
        }
        if self.closure == 0 {
            self.fail(variable, b"variable without a place");
        }
        // Variable of the function around
        let path = self.root_path(variable);
        return self.captured_place(path, kind);
    }

    unsafe fn virtual_place(&mut self, slot: &Slot, key: u32, kind: u32) -> Slot {
        let path = self.child_path(slot.path, key);
        return self.captured_place(path, kind);
    }

    // The place that the closure has for a part of a variable, or a virtual one
    unsafe fn captured_place(&mut self, path: u32, kind: u32) -> Slot {
        let number = (*self.paths.add(path as usize)).capture;
        if number == 0 {
            return Slot {
                is_address: false,
                at: 0,
                offset: 0,
                extra: NO_PLACE,
                kind,
                path,
                is_virtual: true,
            };
        }
        let mut first_capture = *CAPTURE_FIRST.add(self.closure as usize);
        let mut i: u32 = 1;
        while i < number {
            first_capture = (*CAPTURES.add(first_capture as usize)).next;
            i += 1;
        }
        let env = new_place(true, self.captured, self.closure_type());
        let mut slot = self.field_place(&env, 0, number - 1);
        let is_reference_captured = (*CAPTURES.add(first_capture as usize)).mode != BY_COPY;
        if is_reference_captured {
            return self.behind(&slot, false);
        }
        // Only a closure that is called once can give it away
        let is_dropped_here = needs_drop(kind) && *IS_ONCE.add(self.closure as usize) != 0;
        slot.path = if is_dropped_here { path } else { 0 };
        return slot;
    }

    // Give their number to the parts of variables that the closure has
    unsafe fn note_captures(&mut self) {
        let mut capture_number = *CAPTURE_FIRST.add(self.closure as usize);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = &*CAPTURES.add(capture_number as usize);
            let mut path = self.root_path(capture.variable);
            let mut step: u32 = 0;
            while step < capture.steps_count {
                let one = *STEPS_TO.add((capture.steps + step) as usize);
                path = self.child_path(path, if one == STEP_DEREF { BOX_INSIDE } else { one });
                step += 1;
            }
            i += 1;
            (*self.paths.add(path as usize)).capture = i;
            capture_number = capture.next;
        }
    }

    unsafe fn closure_type(&self) -> u32 {
        return self.concrete_type(*TREE_TYPES.add(self.closure as usize));
    }

    unsafe fn fail(&self, t: u32, message: &[u8]) {
        flush();
        write(2, instance_name(self.instance));
        write(2, b": ");
        fail_at(
            token(tree(t).token as usize).file,
            tree(t).start as usize,
            message,
        );
    }

    // Slot of a value before its changes. A value that is not in a variable gets a
    // temporary place
    unsafe fn place(&mut self, v: u32, is_mut: bool) -> Slot {
        let node = tree(v);
        match node.kind {
            Node::Paren => return self.changed_place(node.first, is_mut),
            Node::ValuePath => {
                let path = tree(node.first);
                if is_variable_path(path) {
                    return self.variable_place(path.other);
                }
                if is_path_to(path, Def::Static) {
                    let at = self.space(8, 8);
                    let memory = value_address(instance(VALUE, definition(path.other).tree, UNIT));
                    self.emit(Op::Memory, 8, 0, at, memory as u32, (memory >> 32) as u32);
                    return new_place(true, at, self.kind(v));
                }
            }
            Node::FieldValue => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, field_number(base.kind, node.value));
            }
            Node::TupleField => {
                let base = self.changed_place(node.first, is_mut);
                return self.field_place(&base, 0, tuple_field_number(v));
            }
            Node::Unary => {
                if node.value as u8 == b'*' {
                    let base = self.changed_place(node.first, is_mut);
                    return self.behind(&base, is_mut);
                }
            }
            Node::Index => return self.index_place(v, is_mut),
            _ => {}
        }
        let kind = self.kind(v);
        let can_be_static = !is_mut && is_fixed(v) && !layout(kind).has_cell && !needs_drop(kind);
        if can_be_static {
            // The value lives as long as the program
            *IS_PROMOTED.add(v as usize) = 1;
            *VALUE_ITEMS.add(v as usize) = self.item;
            let at = self.space(8, 8);
            self.memory_address(at, value_address(instance(VALUE, v, self.arguments)));
            return new_place(true, at, kind);
        }
        let to = self.temporary(kind);
        self.plain_value(v, to);
        return self.temporary_place(v, to, kind);
    }

    unsafe fn temporary_place(&mut self, v: u32, at: u32, kind: u32) -> Slot {
        let mut slot = new_place(false, at, kind);
        let is_extended = *IS_EXTENDED.add(v as usize) != 0;
        // The value of a constant can keep a reference to it
        let is_dropped_here = !is_extended || !self.is_constant;
        if is_dropped_here {
            slot.path = self.own(v, &slot, !is_extended);
        }
        return slot;
    }

    unsafe fn changed_place(&mut self, v: u32, is_mut: bool) -> Slot {
        let is_other_type = *BORROW.add(v as usize) != 0 || *CHANGE.add(v as usize) != 0;
        if is_other_type {
            let kind = self.final_kind(v);
            let to = self.temporary(kind);
            self.value(v, to);
            return self.temporary_place(v, to, kind);
        }
        return self.place_behind(v, is_mut);
    }

    unsafe fn place_behind(&mut self, v: u32, is_mut: bool) -> Slot {
        let mut slot = self.place(v, is_mut);
        let mut derefs = *DEREFS.add(v as usize);
        while derefs > 0 {
            slot = self.behind(&slot, is_mut);
            derefs -= 1;
        }
        return slot;
    }

    unsafe fn index_place(&mut self, v: u32, is_mut: bool) -> Slot {
        let outside = self.site;
        self.site = v;
        let slot = self.site_index_place(v, is_mut);
        self.site = outside;
        return slot;
    }

    unsafe fn site_index_place(&mut self, v: u32, is_mut: bool) -> Slot {
        let first = tree(v).first;
        let base = self.changed_place(first, is_mut);
        let i = child(v, INDEX_NUMBER);
        let index_kind = self.final_kind(i);
        let is = type_(base.kind).is;
        let index = self.temporary(index_kind);
        self.value(i, index);
        let is_plain_index =
            (is == Is::Array || is == Is::Slice) && is_primitive(index_kind, K_USIZE);
        if is_plain_index {
            let one = part(base.kind, INSIDE_TYPE);
            let length = if is == Is::Array {
                self.new_number(constant_number(part(base.kind, ARRAY_COUNT)))
            } else {
                base.extra
            };
            self.check_index(index, length);
            return self.element(&base, one, index);
        }
        let own = type_of(Is::Reference, is_mut as u32, base.kind);
        let argument = self.temporary(own);
        self.address(&base, argument);
        let kind = self.kind(v);
        let result = type_of(Is::Reference, is_mut as u32, kind);
        let to = self.temporary(result);
        let start = begin_arguments();
        push_argument(argument, own);
        push_argument(index, index_kind);
        let of = trait_use_of(
            if is_mut {
                core_item(b"ops", b"IndexMut")
            } else {
                CORE[C_INDEX]
            },
            base.kind,
            index_kind,
        );
        IS_INDEX_CALL = true;
        self.call_method(
            of,
            if is_mut { b"index_mut" } else { b"index" },
            start,
            to,
            result,
        );
        IS_INDEX_CALL = false;
        return Slot {
            is_address: true,
            at: to,
            offset: 0,
            extra: if extra_of(kind) != THIN {
                to + 8
            } else {
                NO_PLACE
            },
            kind,
            path: 0,
            is_virtual: false,
        };
    }

    unsafe fn check_index(&mut self, index: u32, length: u32) {
        let is_right = self.space(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.emit(Op::Less, 8, 0, is_right, index, length);
        self.jump_if_zero(is_right, wrong);
        self.jump(end);
        self.label(wrong);
        let start = begin_arguments();
        push_argument(index, primitive(K_USIZE));
        push_argument(length, primitive(K_USIZE));
        self.call_core(b"panicking", b"panic_bounds_check", start);
        self.label(end);
    }

    // The value number index, of the type one, from the start of a slice
    unsafe fn element(&mut self, base: &Slot, one: u32, index: u32) -> Slot {
        let own_layout = layout(one);
        let size = own_layout.size;
        let at = self.space(8, 8);
        let first = self.space(16, 8);
        self.address(base, first);
        let step = self.new_number(size);
        self.emit(Op::Mul, 8, 0, at, index, step);
        self.emit(Op::Add, 8, 0, at, first, at);
        return new_place(true, at, one);
    }

    // Values

    // Write the value v in the frame, with its last type
    unsafe fn value(&mut self, v: u32, to: u32) {
        MAKING_TREE = v;
        let borrow = *BORROW.add(v as usize);
        let change = *CHANGE.add(v as usize);
        let is_as_written = borrow == 0 && *DEREFS.add(v as usize) == 0;
        if is_as_written {
            if change == 0 {
                self.plain_value(v, to);
                return;
            }
            let kind = self.kind(v);
            let from = self.temporary(kind);
            self.plain_value(v, from);
            self.change(from, kind, to, self.concrete_type(change));
            return;
        }
        if borrow == 0 {
            let slot = self.place_behind(v, false);
            self.load(&slot, to);
            self.move_out(&slot);
            return;
        }
        let kind = self.concrete_type(borrow);
        let slot = self.place_behind(
            v,
            type_(kind).subject != 0 && type_(kind).is != Is::Pointer || type_(kind).subject != 0,
        );
        if change == 0 {
            self.address(&slot, to);
            return;
        }
        let from = self.temporary(kind);
        self.address(&slot, from);
        self.change(from, kind, to, self.concrete_type(change));
    }

    unsafe fn new_value(&mut self, v: u32) -> u32 {
        let kind = self.final_kind(v);
        let to = self.temporary(kind);
        self.value(v, to);
        return to;
    }

    unsafe fn plain_value(&mut self, v: u32, to: u32) {
        let outside = self.site;
        self.site = v;
        self.site_value(v, to);
        self.site = outside;
    }

    unsafe fn site_value(&mut self, v: u32, to: u32) {
        let node = tree(v);
        match node.kind {
            Node::Paren => self.value(node.first, to),
            Node::Literal => self.literal(v, to),
            Node::ValuePath => self.path(v, to),
            Node::FieldValue | Node::TupleField | Node::Index => {
                let slot = self.place(v, false);
                self.load(&slot, to);
                self.move_out(&slot);
            }
            Node::Unary => self.unary(v, to),
            Node::Binary => self.binary(v, to),
            Node::Assign => {
                if tree(node.first).kind == Node::AnyPlace {
                    self.changed_place(child(v, RIGHT_VALUE), false);
                    return;
                }
                let from = self.new_value(child(v, RIGHT_VALUE));
                self.assign(node.first, from, self.final_kind(child(v, RIGHT_VALUE)));
            }
            Node::AssignOperator => self.assign_operator(v),
            Node::Reference => {
                let slot = self.changed_place(node.first, node.flags & FLAG_MUT != 0);
                self.address(&slot, to);
            }
            Node::Cast => {
                let from = self.new_value(node.first);
                self.cast(from, self.final_kind(node.first), to, self.kind(v));
            }
            Node::Range => self.range(v, to),
            Node::Call => self.call(v, to),
            Node::MethodCall => self.method_call(v, to),
            Node::Tuple | Node::Array => self.list_value(v, to),
            Node::Repeat => self.repeat(v, to),
            Node::StructValue => self.struct_value_code(v, to),
            Node::BlockValue => self.block_code(v, to),
            Node::ConstBlock => self.block_value(node.first, to),
            Node::If => self.if_code(v, to),
            Node::LetCondition => {
                self.condition_value(v, to);
            }
            Node::While => self.while_code(v, to),
            Node::Loop => self.loop_code(v, to),
            Node::For => self.for_loop(v),
            Node::Match => self.match_code(v, to),
            Node::Closure => self.closure_value(v, to),
            Node::Return => {
                if tree(node.first).kind != Node::Nothing {
                    self.value(node.first, self.result);
                }
                self.drop_from(0);
                self.emit(Op::Return, 0, 0, 0, 0, 0);
            }
            Node::Break => self.break_code(v),
            Node::Continue => {
                let exit = self.find_exit(node.value);
                self.drop_from((*self.exits.add(exit)).mark);
                self.jump((*self.exits.add(exit)).next);
            }
            Node::Try => self.try_code(v, to),
            Node::TryBlock => self.try_block(v, to),
            Node::FormatArguments => self.format_code(v, to),
            Node::BuiltinValue => self.builtin(v, to),
            Node::Assembly => self.stop_here(b"asm is not done"),
            Node::AnyPlace => {}
            _ => self.fail(v, b"this value is not done"),
        }
    }

    unsafe fn list_value(&mut self, v: u32, to: u32) {
        let node = tree(v);
        let kind = self.kind(v);
        let mut current = node.first;
        let mut index: u32 = 0;
        let step = if node.kind == Node::Array {
            layout(part(kind, INSIDE_TYPE)).size as u32
        } else {
            0
        };
        while current != 0 {
            let offset = if node.kind == Node::Array {
                index * step
            } else {
                field_offset(kind, 0, index) as u32
            };
            self.value(current, to + offset);
            index += 1;
            current = tree(current).next;
        }
    }

    unsafe fn block_code(&mut self, v: u32, to: u32) {
        let node = tree(v);
        if node.value == 0 {
            self.keep_block(node.first, to);
            return;
        }
        let end = self.new_label();
        self.open_exit(v, 0, end, to);
        self.block_value(node.first, to);
        self.exits_count -= 1;
        self.label(end);
    }

    unsafe fn if_code(&mut self, v: u32, to: u32) {
        let node = tree(v);
        let other = self.new_label();
        let end = self.new_label();
        let top = self.top;
        let mark = self.owned_count;
        self.condition(node.first, other);
        self.block_value(child(v, IF_BLOCK), to);
        self.end_scope(mark);
        self.jump(end);
        self.label(other);
        self.top = top;
        let has_else = tree(child(v, IF_ELSE)).kind != Node::Nothing;
        if has_else {
            self.value(child(v, IF_ELSE), to);
        }
        self.end_scope(mark);
        self.label(end);
        self.top = top;
    }

    unsafe fn while_code(&mut self, v: u32, to: u32) {
        let node = tree(v);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.label(next);
        self.open_exit(v, next, end, to);
        let mark = self.owned_count;
        self.condition(node.first, end);
        let nothing = self.space(0, 1);
        self.block_value(child(v, WHILE_BLOCK), nothing);
        self.end_scope(mark);
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
        self.top = top;
    }

    unsafe fn loop_code(&mut self, v: u32, to: u32) {
        let node = tree(v);
        let next = self.new_label();
        let end = self.new_label();
        let top = self.top;
        self.label(next);
        self.open_exit(v, next, end, to);
        let nothing = self.space(0, 1);
        self.block_value(node.first, nothing);
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
        self.top = top;
    }

    unsafe fn break_code(&mut self, v: u32) {
        let node = tree(v);
        let exit = self.find_exit(node.value);
        let place = (*self.exits.add(exit)).to;
        let end = (*self.exits.add(exit)).end;
        if tree(node.first).kind != Node::Nothing {
            self.value(node.first, place);
        }
        self.drop_from((*self.exits.add(exit)).mark);
        self.jump(end);
    }

    // place = the value in from. The place can be a tuple of places
    unsafe fn assign(&mut self, v: u32, from: u32, kind: u32) {
        let node = tree(v);
        let mut fields: u32 = 0;
        let mut first = node.first;
        match node.kind {
            Node::Paren => {
                self.assign(node.first, from, kind);
                return;
            }
            Node::AnyPlace => {
                let slot = new_place(false, from, kind);
                self.drop_place(&slot);
                return;
            }
            Node::Tuple | Node::Array => {}
            Node::Call => first = tree(node.first).next,
            Node::StructValue => {
                fields = *CALLS.add(v as usize);
                first = tree(node.first).next;
            }
            _ => {
                let slot = self.changed_place(v, true);
                self.drop_tracked(&slot);
                self.store(&slot, from);
                if slot.path != 0 {
                    self.reset_flags(slot.path);
                }
                return;
            }
        }
        let is_array = node.kind == Node::Array;
        let total = if is_array {
            constant_number(part(kind, ARRAY_COUNT)) as u32
        } else {
            shape_of(kind, 0).count
        };
        let mut count: u32 = 0;
        let mut current = first;
        while current != 0 {
            count += (tree(current).kind != Node::Range) as u32;
            current = tree(current).next;
        }
        let mut index: u32 = 0;
        current = first;
        while current != 0 {
            if tree(current).kind == Node::Range {
                index = total - (count - index);
            } else {
                let mut place = index;
                let mut to = current;
                if tree(current).kind == Node::StructField {
                    place = field_place_number(fields, tree(current).value);
                    to = tree(current).first;
                }
                if tree(to).kind != Node::Nothing {
                    let one = if is_array {
                        part(kind, INSIDE_TYPE)
                    } else {
                        field_kind(kind, 0, place)
                    };
                    let offset = if is_array {
                        place as u64 * layout(one).size
                    } else {
                        field_offset(kind, 0, place)
                    };
                    self.assign(to, from + offset as u32, one);
                }
                index += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn literal(&mut self, v: u32, to: u32) {
        let t = token(tree(v).value as usize);
        let text = token_text(t);
        let kind = self.kind(v);
        let size = layout(kind).size;
        match t.kind {
            Kind::Integer => {
                if flag_of(kind) == WITH_FLOAT {
                    self.float_literal(text, size, to);
                    return;
                }
                let number_info = integer_value(text);
                self.number(to, number_info.low, size);
                if size == 16 {
                    self.number(to + 8, number_info.high, 8);
                }
            }
            Kind::Float => self.float_literal(text, size, to),
            Kind::Character => self.number(to, character_value(text, 1).value as u64, 4),
            Kind::Byte => self.number(to, character_value(text, 2).value as u64, 1),
            Kind::Text | Kind::ByteText | Kind::CText => {
                let value = text_value(t.kind, text);
                let memory = new_memory(value.len() as u64 + 1, 1);
                copy_bytes(memory, value.as_ptr() as *mut u8, value.len() as u64);
                self.emit(
                    Op::Memory,
                    8,
                    0,
                    to,
                    memory as u64 as u32,
                    (memory as u64 >> 32) as u32,
                );
                if size == 16 {
                    self.number(
                        to + 8,
                        value.len() as u64 + (t.kind == Kind::CText) as u64,
                        8,
                    );
                }
            }
            _ => self.number(to, (t.value == K_TRUE) as u64, 1),
        }
    }

    unsafe fn float_literal(&mut self, text: &[u8], size: u64, to: u32) {
        let wide = real_bits(&float_value(text), size);
        self.number(to, wide.low, size);
        if size == 16 {
            self.number(to + 8, wide.high, 8);
        }
    }

    unsafe fn path(&mut self, v: u32, to: u32) {
        let path_tree = tree(tree(v).first);
        let has_a_place = is_variable_path(path_tree) || is_path_to(path_tree, Def::Static);
        if has_a_place {
            let from = self.place(v, false);
            self.load(&from, to);
            self.move_out(&from);
            return;
        }
        if is_parameter_path(path_tree) {
            // Constant that is a parameter
            let constant = self.concrete_type(simple_type(
                Is::Parameter,
                tree(path_tree.other).other,
                tree(path_tree.other).value,
            ));
            let size = layout(self.kind(v)).size;
            self.number(to, constant_number(constant), size);
            return;
        }
        let used = *CALLS.add(v as usize);
        if used == 0 {
            return;
        }
        self.use_item(self.concrete_type(used), to, self.kind(v));
    }

    // Value of a constant, or of a struct or variant without fields
    unsafe fn use_item(&mut self, used: u32, to: u32, kind: u32) {
        if type_(used).detail == 1 {
            if type_(kind).is == Is::Named {
                self.set_variant(
                    to,
                    kind,
                    variant_number(kind, variant_fields(definition(type_(used).subject).tree)),
                );
            }
            return;
        }
        let is_not_constant = tree(type_(used).subject).kind != Node::Constant;
        if is_not_constant {
            return;
        }
        choose_function(used);
        let size = layout(kind).size;
        let memory = value_address(instance(VALUE, RESOLVED_ITEM, RESOLVED_ARGUMENTS));
        if size == 0 {
            return;
        }
        let at = self.space(8, 8);
        self.emit(Op::Memory, 8, 0, at, memory as u32, (memory >> 32) as u32);
        self.emit(Op::Load, 0, 0, to, at, size as u32);
    }

    // Write the tag of a variant, after its fields
    unsafe fn set_variant(&mut self, to: u32, kind: u32, variant: u32) {
        let own_layout = layout(kind);
        let has_no_tag = !is_named(type_(kind), Def::Enum)
            || own_layout.tag_size == 0
            || own_layout.data_variant == variant;
        if has_no_tag {
            return;
        }
        self.number(
            to + own_layout.tag_offset as u32,
            tag_of(kind, variant),
            own_layout.tag_size,
        );
    }

    // Operators

    unsafe fn unary(&mut self, v: u32, to: u32) {
        let character = tree(v).value as u8;
        let first = tree(v).first;
        if character == b'*' {
            let slot = self.place(v, false);
            self.load(&slot, to);
            self.move_out(&slot);
            return;
        }
        let kind = self.final_kind(first);
        let from = self.new_value(first);
        if type_(kind).is == Is::Primitive {
            if character == b'-' {
                self.emit(Op::Negate, layout(kind).size, flag_of(kind), to, from, 0);
            } else if is_primitive(kind, K_BOOL) {
                let one = self.space(1, 1);
                self.number(one, 1, 1);
                self.emit(Op::Xor, 1, 0, to, from, one);
            } else {
                self.emit(Op::Not, layout(kind).size, 0, to, from, 0);
            }
            return;
        }
        if kind == NEVER {
            return;
        }
        let start = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[if character == b'-' { C_NEG } else { C_NOT }], kind, 0),
            if character == b'-' { b"neg" } else { b"not" },
            start,
            to,
            self.kind(v),
        );
    }

    unsafe fn binary(&mut self, v: u32, to: u32) {
        let operator = tree(v).value;
        let left = tree(v).first;
        let right = child(v, RIGHT_VALUE);
        let is_and_or_or = operator == op(b'&', b'&', 0) || operator == op(b'|', b'|', 0);
        if is_and_or_or {
            self.condition_value(v, to);
            return;
        }
        let left_type = self.final_kind(left);
        let right_type = self.final_kind(right);
        let trait_name = operator_trait(operator);
        let is_on_numbers = is_simple_number(left_type)
            && is_simple_number(right_type)
            && layout(left_type).size != 0;
        if is_on_numbers {
            let left_slot = self.new_value(left);
            let right_slot = self.new_value(right);
            self.simple_binary(v, left_type, left_slot, right_slot, to);
            return;
        }
        if trait_name < C_PARTIAL_EQ {
            let left_slot = self.new_value(left);
            let right_slot = self.new_value(right);
            let start = begin_arguments();
            push_argument(left_slot, left_type);
            push_argument(right_slot, right_type);
            self.call_method(
                trait_use_of(CORE[trait_name], left_type, right_type),
                operator_name(trait_name),
                start,
                to,
                self.kind(v),
            );
            return;
        }
        // == and < take references
        let left_slot = self.changed_place(left, false);
        let right_slot = self.changed_place(right, false);
        self.compare(operator, &left_slot, &right_slot, to);
    }

    unsafe fn compare(&mut self, operator: u32, left: &Slot, right: &Slot, to: u32) {
        let first = type_of(Is::Reference, 0, left.kind);
        let second = type_of(Is::Reference, 0, right.kind);
        let left_place = self.temporary(first);
        let right_place = self.temporary(second);
        self.address(left, left_place);
        self.address(right, right_place);
        let start = begin_arguments();
        push_argument(left_place, first);
        push_argument(right_place, second);
        let name: &[u8] = if operator == op(b'=', b'=', 0) {
            b"eq"
        } else if operator == op(b'!', b'=', 0) {
            b"ne"
        } else if operator == op(b'<', 0, 0) {
            b"lt"
        } else if operator == op(b'>', 0, 0) {
            b"gt"
        } else if operator == op(b'<', b'=', 0) {
            b"le"
        } else {
            b"ge"
        };
        self.call_method(
            trait_use_of(CORE[operator_trait(operator)], left.kind, right.kind),
            name,
            start,
            to,
            primitive(K_BOOL),
        );
    }

    // Both sides are numbers
    unsafe fn simple_binary(&mut self, v: u32, kind: u32, first: u32, second: u32, to: u32) {
        let mut operator = tree(v).value;
        if tree(v).kind == Node::AssignOperator {
            operator = without_equal(operator);
        }
        let size = layout(kind).size;
        let flag = flag_of(kind);
        let mut left_place = first;
        let mut right_place = second;
        let mut code = Op::Equal;
        if operator == op(b'+', 0, 0) {
            code = Op::Add;
        }
        if operator == op(b'-', 0, 0) {
            code = Op::Sub;
        }
        if operator == op(b'*', 0, 0) {
            code = Op::Mul;
        }
        if operator == op(b'/', 0, 0) {
            code = Op::Div;
        }
        if operator == op(b'%', 0, 0) {
            code = Op::Rem;
        }
        if operator == op(b'&', 0, 0) {
            code = Op::And;
        }
        if operator == op(b'|', 0, 0) {
            code = Op::Or;
        }
        if operator == op(b'^', 0, 0) {
            code = Op::Xor;
        }
        if operator == op(b'<', b'<', 0) {
            code = Op::ShiftLeft;
        }
        if operator == op(b'>', b'>', 0) {
            code = Op::ShiftRight;
        }
        if operator == op(b'!', b'=', 0) {
            code = Op::NotEqual;
        }
        let is_less = operator == op(b'<', 0, 0) || operator == op(b'>', 0, 0);
        if is_less {
            code = Op::Less;
        }
        let is_less_or_equal = operator == op(b'<', b'=', 0) || operator == op(b'>', b'=', 0);
        if is_less_or_equal {
            code = Op::LessEqual;
        }
        let is_swapped = operator == op(b'>', 0, 0) || operator == op(b'>', b'=', 0);
        if is_swapped {
            left_place = second;
            right_place = first;
        }
        let is_shift = code == Op::ShiftLeft || code == Op::ShiftRight;
        if is_shift {
            // The count can have another size: only its low bits are used
            let count = self.space(16, 16);
            self.number(count, 0, 16);
            self.copy(count, right_place, 1);
            right_place = count;
        }
        let can_fail = (code == Op::Div || code == Op::Rem) && flag != WITH_FLOAT;
        if can_fail {
            self.check_division(right_place, size, code == Op::Div);
        }
        self.emit(code, size, flag, to, left_place, right_place);
    }

    unsafe fn check_division(&mut self, divisor: u32, size: u64, is_division: bool) {
        let zero = self.space(size, size);
        let is_right = self.space(1, 1);
        let wrong = self.new_label();
        let end = self.new_label();
        self.number(zero, 0, size);
        self.emit(Op::NotEqual, size, 0, is_right, divisor, zero);
        self.jump_if_zero(is_right, wrong);
        self.jump(end);
        self.label(wrong);
        self.divided_by_zero(is_division);
        self.label(end);
    }

    unsafe fn assign_operator(&mut self, v: u32) {
        let left = tree(v).first;
        let right = child(v, RIGHT_VALUE);
        let left_type = self.final_kind(left);
        let right_type = self.final_kind(right);
        let is_on_numbers = is_simple_number(left_type) && is_simple_number(right_type);
        if is_on_numbers {
            let right_slot = self.new_value(right);
            let slot = self.changed_place(left, true);
            let left_slot = self.temporary(left_type);
            self.load(&slot, left_slot);
            self.simple_binary(v, left_type, left_slot, right_slot, left_slot);
            self.store(&slot, left_slot);
            return;
        }
        let slot = self.changed_place(left, true);
        let own = type_of(Is::Reference, 1, slot.kind);
        let left_slot = self.temporary(own);
        self.address(&slot, left_slot);
        let right_slot = self.new_value(right);
        let start = begin_arguments();
        push_argument(left_slot, own);
        push_argument(right_slot, right_type);
        let trait_name = operator_trait(without_equal(tree(v).value));
        let nothing = self.space(0, 1);
        self.call_method(
            trait_use_of(CORE[trait_name + C_ADD_ASSIGN], slot.kind, right_type),
            assign_name(trait_name),
            start,
            nothing,
            UNIT,
        );
    }

    // Jump to other if the condition is false
    unsafe fn condition(&mut self, v: u32, other: u32) {
        let outside = self.condition_mark;
        self.condition_mark = self.owned_count;
        self.condition_part(v, other);
        self.condition_mark = outside;
    }

    unsafe fn condition_part(&mut self, v: u32, other: u32) {
        let node = tree(v);
        if node.kind == Node::Paren {
            self.condition_part(node.first, other);
            return;
        }
        let is_and = node.kind == Node::Binary && node.value == op(b'&', b'&', 0);
        if is_and {
            self.condition_part(node.first, other);
            self.condition_part(child(v, RIGHT_VALUE), other);
            return;
        }
        let is_or = node.kind == Node::Binary && node.value == op(b'|', b'|', 0);
        if is_or {
            let second = self.new_label();
            let is_true = self.new_label();
            self.condition(node.first, second);
            self.jump(is_true);
            self.label(second);
            self.condition_part(child(v, RIGHT_VALUE), other);
            self.label(is_true);
            return;
        }
        let mark = self.owned_count;
        if node.kind == Node::LetCondition {
            let value = child(v, LET_CONDITION_VALUE);
            let slot = self.changed_place(value, pattern_changes(node.first));
            if self.owned_count == self.condition_mark {
                self.pattern_code(node.first, &slot, other);
            } else {
                let wrong = self.new_label();
                let good = self.new_label();
                self.pattern_code(node.first, &slot, wrong);
                self.jump(good);
                self.label(wrong);
                self.drop_from(self.condition_mark);
                self.jump(other);
                self.label(good);
            }
            self.bind(node.first, &slot);
            return;
        }
        let at = self.space(1, 1);
        self.value(v, at);
        self.end_scope(mark);
        if self.owned_count == self.condition_mark {
            self.jump_if_zero(at, other);
            return;
        }
        // Values of the let before are dropped too
        let good = self.new_label();
        let wrong = self.new_label();
        self.jump_if_zero(at, wrong);
        self.jump(good);
        self.label(wrong);
        self.drop_from(self.condition_mark);
        self.jump(other);
        self.label(good);
    }

    unsafe fn condition_value(&mut self, v: u32, to: u32) {
        let other = self.new_label();
        let end = self.new_label();
        let mark = self.owned_count;
        self.condition(v, other);
        self.end_scope(mark);
        self.number(to, 1, 1);
        self.jump(end);
        self.label(other);
        self.number(to, 0, 1);
        self.label(end);
    }

    unsafe fn range(&mut self, v: u32, to: u32) {
        let first = tree(v).first;
        let last = child(v, RANGE_LAST);
        let kind = self.kind(v);
        let has_first = tree(first).kind != Node::Nothing;
        if has_first {
            self.value(first, to + field_offset(kind, 0, 0) as u32);
        }
        if tree(last).kind != Node::Nothing {
            self.value(last, to + field_offset(kind, 0, has_first as u32) as u32);
        }
        // RangeInclusive also says if it is finished
        if shape_of(kind, 0).count == 3 {
            self.number(to + field_offset(kind, 0, 2) as u32, 0, 1);
        }
    }

    unsafe fn repeat(&mut self, v: u32, to: u32) {
        let kind = self.kind(v);
        let one = part(kind, INSIDE_TYPE);
        let count = constant_number(part(kind, ARRAY_COUNT));
        let size = layout(one).size;
        if count == 0 {
            return;
        }
        self.value(tree(v).first, to);
        let has_nothing_to_repeat = size == 0 || count == 1;
        if has_nothing_to_repeat {
            return;
        }
        // Copy the first value to the others, with more and more bytes
        let mut done = size;
        while done < size * count {
            let mut index = done;
            if done + index > size * count {
                index = size * count - done;
            }
            self.copy(to + done as u32, to, index);
            done += index;
        }
    }

    unsafe fn struct_value_code(&mut self, v: u32, to: u32) {
        let kind = self.kind(v);
        let fields = *CALLS.add(v as usize);
        let variant = variant_number(kind, fields);
        let mut field = tree(tree(v).first).next;
        let mut done: u64 = 0;
        while field != 0 {
            if tree(field).kind == Node::StructField {
                let number = field_place_number(fields, tree(field).value);
                self.value(
                    tree(field).first,
                    to + field_offset(kind, variant, number) as u32,
                );
                if number < 64 {
                    done |= 1 << number;
                }
            } else if tree(field).kind != Node::Nothing {
                let base = self.changed_place(field, false);
                let count = shape_of(kind, variant).count;
                let mut number: u32 = 0;
                while number < count {
                    let is_field_missing = number >= 64 || done >> number & 1 == 0;
                    if is_field_missing {
                        let one = self.field_place(&base, variant, number);
                        self.load(&one, to + field_offset(kind, variant, number) as u32);
                        self.move_out(&one);
                    }
                    number += 1;
                }
            }
            field = tree(field).next;
        }
        self.set_variant(to, kind, variant);
    }

    unsafe fn capture_source(&mut self, capture: &Capture) -> Slot {
        let mut slot = self.variable_place(capture.variable);
        let mut step: u32 = 0;
        while step < capture.steps_count {
            let one = *STEPS_TO.add((capture.steps + step) as usize);
            slot = if one == STEP_DEREF {
                self.behind(&slot, capture.mode == BY_MUT)
            } else {
                self.field_place(&slot, 0, one)
            };
            step += 1;
        }
        return slot;
    }

    unsafe fn closure_value(&mut self, v: u32, to: u32) {
        let kind = self.kind(v);
        let mut capture_number = *CAPTURE_FIRST.add(v as usize);
        let mut i: u32 = 0;
        while capture_number != 0 {
            let capture = &*CAPTURES.add(capture_number as usize);
            let source = self.capture_source(capture);
            let at = to + field_offset(kind, 0, i) as u32;
            if capture.mode == BY_COPY {
                self.load(&source, at);
                self.move_out(&source);
            } else {
                self.address(&source, at);
            }
            i += 1;
            capture_number = capture.next;
        }
    }

    // Blocks

    unsafe fn block_value(&mut self, block: u32, to: u32) {
        self.any_block(block, to, false);
    }

    // With the old editions, the temporary values at the end of a block that is only a
    // value live as long as the ones around
    unsafe fn keep_block(&mut self, block: u32, to: u32) {
        self.any_block(block, to, keeps_temporary(block));
    }

    unsafe fn any_block(&mut self, block: u32, to: u32, keeps: bool) {
        let is_plain_block = *CHANGE.add(block as usize) == 0 && *BORROW.add(block as usize) == 0;
        if is_plain_block {
            self.block(block, to, keeps);
            return;
        }
        let kind = self.kind(block);
        let from = self.temporary(kind);
        self.block(block, from, keeps);
        let mut last = kind;
        let mut at = from;
        if *BORROW.add(block as usize) != 0 {
            let slot = new_place(false, from, kind);
            let inside = self.behind(&slot, false);
            last = self.concrete_type(*BORROW.add(block as usize));
            at = self.temporary(last);
            self.address(&inside, at);
        }
        if *CHANGE.add(block as usize) != 0 {
            self.change(
                at,
                last,
                to,
                self.concrete_type(*CHANGE.add(block as usize)),
            );
        } else {
            self.copy(to, at, layout(last).size);
        }
    }

    unsafe fn block(&mut self, block_tree: u32, to: u32, keeps: bool) {
        let top = self.top;
        let mark = self.owned_count;
        let mut statement = tree(block_tree).first;
        let mut last: u32 = 0;
        while statement != 0 {
            if tree(statement).kind == Node::StatementValue {
                last = statement;
            } else if tree(statement).kind != Node::StatementItem
                && tree(statement).kind != Node::Items
                && tree(statement).kind != Node::Nothing
            {
                last = 0;
            }
            statement = tree(statement).next;
        }
        let mut last_mark = NO_MARK;
        statement = tree(block_tree).first;
        while statement != 0 {
            let kind = tree(statement).kind;
            if kind == Node::Let {
                self.let_code(statement);
            }
            let has_value = kind == Node::StatementSemicolon || kind == Node::StatementValue;
            if has_value {
                if statement == last {
                    last_mark = self.owned_count;
                    self.value(tree(statement).first, to);
                } else {
                    let before = self.top;
                    let outside = self.owned_count;
                    let v = tree(statement).first;
                    let result = self.final_kind(v);
                    let slot = new_place(false, self.temporary(result), result);
                    self.value(v, slot.at);
                    self.drop_place(&slot);
                    self.end_scope(outside);
                    self.top = before;
                }
            }
            statement = tree(statement).next;
        }
        let must_keep_last = keeps && last_mark != NO_MARK;
        if must_keep_last {
            let mut i = last_mark;
            while i > mark {
                i -= 1;
                self.drop_owned(i);
            }
            self.forget_owned(mark, last_mark);
            return;
        }
        self.end_scope(mark);
        self.top = top;
    }

    unsafe fn let_code(&mut self, statement: u32) {
        let path = tree(statement).first;
        let v = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mark = self.owned_count;
        if tree(v).kind == Node::Nothing {
            self.make_variables(path, true);
            return;
        }
        extend(v);
        let is_only_a_name = tree(path).kind == Node::PatternName
            && *BORROW.add(path as usize) == 0
            && tree(tree(path).first).kind == Node::Nothing;
        if is_only_a_name {
            let kind = self.final_kind(v);
            let at = self.temporary(kind);
            self.value(v, at);
            self.set_variable_place(path, at);
            let place = new_place(false, at, kind);
            self.own(path, &place, false);
            self.end_temporary(mark);
            return;
        }
        if has_reference(path) {
            extend_place(v);
        }
        let place = self.changed_place(v, pattern_changes(path));
        if tree(other).kind == Node::Nothing {
            self.pattern_code(path, &place, 0);
        } else {
            let wrong = self.new_label();
            let good = self.new_label();
            self.pattern_code(path, &place, wrong);
            self.jump(good);
            self.label(wrong);
            let mut i = self.owned_count;
            while i > mark {
                i -= 1;
                self.drop_owned(i);
                let flag = (*self.paths.add((*self.owned.add(i)).path as usize)).flag;
                self.number(flag, 1, 1);
            }
            let nothing = self.space(0, 1);
            self.block_value(other, nothing);
            self.label(good);
        }
        self.bind(path, &place);
        self.end_temporary(mark);
    }

    // Give a place to the variables of a pattern
    unsafe fn make_variables(&mut self, pattern: u32, is_empty: bool) {
        let is_first_use =
            tree(pattern).kind == Node::PatternName && tree(pattern).other == pattern;
        if is_first_use {
            let kind = self.concrete_type(*VARIABLE_TYPES.add(pattern as usize));
            let at = self.temporary(kind);
            self.set_variable_place(pattern, at);
            let needs_a_flag = is_empty && needs_drop(kind);
            if needs_a_flag {
                // Like a value that is moved
                let place = new_place(false, at, kind);
                let path = self.own(pattern, &place, false);
                let flag = (*self.paths.add(path as usize)).flag;
                self.number(flag, 1, 1);
            }
        }
        let mut current = tree(pattern).first;
        while current != 0 {
            if is_pattern(tree(current).kind) {
                self.make_variables(current, is_empty);
            }
            current = tree(current).next;
        }
    }

    unsafe fn open_exit(&mut self, v: u32, next: u32, end: u32, to: u32) {
        *self.exits.add(self.exits_count) = Exit {
            tree: v,
            label: tree(v).value,
            next,
            end,
            to,
            mark: self.owned_count,
        };
        self.exits_count += 1;
    }

    unsafe fn find_exit(&self, label: u32) -> usize {
        let mut i = self.exits_count;
        while i > 0 {
            i -= 1;
            let exit = &*self.exits.add(i);
            let is_wanted_exit = label == 0 && tree(exit.tree).kind != Node::BlockValue
                || label != 0 && exit.label == label;
            if is_wanted_exit {
                return i;
            }
        }
        stop(b"break without a loop");
        return 0;
    }

    unsafe fn for_loop(&mut self, v: u32) {
        let value = child(v, FOR_VALUE);
        let kind = self.final_kind(value);
        let from = self.new_value(value);
        let iterator = finish(name_type(C_INTO_ITERATOR, b"IntoIter", kind, 0));
        let at = self.temporary(iterator);
        let whole = new_place(false, at, iterator);
        let start = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[C_INTO_ITERATOR], kind, 0),
            b"into_iter",
            start,
            at,
            iterator,
        );
        self.own(v, &whole, true);
        let own = type_of(Is::Reference, 1, iterator);
        let address = self.temporary(own);
        self.emit(Op::Address, 8, 0, address, at, 0);
        let item = finish(name_type(C_ITERATOR, b"Item", iterator, 0));
        let option = named(core_item(b"option", b"Option"), item);
        let one = self.temporary(option);
        let next = self.new_label();
        let end = self.new_label();
        self.label(next);
        push_argument(address, own);
        self.call_method(
            trait_use_of(CORE[C_ITERATOR], iterator, 0),
            b"next",
            start,
            one,
            option,
        );
        let slot = new_place(false, one, option);
        self.test_variant(&slot, 1, end);
        let mut inside = self.field_place(&slot, 1, 0);
        let nothing = self.space(0, 1);
        self.open_exit(v, next, end, nothing);
        let mark = self.owned_count;
        inside.path = self.own(child(v, FOR_BLOCK), &inside, false);
        self.pattern_code(tree(v).first, &inside, 0);
        self.bind(tree(v).first, &inside);
        self.block_value(child(v, FOR_BLOCK), nothing);
        self.end_scope(mark);
        self.exits_count -= 1;
        self.jump(next);
        self.label(end);
    }

    unsafe fn match_code(&mut self, v: u32, to: u32) {
        let first = tree(v).first;
        let mut arm = tree(first).next;
        let mut is_mut = false;
        while arm != 0 {
            let has_mut_binding = pattern_changes(tree(arm).first);
            if has_mut_binding {
                is_mut = true;
            }
            arm = tree(arm).next;
        }
        let slot = self.changed_place(first, is_mut);
        // The place of the value stays until the end of the statement
        let top = self.top;
        let end = self.new_label();
        arm = tree(first).next;
        while arm != 0 {
            let before = self.top;
            let next = self.new_label();
            self.pattern_code(tree(arm).first, &slot, next);
            let guard = child(arm, ARM_CONDITION);
            let mark = self.owned_count;
            if tree(guard).kind != Node::Nothing {
                self.condition(guard, next);
            }
            self.bind(tree(arm).first, &slot);
            let has_value = tree(child(arm, ARM_VALUE)).kind != Node::Nothing;
            if has_value {
                self.value(child(arm, ARM_VALUE), to);
            }
            self.end_scope(mark);
            self.jump(end);
            self.label(next);
            self.top = before;
            arm = tree(arm).next;
        }
        self.stop_here(b"no arm of match for this value");
        self.label(end);
        self.top = top;
    }

    // Patterns

    // Jump to other if the variant is not this one
    unsafe fn test_variant(&mut self, slot: &Slot, variant: u32, other: u32) {
        let own_layout = layout(slot.kind);
        let always_matches = other == 0 || self.is_binding;
        if always_matches {
            return;
        }
        if own_layout.tag_size == 0 {
            // Only one variant can exist
            let is_other_variant =
                own_layout.data_variant != NO_VARIANT && own_layout.data_variant != variant;
            if is_other_variant {
                self.jump(other);
            }
            return;
        }
        let tag = Slot {
            is_address: slot.is_address,
            at: slot.at,
            offset: slot.offset + own_layout.tag_offset as u32,
            extra: NO_PLACE,
            kind: size_type(own_layout.tag_size),
            path: 0,
            is_virtual: false,
        };
        let size = own_layout.tag_size;
        let at = self.temporary(tag.kind);
        self.load(&tag, at);
        let is_right = self.space(1, 1);
        let expected = self.space(size, size);
        let has_other_tag = own_layout.data_variant != NO_VARIANT
            && own_layout.data_variant != variant
            && variant - own_layout.tag_variant >= own_layout.tag_count;
        if has_other_tag {
            self.jump(other);
            return;
        }
        if own_layout.data_variant != variant {
            self.number(expected, tag_of(slot.kind, variant), size);
            self.emit(Op::Equal, size, 0, is_right, at, expected);
        } else {
            // All the values but the ones of the other variants
            self.number(expected, own_layout.first_tag, size);
            self.emit(Op::Sub, size, 0, at, at, expected);
            self.number(expected, own_layout.tag_count as u64, size);
            self.emit(Op::LessEqual, size, 0, is_right, expected, at);
        }
        self.jump_if_zero(is_right, other);
    }

    // Test a pattern and give a value to its variables. It always matches if other is 0
    unsafe fn pattern_code(&mut self, pattern: u32, given: &Slot, other: u32) {
        let node = tree(pattern);
        let mut place = Slot {
            is_address: given.is_address,
            at: given.at,
            offset: given.offset,
            extra: given.extra,
            kind: given.kind,
            path: given.path,
            is_virtual: given.is_virtual,
        };
        let mut derefs = *DEREFS.add(pattern as usize);
        while derefs > 0 {
            place = self.behind(&place, false);
            derefs -= 1;
        }
        match node.kind {
            Node::PatternName => self.name_pattern_code(pattern, other, &place),
            Node::PatternParen => self.pattern_code(node.first, &place, other),
            Node::PatternAny | Node::PatternRest | Node::PatternNever => {}
            Node::PatternOr if self.is_binding => self.bind_all(node.first, &place),
            Node::PatternPath | Node::PatternValue | Node::PatternRange if self.is_binding => {}
            Node::PatternOr => self.or_pattern_code(pattern, other, &place),
            Node::PatternReference | Node::PatternBox => {
                let inside = self.behind(&place, false);
                self.pattern_code(node.first, &inside, other);
            }
            Node::PatternTuple => self.pattern_list(pattern, &place, 0, node.first, other),
            Node::PatternTupleStruct | Node::PatternStruct => {
                self.variant_pattern_code(pattern, other, &place)
            }
            Node::PatternPath => self.path_pattern_code(pattern, other, &place),
            Node::PatternValue => self.value_pattern_code(pattern, other, &place),
            Node::PatternRange => self.range_pattern_code(pattern, other, &place),
            Node::PatternSlice => self.pattern_slice(pattern, &place, other),
            _ => self.fail(pattern, b"this pattern is not done"),
        }
    }

    unsafe fn name_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let borrow = *BORROW.add(pattern as usize);
        let variable = node.other;
        if self.is_binding {
            if tree(node.first).kind != Node::Nothing {
                self.pattern_code(node.first, place, 0);
            }
            if borrow != 0 {
                return;
            }
            self.move_out(place);
            if variable == pattern {
                let own = new_place(false, *self.variables.add(pattern as usize) - 1, place.kind);
                self.own(pattern, &own, false);
            }
            return;
        }
        let mut at = *self.variables.add(variable as usize);
        let is_own_variable = at == 0 || variable == pattern;
        if is_own_variable {
            let kind = self.concrete_type(*VARIABLE_TYPES.add(variable as usize));
            at = self.temporary(kind) + 1;
            self.set_variable_place(variable, at - 1);
        }
        if tree(node.first).kind != Node::Nothing {
            self.pattern_code(node.first, place, other);
        }
        if borrow != 0 {
            self.address(place, at - 1);
        } else {
            self.load(place, at - 1);
        }
    }

    unsafe fn or_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        self.make_variables(node.first, false);
        let done = self.new_label();
        let mut current = node.first;
        while current != 0 {
            if tree(current).next == 0 {
                self.pattern_code(current, place, other);
            } else {
                let next = self.new_label();
                self.pattern_code(current, place, next);
                self.jump(done);
                self.label(next);
            }
            current = tree(current).next;
        }
        self.label(done);
    }

    unsafe fn variant_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let fields = *CALLS.add(pattern as usize);
        let variant = variant_number(place.kind, fields);
        self.test_variant(place, variant, other);
        if node.kind == Node::PatternTupleStruct {
            self.pattern_list(pattern, place, variant, tree(node.first).next, other);
            return;
        }
        let mut current = tree(node.first).next;
        while current != 0 {
            if tree(current).kind == Node::PatternField {
                let inside = self.field_place(
                    place,
                    variant,
                    field_place_number(fields, tree(current).value),
                );
                self.pattern_code(tree(current).first, &inside, other);
            }
            current = tree(current).next;
        }
    }

    unsafe fn path_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let used = self.concrete_type(*CALLS.add(pattern as usize));
        if type_(used).detail == 1 {
            self.test_variant(
                place,
                variant_number(
                    place.kind,
                    variant_fields(definition(type_(used).subject).tree),
                ),
                other,
            );
            return;
        }
        let at = self.temporary(place.kind);
        self.use_item(used, at, place.kind);
        self.test_equal(place, at, other);
    }

    unsafe fn value_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let kind = self.final_kind(node.first);
        let at = self.new_value(node.first);
        let has_other_target = type_(kind).is == Is::Reference
            && type_(place.kind).is == Is::Reference
            && part(kind, INSIDE_TYPE) != part(place.kind, INSIDE_TYPE);
        if has_other_target {
            // b"text" for a slice
            let own = self.temporary(place.kind);
            self.change(at, kind, own, place.kind);
            self.test_equal(place, own, other);
        } else {
            self.test_equal(place, at, other);
        }
    }

    unsafe fn range_pattern_code(&mut self, pattern: u32, other: u32, place: &Slot) {
        let node = tree(pattern);
        let value = self.temporary(place.kind);
        self.load(place, value);
        let is_right = self.space(1, 1);
        let size = layout(place.kind).size;
        let flag = flag_of(place.kind);
        if tree(node.first).kind != Node::Nothing {
            let at = self.new_value(node.first);
            self.emit(Op::LessEqual, size, flag, is_right, at, value);
            self.jump_if_zero(is_right, other);
        }
        let last = child(pattern, RANGE_LAST);
        if tree(last).kind != Node::Nothing {
            let at = self.new_value(last);
            self.emit(
                if node.value == TWO_DOTS {
                    Op::Less
                } else {
                    Op::LessEqual
                },
                size,
                flag,
                is_right,
                value,
                at,
            );
            self.jump_if_zero(is_right, other);
        }
    }

    // Only one of the patterns matches, but the other ones move other parts
    unsafe fn bind_all(&mut self, first: u32, place: &Slot) {
        let mut current = first;
        while current != 0 {
            self.pattern_code(current, place, 0);
            current = tree(current).next;
        }
    }

    unsafe fn test_equal(&mut self, slot: &Slot, at: u32, other: u32) {
        let is_right = self.space(1, 1);
        if is_simple_number(slot.kind) {
            let value = self.temporary(slot.kind);
            self.load(slot, value);
            self.emit(
                Op::Equal,
                layout(slot.kind).size,
                flag_of(slot.kind),
                is_right,
                value,
                at,
            );
        } else {
            let second = new_place(false, at, slot.kind);
            self.compare(op(b'=', b'=', 0), slot, &second, is_right);
        }
        if other != 0 {
            self.jump_if_zero(is_right, other);
        }
    }

    // Patterns for the fields in their order, with .. somewhere
    unsafe fn pattern_list(
        &mut self,
        pattern: u32,
        place: &Slot,
        variant: u32,
        first: u32,
        other: u32,
    ) {
        let total = shape_of(place.kind, variant).count;
        let count = patterns_count(first);
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if tree(current).kind == Node::PatternRest {
                index = total - (count - index);
            } else {
                let inside = self.field_place(place, variant, index);
                self.pattern_code(current, &inside, other);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn pattern_slice(&mut self, pattern: u32, place: &Slot, other: u32) {
        let first = tree(pattern).first;
        let count = patterns_count(first) as u64;
        let mut has_rest = false;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                has_rest = true;
            }
            current = tree(current).next;
        }
        if self.is_binding {
            if type_(place.kind).is == Is::Array {
                self.bind_array(first, place, count as u32);
            }
            return;
        }
        let one = part(place.kind, INSIDE_TYPE);
        let size = layout(one).size as u32;
        let is_slice = type_(place.kind).is == Is::Slice;
        let length = if is_slice {
            place.extra
        } else {
            self.new_number(constant_number(part(place.kind, ARRAY_COUNT)))
        };
        let checks_length = is_slice && other != 0;
        if checks_length {
            let expected = self.new_number(count);
            let is_right = self.space(1, 1);
            self.emit(
                if has_rest { Op::LessEqual } else { Op::Equal },
                8,
                0,
                is_right,
                expected,
                length,
            );
            self.jump_if_zero(is_right, other);
        }
        let mut number: u32 = 0;
        let mut is_after = false;
        current = first;
        while current != 0 {
            if is_rest(current) {
                // The part between, that has length - count values
                is_after = true;
                if tree(current).kind == Node::PatternName {
                    self.pattern_rest(current, place, number * size, count);
                }
            } else {
                let mut inside = Slot {
                    is_address: place.is_address,
                    at: place.at,
                    offset: place.offset + number * size,
                    extra: NO_PLACE,
                    kind: one,
                    path: 0,
                    is_virtual: false,
                };
                if is_after {
                    let index = self.new_number(count - number as u64);
                    self.emit(Op::Sub, 8, 0, index, length, index);
                    let start = Slot {
                        is_address: place.is_address,
                        at: place.at,
                        offset: place.offset,
                        extra: NO_PLACE,
                        kind: one,
                        path: 0,
                        is_virtual: false,
                    };
                    inside = self.element(&start, one, index);
                }
                self.pattern_code(current, &inside, other);
                number += 1;
            }
            current = tree(current).next;
        }
    }

    unsafe fn bind_array(&mut self, first: u32, place: &Slot, count: u32) {
        let total = constant_number(part(place.kind, ARRAY_COUNT)) as u32;
        let mut index: u32 = 0;
        let mut current = first;
        while current != 0 {
            if is_rest(current) {
                index = total - (count - index);
            } else {
                let one = self.array_part(place, index);
                self.pattern_code(current, &one, 0);
                index += 1;
            }
            current = tree(current).next;
        }
    }

    // name @ .. in a slice or an array
    unsafe fn pattern_rest(&mut self, elements: u32, place: &Slot, offset: u32, count: u64) {
        let kind = self.concrete_type(*VARIABLE_TYPES.add(tree(elements).other as usize));
        let mut inside = Slot {
            is_address: place.is_address,
            at: place.at,
            offset: place.offset + offset,
            extra: NO_PLACE,
            kind,
            path: 0,
            is_virtual: false,
        };
        if *BORROW.add(elements as usize) != 0 {
            inside.kind = part(kind, INSIDE_TYPE);
        }
        if type_(place.kind).is == Is::Slice {
            let length = self.new_number(count);
            self.emit(Op::Sub, 8, 0, length, place.extra, length);
            inside.extra = length;
        }
        let at = self.temporary(kind);
        self.set_variable_place(tree(elements).other, at);
        if *BORROW.add(elements as usize) != 0 {
            self.address(&inside, at);
        } else {
            self.load(&inside, at);
        }
    }

    // ?

    unsafe fn try_code(&mut self, v: u32, to: u32) {
        let first = tree(v).first;
        let kind = self.final_kind(first);
        let from = self.new_value(first);
        let output = finish(name_type(C_TRY, b"Output", kind, 0));
        let residual = finish(name_type(C_TRY, b"Residual", kind, 0));
        let start = STACK_COUNT;
        push(residual);
        push(output);
        let flow = new_type(Is::Named, core_item(b"ops", b"ControlFlow"), 0, start);
        let at = self.temporary(flow);
        let arguments = begin_arguments();
        push_argument(from, kind);
        self.call_method(
            trait_use_of(CORE[C_TRY], kind, 0),
            b"branch",
            arguments,
            at,
            flow,
        );
        let slot = new_place(false, at, flow);
        let other = self.new_label();
        let end = self.new_label();
        let going = variant_by_name(flow, b"Continue");
        self.test_variant(&slot, going, other);
        let inside = self.field_place(&slot, going, 0);
        self.load(&inside, to);
        self.jump(end);
        self.label(other);
        let left = self.field_place(&slot, 1 - going, 0);
        push_argument(left.at + left.offset, residual);
        let result = if self.try_label != 0 {
            self.try_type
        } else {
            self.result_type()
        };
        self.call_method(
            trait_use_of(CORE[C_FROM_RESIDUAL], result, residual),
            b"from_residual",
            arguments,
            if self.try_label != 0 {
                self.try_place
            } else {
                self.result
            },
            result,
        );
        if self.try_label != 0 {
            self.drop_from(self.try_mark);
            self.jump(self.try_label);
        } else {
            self.drop_from(0);
            self.emit(Op::Return, 0, 0, 0, 0, 0);
        }
        self.label(end);
    }

    unsafe fn try_block(&mut self, v: u32, to: u32) {
        let label = self.try_label;
        let place = self.try_place;
        let kind = self.try_type;
        let mark = self.try_mark;
        self.try_mark = self.owned_count;
        self.try_label = self.new_label();
        self.try_place = to;
        self.try_type = self.kind(v);
        let output = finish(name_type(C_TRY, b"Output", self.try_type, 0));
        let from = self.temporary(output);
        self.block_value(tree(v).first, from);
        let start = begin_arguments();
        push_argument(from, output);
        self.call_method(
            trait_use_of(CORE[C_TRY], self.try_type, 0),
            b"from_output",
            start,
            to,
            self.try_type,
        );
        self.label(self.try_label);
        self.try_label = label;
        self.try_mark = mark;
        self.try_place = place;
        self.try_type = kind;
    }

    unsafe fn result_type(&self) -> u32 {
        if self.closure != 0 {
            return part(self.closure_type(), SIGNATURE_RESULT);
        }
        return concrete(
            result_from(child(self.item, FUNCTION_RESULT), self.item),
            self.arguments,
        );
    }

    unsafe fn builtin(&mut self, v: u32, to: u32) {
        let node = tree(v);
        if node.value == K_TYPE_ASCRIBE {
            self.value(node.first, to);
            return;
        }
        if node.value == K_OFFSET_OF {
            // (Type, a.b)
            let mut t = concrete(type_from(node.first, self.item), self.arguments);
            let end = token(node.other as usize).value as usize;
            let mut i = tree(node.first).token_end as usize;
            let mut offset: u64 = 0;
            while i < end {
                let kind = token(i).kind;
                let has_text = kind == Kind::Integer || kind == Kind::Name || kind == Kind::RawName;
                if has_text {
                    let number_info = if kind == Kind::Integer {
                        integer_value(token_text(token(i))).low as u32
                    } else {
                        field_number(t, token(i).value)
                    };
                    offset += field_offset(t, 0, number_info);
                    t = field_kind(t, 0, number_info);
                }
                i += 1;
            }
            self.number(to, offset, 8);
            return;
        }
        self.fail(v, b"this builtin is not done");
    }

    // Change of type

    unsafe fn change(&mut self, from: u32, old_kind: u32, to: u32, new_kind: u32) {
        let type_info = type_(old_kind);
        let other_info = type_(new_kind);
        let is_same_type = old_kind == new_kind || old_kind == NEVER;
        if is_same_type {
            self.copy(to, from, layout(old_kind).size);
            return;
        }
        if other_info.is == Is::FunctionPointer {
            if type_info.is == Is::FunctionPointer {
                self.copy(to, from, 8);
            } else {
                self.function_address(old_kind, to);
            }
            return;
        }
        let are_addresses = (type_info.is == Is::Reference || type_info.is == Is::Pointer)
            && (other_info.is == Is::Reference || other_info.is == Is::Pointer);
        if are_addresses {
            self.copy(to, from, 8);
            self.change_extra(
                from,
                part(old_kind, INSIDE_TYPE),
                to,
                part(new_kind, INSIDE_TYPE),
            );
            return;
        }
        let is_same_struct = type_info.is == Is::Named
            && other_info.is == Is::Named
            && type_info.subject == other_info.subject;
        if is_same_struct {
            // Box<T> to Box<dyn Trait>
            let count = shape_of(old_kind, 0).count;
            let mut i: u32 = 0;
            while i < count {
                self.change(
                    from + field_offset(old_kind, 0, i) as u32,
                    field_kind(old_kind, 0, i),
                    to + field_offset(new_kind, 0, i) as u32,
                    field_kind(new_kind, 0, i),
                );
                i += 1;
            }
            return;
        }
        let are_patterns = type_info.is == Is::Pattern && other_info.is == Is::Pattern;
        if are_patterns {
            self.change(
                from,
                part(old_kind, INSIDE_TYPE),
                to,
                part(new_kind, INSIDE_TYPE),
            );
            return;
        }
        fail_type(b"change of type that is not done: ", new_kind);
    }

    // The second half of a pointer, when a becomes b
    unsafe fn change_extra(&mut self, from: u32, left: u32, to: u32, to_type: u32) {
        if extra_of(to_type) == THIN {
            return;
        }
        let mut from_info = left;
        let mut to_info = to_type;
        while type_(from_info).is == Is::Named
            && type_(to_info).is == Is::Named
            && from_info != to_info
        {
            let last = shape_of(from_info, 0).count - 1;
            from_info = field_kind(from_info, 0, last);
            to_info = field_kind(to_info, 0, last);
        }
        let has_same_extra = from_info == to_info
            || type_(from_info).is == type_(to_info).is && type_(from_info).is != Is::Dyn;
        if has_same_extra {
            self.copy(to + 8, from + 8, 8);
            return;
        }
        if type_(to_info).is == Is::Slice {
            self.number(to + 8, constant_number(part(from_info, ARRAY_COUNT)), 8);
            return;
        }
        let wanted = main_trait(to_info, from_info);
        if type_(from_info).is != Is::Dyn {
            self.memory_address(to + 8, table(wanted));
            return;
        }
        let of = main_trait(from_info, from_info);
        let at = if type_(wanted).subject == 0 {
            from + 8
        } else {
            self.find_table(from + 8, of, wanted)
        };
        self.copy(to + 8, at, 8);
    }

    unsafe fn function_address(&mut self, t: u32, to: u32) {
        let type_info = type_(t);
        let mut index: u32 = 0;
        if type_info.is == Is::Closure {
            index = instance(CLOSURE_POINTER, type_info.subject, closure_arguments(t));
        } else if type_info.detail == 1 {
            index = instance(SHIM, t, UNIT);
        } else {
            choose_function(t);
            index = found_instance(t);
        }
        self.emit(Op::Function, 8, 0, to, index, 0);
    }

    // as

    unsafe fn cast(&mut self, from: u32, old_kind: u32, to: u32, new_kind: u32) {
        let type_info = type_(old_kind);
        let other_info = type_(new_kind);
        if old_kind == NEVER {
            return;
        }
        let is_function = type_info.is == Is::FunctionItem || type_info.is == Is::Closure;
        if is_function {
            self.function_address(old_kind, to);
            return;
        }
        let are_structs = type_info.is == Is::Named && other_info.is == Is::Named;
        if are_structs {
            // Box<[T; 3]> to Box<[T]>
            self.change(from, old_kind, to, new_kind);
            return;
        }
        if type_info.is == Is::Named {
            // Number of the variant
            let slot = new_place(false, from, old_kind);
            let at = self.space(8, 8);
            self.read_discriminant(&slot, at);
            self.emit(Op::Copy, 0, 0, to, at, layout(new_kind).size as u32);
            return;
        }
        let size = layout(old_kind).size;
        let new_size = layout(new_kind).size;
        let is_pointer = type_info.is == Is::Reference || type_info.is == Is::Pointer;
        let is_pointer_change =
            is_pointer && (other_info.is == Is::Reference || other_info.is == Is::Pointer);
        if is_pointer_change {
            self.copy(to, from, if size < new_size { size } else { new_size });
            return;
        }
        let has_same_bits = flag_of(old_kind) == flag_of(new_kind) && size == new_size
            || is_pointer && new_size == 8
            || other_info.is == Is::Pointer && size == 8;
        if has_same_bits {
            self.copy(to, from, new_size);
            return;
        }
        let kind = (if flag_of(new_kind) == WITH_SIGN {
            TO_SIGNED
        } else {
            0
        }) | if flag_of(new_kind) == WITH_FLOAT {
            TO_FLOAT
        } else {
            0
        };
        self.emit(
            Op::Convert,
            if is_pointer { 8 } else { size },
            flag_of(old_kind),
            to,
            from,
            new_size as u32 | kind,
        );
    }

    // Number of the variant in the source, on 8 bytes
    unsafe fn read_discriminant(&mut self, slot: &Slot, to: u32) {
        let own_layout = layout(slot.kind);
        let size = own_layout.tag_size;
        let has_no_discriminant = type_(slot.kind).is != Is::Named
            || own_layout.count == 0
            || definition(type_(slot.kind).subject).kind != Def::Enum;
        if has_no_discriminant {
            self.number(to, 0, 8);
            return;
        }
        if size == 0 {
            self.number(
                to,
                shape_of(
                    slot.kind,
                    if own_layout.data_variant == NO_VARIANT {
                        0
                    } else {
                        own_layout.data_variant
                    },
                )
                .discriminant,
                8,
            );
            return;
        }
        let tag = Slot {
            is_address: slot.is_address,
            at: slot.at,
            offset: slot.offset + own_layout.tag_offset as u32,
            extra: NO_PLACE,
            kind: size_type(size),
            path: 0,
            is_virtual: false,
        };
        let at = self.temporary(tag.kind);
        self.load(&tag, at);
        if own_layout.data_variant == NO_VARIANT {
            let repr = repr_of(type_tree(slot.kind));
            let is_unsigned =
                repr.integer != 0 && name_text(repr.integer)[0] == b'u' || !has_negative(slot.kind);
            self.emit(
                Op::Convert,
                size,
                if is_unsigned { 0 } else { WITH_SIGN },
                to,
                at,
                8,
            );
            return;
        }
        // The free values give the variants without data, in their order
        let mut i: u32 = 0;
        let end = self.new_label();
        self.number(
            to,
            shape_of(slot.kind, own_layout.data_variant).discriminant,
            8,
        );
        while i < own_layout.count {
            let is_tag_of_other =
                i != own_layout.data_variant && i - own_layout.tag_variant < own_layout.tag_count;
            if is_tag_of_other {
                let next = self.new_label();
                let expected = self.space(size, size);
                let is_right = self.space(1, 1);
                self.number(expected, tag_of(slot.kind, i), size);
                self.emit(Op::Equal, size, 0, is_right, at, expected);
                self.jump_if_zero(is_right, next);
                self.number(to, shape_of(slot.kind, i).discriminant, 8);
                self.jump(end);
                self.label(next);
            }
            i += 1;
        }
        self.label(end);
    }

    // Calls

    unsafe fn call_instance(&mut self, instance: u32, start: usize, to: u32, result: u32) {
        let i = &*INSTANCES.add(instance as usize);
        let needs_call_place = i.kind == PLAIN && is_tracked(i.item);
        if needs_call_place {
            // The last argument is the address of the place
            let mut at = self.own_site;
            if at == NO_PLACE {
                at = self.space(8, 8);
                self.memory_address(
                    at,
                    call_location(if self.site == 0 { i.item } else { self.site }),
                );
            }
            push_argument(at, primitive(K_USIZE));
        }
        let passed = pass(start, to, result);
        self.emit(Op::Call, 0, 0, instance, passed, 0);
    }

    unsafe fn divided_by_zero(&mut self, is_division: bool) {
        let binding = find_binding(
            core_item(b"panicking", b"panic_const"),
            VALUES,
            name_number(if is_division {
                b"panic_const_div_by_zero"
            } else {
                b"panic_const_rem_by_zero"
            }),
        );
        let start = begin_arguments();
        let nothing = self.space(0, 1);
        self.call_instance(
            instance(
                PLAIN,
                definition((*BINDINGS.add(binding as usize)).definition).tree,
                UNIT,
            ),
            start,
            nothing,
            NEVER,
        );
    }

    unsafe fn call_core(&mut self, module: &[u8], name: &[u8], start: usize) {
        let nothing = self.space(0, 1);
        self.call_instance(
            instance(PLAIN, core_function(module, name), UNIT),
            start,
            nothing,
            NEVER,
        );
    }

    // The method of a trait. of is the trait with its arguments
    unsafe fn call_method(&mut self, of: u32, name: &[u8], start: usize, to: u32, result: u32) {
        let mut function = impl_member(
            definition(type_(of).subject).tree,
            Node::Function,
            name_number(name),
        );
        if function == 0 {
            fail_type(b"method not found in ", of);
        }
        let first = STACK_COUNT;
        push_parts(of);
        self.call_function(
            new_type(Is::FunctionItem, function, 0, first),
            start,
            to,
            result,
        );
    }

    // Call a function whose type is known, with the arguments from start
    unsafe fn call_function(&mut self, t: u32, start: usize, to: u32, result: u32) {
        let type_info = type_(t);
        if type_info.detail == 1 {
            // Make a struct or a variant
            let variant =
                variant_number(result, variant_fields(definition(type_info.subject).tree));
            let mut i = start;
            let mut index: u32 = 0;
            while i < ARGUMENTS_COUNT {
                self.copy(
                    to + field_offset(result, variant, index) as u32,
                    ARGUMENTS[i],
                    layout(ARGUMENTS[i + 1]).size,
                );
                index += 1;
                i += 2;
            }
            ARGUMENTS_COUNT = start;
            self.set_variant(to, result, variant);
            return;
        }
        choose_function(t);
        let function = RESOLVED_ITEM;
        let arguments = RESOLVED_ARGUMENTS;
        match RESOLVED {
            FOUND => self.call_instance(instance(PLAIN, function, arguments), start, to, result),
            INTRINSIC => self.intrinsic(function, arguments, start, to, result),
            FUNCTION_TRAIT => self.call_function_trait(start, to, result),
            CLONE => {
                let slot = new_place(true, ARGUMENTS[start], result);
                ARGUMENTS_COUNT = start;
                self.clone_code(&slot, to);
            }
            FOREIGN => self.call_foreign(function, start, to, result),
            _ => self.call_table(t, start, to, result),
        }
    }

    unsafe fn call_foreign(&mut self, function: u32, start: usize, to: u32, result: u32) {
        let found = find_symbol(function);
        if found != 0 {
            self.call_instance(instance(PLAIN, found, UNIT), start, to, result);
            return;
        }
        let is_linux_call = same_text(name_text(tree(function).value), b"linux_call");
        if is_linux_call {
            // The number of the call, then 6 arguments
            let numbers = self.space(56, 8);
            let mut i: usize = 0;
            while i < 7 {
                self.copy(numbers + i as u32 * 8, ARGUMENTS[start + i * 2], 8);
                i += 1;
            }
            ARGUMENTS_COUNT = start;
            self.emit(Op::LinuxCall, 8, 0, to, numbers, 0);
            return;
        }
        ARGUMENTS_COUNT = start;
        let has_no_meaning = !same_text(
            name_text(tree(function).value),
            b"__rust_no_alloc_shim_is_unstable_v2",
        );
        if has_no_meaning {
            self.stop_here(name_text(tree(function).value));
        }
    }

    // Clone of a tuple, an array, a closure or a function
    unsafe fn clone_code(&mut self, slot: &Slot, to: u32) {
        let type_info = type_(slot.kind);
        let is_simple_copy = is_copy(slot.kind) || type_info.is == Is::FunctionItem;
        if is_simple_copy {
            self.load(slot, to);
            return;
        }
        let has_parts = type_info.is == Is::Tuple || type_info.is == Is::Closure;
        if has_parts {
            let count = shape_of(slot.kind, 0).count;
            let mut i: u32 = 0;
            while i < count {
                let one = self.field_place(slot, 0, i);
                let own = type_of(Is::Reference, 0, one.kind);
                let argument = self.temporary(own);
                self.address(&one, argument);
                let start = begin_arguments();
                push_argument(argument, own);
                self.call_method(
                    trait_use_of(core_item(b"clone", b"Clone"), one.kind, 0),
                    b"clone",
                    start,
                    to + field_offset(slot.kind, 0, i) as u32,
                    one.kind,
                );
                i += 1;
            }
            return;
        }
        fail_type(b"clone that is not done: ", slot.kind);
    }

    // f.call((a, b)): the arguments are self, or its address, and a tuple
    unsafe fn call_function_trait(&mut self, start: usize, to: u32, result: u32) {
        let own = ARGUMENTS[start];
        let own_kind = ARGUMENTS[start + 1];
        let tuple = ARGUMENTS[start + 2];
        let tuple_kind = ARGUMENTS[start + 3];
        ARGUMENTS_COUNT = start;
        let callee = new_place(false, own, own_kind);
        self.push_tuple(tuple, tuple_kind);
        self.call_place(&callee, start, to, result);
        // call_once takes the value
        let is_callee_left = type_(own_kind).is != Is::Closure
            || *IS_ONCE.add(type_(own_kind).subject as usize) == 0;
        if is_callee_left {
            self.drop_place(&callee);
        }
    }

    // Call a value: a function, a pointer or a closure, maybe behind references
    unsafe fn call_place(&mut self, callee: &Slot, start: usize, to: u32, result: u32) {
        let mut slot = Slot {
            is_address: callee.is_address,
            at: callee.at,
            offset: callee.offset,
            extra: callee.extra,
            kind: callee.kind,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        while type_(slot.kind).is == Is::Reference || is_box(type_(slot.kind)) {
            slot = self.behind(&slot, false);
        }
        let is = type_(slot.kind).is;
        if is == Is::FunctionItem {
            self.call_function(slot.kind, start, to, result);
            return;
        }
        if is == Is::FunctionPointer {
            let at = self.space(8, 8);
            self.load(&slot, at);
            let passed = pass(start, to, result);
            self.emit(Op::CallPointer, 0, 0, at, passed, 0);
            return;
        }
        if is == Is::Closure {
            let at = self.space(8, 8);
            self.address(&slot, at);
            let can_run_once = *IS_ONCE.add(type_(slot.kind).subject as usize) != 0;
            if can_run_once {
                self.move_out(&slot);
            }
            // The address of the closure is the first argument
            push_argument(0, 0);
            let mut i = ARGUMENTS_COUNT - 2;
            while i > start {
                ARGUMENTS[i] = ARGUMENTS[i - 2];
                ARGUMENTS[i + 1] = ARGUMENTS[i - 1];
                i -= 2;
            }
            ARGUMENTS[start] = at;
            ARGUMENTS[start + 1] = primitive(K_USIZE);
            self.call_instance(
                instance(
                    CLOSURE,
                    type_(slot.kind).subject,
                    closure_arguments(slot.kind),
                ),
                start,
                to,
                result,
            );
            return;
        }
        if is == Is::Dyn {
            self.call_dyn(&slot, start, to, result);
            return;
        }
        self.call_own_impl(callee, start, to, result);
    }

    // Call a value whose type has its own impl of FnMut or of FnOnce
    unsafe fn call_own_impl(&mut self, callee: &Slot, start: usize, to: u32, result: u32) {
        let first = STACK_COUNT;
        let mut i = start;
        while i < ARGUMENTS_COUNT {
            push(ARGUMENTS[i + 1]);
            i += 2;
        }
        let tuple = new_type(Is::Tuple, 0, 0, first);
        let all = self.temporary(tuple);
        let mut index: u32 = 0;
        while (index as usize) < (ARGUMENTS_COUNT - start) / 2 {
            let from = start + index as usize * 2;
            self.copy(
                all + field_offset(tuple, 0, index) as u32,
                ARGUMENTS[from],
                layout(ARGUMENTS[from + 1]).size,
            );
            index += 1;
        }
        ARGUMENTS_COUNT = start;
        let mut slot = Slot {
            is_address: callee.is_address,
            at: callee.at,
            offset: callee.offset,
            extra: callee.extra,
            kind: callee.kind,
            path: callee.path,
            is_virtual: callee.is_virtual,
        };
        loop {
            let of = trait_use_of(core_item(b"ops", b"FnMut"), slot.kind, tuple);
            if solve(of) == YES {
                let own = type_of(Is::Reference, 1, slot.kind);
                let at = self.temporary(own);
                self.address(&slot, at);
                push_argument(at, own);
                push_argument(all, tuple);
                self.call_method(of, b"call_mut", start, to, result);
                return;
            }
            let once = trait_use_of(core_item(b"ops", b"FnOnce"), slot.kind, tuple);
            if solve(once) == YES {
                let at = self.temporary(slot.kind);
                self.load(&slot, at);
                self.move_out(&slot);
                push_argument(at, slot.kind);
                push_argument(all, tuple);
                self.call_method(once, b"call_once", start, to, result);
                return;
            }
            let is = type_(slot.kind).is;
            let is_unknown_function =
                is != Is::Reference && !(is == Is::Named && is_box_type(type_(slot.kind).subject));
            if is_unknown_function {
                fail_type(b"this type cannot be called: ", slot.kind);
            }
            slot = self.behind(&slot, false);
        }
    }

    unsafe fn call(&mut self, v: u32, to: u32) {
        let callee_tree = tree(v).first;
        let kind = self.final_kind(callee_tree);
        let mut callee = new_place(false, 0, kind);
        if type_(kind).is != Is::FunctionItem {
            callee = self.changed_place(callee_tree, true);
        }
        let start = begin_arguments();
        self.arguments_code(tree(callee_tree).next);
        self.call_place(&callee, start, to, self.kind(v));
    }

    // The arguments are computed first, because they can have calls too
    unsafe fn arguments_code(&mut self, first: u32) {
        let mut argument = first;
        while argument != 0 {
            self.argument(argument);
            argument = tree(argument).next;
        }
    }

    unsafe fn argument(&mut self, v: u32) {
        let kind = self.final_kind(v);
        if layout(kind).is_unsized {
            // dyn FnOnce takes itself by value: only its address is given
            let slot = self.changed_place(v, true);
            let at = self.space(16, 8);
            self.address(&slot, at);
            self.move_out(&slot);
            push_argument(at, type_of(Is::Pointer, 1, kind));
            return;
        }
        let at = self.new_value(v);
        push_argument(at, kind);
    }

    unsafe fn method_call(&mut self, v: u32, to: u32) {
        let first = tree(v).first;
        let start = begin_arguments();
        self.argument(first);
        self.arguments_code(tree(tree(first).next).next);
        self.call_function(
            self.concrete_type(*CALLS.add(v as usize)),
            start,
            to,
            self.kind(v),
        );
    }
}

unsafe fn trait_use_of(meaning: u32, t: u32, other: u32) -> u32 {
    return use_of(meaning, t, other);
}

// The arguments of the function around are after the signature
unsafe fn closure_arguments(t: u32) -> u32 {
    let start = STACK_COUNT;
    push_after(t, 2);
    return tuple_type(start);
}

unsafe fn is_box_type(meaning: u32) -> bool {
    return same_text(name_text(definition(meaning).name), b"Box")
        && definition(meaning).kind == Def::Struct
        && crate_(definition(meaning).owner).name == K_ALLOC;
}

fn operator_name(place: usize) -> &'static [u8] {
    let names: [&'static [u8]; 10] = [
        b"add", b"sub", b"mul", b"div", b"rem", b"bitand", b"bitor", b"bitxor", b"shl", b"shr",
    ];
    return names[place];
}

fn assign_name(place: usize) -> &'static [u8] {
    let names: [&'static [u8]; 10] = [
        b"add_assign",
        b"sub_assign",
        b"mul_assign",
        b"div_assign",
        b"rem_assign",
        b"bitand_assign",
        b"bitor_assign",
        b"bitxor_assign",
        b"shl_assign",
        b"shr_assign",
    ];
    return names[place];
}

unsafe fn size_type(size: u64) -> u32 {
    return primitive(if size == 1 {
        K_U8
    } else if size == 2 {
        K_U16
    } else if size == 4 {
        K_U32
    } else if size == 8 {
        K_U64
    } else {
        K_U128
    });
}

// Slot of a variant from the tree of its fields, 0 for a struct
unsafe fn variant_number(t: u32, fields: u32) -> u32 {
    if !is_named(type_(t), Def::Enum) {
        return 0;
    }
    let mut v = first_variant(type_tree(t));
    let mut index: u32 = 0;
    while v != 0 && child(v, VARIANT_FIELDS) != fields {
        index += 1;
        v = tree(v).next;
    }
    if v == 0 {
        stop(b"variant not found");
    }
    return index;
}

unsafe fn variant_by_name(t: u32, name: &[u8]) -> u32 {
    let mut v = first_variant(type_tree(t));
    let mut index: u32 = 0;
    while v != 0 && !same_text(name_text(tree(v).value), name) {
        index += 1;
        v = tree(v).next;
    }
    return index;
}

unsafe fn has_negative(t: u32) -> bool {
    let mut i: u32 = 0;
    while i < layout(t).count {
        let is_negative = (shape_of(t, i).discriminant as i64) < 0;
        if is_negative {
            return true;
        }
        i += 1;
    }
    return false;
}

// Tag of a variant that is not the one with data
unsafe fn tag_of(t: u32, variant: u32) -> u64 {
    let own_layout = layout(t);
    let tag = if own_layout.data_variant == NO_VARIANT {
        shape_of(t, variant).discriminant
    } else {
        own_layout.first_tag + (variant - own_layout.tag_variant) as u64
    };
    return cut(tag, own_layout.tag_size);
}

unsafe fn field_place_number(fields: u32, name: u32) -> u32 {
    let wanted = named_field(fields, name, 0);
    let mut field = tree(fields).first;
    let mut index: u32 = 0;
    while field != wanted {
        index += 1;
        field = tree(field).next;
    }
    return index;
}

unsafe fn field_number(t: u32, name: u32) -> u32 {
    return field_place_number(child(type_tree(t), STRUCT_FIELDS), name);
}

// Number in v.0, or in the parts of v.0.1
unsafe fn tuple_field_number(v: u32) -> u32 {
    let node = tree(v);
    let text = token_text(token(node.value as usize));
    let mut start: usize = 0;
    let mut end = text.len();
    if node.other != 0 {
        let mut dot: usize = 0;
        while text[dot] != b'.' {
            dot += 1;
        }
        if node.other == 1 {
            end = dot;
        } else {
            start = dot + 1;
        }
    }
    let mut index: u32 = 0;
    while start < end {
        index = index * 10 + (text[start] - b'0') as u32;
        start += 1;
    }
    return index;
}

unsafe fn is_rest(pattern: u32) -> bool {
    return tree(pattern).kind == Node::PatternRest
        || tree(pattern).kind == Node::PatternName
            && tree(tree(pattern).first).kind == Node::PatternRest;
}

// Without ..
unsafe fn patterns_count(first: u32) -> u32 {
    let mut index: u32 = 0;
    let mut current = first;
    while current != 0 {
        if !is_rest(current) {
            index += 1;
        }
        current = tree(current).next;
    }
    return index;
}

// If a pattern takes a mutable reference
unsafe fn pattern_changes(pattern: u32) -> bool {
    let changes_type = tree(pattern).kind == Node::PatternName
        && *BORROW.add(pattern as usize) != 0
        && type_(known(*BORROW.add(pattern as usize))).subject != 0;
    if changes_type {
        return true;
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_one_inside = is_pattern(tree(current).kind) && pattern_changes(current);
        if has_one_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

impl Builder {
    unsafe fn start_again(&mut self) {
        self.has_new_flag = false;
        self.count = 0;
        self.top = 0;
        self.highest = 0;
        self.labels_count = 0;
        self.forget_variables();
    }

    unsafe fn forget_roots(&mut self) {
        while self.used_roots_count > 0 {
            self.used_roots_count -= 1;
            *self
                .roots
                .add(*self.used_roots.add(self.used_roots_count) as usize) = 0;
        }
    }

    // Copy the code, with the places of the labels, and the flags at their place
    unsafe fn finish_code(&self, to: *mut Code, flags: u32) {
        let mut i: usize = 0;
        while i < self.count {
            let instruction = &mut *self.code.add(i);
            let has_label = instruction.op == Op::Jump || instruction.op == Op::JumpIfZero;
            if has_label {
                instruction.target = *self.labels.add(instruction.target as usize);
            }
            let sets_flag = instruction.op == Op::Number && instruction.target >= FLAG_START;
            if sets_flag {
                instruction.target = instruction.target - FLAG_START + flags;
            }
            let reads_flag = instruction.op == Op::JumpIfZero && instruction.source >= FLAG_START;
            if reads_flag {
                instruction.source = instruction.source - FLAG_START + flags;
            }
            *to.add(i) = Code {
                op: instruction.op,
                size: instruction.size,
                flag: instruction.flag,
                target: instruction.target,
                source: instruction.source,
                other: instruction.other,
            };
            i += 1;
        }
    }
}

// The lists of a function that is made are in one area, at these places. The code is
// the first one
const VARIABLES_PLACE: usize = 0x40000000;
const ROOTS_PLACE: usize = 0x50000000;
const USED_PLACE: usize = 0x80000000;
const USED_ROOTS_PLACE: usize = 0x90000000;
const PATHS_PLACE: usize = 0xa0000000;
const LABELS_PLACE: usize = 0xc0000000;
const EXITS_PLACE: usize = 0xe0000000;
const OWNED_PLACE: usize = 0xf0000000;

unsafe fn make_code(number: u32) {
    let i = &mut *INSTANCES.add(number as usize);
    if LEVEL == WORKPLACES_MAX {
        stop(b"too many constants inside each other");
    }
    if WORKPLACES[LEVEL] as u64 == 0 {
        WORKPLACES[LEVEL] = reserve_large();
    }
    let work = WORKPLACES[LEVEL];
    LEVEL += 1;
    let making = MAKING;
    let making_tree = MAKING_TREE;
    MAKING = number;
    MAKING_TREE = (*INSTANCES.add(number as usize)).item;
    let is_closure = i.kind == CLOSURE || i.kind == CLOSURE_POINTER;
    let mut item = i.item;
    let is_item = i.kind == PLAIN || i.kind == VALUE || is_closure;
    let has_shared_value = is_item && *VALUE_ITEMS.add(item as usize) != 0;
    if has_shared_value {
        item = *VALUE_ITEMS.add(i.item as usize);
    }
    let mut builder = Builder {
        instance: number,
        item,
        arguments: i.arguments,
        closure: if is_closure { i.item } else { 0 },
        captured: NO_PLACE,
        result: 0,
        code: work as *mut Code,
        count: 0,
        top: 0,
        highest: 0,
        variables: work.add(VARIABLES_PLACE) as *mut u32,
        used: work.add(USED_PLACE) as *mut u32,
        used_count: 0,
        labels: work.add(LABELS_PLACE) as *mut u32,
        labels_count: 0,
        exits: work.add(EXITS_PLACE) as *mut Exit,
        exits_count: 0,
        try_label: 0,
        try_place: 0,
        try_type: 0,
        try_mark: 0,
        paths: work.add(PATHS_PLACE) as *mut Path,
        paths_count: 0,
        roots: work.add(ROOTS_PLACE) as *mut u32,
        used_roots: work.add(USED_ROOTS_PLACE) as *mut u32,
        used_roots_count: 0,
        owned: work.add(OWNED_PLACE) as *mut Owned,
        owned_count: 0,
        flags_count: 0,
        has_new_flag: false,
        is_binding: false,
        is_constant: i.kind == VALUE,
        arguments_end: 0,
        condition_mark: 0,
        site: 0,
        own_site: NO_PLACE,
    };
    builder.instance_code(i.kind, i.item);
    if builder.has_new_flag {
        // Now the parts that are moved are known from the start
        builder.start_again();
        builder.instance_code(i.kind, i.item);
        if builder.has_new_flag {
            stop(b"the code of a function changes");
        }
    }
    builder.highest = round_up(builder.highest as u64, 8) as u32;
    let flags = builder.highest;
    builder.highest += builder.flags_count;
    let code = ALL_CODE.add(ALL_CODE_COUNT);
    builder.finish_code(code, flags);
    ALL_CODE_COUNT += builder.count;
    builder.forget_variables();
    builder.forget_roots();
    i.code = code;
    i.code_count = builder.count as u32;
    i.frame = builder.highest;
    i.arguments_end = builder.arguments_end;
    MAKING = making;
    MAKING_TREE = making_tree;
    LEVEL -= 1;
}

impl Builder {
    unsafe fn instance_code(&mut self, kind: u32, item: u32) {
        if kind == VALUE {
            let is_constant = tree(item).kind == Node::Constant || tree(item).kind == Node::Static;
            if is_constant {
                need_types(item);
                let t = value_type_of(self.instance);
                self.result = self.temporary(t);
                extend(constant_value(item));
                self.value(constant_value(item), self.result);
            } else {
                self.result = self.temporary(value_type_of(self.instance));
                if tree(item).kind == Node::Block {
                    self.block(item, self.result, false);
                } else {
                    self.plain_value(item, self.result);
                }
            }
            self.end_scope(0);
        } else if kind == SHIM || kind == POINTER_SHIM {
            self.shim_code(item, kind == POINTER_SHIM);
        } else if kind == DROP {
            self.drop_code(item);
        } else {
            self.function_code(kind);
        }
        self.emit(Op::Return, 0, 0, 0, 0, 0);
    }

    // The closure is called only once: it drops its own variables
    unsafe fn own_captures(&mut self) {
        if self.captured == NO_PLACE {
            return;
        }
        let mut path: u32 = 1;
        while path <= self.paths_count {
            let is_capture = (*self.paths.add(path as usize)).capture != 0;
            if is_capture {
                let slot = self.captured_place(path, UNIT);
                let one = self.captured_place(path, slot.kind);
                if one.path != 0 {
                    self.own_path(path, &one, false);
                }
            }
            path += 1;
        }
    }

    unsafe fn function_code(&mut self, kind: u32) {
        need_types(self.item);
        let result = self.result_type();
        self.result = self.temporary(result);
        // The arguments are after the result, and their patterns are read after them all
        let mut first: u32 = 0;
        let mut body: u32 = 0;
        if self.closure == 0 {
            first = tree(child(self.item, FUNCTION_PARAMETERS)).first;
            body = child(self.item, FUNCTION_BODY);
        } else {
            first = tree(child(self.closure, CLOSURE_PARAMETERS)).first;
            body = child(self.closure, CLOSURE_BODY);
            if kind == CLOSURE {
                self.captured = self.space(8, 8);
            }
            self.note_captures();
            if *IS_ONCE.add(self.closure as usize) != 0 {
                self.own_captures();
            }
        }
        let start = begin_arguments();
        let mut parameter = first;
        let mut number: u32 = 0;
        while parameter != 0 {
            let t = if self.closure == 0 {
                concrete(parameter_type(parameter, self.item), self.arguments)
            } else {
                part(part(self.closure_type(), SIGNATURE_PARAMETERS), number)
            };
            push_argument(self.temporary(t), t);
            number += 1;
            parameter = tree(parameter).next;
        }
        let needs_location = self.closure == 0 && is_tracked(self.item);
        self.own_site = if needs_location {
            self.space(8, 8)
        } else {
            NO_PLACE
        };
        self.arguments_end = self.top;
        let mut i = start;
        parameter = first;
        while parameter != 0 {
            let place = new_place(false, ARGUMENTS[i], ARGUMENTS[i + 1]);
            if tree(parameter).kind == Node::SelfParameter {
                self.set_variable_place(parameter, place.at);
                self.own(parameter, &place, false);
            } else {
                let mut whole = new_place(false, place.at, place.kind);
                whole.path = self.own(parameter, &place, false);
                self.pattern_code(tree(parameter).first, &whole, 0);
                self.bind(tree(parameter).first, &whole);
            }
            i += 2;
            parameter = tree(parameter).next;
        }
        ARGUMENTS_COUNT = start;
        if self.closure == 0 {
            self.block_value(body, self.result);
        } else {
            self.value(body, self.result);
        }
        self.end_scope(0);
    }
}

impl Builder {
    unsafe fn push_tuple(&mut self, tuple: u32, tuple_kind: u32) {
        let count = type_(tuple_kind).count;
        let mut i: u32 = 0;
        while i < count {
            push_argument(
                tuple + field_offset(tuple_kind, 0, i) as u32,
                part(tuple_kind, i),
            );
            i += 1;
        }
    }
}

// Run the function test of the last crate and write its result
unsafe fn put_run() {
    collect_impls();
    find_core();
    init_lower();
    let binding = find_binding(crate_(CRATES_COUNT).root, VALUES, name_number(b"test"));
    let mut result: u64 = 0;
    run(
        instance(
            PLAIN,
            definition((*BINDINGS.add(binding as usize)).definition).tree,
            UNIT,
        ),
        &raw mut result as *mut u8,
        8,
    );
    put_number(result);
    put(b"\n");
}
