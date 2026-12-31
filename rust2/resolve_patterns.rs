// Copyright (C) 2026 Eugenio BAYE

// Find the variables and the constants of the patterns

// None is a name for the parser, but it is a path to a variant
unsafe fn make_constant_pattern(pattern: u32, meaning: u32) {
    let node = tree(pattern);
    let path = tree_from(Node::Path, pattern);
    let segment = tree_from(Node::Segment, pattern);
    tree(segment).value = node.value;
    add_child(segment, new_tree(Node::Nothing, node.start));
    add_child(path, segment);
    set_meaning(path, MEANS_DEFINITION, meaning, 0);
    node.kind = Node::PatternPath;
    node.first = path;
    node.last = path;
}

impl Resolver {
    // The variables of a pattern. first is the first visible name of the whole pattern: in
    // A(x) | B(x), there is one variable
    unsafe fn resolve_pattern(&mut self, pattern_tree: u32, first: usize) {
        match tree(pattern_tree).kind {
            Node::PatternName => self.resolve_pattern_name(pattern_tree, first),
            Node::PatternPath => {
                tree(pattern_tree).other = self.module;
                self.resolve_path(tree(pattern_tree).first, VALUES);
            }
            Node::PatternTupleStruct => {
                self.resolve_path(tree(pattern_tree).first, VALUES);
                let fields = tree(tree(pattern_tree).first).next;
                self.resolve_patterns(fields, first);
            }
            Node::PatternStruct => {
                self.resolve_path(tree(pattern_tree).first, TYPES);
                self.resolve_patterns(tree(tree(pattern_tree).first).next, first);
            }
            Node::PatternValue | Node::PatternRange => self.resolve_children(pattern_tree),
            _ => self.resolve_patterns(tree(pattern_tree).first, first),
        }
    }

    unsafe fn resolve_patterns(&mut self, one: u32, first: usize) {
        let mut current = one;
        while current != 0 {
            self.resolve_pattern(current, first);
            current = tree(current).next;
        }
    }

    // A new variable, a constant, or a variable that another part of a | b has already
    unsafe fn resolve_pattern_name(&mut self, pattern: u32, first: usize) {
        let node = tree(pattern);
        let inside = node.first;
        let name = node.value;
        let can_be_constant = node.flags & (FLAG_MUT | FLAG_REF) == 0 && !is_written(inside);
        if can_be_constant {
            let meaning = self.find_constant(name, node.token);
            if meaning != 0 {
                make_constant_pattern(pattern, meaning);
                return;
            }
        }
        let same_variable = self.find_variable_from(first, name, node.token);
        if same_variable != 0 {
            node.other = same_variable;
            self.resolve_pattern(inside, first);
            return;
        }
        node.other = pattern;
        add_visible_name(VisibleKind::Variable, name, node.token, pattern);
        self.resolve_pattern(inside, first);
    }

    // The same name in another part of a | b, 0 if there is none. first is the start of the
    // pattern
    unsafe fn find_variable_from(&self, first: usize, name: u32, token_id: u32) -> u32 {
        let context = token(token_id as usize).context;
        let mut i = first;
        while i < VISIBLE_NAMES_COUNT {
            let visible = visible_name(i);
            let is_same_variable = visible.kind == VisibleKind::Variable
                && visible.name == name
                && visible.context == context;
            if is_same_variable {
                return visible.tree;
            }
            i += 1;
        }
        return 0;
    }

    // In a pattern, a name can be a constant, or a struct or variant without fields
    unsafe fn find_constant(&self, name: u32, token_id: u32) -> u32 {
        let visible_number = self.find_visible_name(name, token_id, VALUES);
        let mut meaning: u32 = 0;
        let is_in_block =
            visible_number != 0 && visible_name(visible_number - 1).kind == VisibleKind::Block;
        if is_in_block {
            let block = visible_name(visible_number - 1).tree;
            meaning = bound_definition(find_binding(block, VALUES, name));
        } else {
            let steps = STEPS_COUNT;
            add_step(name, token_id);
            meaning = find_path(steps, STEPS_COUNT, self.module, VALUES, 0, false);
            STEPS_COUNT = steps;
        }
        if meaning == 0 {
            return 0;
        }
        let info = definition(meaning);
        let is_constant = info.kind == Def::Constant || info.kind == Def::Static;
        if is_constant {
            return meaning;
        }
        if info.kind != Def::Constructor {
            return 0;
        }
        let has_no_function = tree(variant_fields(info.tree)).flags & FLAG_PAREN == 0;
        if has_no_function {
            return meaning;
        }
        return 0;
    }
}
