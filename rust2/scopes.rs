// Copyright (C) 2026 Eugenio BAYE

// The values to drop at the end of each scope, like a block or a statement

const NO_MARK: usize = 0xffffffffffffffff;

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
#[derive(Clone, Copy)]
struct Owned {
    path: u32,
    depth: u32,
    is_address: bool,
    frame_place: u32,
    offset: u32,
    type_id: u32,
    role: Role,
}

// By tree: 0 not known, 1 no, 2 yes
static mut CAN_LEAVE: *mut u8 = 0 as *mut u8;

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
        _ => return one_of_them_can_leave(tree(tree_id).first),
    }
}

unsafe fn one_of_them_can_leave(first: u32) -> bool {
    let mut current = first;
    while current != 0 {
        if can_leave(current) {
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
    unsafe fn owned_with_number(&self, number: usize) -> &mut Owned {
        return &mut *self.owned.add(number);
    }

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
        if self.path_with_number(path).flag == 0 {
            self.add_flag(path);
        }
        self.reset_flags(path);
        *self.owned_with_number(self.owned_count) = Owned {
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
        let owned_value = self.owned_with_number(i);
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
        if depths.variables > depths.temporaries {
            return depths.variables;
        }
        return depths.temporaries;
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
                if self.owned_with_number(i).depth == depth {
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
        let mut new_number = start;
        while i < self.owned_count {
            let kept_value = *self.owned.add(i);
            *self.owned_with_number(new_number) = kept_value;
            i += 1;
            new_number += 1;
        }
        self.owned_count = new_number;
    }

    // Drop the temporary values after mark, but not the variables
    unsafe fn end_temporary(&mut self, mark: usize) {
        let mut i = self.owned_count;
        while i > mark {
            i -= 1;
            if self.owned_with_number(i).role == Role::Temporary {
                self.drop_owned(i);
                self.forget_owned(i, i + 1);
            }
        }
    }

    // The values after mark that would live as long as a let around end with the statement
    unsafe fn end_with_statement(&mut self, mark: usize) {
        let mut i = mark;
        while i < self.owned_count {
            let owned = self.owned_with_number(i);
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
            if self.owned_with_number(i).role != Role::Extended {
                self.drop_owned(i);
                self.forget_owned(i, i + 1);
            }
        }
    }

    // The code comes here without the values after mark: nothing to drop
    unsafe fn mark_as_absent(&mut self, mark: usize) {
        let mut i = mark;
        while i < self.owned_count {
            let path = self.owned_with_number(i).path;
            let flag = self.path_with_number(path).flag;
            self.write_number_at(flag, MOVED, 1);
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
        self.top = top;
        if self.kept_top > top {
            self.top = self.kept_top;
        }
    }

    // The part value_tree of a value is ready at this place. The trees from next are
    // computed after it
    unsafe fn drop_part_with_scope(&mut self, value_tree: u32, frame_place: u32, next: u32) {
        let type_id = self.type_after_changes(value_tree);
        let must_own = needs_drop(type_id) && one_of_them_can_leave(next);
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
            if self.owned_with_number(i).role == Role::Part {
                self.forget_owned(i, i + 1);
            }
        }
    }
}
