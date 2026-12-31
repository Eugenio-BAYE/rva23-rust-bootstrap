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
// write_value(value_tree, target_place) writes the code that computes the value and puts it
// at this place of the frame. The frame is the part of the stack for one call of the function:
// a place is a number of bytes from its start. place(value_tree) does not read the value: it
// says where the value is, in a Slot, for example to write it or to take its address

const NO_PLACE: u32 = 0xffffffff;

// Where a value is
struct Slot {
    // The place in the frame has the address of the value, or the value itself
    is_address: bool,
    frame_place: u32,
    offset: u32,
    // Slot in the frame of the length or of the table of the methods, or NO_PLACE
    extra: u32,
    type_id: u32,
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
    // First free byte of the frame now, and the highest one that the function had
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
    depths: Depths,
    // End in the frame of the values that live as long as the let around
    kept_top: u32,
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
    // If the variables of the pattern already have their places
    has_variables: bool,
    // Slot that is 1 if the side of A | B that is bound now matched, NO_PLACE outside of one
    matched: u32,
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

unsafe fn init_lower() {
    init_code();
    init_inline();
    init_shorten();
    init_layout();
    init_drops();
    SIDES = reserve_memory() as *mut u32;
    TABLES = reserve_memory() as *mut u64;
    ALL_CODE = reserve_large() as *mut Code;
    IS_INFERRED = reserve_memory();
    IS_PROMOTED = reserve_memory();
    FINISHED = reserve_memory() as *mut u32;
    VALUES_AT = reserve_memory() as *mut u64;
    SYMBOLS = reserve_memory() as *mut u32;
    collect_symbols(FUNCTIONS, FUNCTIONS_COUNT as usize);
    collect_symbols(CONSTANTS, CONSTANTS_COUNT as usize);
    LAST_TURN += 1;
    CONCRETE_TURN = LAST_TURN;
}

// Instance whose code is being made
static mut MAKING: u32 = 0;
// The last value that was looked at in its item
static mut MAKING_TREE: u32 = 0;

unsafe fn fail_type(message: &[u8], type_id: u32) {
    flush();
    put(message);
    put_type(type_id);
    if MAKING != 0 {
        put(b" in ");
        put(instance_name(MAKING));
    }
    put(b"\n");
    flush();
    let is_in_function = MAKING != 0 && instance_with_number(MAKING).kind == PLAIN;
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

// .. in the places at the left of =
unsafe fn is_rest_place(value_tree: u32) -> bool {
    let is_range = tree(value_tree).kind == Node::Range;
    return is_range
        && tree(tree(value_tree).first).kind == Node::Nothing
        && tree(child(value_tree, RANGE_LAST)).kind == Node::Nothing;
}

// Number of the places in a list, without ..
unsafe fn places_count(first: u32) -> u32 {
    let mut count: u32 = 0;
    let mut current = first;
    while current != 0 {
        let is_rest = tree(current).kind == Node::Range;
        if !is_rest {
            count += 1;
        }
        current = tree(current).next;
    }
    return count;
}

fn flag_of_name(name: u32) -> u8 {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE => WITH_SIGN,
        K_F16 | K_F32 | K_F64 | K_F128 => WITH_FLOAT,
        _ => 0,
    };
}

unsafe fn flag_of(type_id: u32) -> u8 {
    return if type_(type_id).kind == TypeKind::Primitive {
        flag_of_name(type_(type_id).subject)
    } else {
        0
    };
}

unsafe fn is_simple_number(type_id: u32) -> bool {
    let type_info = type_(type_id);
    let is_number = type_info.kind == TypeKind::Primitive && type_info.subject != K_STR;
    let is_pointer = type_info.kind == TypeKind::Pointer;
    return is_number || is_pointer || type_info.kind == TypeKind::FunctionPointer;
}

unsafe fn new_place(is_address: bool, frame_place: u32, type_id: u32) -> Slot {
    return Slot {
        is_address,
        frame_place,
        offset: 0,
        extra: NO_PLACE,
        type_id,
        path: 0,
        is_virtual: false,
    };
}

// The part of another place at this offset, with its own type
unsafe fn slot_at(whole: &Slot, offset: u32, type_id: u32) -> Slot {
    let mut slot = new_place(whole.is_address, whole.frame_place, type_id);
    slot.offset = whole.offset + offset;
    return slot;
}

unsafe fn begin_arguments() -> usize {
    return ARGUMENTS_COUNT;
}

// Arguments of the calls that are in progress
static mut ARGUMENTS: [u32; ARGUMENTS_MAX] = [0; ARGUMENTS_MAX];
static mut ARGUMENTS_COUNT: usize = 0;

unsafe fn push_argument(frame_place: u32, type_id: u32) {
    if ARGUMENTS_COUNT + 2 > ARGUMENTS_MAX {
        stop_with_message(b"too many arguments");
    }
    ARGUMENTS[ARGUMENTS_COUNT] = frame_place;
    ARGUMENTS[ARGUMENTS_COUNT + 1] = type_id;
    ARGUMENTS_COUNT += 2;
}

// The arguments from start, after the result, for a call
unsafe fn pass(start: usize, target_place: u32, result: u32) -> u32 {
    let first = PASSED_COUNT;
    add_passed(target_place, result);
    let mut i = start;
    while i < ARGUMENTS_COUNT {
        add_passed(ARGUMENTS[i], ARGUMENTS[i + 1]);
        i += 2;
    }
    *passed_with_number(PASSED_COUNT as usize) = Passed {
        place: 0,
        size: 0,
        align: 0,
    };
    PASSED_COUNT += 1;
    ARGUMENTS_COUNT = start;
    return first;
}

unsafe fn add_passed(place: u32, type_id: u32) {
    let own_layout = layout_of(type_id);
    *passed_with_number(PASSED_COUNT as usize) = Passed {
        place,
        size: own_layout.size as u32,
        align: own_layout.align as u32,
    };
    PASSED_COUNT += 1;
}

unsafe fn tuple_type(start: usize) -> u32 {
    return new_type(TypeKind::Tuple, 0, 0, start);
}

impl Builder {
    unsafe fn emit_instruction(
        &mut self,
        op: Op,
        size: u64,
        flag: u8,
        target: u32,
        source: u32,
        other: u32,
    ) {
        *self.code.add(self.count) = Code {
            op,
            size: size as u8,
            flag,
            target,
            source,
            other,
        };
        self.count += 1;
    }

