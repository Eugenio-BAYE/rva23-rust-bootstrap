// Copyright (C) 2026 Eugenio BAYE

// Find what each path means. The result is in the tree of the Path: value is a
// Meaning, other is its number, and rest is the count of names at the end that
// depend on a type, like new in Vec::new
//
// The same name can mean many things: in "let a = 1; { let a = 2; f(a) }", the a of the
// call is the second one. The names that can be seen at a place of a function are in a
// list, VISIBLE_NAMES, and the search starts from the last one. A name that is not there is
// searched in the module, then in the crates

// They are not an enum because they are in the value of a tree
const MEANS_NOTHING: u32 = 0;
// other is a definition
const MEANS_DEFINITION: u32 = 1;
// other is the PatternName of the variable, or the SelfParameter
const MEANS_VARIABLE: u32 = 2;
// other is the TypeParameter or the ConstParameter
const MEANS_PARAMETER: u32 = 3;
// Self: other is the Impl or the Trait, or a struct, union or enum
const MEANS_SELF: u32 = 4;

// use a::u8 can hide the type u8: choose the type if the module a::u8 does not have the
// next name of the path
unsafe fn module_or_primitive(module: u32, first: u32, rest: u32, space: u32) -> u32 {
    let name = tree(first).value;
    let is_primitive_name = name >= K_BOOL && name <= K_F128;
    let is_also_primitive = is_primitive_name && definition(module).kind == Def::Module;
    if !is_also_primitive {
        return module;
    }
    let type_number = PRIMITIVES[(name - K_BOOL) as usize];
    if rest == 0 {
        return type_number;
    }
    let second = tree(tree(first).next).value;
    let second_space = if rest == 1 { space } else { TYPES };
    let has_second = find_binding(module, second_space, second) != 0;
    if has_second {
        return module;
    }
    return type_number;
}

// How many names a path has after this one
unsafe fn segments_after(segment: u32) -> u32 {
    let mut count: u32 = 0;
    let mut after = tree(segment).next;
    while after != 0 {
        count += 1;
        after = tree(after).next;
    }
    return count;
}

struct Resolver {
    module: u32,
    // Impl, Trait or type around, 0 if there is none
    self_tree: u32,
}

unsafe fn set_meaning(path: u32, meaning: u32, other: u32, rest: u32) {
    tree(path).value = meaning;
    tree(path).other = other;
    tree(path).rest = rest;
}

unsafe fn tree_fail(tree_id: u32, message: &[u8]) {
    let token_info = token(tree(tree_id).token as usize);
    if token_info.context == 0 {
        fail_at(token_info.file, token_info.start as usize, message);
    }
    call_fail(context_with_number(token_info.context).call, message);
}

// If the whole path means a definition of this kind
unsafe fn is_path_to(path: &Tree, kind: Def) -> bool {
    return path.kind == Node::Path
        && path.value == MEANS_DEFINITION
        && path.rest == 0
        && definition(path.other).kind == kind;
}

unsafe fn is_variable_path(path: &Tree) -> bool {
    return path.kind == Node::Path && path.value == MEANS_VARIABLE;
}

unsafe fn is_parameter_path(path: &Tree) -> bool {
    return path.kind == Node::Path && path.value == MEANS_PARAMETER && path.rest == 0;
}

// If names can be directly inside, like in Enum::Variant
fn has_names(kind: Def) -> bool {
    return kind == Def::Module || kind == Def::Enum || kind == Def::Trait;
}

// Follow the names after last, as long as they are names of a module, a type or a trait. rest is
// their number
unsafe fn follow_names(
    path: u32,
    first_meaning: u32,
    first: u32,
    all_rest: u32,
    space: u32,
) -> bool {
    let mut meaning = first_meaning;
    let mut last = first;
    let mut rest = all_rest;
    while rest > 0 {
        let next = tree(last).next;
        let word = tree(next).value;
        let kind = definition(meaning).kind;
        if word == K_SUPER {
            let parent = definition(real_module(meaning)).parent;
            meaning = real_module(parent);
        } else if has_names(kind) {
            let name_space = if rest == 1 { space } else { TYPES };
            let binding = find_binding(meaning, name_space, word);
            let is_missing_in_module = binding == 0 && kind == Def::Module;
            if is_missing_in_module {
                return false;
            }
            if binding == 0 {
                break;
            }
            meaning = bound_definition(binding);
        } else {
            break;
        }
        last = next;
        rest -= 1;
    }
    set_meaning(path, MEANS_DEFINITION, meaning, rest);
    return true;
}

