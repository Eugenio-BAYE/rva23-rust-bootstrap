// Copyright (C) 2026 Eugenio BAYE

// End of the values: which ones need a drop, and what is already moved
//
// A value like a Box or a Vec owns memory. At the end of the block of its variable, its
// drop gives the memory back. But if the value moved to another place, like in
// "let b = a;", the new owner drops it, and a must not be dropped a second time.
//
// The move can be in only one branch of an if. Then only the program that runs knows if
// it happened: a flag of one byte in the frame is 1 if the value is moved, and the drop
// reads it. A part of a variable can also move alone, like a.b: each part that moves has
// its Path, and its own flag

// Numbers of places in the frame from here are flags: 1 if a value is moved
const FLAG_START: u32 = 0x80000000;
const NO_MARK: usize = 0xffffffffffffffff;

// A variable, or a part of one that can be moved alone
struct Path {
    // Variant and number of the field, or BOX_INSIDE
    key: u32,
    first: u32,
    next: u32,
    flag: u32,
    // Place + 1 of the capture of a closure that has exactly this part
    capture: u32,
}

const BOX_INSIDE: u32 = 0xffffffff;

// When a value ends
#[derive(Clone, Copy, PartialEq)]
enum Role {
    // At the end of the block
    Variable,
    // At the end of the statement
    Temporary,
    // In let x = &value, with x: it can be made in a block or in a branch inside the let
    Extended,
    // Part of a value that is not finished, like a in (a, b?). The whole value drops it
    // later, but a return in the middle must drop it now
    Part,
}

// Order of the drops when return, break or ? leaves several scopes at the same time: the
// deepest values are first
#[derive(Clone, Copy)]
struct Depths {
    variables: u32,
    temporaries: u32,
    // For the variables of the let around
    extended: u32,
}

// Value to drop at the end of its scope
struct Owned {
    path: u32,
    depth: u32,
    is_address: bool,
    frame_place: u32,
    offset: u32,
    type_id: u32,
    role: Role,
}

static mut DROP_TRAIT: u32 = 0;
// By type: 0 not known, 1 no, 2 yes
static mut NEEDS: *mut u8 = 0 as *mut u8;
// By value, 1 if its temporary place lives as long as the variable of the let
static mut IS_EXTENDED: *mut u8 = 0 as *mut u8;
// By tree: 0 not known, 1 no, 2 yes
static mut CAN_LEAVE: *mut u8 = 0 as *mut u8;

unsafe fn has_extended_life(value_tree: u32) -> bool {
    return *IS_EXTENDED.add(value_tree as usize) != 0;
}

unsafe fn set_has_extended_life(value_tree: u32, is_true: bool) {
    *IS_EXTENDED.add(value_tree as usize) = is_true as u8;
}

unsafe fn init_drops() {
    DROP_TRAIT = core_item(b"ops", b"Drop");
    NEEDS = reserve_memory();
    IS_EXTENDED = reserve_memory();
    CAN_LEAVE = reserve_memory();
}

unsafe fn has_drop(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Named && is_true(use_of(DROP_TRAIT, type_id, 0));
}

unsafe fn needs_drop(type_id: u32) -> bool {
    let answer = NEEDS.add(type_id as usize);
    if *answer == 0 {
        *answer = 1;
        if search_drop(type_id) {
            *answer = 2;
        }
    }
    return *answer == 2;
}

// If the end of a value of this type has something to do: a Drop impl, or a part that
// needs one
unsafe fn search_drop(type_id: u32) -> bool {
    let type_info = type_(type_id);
    match type_info.kind {
        TypeKind::Dyn => return true,
        TypeKind::Slice => return needs_drop(type_part(type_id, INSIDE_TYPE)),
        TypeKind::Array => {
            return needs_drop(type_part(type_id, INSIDE_TYPE))
                && constant_number(type_part(type_id, ARRAY_COUNT)) != 0
        }
        TypeKind::Named => {
            if is_core_type(type_info.subject, b"ManuallyDrop") {
                return false;
            }
            if has_drop(type_id) {
                return true;
            }
            if definition(type_info.subject).kind == Def::Union {
                return false;
            }
        }
        TypeKind::Tuple | TypeKind::Closure => {}
        _ => return false,
    }
    let count = layout_of(type_id).count;
    let mut variant_number: u32 = 0;
    while variant_number < count {
        let fields = shape_of(type_id, variant_number).count;
        let mut i: u32 = 0;
        while i < fields {
            if needs_drop(type_of_variant_field(type_id, variant_number, i)) {
                return true;
            }
            i += 1;
        }
        variant_number += 1;
    }
    return false;
}