    // The frame

    unsafe fn reserve_in_frame(&mut self, size: u64, align: u64) -> u32 {
        let frame_place = round_up(self.top as u64, align);
        if frame_place + size > LARGEST_FRAME {
            stop_with_message(b"too many variables in a function");
        }
        self.top = (frame_place + size) as u32;
        if self.top > self.highest {
            self.highest = self.top;
        }
        return frame_place as u32;
    }

    unsafe fn reserve_for_type(&mut self, type_id: u32) -> u32 {
        let own_layout = layout_of(type_id);
        return self.reserve_in_frame(own_layout.size, own_layout.align);
    }

    unsafe fn new_label(&mut self) -> u32 {
        self.labels_count += 1;
        return self.labels_count;
    }

    unsafe fn place_label(&mut self, label_number: u32) {
        *self.labels.add(label_number as usize) = self.count as u32;
    }

    unsafe fn write_jump(&mut self, label: u32) {
        self.emit_instruction(Op::Jump, 0, 0, label, 0, 0);
    }

    unsafe fn jump_if_zero(&mut self, frame_place: u32, label: u32) {
        self.emit_instruction(Op::JumpIfZero, 0, 0, label, frame_place, 0);
    }

    unsafe fn write_number_at(&mut self, target_place: u32, value: u64, size: u64) {
        let low_half = value as u32;
        let high_half = (value >> 32) as u32;
        self.emit_instruction(Op::Number, size, 0, target_place, low_half, high_half);
    }

    unsafe fn new_number(&mut self, number: u64) -> u32 {
        let frame_place = self.reserve_in_frame(8, 8);
        self.write_number_at(frame_place, number, 8);
        return frame_place;
    }

    unsafe fn write_copy(&mut self, target_place: u32, source_place: u32, size: u64) {
        let is_needed = size != 0 && target_place != source_place;
        if is_needed {
            self.emit_instruction(Op::Copy, 0, 0, target_place, source_place, size as u32);
        }
    }

    unsafe fn stop_here(&mut self, message: &[u8]) {
        let text_address = message.as_ptr() as u64;
        let low_half = text_address as u32;
        let high_half = (text_address >> 32) as u32;
        self.emit_instruction(Op::Stop, 0, 0, message.len() as u32, low_half, high_half);
    }

