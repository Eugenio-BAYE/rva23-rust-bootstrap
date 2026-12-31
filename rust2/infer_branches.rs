// Copyright (C) 2026 Eugenio BAYE

// Types of if, match and the loops: all the branches must have the same type

#[derive(Clone, Copy)]
struct AnyLoop {
    tree: u32,
    label: u32,
    // The values after break
    branches: Branches,
    has_break: bool,
}

static mut LOOPS: *mut AnyLoop = 0 as *mut AnyLoop;
static mut LOOPS_COUNT: usize = 0;

unsafe fn loop_with_number<'a>(number: usize) -> &'a mut AnyLoop {
    return &mut *LOOPS.add(number);
}

impl Body {
    unsafe fn infer_if_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let block = child(value_tree, IF_BLOCK);
        let other = child(value_tree, IF_ELSE);
        self.infer_value_as(tree(value_tree).first, primitive_type(K_BOOL));
        let was_lost = IS_LOST;
        let mut branches = new_branches(self.solid_want(wanted_type));
        IS_LOST = false;
        if !is_written(other) {
            self.infer_block_as(block, UNIT);
            IS_LOST = was_lost;
            return UNIT;
        }
        let block_type = self.infer_block(block, wanted_type);
        branches.add(block, block_type);
        let is_block_lost = IS_LOST;
        IS_LOST = false;
        let other_type = self.infer_value(other, wanted_type);
        branches.add(other, other_type);
        IS_LOST = was_lost || IS_LOST && is_block_lost;
        return branches.end();
    }

    // The wanted type if it is known, or 0
    unsafe fn solid_want(&self, wanted_type: u32) -> u32 {
        let wanted = resolve_wanted(wanted_type);
        let says_nothing = wanted == 0 || is_unknown(wanted) || wanted == NEVER;
        if says_nothing {
            return 0;
        }
        return wanted;
    }

    unsafe fn infer_match_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let matched = tree(value_tree).first;
        let first_arm = tree(matched).next;
        let matched_type = self.infer_value(matched, 0);
        let was_lost = IS_LOST;
        let mut branches = new_branches(self.solid_want(wanted_type));
        // All the patterns first, because each one can give the type
        let mut arm = first_arm;
        while arm != 0 {
            self.infer_pattern(tree(arm).first, matched_type, BY_VALUE);
            arm = tree(arm).next;
        }
        let mut are_all_lost = true;
        arm = first_arm;
        while arm != 0 {
            let condition = child(arm, ARM_CONDITION);
            if is_written(condition) {
                self.infer_value_as(condition, primitive_type(K_BOOL));
            }
            let arm_value = child(arm, ARM_VALUE);
            if is_written(arm_value) {
                IS_LOST = false;
                let hope = if wanted_type == 0 {
                    branches.result
                } else {
                    wanted_type
                };
                let arm_type = self.infer_value(arm_value, hope);
                branches.add(arm_value, arm_type);
                are_all_lost &= IS_LOST;
            }
            arm = tree(arm).next;
        }
        IS_LOST = was_lost || are_all_lost;
        return branches.end();
    }

    unsafe fn open_loop(&self, value_tree: u32, wanted_type: u32) {
        *loop_with_number(LOOPS_COUNT) = AnyLoop {
            tree: value_tree,
            label: tree(value_tree).value,
            branches: new_branches(self.solid_want(wanted_type)),
            has_break: false,
        };
        LOOPS_COUNT += 1;
    }

    unsafe fn close_loop(&self) -> AnyLoop {
        LOOPS_COUNT -= 1;
        return *loop_with_number(LOOPS_COUNT);
    }

    // The loop that break or continue is for. Without a label, it is never a block
    unsafe fn find_loop(&self, label: u32) -> usize {
        let mut i = LOOPS_COUNT;
        while i > 0 {
            i -= 1;
            let any_loop = loop_with_number(i);
            let is_wanted_loop = if label == 0 {
                tree(any_loop.tree).kind != Node::BlockValue
            } else {
                any_loop.label == label
            };
            if is_wanted_loop {
                return i;
            }
        }
        return 0;
    }

    unsafe fn while_type(&mut self, value_tree: u32) -> u32 {
        self.infer_value_as(tree(value_tree).first, primitive_type(K_BOOL));
        self.infer_loop_block(value_tree, child(value_tree, WHILE_BLOCK));
        return UNIT;
    }

    // The block of a while or of a for: it can run zero times, so the code after it is not lost
    unsafe fn infer_loop_block(&mut self, value_tree: u32, block: u32) {
        self.open_loop(value_tree, 0);
        let was_lost = IS_LOST;
        self.infer_block_as(block, UNIT);
        IS_LOST = was_lost;
        self.close_loop();
    }

    unsafe fn for_type(&mut self, value_tree: u32) -> u32 {
        let type_id = self.infer_value(child(value_tree, FOR_VALUE), 0);
        let iterator = name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0);
        let item = name_type(C_ITERATOR, b"Item", iterator, 0);
        self.infer_pattern(tree(value_tree).first, item, BY_VALUE);
        self.infer_loop_block(value_tree, child(value_tree, FOR_BLOCK));
        return UNIT;
    }

    unsafe fn loop_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        self.open_loop(value_tree, wanted_type);
        self.infer_block_as(tree(value_tree).first, UNIT);
        let own_loop = self.close_loop();
        IS_LOST = !own_loop.has_break;
        if !own_loop.has_break {
            return NEVER;
        }
        let mut branches = own_loop.branches;
        if branches.result == 0 {
            branches.result = UNIT;
        }
        return branches.end();
    }

    unsafe fn break_type(&mut self, value_tree: u32) -> u32 {
        let value = tree(value_tree).first;
        let own_loop = loop_with_number(self.find_loop(tree(value_tree).value));
        let mut type_id = UNIT;
        if is_written(value) {
            type_id = self.infer_value(value, own_loop.branches.result);
        }
        own_loop.has_break = true;
        own_loop.branches.add(value, type_id);
        return NEVER;
    }
}