impl Resolver {
    /// Finds what a path means, for a type or for a value (`space`). False if it means nothing.
    ///
    /// For `Vec::new`, `Vec` is not a name of the function, so it is searched from the module: it
    /// is a struct. `new` is not a name inside a struct, so `rest` is 1: the types will find it.
    unsafe fn find_meaning(&self, path: u32, space: u32) -> bool {
        let first = tree(path).first;
        let name = tree(first).value;
        let rest = segments_after(first);
        if name == K_SELF_TYPE {
            set_meaning(path, MEANS_SELF, self.self_tree, rest);
            return self.self_tree != 0;
        }
        let first_space = if rest == 0 { space } else { TYPES };
        let mut meaning: u32 = 0;
        if self.can_be_local(path) {
            let visible_number = self.find_visible_name(name, tree(first).token, first_space);
            if visible_number != 0 {
                let visible = visible_name(visible_number - 1);
                if visible.kind != VisibleKind::Block {
                    set_meaning(path, meaning_of_visible(visible), visible.tree, rest);
                    return true;
                }
                meaning = bound_definition(find_binding(visible.tree, first_space, name));
            }
        }
        if meaning == 0 {
            meaning = self.find_first_name(path, first_space);
        }
        if meaning == 0 {
            return false;
        }
        let is_global = tree(path).flags & FLAG_GLOBAL != 0;
        if !is_global {
            meaning = module_or_primitive(meaning, first, rest, space);
        }
        return follow_names(path, meaning, first, rest, space);
    }

    // If the first name of a path can be a name of the function
    unsafe fn can_be_local(&self, path: u32) -> bool {
        let is_global = tree(path).flags & FLAG_GLOBAL != 0;
        if is_global {
            return false;
        }
        let first = tree(path).first;
        let is_alone = tree(first).next == 0;
        return match tree(first).value {
            K_CRATE | K_SUPER | K_DOLLAR_CRATE => false,
            // self is a parameter, but self::name starts at the module
            K_SELF => is_alone,
            _ => true,
        };
    }

    // Find the first name of a path, or :: and the first name, from the module. 0 if it is nothing
    unsafe fn find_first_name(&self, path: u32, space: u32) -> u32 {
        let first = tree(path).first;
        let steps = STEPS_COUNT;
        if tree(path).flags & FLAG_GLOBAL != 0 {
            add_step(0, tree(path).token);
        }
        add_step(tree(first).value, tree(first).token);
        let meaning = find_path(steps, STEPS_COUNT, self.module, space, 0, false);
        STEPS_COUNT = steps;
        return meaning;
    }

    unsafe fn fail_path(&self, path: u32) {
        let last_segment = tree(path).last;
        write(2, tree_name(last_segment));
        write(2, b": ");
        tree_fail(path, b"unknown name");
    }

    // A Path or a QualifiedPath, with the types that are inside
    unsafe fn resolve_path(&mut self, path_tree: u32, space: u32) {
        if tree(path_tree).kind == Node::QualifiedPath {
            self.resolve_qualified_path(path_tree, space);
            return;
        }
        self.resolve_arguments(path_tree);
        if !self.find_meaning(path_tree, space) {
            self.fail_path(path_tree);
        }
    }

    // <Type as Trait>::name: the first names of the path are the trait
    unsafe fn resolve_qualified_path(&mut self, qualified: u32, space: u32) {
        self.resolve_tree(tree(qualified).first);
        let path = tree(qualified).last;
        let trait_names_count = tree(qualified).value;
        self.resolve_arguments(path);
        if trait_names_count == 0 {
            // <Type>::name
            set_meaning(path, MEANS_NOTHING, 0, 1);
            return;
        }
        let last_of_trait = child(path, trait_names_count - 1);
        let after = tree(last_of_trait).next;
        let mut rest = segments_after(last_of_trait);
        // Cut the path for a moment, to find only the trait
        tree(last_of_trait).next = 0;
        if !self.find_meaning(path, TYPES) {
            self.fail_path(path);
        }
        tree(last_of_trait).next = after;
        let is_trait_found = tree(path).value == MEANS_DEFINITION && after != 0;
        if is_trait_found {
            let after_space = if rest == 1 { space } else { TYPES };
            let binding = find_binding(tree(path).other, after_space, tree(after).value);
            if binding != 0 {
                tree(path).other = bound_definition(binding);
                rest -= 1;
            }
        }
        tree(path).rest = rest;
        tree(path).start = tree(qualified).start;
    }

    unsafe fn resolve_arguments(&mut self, path: u32) {
        let mut segment = tree(path).first;
        while segment != 0 {
            self.resolve_children(segment);
            segment = tree(segment).next;
        }
    }

    unsafe fn resolve_children(&mut self, tree_id: u32) {
        let mut current = tree(tree_id).first;
        while current != 0 {
            self.resolve_tree(current);
            current = tree(current).next;
        }
    }

