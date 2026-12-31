// Copyright (C) 2026 Eugenio BAYE

// Types of the blocks, and of the statements inside

impl Body {
    // The value at the end of a block
    unsafe fn last_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let mut result = self.infer_value(value_tree, wanted_type);
        let hope = self.solid_want(wanted_type);
        let before = TRAIL_COUNT;
        if hope != 0 {
            if can_become(result, hope) {
                note_wanted_type(value_tree, result, hope);
                result = hope;
            } else {
                go_back(before);
            }
        }
        if resolve_variable(result) == NEVER {
            result = self.lost_type();
        }
        return result;
    }

    unsafe fn infer_statement(&mut self, statement: u32) {
        match tree(statement).kind {
            Node::Let => self.infer_let(statement),
            Node::StatementSemicolon => {
                self.infer_value(tree(statement).first, 0);
            }
            Node::StatementValue => self.infer_value_as(tree(statement).first, UNIT),
            _ => {}
        }
    }

    unsafe fn infer_block(&mut self, block_tree: u32, wanted_type: u32) -> u32 {
        let module = self.module;
        if tree(block_tree).other != 0 {
            self.module = tree(block_tree).other;
        }
        let was_lost = IS_LOST;
        IS_LOST = false;
        let mut result = UNIT;
        let mut has_value = false;
        let mut statement = tree(block_tree).first;
        while statement != 0 {
            result = UNIT;
            has_value = tree(statement).kind == Node::StatementValue && self.is_last(statement);
            if has_value {
                result = self.last_value(tree(statement).first, wanted_type);
            } else {
                self.infer_statement(statement);
            }
            statement = tree(statement).next;
        }
        let never_ends = !has_value && IS_LOST;
        if never_ends {
            result = NEVER;
        }
        IS_LOST = IS_LOST || was_lost;
        self.module = module;
        return self.save(block_tree, result);
    }

    // Type of { return }: the one that the code around needs
    unsafe fn lost_type(&self) -> u32 {
        let variable = new_variable(ANY);
        set_kind_of_variable(type_(variable).subject, LOST);
        return variable;
    }

    // An item or a ; after a value does not change it
    unsafe fn is_last(&self, statement: u32) -> bool {
        let mut next = tree(statement).next;
        while next != 0 {
            let kind = tree(next).kind;
            let is_value =
                kind != Node::StatementItem && kind != Node::Items && kind != Node::Nothing;
            if is_value {
                return false;
            }
            next = tree(next).next;
        }
        return true;
    }

    unsafe fn infer_block_as(&mut self, block: u32, wanted_type: u32) {
        let type_id = self.infer_block(block, wanted_type);
        self.become_type(block, type_id, wanted_type);
    }

    unsafe fn infer_let(&mut self, statement: u32) {
        let written = child(statement, LET_TYPE);
        let value_tree = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mut type_id: u32 = 0;
        if tree(written).kind != Node::Nothing {
            type_id = self.type_in(written);
            if tree(value_tree).kind != Node::Nothing {
                self.infer_value_as(value_tree, type_id);
            }
        } else if tree(value_tree).kind != Node::Nothing {
            type_id = self.infer_value(value_tree, 0);
        } else {
            type_id = new_variable(ANY);
        }
        let was_lost = IS_LOST;
        if tree(other).kind != Node::Nothing {
            self.infer_block(other, NEVER);
        }
        IS_LOST = was_lost;
        self.infer_pattern(
            tree(statement).first,
            if resolve_variable(type_id) == NEVER {
                NEVER
            } else {
                type_id
            },
            BY_VALUE,
        );
    }

    unsafe fn block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        if node.value == 0 {
            return self.infer_block(node.first, wanted_type);
        }
        self.open_loop(value_tree, wanted_type);
        let type_id = self.infer_block(node.first, wanted_type);
        let own_loop = self.close_loop();
        if !own_loop.has_break {
            return type_id;
        }
        let mut branches = Branches {
            result: own_loop.result,
            cell: own_loop.cell,
        };
        branches.add(node.first, type_id);
        return branches.end();
    }

    // Without a written type, each a? says it: in try { a?; 1 }, if a is an Option<u8>, the
    // block is an Option<i32>
    unsafe fn try_block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let node = tree(value_tree);
        let written = tree(node.first).next;
        let has_type = tree(written).kind != Node::Nothing;
        let result = self.result;
        let try_output = self.try_output;
        self.result = if has_type {
            self.type_in(written)
        } else if wanted_type == 0 {
            new_variable(ANY)
        } else {
            wanted_type
        };
        self.try_output = if has_type { 0 } else { new_variable(ANY) };
        let output = self.try_output;
        let type_id = self.infer_block(node.first, 0);
        if output != 0 {
            make_types_equal(output, type_id);
        }
        make_types_equal(name_type(C_TRY, b"Output", self.result, 0), type_id);
        let answer = self.result;
        self.result = result;
        self.try_output = try_output;
        return answer;
    }

    unsafe fn try_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        let type_id = known_after_work(self.infer_value(node.first, 0));
        let residual = name_type(C_TRY, b"Residual", type_id, 0);
        if self.try_output != 0 {
            let block_type = name_type(C_RESIDUAL, b"TryType", residual, self.try_output);
            make_types_equal(self.result, block_type);
        }
        if self.result != 0 {
            wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        }
        return name_type(C_TRY, b"Output", type_id, 0);
    }

    // do yeet a: the function, or the try block around, ends with from_residual(Yeet(a))
    unsafe fn yeet_type(&mut self, value_tree: u32) -> u32 {
        let inside = tree(value_tree).first;
        let type_id = if tree(inside).kind == Node::Nothing {
            UNIT
        } else {
            self.infer_value(inside, 0)
        };
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        wait(use_of(CORE[C_FROM_RESIDUAL], self.result, residual), 0);
        return NEVER;
    }

    unsafe fn return_type(&mut self, value_tree: u32) -> u32 {
        let node = tree(value_tree);
        if tree(node.first).kind == Node::Nothing {
            if self.result != 0 {
                make_types_equal(self.result, UNIT);
            }
        } else {
            self.infer_value_as(node.first, self.result);
        }
        return NEVER;
    }
}
