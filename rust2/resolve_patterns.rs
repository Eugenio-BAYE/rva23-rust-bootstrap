// Copyright (C) 2026 Eugenio BAYE

// Find the variables and the constants of the patterns

impl Resolver {
    // The variables of a pattern. first is the first rib of the whole pattern: in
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

    unsafe fn resolve_pattern_name(&mut self, pattern: u32, first: usize) {
        let node = tree(pattern);
        let inside = node.first;
        let name = node.value;
        let can_be_constant =
            node.flags & (FLAG_MUT | FLAG_REF) == 0 && tree(inside).kind == Node::Nothing;
        if can_be_constant {
            let meaning = self.find_constant(name, node.token);
            if meaning != 0 {
                let path = tree_from(Node::Path, pattern);
                let segment = tree_from(Node::Segment, pattern);
                tree(segment).value = name;
                add_child(segment, new_tree(Node::Nothing, node.start));
                add_child(path, segment);
                set_meaning(path, MEANS_DEFINITION, meaning, 0);
                node.kind = Node::PatternPath;
                node.first = path;
                node.last = path;
                return;
            }
        }
        // The same name in another part of a | b
        let context = token(node.token as usize).context;
        let mut i = first;
        while i < RIBS_COUNT {
            let rib_info = rib_with_number(i);
            let is_same_variable = rib_info.name == name
                && rib_info.context == context
                && rib_info.kind == RibKind::Variable;
            if is_same_variable {
                node.other = rib_info.tree;
                self.resolve_pattern(inside, first);
                return;
            }
            i += 1;
        }
        node.other = pattern;
        add_rib(RibKind::Variable, name, node.token, pattern);
        self.resolve_pattern(inside, first);
    }

    // In a pattern, a name can be a constant, or a struct or variant without fields
    unsafe fn find_constant(&self, name: u32, token_id: u32) -> u32 {
        let rib = self.find_rib(name, token_id, VALUES);
        let mut meaning: u32 = 0;
        let is_in_block = rib != 0 && rib_with_number(rib - 1).kind == RibKind::Block;
        if is_in_block {
            let enum_tree = rib_with_number(rib - 1).tree;
            meaning = bound_definition(find_binding(enum_tree, VALUES, name));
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
        return if has_no_function { meaning } else { 0 };
    }
}
