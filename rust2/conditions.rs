// Copyright (C) 2026 Eugenio BAYE

// The conditions of an item. In `fn f<T: Ord, I: Iterator<Item = T>>()`, they are T: Ord,
// I: Iterator and I::Item == T

struct Condition {
    // TraitUse, or the Projection of an equality
    left: u32,
    // 0 for a TraitUse
    right: u32,
}

static mut CONDITIONS: *mut Condition = 0 as *mut Condition;
static mut CONDITIONS_COUNT: u32 = 0;
// Parameters with the bound ?Sized, in the current item
static mut UNSIZED: [u32; 64] = [0; 64];
static mut UNSIZED_COUNT: usize = 0;
const MOST_UNSIZED: usize = 64;
// First one that is true now
static mut UNSIZED_START: usize = 0;
// The conditions are read to know what is true, so ?Sized must be noted
static mut IS_ENTERING: bool = false;

// Lists of conditions that are already made, by impl or by trait
struct List {
    first: u32,
    count: u32,
    is_ready: bool,
}

static mut TRAIT_LISTS: *mut List = 0 as *mut List;

unsafe fn condition_with_number<'a>(number: u32) -> &'a mut Condition {
    return &mut *CONDITIONS.add(number as usize);
}

unsafe fn add_condition(left: u32, right: u32) {
    *condition_with_number(CONDITIONS_COUNT) = Condition { left, right };
    CONDITIONS_COUNT += 1;
}

// where A: B, C: D
unsafe fn add_predicates(clause: u32, item: u32) {
    let mut predicate = tree(clause).first;
    while predicate != 0 {
        // Not a predicate about lifetimes, like 'a: 'b
        let type_kind = tree(child(predicate, PREDICATE_TYPE)).kind;
        if is_type(type_kind) {
            let bounded_type = type_from(child(predicate, PREDICATE_TYPE), item);
            add_bounds(bounded_type, child(predicate, PREDICATE_BOUNDS), item);
        }
        predicate = tree(predicate).next;
    }
}

// Conditions that are written in one item
unsafe fn add_conditions(item: u32) {
    let generics = item_generics(item);
    if generics == 0 {
        return;
    }
    let mut parameter = tree(generics).first;
    while parameter != 0 {
        if tree(parameter).kind == Node::TypeParameter {
            add_bounds(parameter_as_type(parameter), tree(parameter).first, item);
        }
        parameter = tree(parameter).next;
    }
    if tree(item).kind == Node::Function {
        add_impl_bounds(child(item, FUNCTION_PARAMETERS), item);
    }
    let mut clause = tree(item).first;
    while clause != 0 {
        if tree(clause).kind == Node::Where {
            add_predicates(clause, item);
        }
        clause = tree(clause).next;
    }
}

// fn f(a: impl Trait): the type of a is a parameter without a name
unsafe fn add_impl_bounds(tree_id: u32, item: u32) {
    if tree(tree_id).kind == Node::TypeImpl {
        let hidden_parameter = simple_type(TypeKind::Parameter, tree(tree_id).value - 1, K_IMPL);
        add_bounds(hidden_parameter, tree(tree_id).first, item);
    }
    let mut current = tree(tree_id).first;
    while current != 0 {
        add_impl_bounds(current, item);
        current = tree(current).next;
    }
}

// ?Sized, or a trait that says less than Sized
unsafe fn can_lack_size(bound: u32) -> bool {
    if tree(bound).kind != Node::TraitBound {
        return false;
    }
    let last_segment = tree(child(bound, BOUND_PATH)).last;
    let name = tree(last_segment).value;
    return tree(bound).flags & FLAG_MAYBE != 0 || name == K_POINTEESIZED || name == K_METASIZED;
}

// If a parameter has a size: it does not have ?Sized, or the item says where T: Sized
unsafe fn is_sized(parameter: u32) -> bool {
    let is_self = type_(parameter).detail == K_SELF_TYPE;
    let can_lack_it = is_self || is_in_unsized(parameter);
    return !can_lack_it || has_sized_fact(parameter);
}

unsafe fn is_in_unsized(parameter: u32) -> bool {
    let mut i: usize = UNSIZED_START;
    while i < UNSIZED_COUNT {
        if UNSIZED[i] == parameter {
            return true;
        }
        i += 1;
    }
    return false;
}

