// Copyright (C) 2026 Eugenio BAYE

// What the inference knows about each tree: the results that lower.rs reads

// Type of a value or of a pattern
static mut TREE_TYPES: *mut u32 = 0 as *mut u32;
// Type of the variable of a PatternName or of a SelfParameter
static mut VARIABLE_TYPES: *mut u32 = 0 as *mut u32;
// What a tree uses. For a method call it is the FunctionItem, and for a path it is one
// too: the function, the constant or the Constructor with its arguments. For the value
// or the pattern of a struct, it is the tree of the Fields
static mut USED_ITEMS: *mut u32 = 0 as *mut u32;
// What happens to a value before its use, in this order. In a pattern, DEREFS and BORROW
// say how many references are removed and if the variable takes a reference
// Number of *
static mut DEREFS: *mut u8 = 0 as *mut u8;
// Then the type after &, or 0
static mut BORROW: *mut u32 = 0 as *mut u32;
// Then the type after a change like &[T; 3] to &[T], or 0
static mut CHANGE: *mut u32 = 0 as *mut u32;

unsafe fn used_by_tree(tree_id: u32) -> u32 {
    return *USED_ITEMS.add(tree_id as usize);
}

unsafe fn set_used_by_tree(tree_id: u32, value: u32) {
    *USED_ITEMS.add(tree_id as usize) = value;
}

unsafe fn type_of_variable(pattern_tree: u32) -> u32 {
    return *VARIABLE_TYPES.add(pattern_tree as usize);
}

unsafe fn type_of_tree(tree_id: u32) -> u32 {
    return *TREE_TYPES.add(tree_id as usize);
}

unsafe fn changed_type_of(value_tree: u32) -> u32 {
    return *CHANGE.add(value_tree as usize);
}

unsafe fn borrow_type_of(tree_id: u32) -> u32 {
    return *BORROW.add(tree_id as usize);
}

unsafe fn set_borrow_type_of(tree_id: u32, value: u32) {
    *BORROW.add(tree_id as usize) = value;
}

unsafe fn derefs_count_of(tree_id: u32) -> u8 {
    return *DEREFS.add(tree_id as usize);
}

unsafe fn set_derefs_count_of(tree_id: u32, value: u8) {
    *DEREFS.add(tree_id as usize) = value;
}

// Type of a value or of a pattern, if it is known now
unsafe fn known_type_of(value_tree: u32) -> u32 {
    return resolve_variable(type_of_tree(value_tree));
}
