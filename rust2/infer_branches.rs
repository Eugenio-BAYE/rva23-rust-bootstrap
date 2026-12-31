// Copyright (C) 2026 Eugenio BAYE

// Types of if, match and the loops: all the branches must have the same type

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

impl Body {
    unsafe fn infer_if_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let other = child(value_tree, IF_ELSE);
        self.infer_value_as(tree(value_tree).first, primitive_type(K_BOOL));
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
        };
        IS_LOST = false;
        if tree(other).kind == Node::Nothing {
            let type_id = self.infer_block(child(value_tree, IF_BLOCK), UNIT);
            self.become_type(child(value_tree, IF_BLOCK), type_id, UNIT);
            IS_LOST = before;
            return UNIT;
        }
        let one = self.infer_block(child(value_tree, IF_BLOCK), wanted_type);
        branches.add(child(value_tree, IF_BLOCK), one);
        let first = IS_LOST;
        IS_LOST = false;
        let two = self.infer_value(other, wanted_type);
        branches.add(other, two);
        IS_LOST = before || IS_LOST && first;
        return branches.end();
    }

    unsafe fn solid_want(&self, wanted_type: u32) -> u32 {
        if wanted_type == 0 {
            return 0;
        }
        let wanted = resolve_variable(wanted_type);
        let has_no_wish = is_unknown(wanted) || wanted == NEVER;
        return if has_no_wish { 0 } else { wanted };
    }

    unsafe fn infer_match_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let first = tree(value_tree).first;
        let type_id = self.infer_value(first, 0);
        let before = IS_LOST;
        let mut branches = Branches {
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
        };
        let mut all_lost = true;
        let mut arm = tree(first).next;
        // The patterns can give the type
        while arm != 0 {
            self.infer_pattern(tree(arm).first, type_id, BY_VALUE);
            arm = tree(arm).next;
        }
        arm = tree(first).next;
        while arm != 0 {
            let condition = child(arm, ARM_CONDITION);
            if tree(condition).kind != Node::Nothing {
                self.infer_value_as(condition, primitive_type(K_BOOL));
            }
            let body = child(arm, ARM_VALUE);
            if tree(body).kind != Node::Nothing {
                IS_LOST = false;
                let one = self.infer_value(
                    body,
                    if wanted_type == 0 {
                        branches.result
                    } else {
                        wanted_type
                    },
                );
                branches.add(body, one);
                if !IS_LOST {
                    all_lost = false;
                }
            }
            arm = tree(arm).next;
        }
        IS_LOST = before || all_lost;
        return branches.end();
    }

    unsafe fn open_loop(&self, value_tree: u32, wanted_type: u32) {
        *loop_with_number(LOOPS_COUNT) = AnyLoop {
            tree: value_tree,
            label: tree(value_tree).value,
            result: self.solid_want(wanted_type),
            cell: new_variable(ANY),
            has_break: false,
        };
        LOOPS_COUNT += 1;
    }

    unsafe fn close_loop(&self) -> AnyLoop {
        LOOPS_COUNT -= 1;
        let own_loop = loop_with_number(LOOPS_COUNT);
        return AnyLoop {
            tree: own_loop.tree,
            label: own_loop.label,
            result: own_loop.result,
            cell: own_loop.cell,
            has_break: own_loop.has_break,
        };
    }

    unsafe fn find_loop(&self, label: u32) -> usize {
        let mut i = LOOPS_COUNT;
        while i > 0 {
            i -= 1;
            let is_wanted_loop = label == 0
                && tree(loop_with_number(i).tree).kind != Node::BlockValue
                || label != 0 && loop_with_number(i).label == label;
            if is_wanted_loop {
                return i;
            }
        }
        return 0;
    }

    unsafe fn while_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        self.infer_value_as(node.first, primitive_type(K_BOOL));
        self.open_loop(value_tree, 0);
        let was_lost = IS_LOST;
        self.infer_block_as(child(value_tree, WHILE_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn for_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = self.infer_value(child(value_tree, FOR_VALUE), 0);
        let iterator = name_type(C_INTO_ITERATOR, b"IntoIter", type_id, 0);
        let item = name_type(C_ITERATOR, b"Item", iterator, 0);
        self.infer_pattern(node.first, item, BY_VALUE);
        self.open_loop(value_tree, 0);
        let was_lost = IS_LOST;
        self.infer_block_as(child(value_tree, FOR_BLOCK), UNIT);
        IS_LOST = was_lost;
        self.close_loop();
        return UNIT;
    }

    unsafe fn loop_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        self.open_loop(value_tree, wanted_type);
        self.infer_block_as(node.first, UNIT);
        let own_loop = self.close_loop();
        IS_LOST = !own_loop.has_break;
        if !own_loop.has_break {
            return NEVER;
        }
        let branches = Branches {
            result: if own_loop.result == 0 {
                UNIT
            } else {
                own_loop.result
            },
            cell: own_loop.cell,
        };
        return branches.end();
    }

    unsafe fn break_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let own_loop = self.find_loop(node.value);
        let has_value = tree(node.first).kind != Node::Nothing;
        let hope = loop_with_number(own_loop).result;
        let type_id = if has_value {
            self.infer_value(node.first, hope)
        } else {
            UNIT
        };
        loop_with_number(own_loop).has_break = true;
        let mut branches = Branches {
            result: loop_with_number(own_loop).result,
            cell: loop_with_number(own_loop).cell,
        };
        branches.add(node.first, type_id);
        loop_with_number(own_loop).result = branches.result;
        return NEVER;
    }
}
