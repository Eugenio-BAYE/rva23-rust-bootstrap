// Copyright (C) 2026 Eugenio BAYE

// The names that can be seen at a place of a function: variables, type parameters, items of blocks

#[derive(Clone, Copy, PartialEq)]
enum VisibleKind {
    Variable,
    TypeName,
    ConstantName,
    // Items of a block
    Block,
    // Start of an item: its inside does not see the variables outside
    Item,
}

// Names of the functions, from outside to inside
struct VisibleName {
    kind: VisibleKind,
    name: u32,
    context: u32,
    // For a block, its module
    tree: u32,
}

static mut VISIBLE_NAMES: *mut VisibleName = 0 as *mut VisibleName;
static mut VISIBLE_NAMES_COUNT: usize = 0;
// First one that can be seen
static mut VISIBLE_NAMES_START: usize = 0;

unsafe fn visible_name<'a>(number: usize) -> &'a mut VisibleName {
    return &mut *VISIBLE_NAMES.add(number);
}

// Does this one of VISIBLE_NAMES give a meaning to the name? A block gives all the names of its items
unsafe fn is_same_name(visible: &VisibleName, name: u32, context: u32, space: u32) -> bool {
    if visible.kind == VisibleKind::Item {
        return false;
    }
    if visible.kind == VisibleKind::Block {
        return find_binding(visible.tree, space, name) != 0;
    }
    let is_type = visible.kind == VisibleKind::TypeName;
    return visible.name == name
        && is_type == (space == TYPES)
        && visible.context == hidden_context(visible.kind, context);
}

// macro_rules only hides variables. macro hides all the names
unsafe fn hidden_context(kind: VisibleKind, context: u32) -> u32 {
    if kind == VisibleKind::Variable {
        return context;
    }
    return context_of_new_macro(context);
}

// The closest context around that is of a macro 2.0, which is written with the word macro. 0 if
// there is none
unsafe fn context_of_new_macro(context: u32) -> u32 {
    let mut outer = context;
    while outer != 0 {
        let context_info = context_with_number(outer);
        let macro_info = macro_with_number(context_info.macro_number);
        let is_new_macro = macro_info.tree != 0 && tree(macro_info.tree).kind == Node::Macro;
        if is_new_macro {
            return outer;
        }
        outer = context_info.parent;
    }
    return 0;
}

fn meaning_of_visible(visible: &VisibleName) -> u32 {
    if visible.kind == VisibleKind::Variable {
        return MEANS_VARIABLE;
    }
    return MEANS_PARAMETER;
}

unsafe fn add_visible_name(kind: VisibleKind, name: u32, token_id: u32, tree: u32) {
    let mut context: u32 = 0;
    if token_id != 0 {
        context = hidden_context(kind, token(token_id as usize).context);
    }
    *visible_name(VISIBLE_NAMES_COUNT) = VisibleName {
        kind,
        name,
        context,
        tree,
    };
    VISIBLE_NAMES_COUNT += 1;
}

impl Resolver {
    // The last name that can be seen from this context: its number + 1, or 0 if there is none
    unsafe fn find_visible_name_in(&self, name: u32, context: u32, space: u32) -> usize {
        let mut i = VISIBLE_NAMES_COUNT;
        let mut is_outside = false;
        while i > VISIBLE_NAMES_START {
            let visible = visible_name(i - 1);
            // An item does not see the variables and the parameters around it
            let is_visible = visible.kind == VisibleKind::Block || !is_outside;
            let is_found = is_visible && is_same_name(visible, name, context, space);
            if is_found {
                return i;
            }
            if visible.kind == VisibleKind::Item {
                is_outside = true;
            }
            i -= 1;
        }
        return 0;
    }

    // Find a name in the function, first in the macro that wrote it, then around the call of this
    // macro. The result is its number + 1, or 0
    unsafe fn find_visible_name(&self, name: u32, token_id: u32, space: u32) -> usize {
        let mut context = token(token_id as usize).context;
        loop {
            let found = self.find_visible_name_in(name, context, space);
            let is_finished = found != 0 || context == 0;
            if is_finished {
                return found;
            }
            context = context_with_number(context).parent;
        }
    }
}