    // <T, const N: usize>: the parameters can be seen in all of the list
    unsafe fn resolve_generics(&mut self, list: u32) {
        let mut current = tree(list).first;
        while current != 0 {
            let kind = tree(current).kind;
            if kind == Node::TypeParameter {
                let name_token = tree(current).token;
                add_visible_name(
                    VisibleKind::TypeName,
                    tree(current).value,
                    name_token,
                    current,
                );
            }
            if kind == Node::ConstParameter {
                // The name is after const
                let name_token = tree(current).token + 1;
                add_visible_name(
                    VisibleKind::ConstantName,
                    tree(current).value,
                    name_token,
                    current,
                );
            }
            current = tree(current).next;
        }
        self.resolve_children(list);
    }

    unsafe fn resolve_block(&mut self, block_tree: u32) {
        tree(block_tree).rest = self.module;
        let names_count = VISIBLE_NAMES_COUNT;
        let module = self.module;
        if tree(block_tree).other != 0 {
            self.module = tree(block_tree).other;
            add_visible_name(VisibleKind::Block, 0, 0, self.module);
        }
        self.resolve_children(block_tree);
        self.module = module;
        VISIBLE_NAMES_COUNT = names_count;
    }

    unsafe fn resolve_item(&mut self, item_tree: u32) {
        let names_count = VISIBLE_NAMES_COUNT;
        let outside = self.self_tree;
        add_visible_name(VisibleKind::Item, 0, 0, 0);
        match tree(item_tree).kind {
            Node::Struct | Node::Union | Node::Enum => {
                self.self_tree = item_tree;
                self.resolve_item_children(item_tree);
            }
            Node::Impl | Node::Trait => {
                self.self_tree = item_tree;
                self.resolve_generics(child(item_tree, ITEM_GENERICS));
                let mut current = child(item_tree, AFTER_GENERICS);
                while current != 0 {
                    self.resolve_member(current);
                    current = tree(current).next;
                }
            }
            Node::Module => {
                // A module in a function does not see the function
                let start = VISIBLE_NAMES_START;
                VISIBLE_NAMES_START = VISIBLE_NAMES_COUNT;
                let binding = find_binding(self.module, TYPES, tree(item_tree).value);
                resolve_items(tree(item_tree).first, bound_definition(binding));
                VISIBLE_NAMES_START = start;
            }
            Node::Use | Node::ExternCrate | Node::MacroRules | Node::Macro => {}
            _ => {
                self.self_tree = 0;
                self.resolve_item_children(item_tree);
            }
        }
        self.self_tree = outside;
        VISIBLE_NAMES_COUNT = names_count;
    }

    // An item of an impl, a trait or an extern block
    unsafe fn resolve_member(&mut self, item: u32) {
        let kind = tree(item).kind;
        if kind == Node::Items {
            let mut current = tree(item).first;
            while current != 0 {
                self.resolve_member(current);
                current = tree(current).next;
            }
        } else if is_item(kind) {
            let names_count = VISIBLE_NAMES_COUNT;
            self.resolve_item_children(item);
            VISIBLE_NAMES_COUNT = names_count;
        } else {
            self.resolve_tree(item);
        }
    }

    unsafe fn resolve_item_children(&mut self, item_tree: u32) {
        let is_constant_item =
            tree(item_tree).kind == Node::Constant || tree(item_tree).kind == Node::Static;
        if is_constant_item {
            tree(item_tree).other = self.module;
        }
        let mut current = tree(item_tree).first;
        while current != 0 {
            let kind = tree(current).kind;
            if kind == Node::Generics {
                self.resolve_generics(current);
            } else if kind != Node::Visibility {
                self.resolve_member(current);
            }
            current = tree(current).next;
        }
    }

