// Copyright (C) 2026 Eugenio BAYE

// Types of the blocks, and of the statements inside

impl Body {
    // The value at the end of a block
    unsafe fn last_value(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let value_type = self.infer_value(value_tree, wanted_type);
        let hope = self.solid_want(wanted_type);
        let type_id = self.wanted_if_possible(value_tree, value_type, hope);
        if resolve_variable(type_id) == NEVER {
            return self.lost_type();
        }
        return type_id;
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
        let module_around = self.module;
        let own_module = tree(block_tree).other;
        if own_module != 0 {
            self.module = own_module;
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
        self.module = module_around;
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

    // let pattern: written = value else { other };
    unsafe fn infer_let(&mut self, statement: u32) {
        let written = child(statement, LET_TYPE);
        let value_tree = child(statement, LET_VALUE);
        let other = child(statement, LET_ELSE);
        let mut type_id: u32 = 0;
        if is_written(written) {
            type_id = self.type_in(written);
            if is_written(value_tree) {
                self.infer_value_as(value_tree, type_id);
            }
        } else if is_written(value_tree) {
            type_id = self.infer_value(value_tree, 0);
        } else {
            type_id = new_variable(ANY);
        }
        let was_lost = IS_LOST;
        if is_written(other) {
            self.infer_block(other, NEVER);
        }
        IS_LOST = was_lost;
        if resolve_variable(type_id) == NEVER {
            type_id = NEVER;
        }
        self.infer_pattern(tree(statement).first, type_id, BY_VALUE);
    }

    unsafe fn block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let block = tree(value_tree).first;
        let has_label = tree(value_tree).value != 0;
        if !has_label {
            return self.infer_block(block, wanted_type);
        }
        // break can leave a block with a label, like a loop
        self.open_loop(value_tree, wanted_type);
        let type_id = self.infer_block(block, wanted_type);
        let own_loop = self.close_loop();
        if !own_loop.has_break {
            return type_id;
        }
        let mut branches = own_loop.branches;
        branches.add(block, type_id);
        return branches.end();
    }

    // Without a written type, each a? says it: in try { a?; 1 }, if a is an Option<u8>, the
    // block is an Option<i32>
    unsafe fn try_block_type(&mut self, value_tree: u32, wanted_type: u32) -> u32 {
        let block = tree(value_tree).first;
        let written = tree(block).next;
        let result_around = self.result;
        let output_around = self.try_output;
        self.try_output = 0;
        if is_written(written) {
            self.result = self.type_in(written);
        } else {
            self.result = wanted_type;
            if wanted_type == 0 {
                self.result = new_variable(ANY);
            }
            self.try_output = new_variable(ANY);
        }
        let output = self.try_output;
        let type_id = self.infer_block(block, 0);
        if output != 0 {
            make_types_equal(output, type_id);
        }
        let block_type = self.result;
        make_types_equal(name_type(C_TRY, b"Output", block_type, 0), type_id);
        self.result = result_around;
        self.try_output = output_around;
        return block_type;
    }

    // value?: the function, or the try block around, can end with the residual of the value, like
    // Err(e) or None
    unsafe fn try_type(&mut self, value_tree: u32) -> u32 {
        let type_id = known_after_work(self.infer_value(tree(value_tree).first, 0));
        let residual = name_type(C_TRY, b"Residual", type_id, 0);
        if self.try_output != 0 {
            let block_type = name_type(C_RESIDUAL, b"TryType", residual, self.try_output);
            make_types_equal(self.result, block_type);
        }
        if self.result != 0 {
            wait(
                trait_use_of(CORE[C_FROM_RESIDUAL], self.result, residual),
                0,
            );
        }
        return name_type(C_TRY, b"Output", type_id, 0);
    }

    // do yeet a: the function, or the try block around, ends with from_residual(Yeet(a))
    unsafe fn yeet_type(&mut self, value_tree: u32) -> u32 {
        let inside = tree(value_tree).first;
        let mut type_id = UNIT;
        if is_written(inside) {
            type_id = self.infer_value(inside, 0);
        }
        let residual = type_of(TypeKind::Named, CORE[C_YEET], type_id);
        wait(
            trait_use_of(CORE[C_FROM_RESIDUAL], self.result, residual),
            0,
        );
        return NEVER;
    }

    unsafe fn return_type(&mut self, value_tree: u32) -> u32 {
        let returned = tree(value_tree).first;
        if is_written(returned) {
            self.infer_value_as(returned, self.result);
        } else if self.result != 0 {
            make_types_equal(self.result, UNIT);
        }
        return NEVER;
    }
}