unsafe fn extend_fields(first: u32) {
    let mut field = first;
    while field != 0 {
        if tree(field).kind == Node::StructField {
            extend_life(tree(field).first);
        }
        field = tree(field).next;
    }
}

// Values in let x = &value that live as long as x
unsafe fn extend_life(value_tree: u32) {
    let node = tree(value_tree);
    match node.kind {
        Node::Reference => extend_place(node.first),
        Node::Paren | Node::Cast => extend_life(node.first),
        Node::Tuple | Node::Array => extend_all(node.first),
        Node::StructValue => {
            extend_fields(tree(node.first).next);
        }
        Node::Call => {
            let type_info = type_(known_type_of(node.first));
            let makes_a_value = type_info.kind == TypeKind::FunctionItem && type_info.detail == 1;
            if makes_a_value {
                extend_all(tree(node.first).next);
            }
        }
        Node::FormatArguments => {
            let mut current = tree(node.first).next;
            while current != 0 {
                extend_place(format_value(current));
                current = tree(current).next;
            }
        }
        Node::BlockValue => extend_last(node.first),
        Node::If => {
            extend_last(child(value_tree, IF_BLOCK));
            extend_life(child(value_tree, IF_ELSE));
        }
        Node::Match => {
            let mut arm = tree(node.first).next;
            while arm != 0 {
                extend_life(child(arm, ARM_VALUE));
                arm = tree(arm).next;
            }
        }
        _ => {}
    }
}

unsafe fn extend_all(first: u32) {
    let mut current = first;
    while current != 0 {
        extend_life(current);
        current = tree(current).next;
    }
}

unsafe fn extend_last(block: u32) {
    // For its super let
    set_has_extended_life(block, true);
    let statement = tree(block).last;
    let ends_with_value = statement != 0 && tree(statement).kind == Node::StatementValue;
    if ends_with_value {
        extend_life(tree(statement).first);
    }
}

unsafe fn extend_place(value_tree: u32) {
    set_has_extended_life(value_tree, true);
    let node = tree(value_tree);
    match node.kind {
        Node::FieldValue | Node::TupleField | Node::Index | Node::Paren => extend_place(node.first),
        Node::Unary => {
            if node.value as u8 == b'*' {
                extend_place(node.first);
            }
        }
        _ => {}
    }
    extend_life(value_tree);
}

// If the code of a tree can go out of the value around it, with return, break, continue or ?
unsafe fn can_leave(tree_id: u32) -> bool {
    let answer = CAN_LEAVE.add(tree_id as usize);
    if *answer == 0 {
        *answer = 1;
        if search_exit(tree_id) {
            *answer = 2;
        }
    }
    return *answer == 2;
}

unsafe fn search_exit(tree_id: u32) -> bool {
    match tree(tree_id).kind {
        Node::Return | Node::Break | Node::Continue | Node::Try | Node::Yeet => return true,
        // Their code is another function
        Node::Closure | Node::ConstBlock | Node::StatementItem | Node::Items => return false,
        _ => return one_can_leave(tree(tree_id).first),
    }
}