    // Find the meaning of the paths in a tree. The names that a block adds are lost at its
    // end
    unsafe fn resolve_tree(&mut self, tree_id: u32) {
        let kind = tree(tree_id).kind;
        if is_item(kind) {
            self.resolve_item(tree_id);
            return;
        }
        let names_count = VISIBLE_NAMES_COUNT;
        let first = tree(tree_id).first;
        match kind {
            Node::ValuePath => {
                tree(tree_id).other = self.module;
                self.resolve_path(first, VALUES);
            }
            Node::Field | Node::MethodCall => {
                tree(tree_id).other = self.module;
                self.resolve_children(tree_id);
            }
            Node::TypePath => self.resolve_type_path(tree_id),
            Node::StructValue => {
                self.resolve_path(first, TYPES);
                let mut current = tree(first).next;
                while current != 0 {
                    self.resolve_tree(current);
                    current = tree(current).next;
                }
            }
            Node::TraitName => self.resolve_path(first, TYPES),
            Node::Visibility | Node::Nothing | Node::Lifetime | Node::UseBound => {}
            Node::TraitBound => {
                self.resolve_generics(first);
                self.resolve_path(tree(first).next, TYPES);
                VISIBLE_NAMES_COUNT = names_count;
            }
            Node::Generics => self.resolve_generics(tree_id),
            Node::Predicate
            | Node::TypeFunction
            | Node::TypeBinder
            | Node::While
            | Node::Match
            | Node::Closure => {
                self.resolve_children(tree_id);
                VISIBLE_NAMES_COUNT = names_count;
            }
            Node::Block => self.resolve_block(tree_id),
            Node::Let => {
                // The value does not see the new variables
                self.resolve_tree(child(tree_id, LET_TYPE));
                self.resolve_tree(child(tree_id, LET_VALUE));
                self.resolve_tree(child(tree_id, LET_ELSE));
                self.resolve_pattern(first, VISIBLE_NAMES_COUNT);
            }
            Node::LetCondition => {
                self.resolve_tree(child(tree_id, LET_CONDITION_VALUE));
                self.resolve_pattern(first, VISIBLE_NAMES_COUNT);
            }
            Node::If => {
                self.resolve_tree(first);
                self.resolve_tree(child(tree_id, IF_BLOCK));
                VISIBLE_NAMES_COUNT = names_count;
                self.resolve_tree(child(tree_id, IF_ELSE));
            }
            Node::For => {
                self.resolve_tree(child(tree_id, FOR_VALUE));
                self.resolve_pattern(first, VISIBLE_NAMES_COUNT);
                self.resolve_tree(child(tree_id, FOR_BLOCK));
                VISIBLE_NAMES_COUNT = names_count;
            }
            Node::Arm => {
                self.resolve_pattern(first, VISIBLE_NAMES_COUNT);
                self.resolve_tree(child(tree_id, ARM_CONDITION));
                self.resolve_tree(child(tree_id, ARM_VALUE));
                VISIBLE_NAMES_COUNT = names_count;
            }
            Node::Parameters => self.resolve_parameters(tree_id),
            Node::SelfParameter => {
                self.resolve_children(tree_id);
                add_visible_name(VisibleKind::Variable, K_SELF, self_token(tree_id), tree_id);
            }
            Node::TypePattern => {
                self.resolve_tree(first);
                self.resolve_pattern(child(tree_id, TYPE_PATTERN), VISIBLE_NAMES_COUNT);
                VISIBLE_NAMES_COUNT = names_count;
            }
            Node::FormatArguments => self.resolve_format(tree_id),
            _ => self.resolve_children(tree_id),
        }
    }

    unsafe fn resolve_parameters(&mut self, tree_id: u32) {
        let first = VISIBLE_NAMES_COUNT;
        let mut parameter = tree(tree_id).first;
        while parameter != 0 {
            if tree(parameter).kind == Node::Parameter {
                self.resolve_tree(child(parameter, PARAMETER_TYPE));
                self.resolve_pattern(tree(parameter).first, first);
            } else {
                // SelfParameter, or a type for Fn(A, B)
                self.resolve_tree(parameter);
            }
            parameter = tree(parameter).next;
        }
    }

    unsafe fn resolve_type_path(&mut self, tree_id: u32) {
        let path = tree(tree_id).first;
        if tree(path).kind != Node::Path {
            self.resolve_path(path, TYPES);
            return;
        }
        self.resolve_arguments(path);
        if self.find_meaning(path, TYPES) {
            return;
        }
        // In A<N>, N can be a constant
        if !self.find_meaning(path, VALUES) {
            self.fail_path(path);
        }
        tree(tree_id).kind = Node::ValuePath;
    }
}

// The token self of a parameter like &mut self
unsafe fn self_token(tree_id: u32) -> u32 {
    let mut number = tree(tree_id).token;
    while token(number as usize).kind != TokenKind::Name || token(number as usize).value != K_SELF {
        number += 1;
    }
    return number;
}

unsafe fn resolve_items(first: u32, module: u32) {
    let mut item = first;
    while item != 0 {
        if tree(item).kind == Node::Items {
            resolve_items(tree(item).first, module);
        } else {
            let mut resolver = Resolver {
                module,
                self_tree: 0,
            };
            resolver.resolve_tree(item);
        }
        item = tree(item).next;
    }
}

// Find the meaning of all the paths of a crate, also in what the derives gave
unsafe fn resolve_crate(crate_number: u32) {
    let root = crate_(crate_number).root;
    let first_item = tree(definition(root).tree).first;
    resolve_items(first_item, root);
    number_items(definition(root).tree, 0, 0);
    let mut i: usize = 0;
    while i < DERIVED_COUNT {
        let derived = &*DERIVED.add(i);
        resolve_items(tree(derived.item).first, derived.module);
        number_items(derived.item, 0, 0);
        i += 1;
    }
    DERIVED_COUNT = 0;
    find_definers(crate_(crate_number).trees + 1);
}