    // Types

    unsafe fn concrete_type(&self, type_id: u32) -> u32 {
        return concrete(resolve_all_variables(type_id), self.arguments);
    }

    // Type of a value before its changes
    unsafe fn type_before_changes(&self, value_tree: u32) -> u32 {
        MAKING_TREE = value_tree;
        return self.concrete_type(type_of_tree(value_tree));
    }

    // Type of a value after its changes
    unsafe fn type_after_changes(&self, value_tree: u32) -> u32 {
        if changed_type_of(value_tree) != 0 {
            return self.concrete_type(changed_type_of(value_tree));
        }
        if borrow_type_of(value_tree) != 0 {
            return self.concrete_type(borrow_type_of(value_tree));
        }
        let mut type_id = resolve_all_variables(type_of_tree(value_tree));
        let mut derefs = derefs_count_of(value_tree);
        type_id = self.concrete_type(type_id);
        while derefs > 0 {
            type_id = finish_type(type_after_deref(type_id));
            derefs -= 1;
        }
        return type_id;
    }
}

unsafe fn trait_use_of(meaning: u32, type_id: u32, other: u32) -> u32 {
    return use_of(meaning, type_id, other);
}

// The arguments of the function around are after the signature
unsafe fn closure_arguments(type_id: u32) -> u32 {
    let start = STACK_COUNT;
    push_after(type_id, 2);
    return tuple_type(start);
}

unsafe fn is_box_type(meaning: u32) -> bool {
    return same_text(definition_name(meaning), b"Box")
        && definition(meaning).kind == Def::Struct
        && crate_of(meaning).name == K_ALLOC;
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
    let name = match size {
        1 => K_U8,
        2 => K_U16,
        4 => K_U32,
        8 => K_U64,
        _ => K_U128,
    };
    return primitive_type(name);
}

// If one of the patterns of a list is ..
unsafe fn has_rest(first: u32) -> bool {
    let mut current = first;
    while current != 0 {
        if is_rest(current) {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

// .. or name @ ..
unsafe fn is_rest(pattern: u32) -> bool {
    let node = tree(pattern);
    let is_named_rest =
        node.kind == Node::PatternName && tree(node.first).kind == Node::PatternRest;
    return node.kind == Node::PatternRest || is_named_rest;
}

// Without ..
unsafe fn patterns_count(first: u32) -> u32 {
    let mut count: u32 = 0;
    let mut current = first;
    while current != 0 {
        if !is_rest(current) {
            count += 1;
        }
        current = tree(current).next;
    }
    return count;
}

// If a pattern takes a mutable reference
unsafe fn pattern_changes(pattern: u32) -> bool {
    let borrow = borrow_type_of(pattern);
    let is_borrowed_name = tree(pattern).kind == Node::PatternName && borrow != 0;
    let is_borrowed_mut = is_borrowed_name && type_(resolve_variable(borrow)).subject != 0;
    if is_borrowed_mut {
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
        self.kept_top = 0;
        self.highest = 0;
        self.labels_count = 0;
        self.forget_variables();
    }

    unsafe fn forget_roots(&mut self) {
        while self.used_roots_count > 0 {
            self.used_roots_count -= 1;
            let used_root = *self.used_roots.add(self.used_roots_count);
            *self.roots.add(used_root as usize) = 0;
        }
    }

    // Copy the code. A jump to a label becomes a jump to the place of the label, and the flags get
    // their place in the frame, that is known only now: they are after all the variables
    unsafe fn finish_code(&self, finished_code: *mut Code, flags_place: u32) {
        let mut i: usize = 0;
        while i < self.count {
            let mut instruction = *self.code.add(i);
            if is_jump(instruction.op) {
                let label = instruction.target;
                instruction.target = *self.labels.add(label as usize);
            }
            let sets_flag = instruction.op == Op::Number && instruction.target >= FLAG_START;
            if sets_flag {
                let flag_number = instruction.target - FLAG_START;
                instruction.target = flags_place + flag_number;
            }
            let reads_flag = instruction.op == Op::JumpIfZero && instruction.source >= FLAG_START;
            if reads_flag {
                let flag_number = instruction.source - FLAG_START;
                instruction.source = flags_place + flag_number;
            }
            *finished_code.add(i) = instruction;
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

// Everything is empty at the start. work is the memory of the lists
unsafe fn new_builder(number: u32, work: *mut u8) -> Builder {
    let instance_info = instance_with_number(number);
    let is_closure = instance_info.kind == CLOSURE || instance_info.kind == CLOSURE_POINTER;
    let mut item = instance_info.item;
    let is_item = instance_info.kind == PLAIN || instance_info.kind == VALUE || is_closure;
    let has_shared_value = is_item && item_of_value(item) != 0;
    if has_shared_value {
        item = item_of_value(instance_info.item);
    }
    return Builder {
        instance: number,
        item,
        arguments: instance_info.arguments,
        closure: if is_closure { instance_info.item } else { 0 },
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
        depths: Depths {
            variables: 0,
            temporaries: 1,
            extended: 0,
        },
        kept_top: 0,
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
        has_variables: false,
        matched: NO_PLACE,
        is_constant: instance_info.kind == VALUE,
        arguments_end: 0,
        condition_mark: 0,
        site: 0,
        own_site: NO_PLACE,
    };
}

/// Makes the intermediate code of an instance.
///
/// It can start again inside itself: the code of a function needs the length of an array, so
/// a constant runs, and this constant calls a function that has no code yet.
unsafe fn make_code(number: u32) {
    let old_making = MAKING;
    let old_making_tree = MAKING_TREE;
    let instance_info = instance_with_number(number);
    MAKING = number;
    MAKING_TREE = instance_info.item;
    let mut builder = new_builder(number, next_workplace());

    builder.write_instance(instance_info.kind, instance_info.item);
    if builder.has_new_flag {
        // Now the parts that are moved are known from the start
        builder.start_again();
        builder.write_instance(instance_info.kind, instance_info.item);
        if builder.has_new_flag {
            stop_with_message(b"the code of a function changes");
        }
    }
    let flags_place = round_up(builder.highest as u64, 8) as u32;
    let code = ALL_CODE.add(ALL_CODE_COUNT);
    builder.finish_code(code, flags_place);
    ALL_CODE_COUNT += builder.count;
    builder.forget_variables();
    builder.forget_roots();

    instance_info.code = code;
    instance_info.code_count = builder.count as u32;
    instance_info.frame = flags_place + builder.flags_count;
    instance_info.arguments_end = builder.arguments_end;
    MAKING = old_making;
    MAKING_TREE = old_making_tree;
    LEVEL -= 1;
}

unsafe fn next_workplace() -> *mut u8 {
    if LEVEL == WORKPLACES_MAX {
        stop_with_message(b"too many constants inside each other");
    }
    if WORKPLACES[LEVEL] as u64 == 0 {
        WORKPLACES[LEVEL] = reserve_large();
    }
    LEVEL += 1;
    return WORKPLACES[LEVEL - 1];
}

impl Builder {
    // The code depends on the kind of the instance: a function of the source, or a
    // function that the compiler makes, like the drop of a type
    unsafe fn write_instance(&mut self, kind: u32, item: u32) {
        match kind {
            VALUE => self.write_constant(item),
            SHIM => self.shim_code(item, false),
            POINTER_SHIM => self.shim_code(item, true),
            DROP => self.drop_code(item),
            _ => self.write_function(kind),
        }
        self.emit_instruction(Op::Return, 0, 0, 0, 0, 0);
    }

    // The value of a constant or of a static, or a value in the middle of a function, like const { }
    unsafe fn write_constant(&mut self, item: u32) {
        let has_name = is_constant_item(item);
        if has_name {
            need_types(item);
        }
        self.result = self.reserve_for_type(value_type_of(self.instance));
        if has_name && is_foreign_static(item) {
            self.weak_value(item);
            return;
        }
        if has_name {
            extend_life(constant_value(item));
            self.write_value(constant_value(item), self.result);
        } else if tree(item).kind == Node::Block {
            self.write_block(item, self.result, false);
        } else {
            self.write_plain_value(item, self.result);
        }
        self.end_scope(0);
    }

    unsafe fn weak_value(&mut self, item: u32) {
        let found = find_symbol(item);
        if found == 0 {
            self.write_number_at(self.result, 0, 8);
        } else {
            let function = instance(PLAIN, found, UNIT);
            self.emit_instruction(Op::Function, 8, 0, self.result, function, 0);
        }
    }

    // The closure is called only once: it drops its own variables, the first one first
    unsafe fn own_captures(&mut self) {
        if self.captured == NO_PLACE {
            return;
        }
        let mut number = shape_of(self.closure_type(), 0).count;
        while number > 0 {
            let path = self.capture_path(number);
            let slot = self.captured_place(path, UNIT);
            let one = self.captured_place(path, slot.type_id);
            if one.path != 0 {
                self.own_path(path, &one, Role::Variable);
            }
            number -= 1;
        }
    }

    unsafe fn capture_path(&self, number: u32) -> u32 {
        let mut path = self.paths_count;
        while path > 0 && (*self.paths.add(path as usize)).capture != number {
            path -= 1;
        }
        return path;
    }

    /// Writes the code of a function or of a closure.
    ///
    /// The frame starts with what the caller gives or reads: the result, the address of the captures
    /// for a closure, then the parameters. The variables are after them.
    unsafe fn write_function(&mut self, kind: u32) {
        need_types(self.item);
        self.result = self.reserve_for_type(self.result_type());
        if self.closure != 0 {
            if kind == CLOSURE {
                self.captured = self.reserve_in_frame(8, 8);
            }
            self.note_captures();
        }
        let first_argument = begin_arguments();
        self.reserve_parameters();
        self.arguments_end = self.top;
        // It makes places in the frame, so it is after the arguments
        let is_called_once = self.closure != 0 && runs_only_once(self.closure);
        if is_called_once {
            self.own_captures();
        }
        self.bind_parameters(first_argument);
        ARGUMENTS_COUNT = first_argument;
        if self.closure == 0 {
            self.keep_block(child(self.item, FUNCTION_BODY), self.result);
        } else {
            self.write_value(child(self.closure, CLOSURE_BODY), self.result);
        }
        self.end_scope(0);
    }

    unsafe fn first_parameter_tree(&self) -> u32 {
        if self.closure == 0 {
            return first_parameter(self.item);
        }
        return tree(child(self.closure, CLOSURE_PARAMETERS)).first;
    }

    unsafe fn type_of_parameter(&self, parameter: u32, number: u32) -> u32 {
        if self.closure == 0 {
            return concrete(parameter_type(parameter, self.item), self.arguments);
        }
        let parameters = type_part(self.closure_type(), SIGNATURE_PARAMETERS);
        return type_part(parameters, number);
    }

    unsafe fn reserve_parameters(&mut self) {
        let mut parameter = self.first_parameter_tree();
        let mut number: u32 = 0;
        while parameter != 0 {
            let type_id = self.type_of_parameter(parameter, number);
            push_argument(self.reserve_for_type(type_id), type_id);
            number += 1;
            parameter = tree(parameter).next;
        }
        self.own_site = NO_PLACE;
        let needs_location = self.closure == 0 && is_tracked(self.item);
        if needs_location {
            self.own_site = self.reserve_in_frame(8, 8);
        }
    }

    // Give their values to the variables of the parameters. A parameter is a pattern: with
    // (a, b): (u8, u8), there are two variables
    unsafe fn bind_parameters(&mut self, first_argument: usize) {
        let mut parameter = self.first_parameter_tree();
        let mut i = first_argument;
        while parameter != 0 {
            let mut place = new_place(false, ARGUMENTS[i], ARGUMENTS[i + 1]);
            if tree(parameter).kind == Node::SelfParameter {
                self.set_variable_place(parameter, place.frame_place);
                self.drop_with_scope(parameter, &place, Role::Variable);
            } else {
                place.path = self.drop_with_scope(parameter, &place, Role::Variable);
                self.write_pattern(tree(parameter).first, &place, 0);
                self.bind_pattern(tree(parameter).first, &place);
            }
            i += 2;
            parameter = tree(parameter).next;
        }
    }
}

impl Builder {
    unsafe fn push_tuple(&mut self, tuple: u32, tuple_type: u32) {
        let count = type_(tuple_type).count;
        let mut i: u32 = 0;
        while i < count {
            push_argument(
                tuple + field_offset(tuple_type, 0, i) as u32,
                type_part(tuple_type, i),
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
    let function = definition(bound_definition(binding)).tree;
    let function_instance = instance(PLAIN, function, UNIT);
    run(function_instance, &raw mut result as *mut u8, 8);
    put_number(result);
    put(b"\n");
}