unsafe fn one_can_leave(first: u32) -> bool {
    let mut current = first;
    while current != 0 {
        if can_leave(current) {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

// If a pattern has a name with ref
unsafe fn has_reference(pattern: u32) -> bool {
    let takes_reference =
        tree(pattern).kind == Node::PatternName && tree(pattern).flags & FLAG_REF != 0;
    if takes_reference {
        return true;
    }
    let mut current = tree(pattern).first;
    while current != 0 {
        let has_one_inside = is_pattern(tree(current).kind) && has_reference(current);
        if has_one_inside {
            return true;
        }
        current = tree(current).next;
    }
    return false;
}

// If the temporary values at the end of a block live after it
unsafe fn keeps_temporary(block: u32) -> bool {
    return tree_edition(block) < 2024;
}

impl Builder {
    // Paths

    unsafe fn new_path(&mut self, key: u32) -> u32 {
        self.paths_count += 1;
        *self.paths.add(self.paths_count as usize) = Path {
            key,
            first: 0,
            next: 0,
            flag: 0,
            capture: 0,
        };
        return self.paths_count;
    }

    // Path of a variable, or of a temporary value that is known by its tree
    unsafe fn root_path(&mut self, tree_id: u32) -> u32 {
        let old = *self.roots.add(tree_id as usize);
        if old != 0 {
            return old;
        }
        let new_one = self.new_path(0);
        *self.roots.add(tree_id as usize) = new_one;
        *self.used_roots.add(self.used_roots_count) = tree_id;
        self.used_roots_count += 1;
        return new_one;
    }

    unsafe fn child_path(&mut self, parent: u32, key: u32) -> u32 {
        if parent == 0 {
            return 0;
        }
        let mut current = (*self.paths.add(parent as usize)).first;
        while current != 0 {
            if (*self.paths.add(current as usize)).key == key {
                return current;
            }
            current = (*self.paths.add(current as usize)).next;
        }
        let new_one = self.new_path(key);
        (*self.paths.add(new_one as usize)).next = (*self.paths.add(parent as usize)).first;
        (*self.paths.add(parent as usize)).first = new_one;
        return new_one;
    }

    unsafe fn flag_for(&mut self, path: u32) -> u32 {
        let path_info = &mut *self.paths.add(path as usize);
        if path_info.flag == 0 {
            path_info.flag = FLAG_START + self.flags_count;
            self.flags_count += 1;
            self.has_new_flag = true;
        }
        return path_info.flag;
    }

    unsafe fn has_flags(&self, path: u32) -> bool {
        let path_info = &*self.paths.add(path as usize);
        if path_info.flag != 0 {
            return true;
        }
        return self.has_flags_inside(path);
    }

    unsafe fn has_flags_inside(&self, path: u32) -> bool {
        let mut current = (*self.paths.add(path as usize)).first;
        while current != 0 {
            if self.has_flags(current) {
                return true;
            }
            current = (*self.paths.add(current as usize)).next;
        }
        return false;
    }

    // Nothing is moved now
    unsafe fn reset_flags(&mut self, path: u32) {
        let flag = (*self.paths.add(path as usize)).flag;
        if flag != 0 {
            self.write_number_at(flag, 0, 1);
        }
        let mut current = (*self.paths.add(path as usize)).first;
        while current != 0 {
            self.reset_flags(current);
            current = (*self.paths.add(current as usize)).next;
        }
    }

    unsafe fn move_out(&mut self, slot: &Slot) {
        let stays_here = slot.path == 0 || !needs_drop(slot.type_id);
        if stays_here {
            return;
        }
        let flag = self.flag_for(slot.path);
        self.write_number_at(flag, 1, 1);
    }

    // Scopes

    // From now, the value of a variable or of a temporary place is dropped with its scope
    unsafe fn drop_with_scope(&mut self, tree_id: u32, slot: &Slot, role: Role) -> u32 {
        if !needs_drop(slot.type_id) {
            return 0;
        }
        let path = self.root_path(tree_id);
        self.own_path(path, slot, role);
        return path;
    }

    unsafe fn own_path(&mut self, path: u32, slot: &Slot, role: Role) {
        // A root always has a flag, so that the code is made again only for the parts
        if (*self.paths.add(path as usize)).flag == 0 {
            (*self.paths.add(path as usize)).flag = FLAG_START + self.flags_count;
            self.flags_count += 1;
        }
        self.reset_flags(path);
        *self.owned.add(self.owned_count) = Owned {
            path,
            depth: self.depth_of(role),
            is_address: slot.is_address,
            frame_place: slot.frame_place,
            offset: slot.offset,
            type_id: slot.type_id,
            role,
        };
        self.owned_count += 1;
    }

    unsafe fn drop_owned(&mut self, i: usize) {
        let owned_value = &*self.owned.add(i);
        let slot = Slot {
            is_address: owned_value.is_address,
            frame_place: owned_value.frame_place,
            offset: owned_value.offset,
            extra: NO_PLACE,
            type_id: owned_value.type_id,
            path: owned_value.path,
            is_virtual: false,
        };
        self.drop_tracked(&slot);
    }

    // Drop the values from start to end, without the end of their scope
    unsafe fn drop_range(&mut self, start: usize, end: usize) {
        let mut i = end;
        while i > start {
            i -= 1;
            self.drop_owned(i);
        }
    }

    // The parts of a value that is not finished are the deepest
    unsafe fn depth_of(&self, role: Role) -> u32 {
        return match role {
            Role::Variable => self.depths.variables,
            Role::Temporary => self.depths.temporaries,
            Role::Extended => self.depths.extended,
            Role::Part => self.deepest() + 1,
        };
    }

    unsafe fn deepest(&self) -> u32 {
        let depths = self.depths;
        return if depths.variables > depths.temporaries {
            depths.variables
        } else {
            depths.temporaries
        };
    }

    // A block, or a branch that has its own variables. The result is for the end of the scope
    unsafe fn enter_scope(&mut self) -> Depths {
        let outside = self.depths;
        // The parts that are not finished are between the two
        self.depths.variables = self.deepest() + 2;
        self.depths.temporaries = self.depths.variables + 1;
        return outside;
    }

    // The code goes out of all the scopes after mark
    unsafe fn leave_scopes(&mut self, mark: usize) {
        let mut depth = self.deepest() + 1;
        loop {
            let mut i = self.owned_count;
            while i > mark {
                i -= 1;
                if (*self.owned.add(i)).depth == depth {
                    self.drop_owned(i);
                }
            }
            if depth == 0 {
                return;
            }
            depth -= 1;
        }
    }

    unsafe fn drop_from(&mut self, mark: usize) {
        self.drop_range(mark, self.owned_count);
    }

    unsafe fn end_scope(&mut self, mark: usize) {
        self.drop_from(mark);
        self.owned_count = mark;
    }

    // Remove the values from start to end
    unsafe fn forget_owned(&mut self, start: usize, end: usize) {
        let mut i = end;
        let mut target_place = start;
        while i < self.owned_count {
            let operator = &*self.owned.add(i);
            *self.owned.add(target_place) = Owned {
                path: operator.path,
                depth: operator.depth,
                is_address: operator.is_address,
                frame_place: operator.frame_place,
                offset: operator.offset,
                type_id: operator.type_id,
                role: operator.role,
            };
            i += 1;
            target_place += 1;
        }
        self.owned_count = target_place;
    }

    // Drop the temporary values after mark, but not the variables
    unsafe fn end_temporary(&mut self, mark: usize) {
        let mut i = self.owned_count;
        while i > mark {
            i -= 1;
            if (*self.owned.add(i)).role == Role::Temporary {
                self.drop_owned(i);
                self.forget_owned(i, i + 1);
            }
        }
    }

    // The values after mark that would live as long as a let around end with the statement
    unsafe fn end_with_statement(&mut self, mark: usize) {
        let mut i = mark;
        while i < self.owned_count {
            let owned = &mut *self.owned.add(i);
            if owned.role == Role::Extended {
                owned.role = Role::Temporary;
                owned.depth = self.depths.temporaries;
            }
            i += 1;
        }
    }

    // Drop the values after mark, but not the ones that live as long as the let around
    unsafe fn end_inside_let(&mut self, mark: usize) {
        let mut i = self.owned_count;
        while i > mark {
            i -= 1;
            if (*self.owned.add(i)).role != Role::Extended {
                self.drop_owned(i);
                self.forget_owned(i, i + 1);
            }
        }
    }

    // The code comes here without the values after mark: nothing to drop
    unsafe fn mark_as_absent(&mut self, mark: usize) {
        let mut i = mark;
        while i < self.owned_count {
            let path = (*self.owned.add(i)).path;
            self.write_number_at((*self.paths.add(path as usize)).flag, 1, 1);
            i += 1;
        }
    }

    // The code of a branch, that ends here, and the ones that jump to the label end now go
    // on together. If this branch has values after mark, the others must say that they do
    // not have them. Returns the new label where all these branches meet
    unsafe fn join_branches(&mut self, mark: usize, end: u32) -> u32 {
        if self.owned_count == mark {
            self.write_jump(end);
            return end;
        }
        let new_end = self.new_label();
        self.write_jump(new_end);
        self.place_label(end);
        self.mark_as_absent(mark);
        self.write_jump(new_end);
        return new_end;
    }

    // End of a branch of if or match: only the values of the let around live after it
    unsafe fn end_branch(&mut self, mark: usize, end: u32) -> u32 {
        self.end_inside_let(mark);
        return self.join_branches(mark, end);
    }

    // Use again the places of the frame after top, but not the ones that live as long as
    // the let around
    unsafe fn free_frame_after(&mut self, top: u32) {
        self.top = if self.kept_top > top {
            self.kept_top
        } else {
            top
        };
    }

    // The part value_tree of a value is ready at this place. The trees from next are
    // computed after it
    unsafe fn drop_part_with_scope(&mut self, value_tree: u32, frame_place: u32, next: u32) {
        let type_id = self.type_after_changes(value_tree);
        let must_own = needs_drop(type_id) && one_can_leave(next);
        if must_own {
            let slot = new_place(false, frame_place, type_id);
            self.drop_with_scope(value_tree, &slot, Role::Part);
        }
    }

    // The value around the parts after mark is finished, and is now their owner
    unsafe fn forget_parts(&mut self, mark: usize) {
        let mut i = self.owned_count;
        while i > mark {
            i -= 1;
            if (*self.owned.add(i)).role == Role::Part {
                self.forget_owned(i, i + 1);
            }
        }
    }

    // Drops

    // Drop a place, but not its parts that are moved
    unsafe fn drop_tracked(&mut self, slot: &Slot) {
        if !needs_drop(slot.type_id) {
            return;
        }
        if slot.path == 0 {
            self.drop_place(slot);
            return;
        }
        let top = self.top;
        let flag = (*self.paths.add(slot.path as usize)).flag;
        let end = self.new_label();
        if flag != 0 {
            let there_label = self.new_label();
            self.jump_if_zero(flag, there_label);
            self.write_jump(end);
            self.place_label(there_label);
        }
        if self.has_flags_inside(slot.path) {
            self.drop_parts(slot);
        } else {
            self.drop_place(slot);
        }
        self.place_label(end);
        self.top = top;
    }

    // Drop the content of a value: what a Box contains, the items of an array, or the
    // fields. For an enum, the code tests which variant is there
    unsafe fn drop_parts(&mut self, slot: &Slot) {
        let type_info = type_(slot.type_id);
        if is_box(type_info) {
            let inside = self.pointed_place(slot, true);
            self.drop_tracked(&inside);
            self.free_box(slot);
            return;
        }
        if type_info.kind == TypeKind::Array {
            self.drop_items(slot);
            return;
        }
        let end = self.new_label();
        let count = if is_named(type_info, Def::Enum) {
            layout_of(slot.type_id).count
        } else {
            1
        };
        let mut variant_number: u32 = 0;
        while variant_number < count {
            let next = self.new_label();
            if count > 1 {
                self.test_variant(slot, variant_number, next);
            }
            let fields = shape_of(slot.type_id, variant_number).count;
            let mut i: u32 = 0;
            while i < fields {
                if needs_drop(type_of_variant_field(slot.type_id, variant_number, i)) {
                    let one = self.field_place(slot, variant_number, i);
                    self.drop_tracked(&one);
                }
                i += 1;
            }
            self.write_jump(end);
            self.place_label(next);
            variant_number += 1;
        }
        self.place_label(end);
    }

    // Drop an array that has items that can move alone. This is the order of rustc: from
    // the last item to the first one, but the items between two that can move are a group,
    // and the first one of the group is dropped first
    unsafe fn drop_items(&mut self, slot: &Slot) {
        let mut end = constant_number(type_part(slot.type_id, ARRAY_COUNT)) as u32;
        while end > 0 {
            let mut start = end - 1;
            while start > 0
                && !self.can_move_alone(slot, start)
                && !self.can_move_alone(slot, start - 1)
            {
                start -= 1;
            }
            let mut i = start;
            while i < end {
                let one = self.array_part(slot, i);
                self.drop_tracked(&one);
                i += 1;
            }
            end = start;
        }
    }

    unsafe fn can_move_alone(&mut self, slot: &Slot, number: u32) -> bool {
        let one = self.array_part(slot, number);
        return self.has_flags(one.path);
    }

    unsafe fn array_part(&mut self, slot: &Slot, number: u32) -> Slot {
        let one = type_part(slot.type_id, INSIDE_TYPE);
        let size = layout_of(one).size as u32;
        let path = self.child_path(slot.path, number);
        return Slot {
            is_address: slot.is_address,
            frame_place: slot.frame_place,
            offset: slot.offset + number * size,
            extra: NO_PLACE,
            type_id: one,
            path,
            is_virtual: false,
        };
    }

    // Drop a whole value
    unsafe fn drop_place(&mut self, slot: &Slot) {
        if !needs_drop(slot.type_id) {
            return;
        }
        let top = self.top;
        let frame_place = self.reserve_in_frame(16, 8);
        self.write_address(slot, frame_place);
        let start = begin_arguments();
        let nothing = self.reserve_in_frame(0, 1);
        if type_(slot.type_id).kind == TypeKind::Dyn {
            let function = self.reserve_in_frame(8, 8);
            let zero = self.new_number(0);
            let function_answer_place = self.reserve_in_frame(1, 1);
            let end = self.new_label();
            self.table_word(frame_place + 8, 0, function);
            self.emit_instruction(Op::NotEqual, 8, 0, function_answer_place, function, zero);
            self.jump_if_zero(function_answer_place, end);
            push_argument(frame_place, primitive_type(K_USIZE));
            let passed = pass(start, nothing, UNIT);
            self.emit_instruction(Op::CallPointer, 0, 0, function, passed, 0);
            self.place_label(end);
        } else {
            push_argument(frame_place, type_of(TypeKind::Pointer, 1, slot.type_id));
            self.call_instance(instance(DROP, slot.type_id, UNIT), start, nothing, UNIT);
        }
        self.top = top;
    }

    unsafe fn call_drop(&mut self, slot: &Slot) {
        let own = type_of(TypeKind::Reference, 1, slot.type_id);
        let frame_place = self.reserve_for_type(own);
        self.write_address(slot, frame_place);
        let start = begin_arguments();
        push_argument(frame_place, own);
        let nothing = self.reserve_in_frame(0, 1);
        self.call_method(
            use_of(DROP_TRAIT, slot.type_id, 0),
            b"drop",
            start,
            nothing,
            UNIT,
        );
    }

    // The value in the Box is already dropped or moved
    unsafe fn free_box(&mut self, slot: &Slot) {
        self.call_drop(slot);
        let allocator = self.field_place(slot, 0, 1);
        self.drop_place(&allocator);
    }

    // Code of the instance that drops a type
    unsafe fn drop_code(&mut self, type_id: u32) {
        let frame_place = self.reserve_for_type(type_of(TypeKind::Pointer, 1, type_id));
        self.arguments_end = self.top;
        let slot = Slot {
            is_address: true,
            frame_place: frame_place,
            offset: 0,
            extra: if extra_of(type_id) != THIN {
                frame_place + 8
            } else {
                NO_PLACE
            },
            type_id: type_id,
            path: 0,
            is_virtual: false,
        };
        let type_info = type_(type_id);
        let is_list = type_info.kind == TypeKind::Array || type_info.kind == TypeKind::Slice;
        if is_list {
            let one = type_part(type_id, INSIDE_TYPE);
            let length = if type_info.kind == TypeKind::Array {
                self.new_number(constant_number(type_part(type_id, ARRAY_COUNT)))
            } else {
                slot.extra
            };
            let index = self.new_number(0);
            let inside_answer_place = self.reserve_in_frame(1, 1);
            let next = self.new_label();
            let end = self.new_label();
            self.place_label(next);
            self.emit_instruction(Op::Less, 8, 0, inside_answer_place, index, length);
            self.jump_if_zero(inside_answer_place, end);
            let inside = self.element(&slot, one, index);
            self.drop_place(&inside);
            self.with_number(Op::Add, 0, index, index, 1);
            self.write_jump(next);
            self.place_label(end);
            return;
        }
        if is_box(type_info) {
            let inside = self.pointed_place(&slot, true);
            self.drop_place(&inside);
            self.free_box(&slot);
            return;
        }
        if has_drop(type_id) {
            self.call_drop(&slot);
        }
        if is_named(type_info, Def::Union) {
            return;
        }
        self.drop_parts(&slot);
    }

    // Moves of a pattern that matches: its variables are now the owners
    unsafe fn bind_pattern(&mut self, pattern: u32, place: &Slot) {
        self.is_binding = true;
        self.write_pattern(pattern, place, 0);
        self.is_binding = false;
    }
}
