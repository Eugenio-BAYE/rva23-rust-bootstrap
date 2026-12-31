// Copyright (C) 2026 Eugenio BAYE

// The names that can be seen at a place of a function: variables, type parameters, items of blocks

#[derive(Clone, Copy, PartialEq)]
enum RibKind {
    Variable,
    TypeName,
    ConstantName,
    // Items of a block
    Block,
    // Start of an item: its inside does not see the variables outside
    Item,
}

// Names of the functions, from outside to inside
struct Rib {
    kind: RibKind,
    name: u32,
    context: u32,
    tree: u32,
}

static mut RIBS: *mut Rib = 0 as *mut Rib;
static mut RIBS_COUNT: usize = 0;
// First one that can be seen
static mut RIBS_START: usize = 0;

unsafe fn rib_with_number<'a>(number: usize) -> &'a mut Rib {
    return &mut *RIBS.add(number);
}

// If this rib gives a meaning to the name. A block gives all the names of its items
unsafe fn is_name_of_rib(rib: &Rib, name: u32, context: u32, space: u32) -> bool {
    if rib.kind == RibKind::Item {
        return false;
    }
    if rib.kind == RibKind::Block {
        return find_binding(rib.tree, space, name) != 0;
    }
    let is_type = rib.kind == RibKind::TypeName;
    return rib.name == name
        && is_type == (space == TYPES)
        && rib.context == hidden_context(rib.kind, context);
}

// macro_rules only hides variables. macro hides all the names
unsafe fn hidden_context(kind: RibKind, context: u32) -> u32 {
    if kind == RibKind::Variable {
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
        let macro_info = macro_with_number(context_info.code);
        let is_new_macro = macro_info.tree != 0 && tree(macro_info.tree).kind == Node::Macro;
        if is_new_macro {
            return outer;
        }
        outer = context_info.parent;
    }
    return 0;
}

fn meaning_of_rib(rib: &Rib) -> u32 {
    if rib.kind == RibKind::Variable {
        return MEANS_VARIABLE;
    }
    return MEANS_PARAMETER;
}

unsafe fn add_rib(kind: RibKind, name: u32, token_id: u32, tree: u32) {
    let mut context: u32 = 0;
    if token_id != 0 {
        context = hidden_context(kind, token(token_id as usize).context);
    }
    *rib_with_number(RIBS_COUNT) = Rib {
        kind,
        name,
        context,
        tree,
    };
    RIBS_COUNT += 1;
}

impl Resolver {
    // The last name that can be seen from this context: a rib + 1, or 0 if there is none
    unsafe fn find_rib_in(&self, name: u32, context: u32, space: u32) -> usize {
        let mut i = RIBS_COUNT;
        let mut is_outside = false;
        while i > RIBS_START {
            let rib_info = rib_with_number(i - 1);
            // An item does not see the variables and the parameters around it
            let is_visible = rib_info.kind == RibKind::Block || !is_outside;
            let is_found = is_visible && is_name_of_rib(rib_info, name, context, space);
            if is_found {
                return i;
            }
            if rib_info.kind == RibKind::Item {
                is_outside = true;
            }
            i -= 1;
        }
        return 0;
    }

    // Find a name in the function, first in the macro that wrote it, then around the call of this
    // macro. The result is a rib + 1, or 0
    unsafe fn find_rib(&self, name: u32, token_id: u32, space: u32) -> usize {
        let mut context = token(token_id as usize).context;
        loop {
            let found = self.find_rib_in(name, context, space);
            let is_finished = found != 0 || context == 0;
            if is_finished {
                return found;
            }
            context = context_with_number(context).parent;
        }
    }
}
