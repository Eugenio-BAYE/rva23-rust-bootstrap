// Copyright (C) 2026 Eugenio BAYE

// Which impl gives a trait to a type, and what is <T as Trait>::Name
//
// A trait is a list of functions that a type promises to have, and an impl is the code
// that gives them for one type or for many. In "impl<T: Clone> Clone for Vec<T>", the
// part T: Clone is a condition. The question "is Vec<u8>: Clone true?" is a TraitUse, and
// solve answers it: it finds the impl whose type can be Vec<u8>, so T is u8, then it asks
// the same question for the condition u8: Clone.
//
// Inside a function, some types are not known at first. After "let a = Vec::new()", a is
// a Vec of something. The something is a variable: a type that gets its value later.
// make_types_equal(a, b) makes two types equal: it gives values to their variables, or it returns
// false if the types can never be the same. With variables, solve can also answer MAYBE:
// more than one impl is possible, and the question must be asked again later.
//
// To try an impl can give values to variables. If the try fails, go_back removes them:
// TRAIL is the list of the variables in the order in which they got a value

// Variables: types that are not known yet

const ANY: u32 = 0;
const INTEGER: u32 = 1;
const FLOAT: u32 = 2;

// Value of each variable, 0 if it is not known
static mut VARIABLES: *mut u32 = 0 as *mut u32;
static mut VARIABLES_COUNT: u32 = 0;
// Kind of each variable
static mut IS_NUMBER: *mut u8 = 0 as *mut u8;
// Variables that got a value, to remove it after a try
static mut TRAIL: *mut u32 = 0 as *mut u32;
static mut TRAIL_COUNT: usize = 0;

unsafe fn number_kind_of_variable(variable: u32) -> u8 {
    return *IS_NUMBER.add(variable as usize);
}

unsafe fn set_number_kind_of_variable(variable: u32, value: u8) {
    *IS_NUMBER.add(variable as usize) = value;
}

unsafe fn type_in_variable(variable: u32) -> u32 {
    return *VARIABLES.add(variable as usize);
}

unsafe fn set_type_in_variable(variable: u32, value: u32) {
    *VARIABLES.add(variable as usize) = value;
}

unsafe fn new_variable(kind: u32) -> u32 {
    VARIABLES_COUNT += 1;
    set_type_in_variable(VARIABLES_COUNT, 0);
    set_number_kind_of_variable(VARIABLES_COUNT, kind as u8);
    return simple_type(TypeKind::Variable, VARIABLES_COUNT, kind);
}

unsafe fn set_variable(variable: u32, type_id: u32) {
    set_type_in_variable(type_(variable).subject, type_id);
    *TRAIL.add(TRAIL_COUNT) = type_(variable).subject;
    TRAIL_COUNT += 1;
}

unsafe fn go_back(count: usize) {
    while TRAIL_COUNT > count {
        TRAIL_COUNT -= 1;
        set_type_in_variable(*TRAIL.add(TRAIL_COUNT), 0);
    }
}

// The type, or its value if it is a variable
unsafe fn resolve_variable(type_id: u32) -> u32 {
    let mut current = type_id;
    while type_(current).kind == TypeKind::Variable {
        let next = type_in_variable(type_(current).subject);
        if next == 0 {
            return current;
        }
        current = next;
    }
    return current;
}

// If nothing is known about it, not even that it is a number
unsafe fn is_unknown(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Variable && type_(type_id).detail == ANY;
}

// With the values of all the variables inside
unsafe fn resolve_all_variables(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return type_id;
    }
    let known_type = resolve_variable(type_id);
    let is_already_simple =
        type_(known_type).kind == TypeKind::Variable || type_(known_type).has & HAS_VARIABLE == 0;
    if is_already_simple {
        return known_type;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        push_type(resolve_all_variables(type_part(known_type, i)));
        i += 1;
    }
    return new_type(
        type_(known_type).kind,
        type_(known_type).subject,
        type_(known_type).detail,
        start,
    );
}

unsafe fn has_inside(type_id: u32, searched_type: u32) -> bool {
    if type_(type_id).has & HAS_VARIABLE == 0 {
        return false;
    }
    let known_type = resolve_variable(type_id);
    if known_type == searched_type {
        return true;
    }
    let mut i: u32 = 0;
    while i < type_(known_type).count {
        if has_inside(type_part(known_type, i), searched_type) {
            return true;
        }
        i += 1;
    }
    return false;
}

fn is_integer_name(name: u32) -> bool {
    return match name {
        K_I8 | K_I16 | K_I32 | K_I64 | K_I128 | K_ISIZE | K_U8 | K_U16 | K_U32 | K_U64 | K_U128
        | K_USIZE => true,
        _ => false,
    };
}

fn is_float_name(name: u32) -> bool {
    return match name {
        K_F16 | K_F32 | K_F64 | K_F128 => true,
        _ => false,
    };
}

unsafe fn can_set(variable: u32, type_id: u32) -> bool {
    let kind = type_(variable).detail;
    if kind == ANY {
        return !has_inside(type_id, variable);
    }
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Variable {
        return type_info.detail == kind || type_info.detail == ANY;
    }
    return type_info.kind == TypeKind::Primitive
        && if kind == INTEGER {
            is_integer_name(type_info.subject)
        } else {
            is_float_name(type_info.subject)
        };
}

// Function that is read now: inside it, its impl Trait can be any type
static mut DEFINING: u32 = 0;
// The variable that holds this type, by TypeImpl tree
static mut HIDDEN: *mut u32 = 0 as *mut u32;

// With type X = impl Trait, this function gives the real type
struct Definer {
    alias: u32,
    function: u32,
}

static mut DEFINERS: *mut Definer = 0 as *mut Definer;
static mut DEFINERS_COUNT: usize = 0;

unsafe fn definer_with_number<'a>(number: usize) -> &'a mut Definer {
    return &mut *DEFINERS.add(number);
}

unsafe fn add_definer(alias: u32, function: u32) {
    *definer_with_number(DEFINERS_COUNT) = Definer { alias, function };
    DEFINERS_COUNT += 1;
}

// Read which functions of a crate give the real type of an alias
unsafe fn find_definers(first: u32) {
    let mut tree_id = first;
    while tree_id <= TREES_COUNT {
        let kind = tree(tree_id).kind;
        if kind == Node::Function {
            add_named_definers(tree_id);
        } else if kind == Node::Impl {
            add_impl_definers(tree_id);
        }
        tree_id += 1;
    }
}

// #[define_opaque(X, Y)]
unsafe fn add_named_definers(function: u32) {
    let open = find_attribute(function, K_DEFINE_OPAQUE);
    let has_names = open != 0 && child(function, FUNCTION_BODY) != 0;
    if !has_names {
        return;
    }
    let module = tree(child(function, FUNCTION_BODY)).rest;
    let mut token_id = open + 1;
    while token_id < token(open).value as usize {
        let binding = find_binding(module, TYPES, token(token_id).value);
        let is_found = token(token_id).kind == TokenKind::Name && binding != 0;
        if is_found {
            let alias = definition(bound_definition(binding)).tree;
            add_definer(alias, function);
        }
        token_id += 1;
    }
}

// In an impl, a function whose result has the name of the alias, such as Self::IntoIter
unsafe fn add_impl_definers(impl_tree: u32) {
    let mut alias = tree(impl_tree).first;
    while alias != 0 {
        let is_hidden = tree(alias).kind == Node::TypeAlias
            && has_kind_inside(child(alias, ALIAS_TYPE), Node::TypeImpl);
        let mut function = if is_hidden { tree(impl_tree).first } else { 0 };
        while function != 0 {
            let gives_alias = tree(function).kind == Node::Function
                && names_segment(child(function, FUNCTION_RESULT), tree(alias).value);
            if gives_alias {
                add_definer(alias, function);
            }
            function = tree(function).next;
        }
        alias = tree(alias).next;
    }
}