// where T: Sized
unsafe fn has_sized_fact(parameter: u32) -> bool {
    let mut number = FACTS_START;
    while number < FACTS_COUNT {
        let fact = fact_with_number(number).left;
        let says_sized = type_(fact).kind == TypeKind::TraitUse
            && type_part(fact, USE_SELF) == parameter
            && definition(type_(fact).subject).name == K_SIZED;
        if says_sized {
            return true;
        }
        number += 1;
    }
    return false;
}

// T: A + B, where type_id is T
unsafe fn add_bounds(type_id: u32, bounds: u32, item: u32) {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let is_unsized_parameter =
            IS_ENTERING && can_lack_size(bound) && UNSIZED_COUNT < MOST_UNSIZED;
        if is_unsized_parameter {
            UNSIZED[UNSIZED_COUNT] = type_id;
            UNSIZED_COUNT += 1;
        }
        let path = bound_path(bound);
        if path != 0 {
            let trait_use_id = trait_use(path, type_id, item);
            add_condition(trait_use_id, 0);
            add_equalities(path, trait_use_id, item);
        }
        bound = tree(bound).next;
    }
}

// Name = Type or Name: Bounds in Trait<...>, for the use of the trait
unsafe fn add_constraint(argument: u32, meaning: u32, trait_use_id: u32, item: u32) {
    let name = trait_name(meaning, tree(argument).value);
    if name == 0 {
        return;
    }
    let start = STACK_COUNT;
    push_parts(climb(trait_use_id, name));
    push_arguments(definition(name).tree, argument, start, false, item);
    let left = new_type(TypeKind::Projection, name, 0, start);
    let right = child(argument, CONSTRAINT_VALUE);
    if tree(right).kind == Node::Bounds {
        add_bounds(left, right, item);
    } else {
        add_condition(left, argument_from(right, item, 0));
    }
}

// Trait<Name = type>, Trait<Name: Bound> and Fn(A) -> B
unsafe fn add_equalities(path: u32, trait_use_id: u32, item: u32) {
    let arguments = tree(tree(path).last).first;
    let meaning = tree(path).other;
    if tree(arguments).kind == Node::ParenArguments {
        // Fn(..) says nothing about the result
        if tree(arguments).flags & FLAG_REST != 0 {
            return;
        }
        let output = trait_name(meaning, K_OUTPUT);
        if output != 0 {
            let result = result_from(child(arguments, PARENTHESES_RESULT), item);
            add_condition(name_of_use(trait_use_id, output), result);
        }
        return;
    }
    let mut argument = tree(arguments).first;
    while argument != 0 {
        if tree(argument).kind == Node::Constraint {
            add_constraint(argument, meaning, trait_use_id, item);
        }
        argument = tree(argument).next;
    }
}

// <T as Trait>::Name without arguments for the name
unsafe fn name_of_use(trait_use_id: u32, name: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(climb(trait_use_id, name));
    return new_type(TypeKind::Projection, name, 0, start);
}

// Conditions of the traits, with Self: the traits that they need
unsafe fn add_trait_conditions(meaning: u32) {
    let tree_id = definition(meaning).tree;
    add_bounds(
        simple_type(TypeKind::Parameter, 0, K_SELF_TYPE),
        child(tree_id, TRAIT_BOUNDS),
        tree_id,
    );
    let mut predicate = tree(child(tree_id, TRAIT_WHERE)).first;
    while predicate != 0 {
        let is_about_self = is_self_path(child(predicate, PREDICATE_TYPE));
        if is_about_self {
            add_bounds(
                simple_type(TypeKind::Parameter, 0, K_SELF_TYPE),
                child(predicate, PREDICATE_BOUNDS),
                tree_id,
            );
        }
        predicate = tree(predicate).next;
    }
}

unsafe fn trait_conditions<'a>(meaning: u32) -> &'a List {
    let list = &mut *TRAIT_LISTS.add(meaning as usize);
    if !list.is_ready {
        list.is_ready = true;
        list.first = CONDITIONS_COUNT;
        add_trait_conditions(meaning);
        list.count = CONDITIONS_COUNT - list.first;
    }
    return list;
}