unsafe fn has_kind_inside(tree_id: u32, kind: Node) -> bool {
    if tree(tree_id).kind == kind {
        return true;
    }
    let mut inside = tree(tree_id).first;
    while inside != 0 {
        if has_kind_inside(inside, kind) {
            return true;
        }
        inside = tree(inside).next;
    }
    return false;
}

unsafe fn names_segment(tree_id: u32, name: u32) -> bool {
    let is_here = tree(tree_id).kind == Node::Segment && tree(tree_id).value == name;
    if is_here {
        return true;
    }
    let mut inside = tree(tree_id).first;
    while inside != 0 {
        if names_segment(inside, name) {
            return true;
        }
        inside = tree(inside).next;
    }
    return false;
}

// The function that gives the real type of the impl Trait of an item
unsafe fn definer_of(item: u32) -> u32 {
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        if definer.alias == item {
            return definer.function;
        }
        i += 1;
    }
    return item;
}

unsafe fn is_defining(type_id: u32) -> bool {
    let is_possible = DEFINING != 0 && type_(type_id).kind == TypeKind::Opaque;
    if !is_possible {
        return false;
    }
    let item = opaque_item(type_(type_id).subject);
    if item == DEFINING {
        return true;
    }
    let mut i: usize = 0;
    while i < DEFINERS_COUNT {
        let definer = definer_with_number(i);
        let is_definer = definer.alias == item && definer.function == DEFINING;
        if is_definer {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn hidden_type(type_id: u32) -> u32 {
    let hidden = HIDDEN.add(type_(type_id).subject as usize);
    // Another item that knows this type can have been read before without giving it
    let has_no_type = *hidden == 0 || *hidden == UNKNOWN;
    if has_no_type {
        keep_type(hidden, new_variable(ANY));
    }
    return *hidden;
}

// Make two types equal: give a value to their variables. The result is false if it is not
// possible, then the caller must go back
unsafe fn make_types_equal(first: u32, second: u32) -> bool {
    let from_type = resolve_variable(first);
    let to_type = resolve_variable(second);
    let is_same_or_any = from_type == to_type || from_type == UNKNOWN || to_type == UNKNOWN;
    if is_same_or_any {
        return true;
    }
    if type_(from_type).kind == TypeKind::Variable {
        // The kind that says more is kept
        if is_unknown(to_type) {
            set_variable(to_type, from_type);
            return true;
        }
        if !can_set(from_type, to_type) {
            return false;
        }
        set_variable(from_type, to_type);
        return true;
    }
    if type_(to_type).kind == TypeKind::Variable {
        if !can_set(to_type, from_type) {
            return false;
        }
        set_variable(to_type, from_type);
        return true;
    }
    let has_projection = type_(from_type).kind == TypeKind::Projection
        || type_(to_type).kind == TypeKind::Projection;
    if has_projection {
        let was_postponing = IS_POSTPONING;
        IS_POSTPONING = false;
        let left = without_projections(from_type);
        let right = without_projections(to_type);
        IS_POSTPONING = was_postponing;
        let has_changed = left != from_type || right != to_type;
        if has_changed {
            return make_types_equal(left, right);
        }
        if IS_POSTPONING {
            *POSTPONED.add(POSTPONED_COUNT) = Condition { left, right };
            POSTPONED_COUNT += 1;
            return true;
        }
    }
    if is_defining(from_type) {
        return make_types_equal(hidden_type(from_type), to_type);
    }
    if is_defining(to_type) {
        return make_types_equal(hidden_type(to_type), from_type);
    }
    let has_computation = type_(from_type).kind == TypeKind::Computation
        || type_(to_type).kind == TypeKind::Computation;
    if has_computation {
        return true;
    }
    let is_different = type_(from_type).kind != type_(to_type).kind
        || type_(from_type).subject != type_(to_type).subject
        || type_(from_type).detail != type_(to_type).detail
        || type_(from_type).count != type_(to_type).count;
    if is_different {
        return false;
    }
    let mut i: u32 = 0;
    while i < type_(from_type).count {
        if !make_types_equal(type_part(from_type, i), type_part(to_type, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// The conditions of an item: T: Trait, or T::Name == type

struct Condition {
    // TraitUse, or the Projection of an equality
    left: u32,
    // 0 for a TraitUse
    right: u32,
}

static mut CONDITIONS: *mut Condition = 0 as *mut Condition;
static mut CONDITIONS_COUNT: u32 = 0;

unsafe fn condition_with_number<'a>(number: u32) -> &'a mut Condition {
    return &mut *CONDITIONS.add(number as usize);
}

// In "impl<S: Server> Encode<Store<S>> for Box<S::Name>", S::Name has no value before S is
// found in Store<S>. The pairs with such a type wait here
static mut POSTPONED: *mut Condition = 0 as *mut Condition;
static mut POSTPONED_COUNT: usize = 0;
static mut IS_POSTPONING: bool = false;

// Like unify, but the types that need a variable of another part are compared at the end
unsafe fn unify_impl(own: u32, wanted: u32) -> bool {
    let was_postponing = IS_POSTPONING;
    let first = POSTPONED_COUNT;
    IS_POSTPONING = true;
    let mut is_same = make_types_equal(own, wanted);
    IS_POSTPONING = false;
    let mut i = first;
    while i < POSTPONED_COUNT && is_same {
        let pair = &*POSTPONED.add(i);
        is_same = make_types_equal(pair.left, pair.right);
        i += 1;
    }
    POSTPONED_COUNT = first;
    IS_POSTPONING = was_postponing;
    return is_same;
}

unsafe fn add_condition(left: u32, right: u32) {
    *condition_with_number(CONDITIONS_COUNT) = Condition { left, right };
    CONDITIONS_COUNT += 1;
}

// where A: B, C: D
unsafe fn add_predicates(clause: u32, item: u32) {
    let mut predicate = tree(clause).first;
    while predicate != 0 {
        let type_kind = tree(child(predicate, PREDICATE_TYPE)).kind;
        let is_type_predicate = is_type(type_kind);
        if is_type_predicate {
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

// Parameters with the bound ?Sized, in the current item
static mut UNSIZED: [u32; 64] = [0; 64];
static mut UNSIZED_COUNT: usize = 0;
// First one that is true now
static mut UNSIZED_START: usize = 0;
static mut SIZED_PLACES: *mut u32 = 0 as *mut u32;
static mut SIZED_PLACES_COUNT: u32 = 0;
static mut IS_ENTERING: bool = false;

// ?Sized, or a trait that says less than Sized
unsafe fn can_lack_size(bound: u32) -> bool {
    if tree(bound).kind != Node::TraitBound {
        return false;
    }
    let last_segment = tree(child(bound, BOUND_PATH)).last;
    let name = tree(last_segment).value;
    return tree(bound).flags & FLAG_MAYBE != 0 || name == K_POINTEESIZED || name == K_METASIZED;
}

unsafe fn is_sized(type_id: u32) -> bool {
    let mut is_known = type_(type_id).detail != K_SELF_TYPE;
    let mut i: usize = UNSIZED_START;
    while i < UNSIZED_COUNT && is_known {
        if UNSIZED[i] == type_id {
            is_known = false;
        }
        i += 1;
    }
    // where T: Sized
    let mut number = FACTS_START;
    while number < FACTS_COUNT && !is_known {
        let fact = fact_with_number(number).left;
        let has_sized_bound = type_(fact).kind == TypeKind::TraitUse
            && type_part(fact, USE_SELF) == type_id
            && definition(type_(fact).subject).name == K_SIZED;
        if has_sized_bound {
            is_known = true;
        }
        number += 1;
    }
    return is_known;
}

unsafe fn add_bounds(type_id: u32, bounds: u32, item: u32) {
    let mut bound = tree(bounds).first;
    while bound != 0 {
        let is_unsized_parameter = IS_ENTERING && can_lack_size(bound) && UNSIZED_COUNT < 64;
        if is_unsized_parameter {
            UNSIZED[UNSIZED_COUNT] = type_id;
            UNSIZED_COUNT += 1;
        }
        let path = bound_path(bound);
        if path != 0 {
            let trait_use_id = trait_use(path, type_id, item);
            add_condition(trait_use_id, 0);
            add_equal(path, trait_use_id, item);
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
unsafe fn add_equal(path: u32, trait_use_id: u32, item: u32) {
    let arguments = tree(tree(path).last).first;
    let meaning = tree(path).other;
    if tree(arguments).kind == Node::ParenArguments {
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

// Lists of conditions that are already made, by impl or by trait
struct List {
    first: u32,
    count: u32,
    is_ready: bool,
}

static mut TRAIT_LISTS: *mut List = 0 as *mut List;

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

// What is true in the item that is read now, with the traits that the others need
static mut FACTS: *mut Condition = 0 as *mut Condition;
static mut FACTS_COUNT: u32 = 0;
// It changes with the facts
static mut FACTS_TURN: u32 = 1;
static mut LAST_TURN: u32 = 1;
// First one that is true now
static mut FACTS_START: u32 = 0;
// Crate of the item that is read now, 0 to use the impls of all the crates
static mut READING_CRATE: u32 = 0;

unsafe fn fact_with_number<'a>(number: u32) -> &'a mut Condition {
    return &mut *FACTS.add(number as usize);
}

// Add something that is true in this item, like T: Ord, then what the trait itself asks
// for, like T: Eq
unsafe fn add_fact(left: u32, right: u32) {
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        let is_known_fact = fact.left == left && fact.right == right;
        if is_known_fact {
            return;
        }
        i += 1;
    }
    *fact_with_number(FACTS_COUNT) = Condition { left, right };
    FACTS_COUNT += 1;
    if right != 0 {
        return;
    }
    let list = trait_conditions(type_(left).subject);
    let first = list.first;
    let count = list.count;
    i = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        let own_left = replace_parameters(condition.left, left);
        let own_right = if condition.right == 0 {
            0
        } else {
            replace_parameters(condition.right, left)
        };
        add_fact(own_left, own_right);
        i += 1;
    }
}

// Start to work on an item: its conditions, and the ones of the items around, become the
// facts
unsafe fn enter_item(item: u32) {
    READING_CRATE = crate_with_tree(item);
    FACTS_COUNT = 0;
    UNSIZED_COUNT = 0;
    LAST_TURN += 1;
    FACTS_TURN = LAST_TURN;
    let mut owner = item;
    while owner != 0 {
        let first = CONDITIONS_COUNT;
        IS_ENTERING = true;
        add_conditions(owner);
        IS_ENTERING = false;
        if tree(owner).kind == Node::Trait {
            let start = STACK_COUNT;
            push_own_parameters(owner);
            let trait_use_id = new_type(TypeKind::TraitUse, tree(owner).other, 0, start);
            add_condition(trait_use_id, 0);
        }
        let end = CONDITIONS_COUNT;
        let mut i = first;
        while i < end {
            let condition = condition_with_number(i);
            // where u8: Trait does not say more than the impls
            if type_(condition.left).has & HAS_PARAMETER != 0 {
                add_fact(condition.left, condition.right);
            }
            i += 1;
        }
        owner = outside_item(owner);
    }
    // T::Name: Trait can be used with another name of the same type
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        fact.left = normal_parts(fact.left);
        i += 1;
    }
    LAST_TURN += 1;
    FACTS_TURN = LAST_TURN;
}

// Impls

struct Impl {
    tree: u32,
    owner: u32,
    // TraitUse
    of: u32,
    conditions: List,
    // Places of its parameters that must have a size, in SIZED_PLACES
    sized: u32,
    sized_count: u32,
    // Next impl of the same trait
    next: u32,
}

static mut TRAIT_IMPLS: *mut Impl = 0 as *mut Impl;
static mut TRAIT_IMPLS_COUNT: u32 = 0;
// First impl of each trait, by definition
static mut IMPL_FIRST: *mut u32 = 0 as *mut u32;
static mut IMPL_TREES_DONE: u32 = 0;

unsafe fn first_impl_of(trait_id: u32) -> u32 {
    return *IMPL_FIRST.add(trait_id as usize);
}

unsafe fn set_first_impl_of(trait_id: u32, value: u32) {
    *IMPL_FIRST.add(trait_id as usize) = value;
}

unsafe fn impl_with_number<'a>(number: u32) -> &'a mut Impl {
    return &mut *TRAIT_IMPLS.add(number as usize);
}

unsafe fn init_traits() {
    VARIABLES = reserve_memory() as *mut u32;
    IS_NUMBER = reserve_memory();
    HIDDEN = reserve_memory() as *mut u32;
    DEFINERS = reserve_memory() as *mut Definer;
    TRAIL = reserve_memory() as *mut u32;
    CONDITIONS = reserve_memory() as *mut Condition;
    POSTPONED = reserve_memory() as *mut Condition;
    SIZED_PLACES = reserve_memory() as *mut u32;
    TRAIT_LISTS = reserve_memory() as *mut List;
    FACTS = reserve_memory() as *mut Condition;
    SPECIAL_PAIRS = reserve_memory() as *mut Pair;
    ANSWERS = reserve_memory() as *mut Answer;
    TRAIT_IMPLS = reserve_memory() as *mut Impl;
    IMPL_FIRST = reserve_memory() as *mut u32;
    KNOWN_USES = reserve_large() as *mut KnownUse;
}

// With impl X<{ length }>, a length that is not known here would be equal to all the others
unsafe fn check_lengths(type_id: u32) {
    let is_not_known = type_(type_id).kind == TypeKind::Computation && type_(type_id).count == 0;
    if is_not_known {
        let length = tree(type_(type_id).subject);
        let place = token(length.token as usize);
        fail_at(
            place.file,
            place.start as usize,
            b"rust2 cannot compute a length here",
        );
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        check_lengths(type_part(type_id, i));
        i += 1;
    }
}

// Put the new impls in the lists: by trait, or by the names of their members
unsafe fn collect_impls() {
    while IMPL_TREES_DONE < IMPL_TREES_COUNT {
        let tree_id = *IMPL_TREES.add(IMPL_TREES_DONE as usize);
        IMPL_TREES_DONE += 1;
        let trait_use_id = impl_trait(tree_id);
        if trait_use_id == 0 {
            check_lengths(impl_type(tree_id));
            add_members(tree_id, tree_id);
        }
        // impl !Trait for T
        let gives_trait = trait_use_id != 0 && tree(tree_id).flags & FLAG_NOT == 0;
        if gives_trait {
            let meaning = type_(trait_use_id).subject;
            TRAIT_IMPLS_COUNT += 1;
            *impl_with_number(TRAIT_IMPLS_COUNT) = Impl {
                tree: tree_id,
                owner: crate_with_tree(tree_id),
                of: trait_use_id,
                conditions: List {
                    first: 0,
                    count: 0,
                    is_ready: false,
                },
                sized: 0,
                sized_count: 0,
                next: first_impl_of(meaning),
            };
            set_first_impl_of(meaning, TRAIT_IMPLS_COUNT);
        }
    }
}

// Parameters of an impl that can lack a size
unsafe fn add_unsized(tree_id: u32) {
    let first = CONDITIONS_COUNT;
    IS_ENTERING = true;
    add_conditions(tree_id);
    IS_ENTERING = false;
    CONDITIONS_COUNT = first;
}

unsafe fn find_sized(own_impl: &mut Impl) {
    let start = UNSIZED_START;
    let count = UNSIZED_COUNT;
    let facts = FACTS_START;
    // The current item can use the same parameters
    FACTS_START = FACTS_COUNT;
    UNSIZED_START = count;
    add_unsized(own_impl.tree);
    own_impl.sized = SIZED_PLACES_COUNT;
    let mut parameter = tree(item_generics(own_impl.tree)).first;
    while parameter != 0 {
        let is_sized_parameter =
            tree(parameter).kind == Node::TypeParameter && is_sized(parameter_as_type(parameter));
        if is_sized_parameter {
            *SIZED_PLACES.add(SIZED_PLACES_COUNT as usize) = tree(parameter).other;
            SIZED_PLACES_COUNT += 1;
        }
        parameter = tree(parameter).next;
    }
    own_impl.sized_count = SIZED_PLACES_COUNT - own_impl.sized;
    FACTS_START = facts;
    UNSIZED_START = start;
    UNSIZED_COUNT = count;
}

unsafe fn load_conditions(own_impl: &mut Impl) {
    if own_impl.conditions.is_ready {
        return;
    }
    own_impl.conditions.is_ready = true;
    own_impl.conditions.first = CONDITIONS_COUNT;
    add_conditions(own_impl.tree);
    own_impl.conditions.count = CONDITIONS_COUNT - own_impl.conditions.first;
    find_sized(own_impl);
}

// If a pattern with parameters can be a type, only from what is outside. It is fast
unsafe fn may_match(pattern: u32, type_id: u32) -> bool {
    let known_type = resolve_variable(type_id);
    let pattern_info = type_(pattern);
    let type_info = type_(known_type);
    let can_be_anything = pattern_info.kind == TypeKind::Parameter
        || pattern_info.kind == TypeKind::Projection
        || pattern_info.kind == TypeKind::Unknown
        || pattern_info.kind == TypeKind::Computation;
    if can_be_anything {
        return true;
    }
    if type_info.kind == TypeKind::Variable {
        return type_info.detail == ANY || can_set(known_type, pattern);
    }
    let can_be_other = type_info.kind == TypeKind::Projection
        || type_info.kind == TypeKind::Unknown
        || type_info.kind == TypeKind::Computation;
    if can_be_other {
        return true;
    }
    let is_different = pattern_info.kind != type_info.kind
        || pattern_info.subject != type_info.subject
        || pattern_info.detail != type_info.detail
        || pattern_info.count != type_info.count;
    if is_different {
        return false;
    }
    let mut i: u32 = 0;
    while i < pattern_info.count {
        if !may_match(type_part(pattern, i), type_part(known_type, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

unsafe fn new_arguments(count: u32) -> u32 {
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < count {
        push_type(new_variable(ANY));
        i += 1;
    }
    return new_type(TypeKind::Tuple, 0, 0, start);
}

const NO: u32 = 0;
const YES: u32 = 1;
// It depends on variables
const MAYBE: u32 = 2;

// What gave the last YES
static mut FOUND_IMPL: u32 = 0;
static mut FOUND_ARGUMENTS: u32 = 0;
static mut DEPTH: u32 = 0;
const DEPTH_MAX: u32 = 60;
// The questions that are open now
static mut SOLVING: [u32; 64] = [0; 64];
// The first open question that was found again below the current one, or DEPTH_NONE. Until
// that question has its answer, the answers below it are not sure
static mut FIRST_REPEATED: u32 = 0xffffffff;
const DEPTH_NONE: u32 = 0xffffffff;

unsafe fn note_repeated(depth: u32) {
    if depth < FIRST_REPEATED {
        FIRST_REPEATED = depth;
    }
}

// By type: the answer for a use without variables or parameters, that is always the same
struct KnownUse {
    is_known: bool,
    answer: u32,
    found: u32,
    arguments: u32,
}

static mut KNOWN_USES: *mut KnownUse = 0 as *mut KnownUse;

// If two types are the same, when all the variables of one kind are the same
unsafe fn is_same_shape(left: u32, second: u32) -> bool {
    if left == second {
        return true;
    }
    let left_info = type_(left);
    let second_info = type_(second);
    let is_different = left_info.kind != second_info.kind
        || left_info.detail != second_info.detail
        || left_info.count != second_info.count;
    if is_different {
        return false;
    }
    if left_info.kind == TypeKind::Variable {
        return true;
    }
    if left_info.subject != second_info.subject {
        return false;
    }
    let mut i: u32 = 0;
    while i < left_info.count {
        if !is_same_shape(type_part(left, i), type_part(second, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

// If T: Trait is true. The variables get a value if there is only one answer
unsafe fn solve(trait_use_id: u32) -> u32 {
    forget_impl();
    if DEPTH > DEPTH_MAX {
        note_repeated(0);
        return MAYBE;
    }
    let wanted = normal_parts(resolve_all_variables(trait_use_id));
    let is_simple = type_(wanted).has == 0;
    let old = &mut *KNOWN_USES.add(wanted as usize);
    let is_already_solved = is_simple && old.is_known;
    if is_already_solved {
        FOUND_IMPL = old.found;
        FOUND_ARGUMENTS = old.arguments;
        FOUND_BOUND = false;
        return old.answer;
    }
    let has_variable = type_(wanted).has & HAS_VARIABLE != 0;
    let mut i: usize = 0;
    while i < DEPTH as usize {
        // It needs itself. With variables, each step would have new ones, without end
        let is_open_with_variables = has_variable && is_same_shape(SOLVING[i], wanted);
        if is_open_with_variables {
            note_repeated(i as u32);
            return MAYBE;
        }
        if SOLVING[i] == wanted {
            note_repeated(i as u32);
            return NO;
        }
        i += 1;
    }
    SOLVING[DEPTH as usize] = wanted;
    DEPTH += 1;
    let repeated_before = FIRST_REPEATED;
    FIRST_REPEATED = DEPTH_NONE;
    let had_unseen_impl = HAS_UNSEEN_IMPL;
    HAS_UNSEEN_IMPL = false;
    let answer = solve_use(wanted);
    DEPTH -= 1;
    let is_sure = FIRST_REPEATED >= DEPTH;
    if is_sure {
        FIRST_REPEATED = DEPTH_NONE;
    }
    note_repeated(repeated_before);
    let can_be_kept = is_simple && is_sure && !FOUND_BOUND && !HAS_UNSEEN_IMPL;
    HAS_UNSEEN_IMPL = HAS_UNSEEN_IMPL || had_unseen_impl;
    if can_be_kept {
        let arguments = if FOUND_ARGUMENTS == 0 {
            0
        } else {
            resolve_all_variables(FOUND_ARGUMENTS)
        };
        let can_be_shared = arguments == 0 || type_(arguments).has == 0;
        if can_be_shared {
            *old = KnownUse {
                is_known: true,
                answer,
                found: FOUND_IMPL,
                arguments,
            };
        }
    }
    return answer;
}

// If there are variables, all the bounds are read: two answers are too many
static mut IS_MANY: bool = false;
// The only answer until now, 0, or MANY
static mut FOUND_USE: u32 = 0;
// The last answer comes from a bound, not from an impl
static mut FOUND_BOUND: bool = false;
const MANY: u32 = 0xffffffff;

// If a bound is the wanted use. With IS_MANY it is only noted
unsafe fn is_same_use(bound: u32, wanted: u32) -> bool {
    let before = TRAIL_COUNT;
    let is_same = make_types_equal(bound, wanted);
    let is_only_one_needed = is_same && !IS_MANY;
    if is_only_one_needed {
        return true;
    }
    if is_same {
        let one = resolve_all_variables(wanted);
        let is_only_use = FOUND_USE == 0 || FOUND_USE == one;
        FOUND_USE = if is_only_use { one } else { MANY };
    }
    go_back(before);
    return false;
}

// What was read does not say if the type has the trait
const NO_ANSWER: u32 = 3;

// With the conditions of the item that uses the trait
unsafe fn solve_with_facts(trait_use_id: u32, type_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    let mut i: u32 = FACTS_START;
    let old_many = IS_MANY;
    let old_found = FOUND_USE;
    IS_MANY = type_(trait_use_id).has & HAS_VARIABLE != 0;
    FOUND_USE = 0;
    let mut is_found = false;
    while i < FACTS_COUNT && !is_found {
        let fact = fact_with_number(i).left;
        let is_right_trait =
            type_(fact).kind == TypeKind::TraitUse && type_(fact).subject == meaning;
        if is_right_trait {
            is_found = is_same_use(fact, trait_use_id);
        }
        i += 1;
    }
    // The conditions of the item are stronger than the bounds of the names
    let needs_own_bounds = !is_found && FOUND_USE == 0;
    if needs_own_bounds {
        is_found = solve_own(trait_use_id, type_id) == YES;
    }
    let found = FOUND_USE;
    IS_MANY = old_many;
    FOUND_USE = old_found;
    FOUND_BOUND = is_found || found != 0;
    if is_found {
        return YES;
    }
    if found == MANY {
        return MAYBE;
    }
    if found != 0 {
        make_types_equal(trait_use_id, found);
        return YES;
    }
    return NO_ANSWER;
}

// An impl was not used because the item that is read now does not see it. For another crate,
// the answer can be different, so solve does not keep it
static mut HAS_UNSEEN_IMPL: bool = false;

// If the item that is read now can use an impl. In core, u32 == _ can only be u32 == u32,
// even if another crate of the program has impl PartialEq<Value> for u32
unsafe fn is_impl_seen(number: u32) -> bool {
    let owner = impl_with_number(number).owner;
    return READING_CRATE == 0 || can_see_crate(READING_CRATE, owner);
}

// Try an impl, then go back to before
unsafe fn answer_of_impl(number: u32, trait_use_id: u32, before: usize) -> u32 {
    if !may_match(impl_with_number(number).of, trait_use_id) {
        return NO;
    }
    if !is_impl_seen(number) {
        HAS_UNSEEN_IMPL = true;
        return NO;
    }
    let answer = try_impl(number, trait_use_id);
    go_back(before);
    return answer;
}

// Find the most special impl
unsafe fn solve_with_impls(trait_use_id: u32, before: usize) -> u32 {
    let has_variable = type_(trait_use_id).has & HAS_VARIABLE != 0;
    let mut best: u32 = 0;
    let mut maybe = false;
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let answer = answer_of_impl(number, trait_use_id, before);
        if answer != NO {
            let is_sure = answer == YES || !has_variable;
            let is_better = best == 0 || is_more_special(number, best) && is_sure;
            let is_best_sure = !maybe || !has_variable;
            let is_worse = best != 0 && is_more_special(best, number) && is_best_sure;
            let has_no_best = !is_better && !is_worse;
            if has_no_best {
                FOUND_IMPL = 0;
                FOUND_BOUND = false;
                return MAYBE;
            }
            if is_better {
                best = number;
                maybe = answer == MAYBE;
            }
        }
        number = impl_with_number(number).next;
    }
    if best == 0 {
        return NO;
    }
    try_impl(best, trait_use_id);
    FOUND_BOUND = false;
    return if maybe { MAYBE } else { YES };
}

// For an answer that is not from an impl: a type inside the question can have found one
unsafe fn forget_impl() {
    FOUND_IMPL = 0;
    FOUND_ARGUMENTS = 0;
}

unsafe fn solve_use(trait_use_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    let type_id = resolve_variable(type_part(trait_use_id, USE_SELF));
    let before = TRAIL_COUNT;
    if can_be_any_type(type_id) {
        return MAYBE;
    }
    if type_(type_id).kind != TypeKind::Variable {
        let answer = solve_with_facts(trait_use_id, type_id);
        if answer != NO_ANSWER {
            forget_impl();
            return answer;
        }
    }
    // Too many answers are possible
    if is_unknown(type_id) {
        return MAYBE;
    }
    FOUND_BOUND = false;
    let special = solve_special(trait_use_id, type_id);
    if special != NO_ANSWER {
        forget_impl();
        return special;
    }
    return solve_with_impls(trait_use_id, before);
}

// A name of a trait whose value depends on a variable, like <_ as ToOwned>::Owned
unsafe fn can_be_any_type(type_id: u32) -> bool {
    return type_(type_id).kind == TypeKind::Projection && type_(type_id).has & HAS_VARIABLE != 0;
}

// If all the conditions of an impl or of a trait alias are true: YES, NO or MAYBE
unsafe fn solve_conditions(list: &List, arguments: u32) -> u32 {
    let mut answer = YES;
    let first = list.first;
    let count = list.count;
    // An equality can give the variables of the next conditions
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        if condition.right == 0 {
            let one = solve(replace_parameters(condition.left, arguments));
            if one == NO {
                return NO;
            }
            if one == MAYBE {
                answer = MAYBE;
            }
        } else {
            let left = simplest_type(replace_parameters(condition.left, arguments));
            let right = simplest_type(replace_parameters(condition.right, arguments));
            let is_not_known = can_be_any_type(left) || can_be_any_type(right);
            if is_not_known {
                answer = MAYBE;
            } else if !make_types_equal(left, right) {
                return NO;
            }
        }
        i += 1;
    }
    return answer;
}

// Compare the use of a trait with one impl. Then the conditions of the impl must be true.
// The answer is YES, NO or MAYBE
unsafe fn try_impl(number: u32, trait_use_id: u32) -> u32 {
    let impl_info = impl_with_number(number);
    let arguments = new_arguments(parameters_count(impl_info.tree));
    if !unify_impl(replace_parameters(impl_info.of, arguments), trait_use_id) {
        return NO;
    }
    load_conditions(impl_info);
    let mut index: u32 = 0;
    while index < impl_info.sized_count {
        let one = resolve_variable(type_part(
            arguments,
            *SIZED_PLACES.add((impl_info.sized + index) as usize),
        ));
        let type_kind = type_(one).kind;
        let has_no_size = type_kind == TypeKind::Slice
            || type_kind == TypeKind::Dyn
            || type_kind == TypeKind::Primitive && type_(one).subject == K_STR
            || type_kind == TypeKind::Parameter && !is_sized(one);
        if has_no_size {
            return NO;
        }
        index += 1;
    }
    let answer = solve_conditions(&impl_info.conditions, arguments);
    if answer == NO {
        return NO;
    }
    FOUND_IMPL = impl_info.tree;
    FOUND_ARGUMENTS = arguments;
    return answer;
}

// Answers of is_more_special
struct Pair {
    first: u32,
    second: u32,
    answer: bool,
}

const PAIRS: usize = 0x10000;

static mut SPECIAL_PAIRS: *mut Pair = 0 as *mut Pair;

// If all the types of the first impl are also in the second one, and not the opposite
unsafe fn is_more_special(first: u32, second: u32) -> bool {
    let pair = &mut *SPECIAL_PAIRS.add((first as usize * 1031 + second as usize) % PAIRS);
    let is_not_computed = pair.first != first || pair.second != second;
    if is_not_computed {
        let answer = is_part_of(first, second) && !is_part_of(second, first);
        pair.first = first;
        pair.second = second;
        pair.answer = answer;
    }
    return pair.answer;
}

// If each type of the first impl is also in the second one. Then the first one is more
// special
unsafe fn is_part_of(first: u32, second: u32) -> bool {
    let impl_info = impl_with_number(first);
    load_conditions(impl_info);
    // Only the conditions of the first impl are true here
    let start = FACTS_START;
    let count = FACTS_COUNT;
    let turn = FACTS_TURN;
    let unsized_start = UNSIZED_START;
    let unsized_count = UNSIZED_COUNT;
    UNSIZED_START = unsized_count;
    add_unsized(impl_info.tree);
    FACTS_START = count;
    LAST_TURN += 1;
    FACTS_TURN = LAST_TURN;
    let mut i: u32 = 0;
    while i < impl_info.conditions.count {
        let condition = condition_with_number(impl_info.conditions.first + i);
        add_fact(condition.left, condition.right);
        i += 1;
    }
    let before = TRAIL_COUNT;
    let answer = try_impl(second, impl_info.of) != NO;
    go_back(before);
    UNSIZED_START = unsized_start;
    UNSIZED_COUNT = unsized_count;
    FACTS_START = start;
    FACTS_COUNT = count;
    FACTS_TURN = turn;
    return answer;
}

// Add the bounds that are written with T::Name or with impl Trait
unsafe fn add_written_bounds(type_id: u32) {
    let type_info = type_(type_id);
    if type_info.kind == TypeKind::Projection {
        let item = definition(type_info.subject).tree;
        add_bounds(
            own_projection(type_info.subject),
            child(item, ALIAS_BOUNDS),
            item,
        );
        return;
    }
    let item = opaque_item(type_info.subject);
    let start = STACK_COUNT;
    push_own_parameters(item);
    add_bounds(
        new_type(TypeKind::Opaque, type_info.subject, 0, start),
        tree(type_info.subject).first,
        item,
    );
}

// The other type whose bounds can say something about t, or 0. The bounds of the type
// impl Iterator<Item: Copy> are also about its Item
unsafe fn type_with_bounds(type_id: u32) -> u32 {
    if type_(type_id).kind != TypeKind::Projection {
        return 0;
    }
    let owner = resolve_variable(type_part(type_id, USE_SELF));
    let has_bounds =
        type_(owner).kind == TypeKind::Projection || type_(owner).kind == TypeKind::Opaque;
    return if has_bounds { owner } else { 0 };
}

// The traits that a type has from its own bounds: T::Name, impl Trait, dyn Trait
unsafe fn solve_own(trait_use_id: u32, type_id: u32) -> u32 {
    if type_(type_id).kind == TypeKind::Dyn {
        return solve_dyn(trait_use_id, type_id);
    }
    let has_bounds =
        type_(type_id).kind == TypeKind::Projection || type_(type_id).kind == TypeKind::Opaque;
    if !has_bounds {
        return NO;
    }
    let before = TRAIL_COUNT;
    let mut owner = type_id;
    while owner != 0 {
        let first = CONDITIONS_COUNT;
        add_written_bounds(owner);
        let mut i = first;
        while i < CONDITIONS_COUNT {
            let condition = condition_with_number(i);
            i += 1;
            if condition.right != 0 {
                continue;
            }
            let own = replace_parameters(condition.left, owner);
            let bounded_type = type_part(own, USE_SELF);
            let is_about_type = if owner == type_id {
                type_(bounded_type).kind == type_(type_id).kind
            } else {
                normal_parts(bounded_type) == type_id
            };
            let is_bound_true = is_about_type && find_above(own, trait_use_id, 0);
            if is_bound_true {
                return YES;
            }
            go_back(before);
        }
        owner = type_with_bounds(owner);
    }
    return NO;
}

unsafe fn solve_dyn(trait_use_id: u32, type_id: u32) -> u32 {
    let before = TRAIL_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        let inside = type_part(type_id, i);
        let is_bound = type_(inside).kind == TypeKind::TraitUse;
        let is_bound_true = is_bound && find_above(use_of_dyn(type_id, inside), trait_use_id, 0);
        if is_bound_true {
            return YES;
        }
        go_back(before);
        i += 1;
    }
    return NO;
}

// Type of a name from the equalities of a trait and of the ones that it needs, or 0
unsafe fn equal_above(own: u32, wanted: u32, depth: u32) -> u32 {
    if depth > 20 {
        return 0;
    }
    let list = trait_conditions(type_(own).subject);
    let first = list.first;
    let count = list.count;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        i += 1;
        let used = replace_parameters(condition.left, own);
        let is_equality = condition.right != 0;
        if is_equality {
            let is_same_projection = normal_parts(used) == wanted;
            if is_same_projection {
                return replace_parameters(condition.right, own);
            }
            continue;
        }
        let is_about_parameter =
            type_(type_part(condition.left, USE_SELF)).kind == TypeKind::Parameter;
        if is_about_parameter {
            let found = equal_above(used, wanted, depth + 1);
            if found != 0 {
                return found;
            }
        }
    }
    return 0;
}

// If the use of a trait is another one, or needs it
unsafe fn find_above(own: u32, wanted: u32, depth: u32) -> bool {
    let is_found = type_(own).subject == type_(wanted).subject && is_same_use(own, wanted);
    if is_found {
        return true;
    }
    if depth > 20 {
        return false;
    }
    let list = trait_conditions(type_(own).subject);
    let first = list.first;
    let count = list.count;
    let mut i: u32 = 0;
    while i < count {
        let condition = condition_with_number(first + i);
        let is_above = condition.right == 0
            && type_(type_part(condition.left, USE_SELF)).kind == TypeKind::Parameter
            && find_above(replace_parameters(condition.left, own), wanted, depth + 1);
        if is_above {
            return true;
        }
        i += 1;
    }
    return false;
}

// Function of a TypeImpl
unsafe fn opaque_item(tree_id: u32) -> u32 {
    return tree(tree_id).other;
}

// Traits that the compiler gives itself

unsafe fn is_core_trait(meaning: u32) -> bool {
    return crate_of(meaning).name == K_CORE;
}

static mut FREEZE_TRAIT: u32 = 0;
// Turn of the facts when there are no parameters
static mut CONCRETE_TURN: u32 = 0;

// If each part of a tuple, the items of an array, or the u32 of u32 is 0..=9, have the trait
unsafe fn solve_parts(meaning: u32, type_id: u32) -> u32 {
    let mut i: u32 = 0;
    let count = if type_(type_id).kind == TypeKind::Tuple {
        type_(type_id).count
    } else {
        1
    };
    let mut answer = YES;
    while i < count {
        let of_part = type_of(TypeKind::TraitUse, meaning, type_part(type_id, i));
        let one = solve(of_part);
        if one == NO {
            return NO;
        }
        if one == MAYBE {
            answer = MAYBE;
        }
        i += 1;
    }
    return answer;
}

// A trait that only one kind of type has
unsafe fn solve_kind(type_kind: TypeKind, wanted: TypeKind) -> u32 {
    if type_kind == TypeKind::Variable {
        return MAYBE;
    }
    return if type_kind == wanted { YES } else { NO };
}

// name is Copy or Clone. core has the impls for the other types
unsafe fn solve_copy(trait_use_id: u32, type_id: u32, name: u32) -> u32 {
    let type_kind = type_(type_id).kind;
    let depends_on_parts = type_kind == TypeKind::Tuple
        || type_kind == TypeKind::Pattern
        || type_kind == TypeKind::Array && name == K_DERIVE_COPY;
    if depends_on_parts {
        return solve_parts(type_(trait_use_id).subject, type_id);
    }
    let is_copied_as_is = type_kind == TypeKind::FunctionItem
        || type_kind == TypeKind::FunctionPointer
        || type_kind == TypeKind::Closure
        || type_kind == TypeKind::Never;
    if is_copied_as_is {
        return YES;
    }
    return NO_ANSWER;
}

// The traits that the compiler gives itself. NO_ANSWER if only the impls can say it
unsafe fn solve_special(trait_use_id: u32, type_id: u32) -> u32 {
    let meaning = type_(trait_use_id).subject;
    if is_auto_trait(meaning) {
        // A parameter has only what the conditions say
        if type_(type_id).kind == TypeKind::Parameter {
            return NO;
        }
        let has_cell_inside =
            meaning == FREEZE_TRAIT && FACTS_TURN == CONCRETE_TURN && layout_of(type_id).has_cell;
        return if has_cell_inside { NO } else { YES };
    }
    // trait Name = A + B is true for all the types that have A and B
    if definition(meaning).kind == Def::TraitAlias {
        return solve_conditions(trait_conditions(meaning), trait_use_id);
    }
    if !is_core_trait(meaning) {
        return NO_ANSWER;
    }
    let name = definition(meaning).name;
    let type_kind = type_(type_id).kind;
    let is_always_true = name == K_METASIZED
        || name == K_POINTEESIZED
        || name == K_DESTRUCT
        || name == K_POINTEE
        || name == K_DISCRIMINANTKIND;
    if is_always_true {
        return YES;
    }
    if name == K_SIZED {
        let has_no_size = type_kind == TypeKind::Slice
            || type_kind == TypeKind::Dyn
            || type_kind == TypeKind::Primitive && type_(type_id).subject == K_STR;
        return if has_no_size { NO } else { YES };
    }
    if name == K_FNPTR {
        return solve_kind(type_kind, TypeKind::FunctionPointer);
    }
    if name == K_TUPLE {
        return solve_kind(type_kind, TypeKind::Tuple);
    }
    let is_copy_or_clone = name == K_DERIVE_COPY || name == K_DERIVE_CLONE;
    if is_copy_or_clone {
        return solve_copy(trait_use_id, type_id, name);
    }
    let is_call_trait = name == K_FNONCE || name == K_FNMUT || name == K_FN_TRAIT;
    if is_call_trait {
        let signature = function_signature(type_id);
        if signature == 0 {
            return NO_ANSWER;
        }
        return compare_parameters(
            type_part(trait_use_id, USE_ARGUMENT),
            type_part(signature, SIGNATURE_PARAMETERS),
        );
    }
    return NO_ANSWER;
}

// If a function with its own parameters can be called with the wanted ones. MAYBE if one
// of them is not known yet
unsafe fn compare_parameters(wanted: u32, own: u32) -> u32 {
    let was_postponing = IS_POSTPONING;
    let first = POSTPONED_COUNT;
    IS_POSTPONING = true;
    let mut answer = if make_types_equal(wanted, own) {
        YES
    } else {
        NO
    };
    IS_POSTPONING = false;
    let mut i = first;
    while i < POSTPONED_COUNT && answer != NO {
        let pair = &*POSTPONED.add(i);
        let left = without_projections(resolve_all_variables(pair.left));
        let right = without_projections(resolve_all_variables(pair.right));
        let is_not_known = can_be_any_type(left) || can_be_any_type(right);
        if is_not_known {
            answer = MAYBE;
        } else if !make_types_equal(left, right) {
            answer = NO;
        }
        i += 1;
    }
    POSTPONED_COUNT = first;
    IS_POSTPONING = was_postponing;
    return answer;
}

// Tuple of (tuple of the parameters, result) for a type that can be called, or 0
unsafe fn function_signature(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let start = STACK_COUNT;
    if type_info.kind == TypeKind::FunctionPointer {
        let mut i: u32 = 0;
        while i + 1 < type_info.count {
            push_type(type_part(type_id, i));
            i += 1;
        }
        let parameters = new_type(TypeKind::Tuple, 0, 0, start);
        push_type(parameters);
        push_type(type_part(type_id, type_info.count - 1));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    if type_info.kind == TypeKind::Closure {
        push_type(type_part(type_id, SIGNATURE_PARAMETERS));
        push_type(type_part(type_id, SIGNATURE_RESULT));
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    if type_info.kind == TypeKind::FunctionItem {
        let mut result = UNKNOWN;
        if is_constructor(type_info) {
            result = constructor_type(type_info.subject, type_id);
            let mut field = tree(fields_of(type_info.subject)).first;
            while field != 0 {
                let written = type_from(
                    child(field, FIELD_TYPE),
                    constructor_item(type_info.subject),
                );
                push_type(replace_parameters(written, type_id));
                field = tree(field).next;
            }
        } else {
            let mut parameter = first_parameter(type_info.subject);
            while parameter != 0 {
                push_type(replace_parameters(
                    parameter_type(parameter, type_info.subject),
                    type_id,
                ));
                parameter = tree(parameter).next;
            }
            result = replace_parameters(written_result(type_info.subject), type_id);
        }
        let parameters = new_type(TypeKind::Tuple, 0, 0, start);
        push_type(parameters);
        push_type(result);
        return new_type(TypeKind::Tuple, 0, 0, start);
    }
    return 0;
}

// Tree of the struct or enum of a Constructor
unsafe fn constructor_item(meaning: u32) -> u32 {
    let parent = definition(definition(meaning).parent);
    return if parent.kind == Def::Variant {
        definition(parent.parent).tree
    } else {
        parent.tree
    };
}

unsafe fn constructor_type(meaning: u32, arguments: u32) -> u32 {
    let start = STACK_COUNT;
    push_parts(arguments);
    let struct_number = tree(constructor_item(meaning)).other;
    return new_type(TypeKind::Named, struct_number, 0, start);
}

// <T as Trait>::Name

// Names that are searched now. One of them inside its own search stays as it is
static mut ACTIVE: [u32; 64] = [0; 64];
static mut ACTIVE_COUNT: usize = 0;

// Answers of normal, for the types without variables
struct Answer {
    turn: u32,
    value: u32,
}

static mut ANSWERS: *mut Answer = 0 as *mut Answer;

// Replace the names of traits by their types, where they are known
unsafe fn without_projections(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return type_id;
    }
    let can_keep = type_(type_id).has & HAS_VARIABLE == 0;
    let old = &mut *ANSWERS.add(type_id as usize);
    let is_still_right = can_keep && old.turn == FACTS_TURN;
    if is_still_right {
        return old.value;
    }
    let simpler = normal_parts(type_id);
    let answer = if type_(simpler).kind == TypeKind::Projection {
        search_projection(simpler)
    } else {
        simpler
    };
    let is_always_the_same = can_keep && ACTIVE_COUNT == 0 && DEPTH == 0;
    if is_always_the_same {
        old.turn = FACTS_TURN;
        old.value = answer;
    }
    return answer;
}

unsafe fn search_projection(projection: u32) -> u32 {
    let mut i: usize = 0;
    while i < ACTIVE_COUNT {
        if ACTIVE[i] == projection {
            return projection;
        }
        i += 1;
    }
    if ACTIVE_COUNT == 64 {
        return projection;
    }
    ACTIVE[ACTIVE_COUNT] = projection;
    ACTIVE_COUNT += 1;
    let found = projection_value(projection);
    let is_not_known = found == 0 || found == projection;
    let answer = if is_not_known {
        projection
    } else {
        without_projections(found)
    };
    ACTIVE_COUNT -= 1;
    return answer;
}

unsafe fn normal_parts(type_id: u32) -> u32 {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return type_id;
    }
    let start = STACK_COUNT;
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        push_type(without_projections(type_part(type_id, i)));
        i += 1;
    }
    return new_type(
        type_(type_id).kind,
        type_(type_id).subject,
        type_(type_id).detail,
        start,
    );
}

// The type that <T as Trait>::Name means, from the facts or from the impl for T
unsafe fn projection_value(type_id: u32) -> u32 {
    let projection = resolve_all_variables(type_id);
    let mut i: u32 = FACTS_START;
    while i < FACTS_COUNT {
        let fact = fact_with_number(i);
        let is_given = fact.right != 0 && fact.left == projection;
        if is_given {
            return fact.right;
        }
        i += 1;
    }
    let name = type_(projection).subject;
    let trait_use_id = projection_use(projection);
    let before = TRAIL_COUNT;
    let answer = solve(trait_use_id);
    let found = FOUND_IMPL;
    let arguments = FOUND_ARGUMENTS;
    let has_impl = answer != NO && found != 0;
    if has_impl {
        let alias = impl_member(found, Node::TypeAlias, definition(name).name);
        let start = STACK_COUNT;
        if alias != 0 {
            push_parts(arguments);
            push_after(projection, type_(trait_use_id).count);
            let all = new_type(TypeKind::Tuple, 0, 0, start);
            return resolve_all_variables(replace_parameters(aliased_type(alias), all));
        }
        // A special impl can leave the name to the impl that it completes
        let other = impl_with_name(trait_use_id, definition(name).name);
        if other != 0 {
            let impl_info = impl_with_number(other);
            try_impl(other, trait_use_id);
            let written = impl_member(impl_info.tree, Node::TypeAlias, definition(name).name);
            push_parts(FOUND_ARGUMENTS);
            push_after(projection, type_(trait_use_id).count);
            let all = new_type(TypeKind::Tuple, 0, 0, start);
            return resolve_all_variables(replace_parameters(aliased_type(written), all));
        }
        // type Name = default type, in the trait
        let written = child(definition(name).tree, ALIAS_TYPE);
        if tree(written).kind != Node::Nothing {
            let default_type = type_from(written, definition(name).tree);
            return replace_parameters(default_type, projection);
        }
        return 0;
    }
    if answer == NO {
        go_back(before);
        return 0;
    }
    // A bound can give the arguments of the trait
    let now = resolve_all_variables(projection);
    let special = special_value(now, resolve_all_variables(trait_use_id));
    return if special == 0 { now } else { special };
}

unsafe fn impl_with_name(trait_use_id: u32, name: u32) -> u32 {
    let mut number = first_impl_of(type_(trait_use_id).subject);
    while number != 0 {
        let impl_info = impl_with_number(number);
        let has_name_and_type = impl_member(impl_info.tree, Node::TypeAlias, name) != 0
            && may_match(impl_info.of, trait_use_id);
        if has_name_and_type {
            let before = TRAIL_COUNT;
            let answer = try_impl(number, trait_use_id);
            go_back(before);
            if answer == YES {
                return number;
            }
        }
        number = impl_info.next;
    }
    return 0;
}

// The trait of <T as Trait>::Name with its arguments
unsafe fn projection_use(type_id: u32) -> u32 {
    let start = STACK_COUNT;
    let meaning = definition(type_(type_id).subject).parent;
    let count = parameters_count(definition(meaning).tree);
    let mut i: u32 = 0;
    while i < count {
        push_type(type_part(type_id, i));
        i += 1;
    }
    return new_type(TypeKind::TraitUse, meaning, 0, start);
}

// If the trait of each <T as Trait>::Name in a type can be true
unsafe fn can_have_meaning(type_id: u32) -> bool {
    if type_(type_id).has & HAS_PROJECTION == 0 {
        return true;
    }
    let is_without_trait =
        type_(type_id).kind == TypeKind::Projection && solve(projection_use(type_id)) == NO;
    if is_without_trait {
        return false;
    }
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        if !can_have_meaning(type_part(type_id, i)) {
            return false;
        }
        i += 1;
    }
    return true;
}

unsafe fn push_after(type_id: u32, first: u32) {
    let mut i = first;
    while i < type_(type_id).count {
        push_type(type_part(type_id, i));
        i += 1;
    }
}

// Item of an impl or a trait, 0 if it is not there
unsafe fn impl_member(tree_id: u32, kind: Node, name: u32) -> u32 {
    let mut member = tree(tree_id).first;
    while member != 0 {
        let is_found = tree(member).kind == kind && tree(member).value == name;
        if is_found {
            return member;
        }
        if tree(member).kind == Node::Items {
            let found = impl_member(member, kind, name);
            if found != 0 {
                return found;
            }
        }
        member = tree(member).next;
    }
    return 0;
}

// B in dyn Trait<Name = B>, 0 if the name is not there
unsafe fn value_of_dyn(type_id: u32, name: u32) -> u32 {
    let type_info = type_(type_id);
    let mut i: u32 = 0;
    while i < type_info.count {
        let inside = type_part(type_id, i);
        let is_named_value = type_(inside).kind == TypeKind::Equal && type_(inside).subject == name;
        if is_named_value {
            return type_part(inside, EQUAL_TYPE);
        }
        i += 1;
    }
    return 0;
}

// The same with "trait Trait: Above<Name = B>", 0 if the traits above do not give the name
unsafe fn value_above_dyn(type_id: u32, number: u32) -> u32 {
    let mut i: u32 = 0;
    while i < type_(type_id).count {
        let inside = type_part(type_id, i);
        i += 1;
        if type_(inside).kind != TypeKind::TraitUse {
            continue;
        }
        let found = equal_above(use_of_dyn(type_id, inside), number, 0);
        if found != 0 {
            return found;
        }
    }
    return 0;
}

// dyn Trait<A>: Trait<A>
unsafe fn use_of_dyn(type_id: u32, inside: u32) -> u32 {
    let start = STACK_COUNT;
    push_type(type_id);
    push_parts(inside);
    return new_type(TypeKind::TraitUse, type_(inside).subject, 0, start);
}

// The value of a name from the bounds of its type, 0 if they do not say it
unsafe fn value_by_bounds(type_id: u32, number: u32) -> u32 {
    let mut owner = type_id;
    while owner != 0 {
        let first = CONDITIONS_COUNT;
        add_written_bounds(owner);
        let mut i = first;
        while i < CONDITIONS_COUNT {
            let condition = condition_with_number(i);
            i += 1;
            let left = replace_parameters(condition.left, owner);
            if condition.right == 0 {
                let found = equal_above(left, number, 0);
                if found != 0 {
                    return found;
                }
            } else if normal_parts(left) == number {
                return replace_parameters(condition.right, owner);
            }
        }
        owner = type_with_bounds(owner);
    }
    return 0;
}

// Names of the traits that the compiler gives, and of dyn Trait
unsafe fn special_value(number: u32, trait_use_id: u32) -> u32 {
    let type_id = resolve_variable(type_part(number, USE_SELF));
    let type_info = type_(type_id);
    let name = type_(number).subject;
    if type_info.kind == TypeKind::Dyn {
        let found = value_of_dyn(type_id, name);
        if found != 0 {
            return found;
        }
        let found_above = value_above_dyn(type_id, number);
        if found_above != 0 {
            return found_above;
        }
    }
    let is_only_known_by_bounds =
        type_info.kind == TypeKind::Projection || type_info.kind == TypeKind::Opaque;
    if is_only_known_by_bounds {
        let found = value_by_bounds(type_id, number);
        if found != 0 {
            return found;
        }
    }
    let is_other_trait = !is_core_trait(type_(trait_use_id).subject);
    if is_other_trait {
        return 0;
    }
    let trait_word = definition(type_(trait_use_id).subject).name;
    if trait_word == K_FNONCE {
        let signature = function_signature(type_id);
        return if signature == 0 {
            0
        } else {
            type_part(signature, SIGNATURE_RESULT)
        };
    }
    if trait_word == K_POINTEE {
        return metadata(type_id);
    }
    if trait_word == K_DISCRIMINANTKIND {
        return discriminant_type(type_id);
    }
    return 0;
}

// What a pointer to this type has more than its address
unsafe fn metadata(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    let has_length = type_info.kind == TypeKind::Slice
        || type_info.kind == TypeKind::Primitive && type_info.subject == K_STR;
    if has_length {
        return primitive_type(K_USIZE);
    }
    if type_info.kind == TypeKind::Dyn {
        return named_type(core_item(b"ptr", b"DynMetadata"), type_id);
    }
    let is_not_known = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Projection
        || type_info.kind == TypeKind::Opaque;
    if is_not_known {
        return 0;
    }
    if type_info.kind == TypeKind::Parameter {
        return if is_sized(type_id) { UNIT } else { 0 };
    }
    if is_named(type_info, Def::Struct) {
        let struct_tree = definition(type_info.subject).tree;
        let last = tree(child(struct_tree, STRUCT_FIELDS)).last;
        if last != 0 {
            let last_type = type_from(child(last, FIELD_TYPE), definition(type_info.subject).tree);
            return metadata(without_projections(replace_parameters(last_type, type_id)));
        }
    }
    return UNIT;
}

unsafe fn discriminant_type(type_id: u32) -> u32 {
    let type_info = type_(type_id);
    if is_named(type_info, Def::Enum) {
        // #[repr(i8)] gives the type
        let written = repr_of(type_tree(type_id)).integer;
        return primitive_type(if written == 0 { K_ISIZE } else { written });
    }
    let is_not_concrete = type_info.kind == TypeKind::Variable
        || type_info.kind == TypeKind::Parameter
        || type_info.kind == TypeKind::Projection;
    return if is_not_concrete {
        0
    } else {
        primitive_type(K_U8)
    };
}

// The type with all that is known now, and the names of traits like T::Item replaced
unsafe fn simplest_type(type_id: u32) -> u32 {
    return resolve_all_variables(without_projections(resolve_all_variables(type_id)));
}
