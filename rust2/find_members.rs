// Copyright (C) 2026 Eugenio BAYE

// Which function a name means for a type. find_member looks first in the impls without trait and in
// the traits that the conditions give, like T: Clone. Then it looks in the traits that the
// module can use

struct FoundMember {
    // 0 if there is none
    number: u32,
    answer: u32,
}

// Another crate must write #![feature(a)] to use a function with #[unstable(feature = "a")]. Such a
// function is only used if there is no other one
static mut ALLOWS_UNSTABLE: bool = false;

// If a condition like I: Iterator<Item = u8> can be true for these arguments
unsafe fn can_be_equal(condition: &Condition, arguments: u32) -> bool {
    let left = simplest_type(replace_parameters(condition.left, arguments));
    let right = simplest_type(replace_parameters(condition.right, arguments));
    return can_be_any_type(left) || can_be_any_type(right) || make_types_equal(left, right);
}

// If a function of an impl without trait can be used in this module
unsafe fn can_see_member(member: &Member, module: u32) -> bool {
    let own_module = tree(member.owner).other;
    let is_known = own_module != 0 && module != 0;
    return !is_known || is_visible(visibility_module(member.tree, own_module), module);
}

// If a name is in #![feature(...)]
unsafe fn has_feature(attribute: u32, name: &[u8]) -> bool {
    // After feature(
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        if same_text(token_text(token(i)), name) {
            return true;
        }
        i += 1;
    }
    return false;
}

// If the crate with this root can use a function: it is stable, or it is in the crate, or the crate
// has the feature
unsafe fn is_stable_for(member: u32, root: u32) -> bool {
    let attribute_place = find_attribute(member, K_UNSTABLE);
    let owner = definition(root).owner;
    let is_in_crate = member > crate_(owner).trees
        && (owner == CRATES_COUNT || member <= crate_(owner + 1).trees);
    if is_in_crate {
        return true;
    }
    // The tokens from this place: ( feature = "a"
    let is_unstable = attribute_place != 0 && token(attribute_place + 1).value == K_FEATURE;
    if !is_unstable {
        return true;
    }
    let name_token = token(attribute_place + 3);
    let feature = text_value(name_token.kind, token_text(name_token));
    let mut attribute = attributes_of(definition(root).tree);
    while attribute != 0 {
        let is_allowed = meta_name(attribute) == K_FEATURE && has_feature(attribute, feature);
        if is_allowed {
            return true;
        }
        attribute = tree(attribute).next;
    }
    return false;
}

// If the module, or a block between it and the code, has a name for this trait
unsafe fn has_name_in(module: u32, wanted_trait: u32) -> bool {
    let mut around = module;
    while around != 0 {
        let mut binding = first_binding_inside(around);
        while binding != 0 {
            let binding_info = binding_with_number(binding);
            if binding_info.definition == wanted_trait {
                return true;
            }
            binding = binding_info.after;
        }
        // use Trait as _
        let mut unnamed = first_unnamed_import_of(around);
        while unnamed != 0 {
            let import_info = import_with_number(unnamed);
            if import_info.definition == wanted_trait {
                return true;
            }
            unnamed = import_info.after;
        }
        if definition(around).kind == Def::Module {
            return false;
        }
        around = definition(around).parent;
    }
    return false;
}

unsafe fn is_in_prelude(module: u32, wanted_trait: u32) -> bool {
    let prelude = crate_of(module).prelude;
    if prelude == 0 {
        return false;
    }
    let binding = find_binding(prelude, TYPES, definition(wanted_trait).name);
    return binding != 0 && bound_definition(binding) == wanted_trait;
}

// First the impls without trait, and the traits in the conditions
const PASS_WITHOUT_IMPORTS: u32 = 0;
// Then the traits that the module can use
const PASS_WITH_IMPORTS: u32 = 1;

impl Body {
    // If a member can be used in this pass of find_member
    unsafe fn is_in_pass(&self, member: &Member, pass: u32, type_id: u32, module: u32) -> bool {
        let is_trait = tree(member.owner).kind == Node::Trait;
        if pass == PASS_WITHOUT_IMPORTS {
            if is_trait {
                return has_rigid(type_id);
            }
            return can_see_member(member, module);
        }
        return is_trait && self.is_in_scope(tree(member.owner).other, module);
    }

    // Try all the members with this name in one pass. The first sure answer is better than
    // the ones that are only possible
    unsafe fn best_member(
        &self,
        type_id: u32,
        name: u32,
        module: u32,
        is_method: bool,
        pass: u32,
    ) -> FoundMember {
        let before = TRAIL_COUNT;
        let mut best = FoundMember {
            number: 0,
            answer: NO,
        };
        let mut number = first_member_with_name(name);
        while number != 0 {
            let member = member_with_number(number);
            let has_self = tree(member.tree).kind == Node::Function
                && tree(first_parameter(member.tree)).kind == Node::SelfParameter;
            let has_right_kind = has_self || !is_method;
            let is_stable = ALLOWS_UNSTABLE || is_stable_for(member.tree, crate_of(module).root);
            let is_tried_now =
                has_right_kind && is_stable && self.is_in_pass(member, pass, type_id, module);
            if is_tried_now {
                let waits = WAITS_COUNT;
                let answer = self.try_member(member.owner, member.tree, type_id, is_method);
                WAITS_COUNT = waits;
                let is_from_condition = FOUND_BOUND && is_rigid(MEMBER_SELF);
                go_back(before);
                let is_found_in_pass = pass == PASS_WITH_IMPORTS
                    || tree(member.owner).kind != Node::Trait
                    || is_from_condition;
                let is_possible = answer != NO && is_found_in_pass;
                let is_better =
                    is_possible && (best.number == 0 || best.answer == MAYBE && answer == YES);
                if is_better {
                    best.number = number;
                    best.answer = answer;
                }
            }
            number = member.next;
        }
        return best;
    }

    // Function or constant that a type has. For a method, type_id is the type of self. The
    // arguments of the impl or of the trait are in MEMBER_ARGUMENTS
    unsafe fn find_member(&self, type_id: u32, name: u32, module: u32, is_method: bool) -> u32 {
        let before = TRAIL_COUNT;
        let mut pass = PASS_WITHOUT_IMPORTS;
        while pass <= PASS_WITH_IMPORTS {
            let best = self.best_member(type_id, name, module, is_method, pass);
            if best.number != 0 {
                let member = member_with_number(best.number);
                self.try_member(member.owner, member.tree, type_id, is_method);
                let are_arguments_unsure =
                    best.answer == MAYBE && tree(member.owner).kind == Node::Trait;
                if are_arguments_unsure {
                    // Forget the arguments of the trait, and keep only the type
                    go_back(before);
                    self.unify_member(member.owner, member.tree, type_id, is_method);
                }
                return member.tree;
            }
            pass += 1;
        }
        return 0;
    }

    // Make self of this member the same type as type_id. False if this is not possible
    unsafe fn unify_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> bool {
        let own_type = self_type(owner);
        let mut written = own_type;
        if is_method {
            written = self_parameter_type(first_parameter(member), member);
        }
        // Most members with this name are for other types. This says it without new variables
        if !may_match(written, type_id) {
            return false;
        }
        MEMBER_ARGUMENTS = new_arguments(parameters_count(owner));
        MEMBER_SELF = without_trait_names(replace_parameters(own_type, MEMBER_ARGUMENTS));
        if !is_method {
            return make_types_equal(MEMBER_SELF, type_id);
        }
        // The type of self can have parameters of the function
        let start = STACK_COUNT;
        push_parts(MEMBER_ARGUMENTS);
        while ((STACK_COUNT - start) as u32) < parameters_count(member) {
            push_type(new_variable(ANY));
        }
        METHOD_ARGUMENTS = new_type(TypeKind::Tuple, 0, 0, start);
        let self_type = without_trait_names(replace_parameters(written, METHOD_ARGUMENTS));
        return make_types_equal(self_type, type_id);
    }

    // If a member is for this type: YES, NO, or MAYBE
    unsafe fn try_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> u32 {
        FOUND_BOUND = false;
        if !self.unify_member(owner, member, type_id, is_method) {
            return NO;
        }
        // The questions below can change MEMBER_ARGUMENTS and METHOD_ARGUMENTS
        let arguments = MEMBER_ARGUMENTS;
        let method_arguments = METHOD_ARGUMENTS;
        if tree(owner).kind == Node::Trait {
            if is_unknown(resolve_variable(MEMBER_SELF)) {
                return NO;
            }
            let start = STACK_COUNT;
            push_parts(arguments);
            return solve(new_type(TypeKind::TraitUse, tree(owner).other, 0, start));
        }
        let list = conditions_of(owner);
        let mut i: u32 = 0;
        while i < list.count {
            let condition = condition_with_number(list.first + i);
            let is_possible = if condition.right == 0 {
                solve(replace_parameters(condition.left, arguments)) != NO
            } else {
                can_be_equal(condition, arguments)
            };
            if !is_possible {
                return NO;
            }
            i += 1;
        }
        let has_no_result = is_method && !self.can_have_result(member, method_arguments);
        if has_no_result {
            return NO;
        }
        return YES;
    }

    // A method of an impl without trait is not used if its result has no meaning, like
    // <&List<T> as IntoIterator>::IntoIter when List<T> is only a list for T: Copy. rustc
    // does the same, and then tries the methods of the type behind
    unsafe fn can_have_result(&self, method: u32, arguments: u32) -> bool {
        let result = result_from(child(method, FUNCTION_RESULT), method);
        return can_have_meaning(replace_parameters(result, arguments));
    }

    // If the module can use the methods of a trait: the trait has a name there, in a block
    // around or in the prelude, or it is the trait of the item or of the impl around it
    unsafe fn is_in_scope(&self, wanted_trait: u32, module: u32) -> bool {
        return self.is_trait_around(wanted_trait, module)
            || has_name_in(module, wanted_trait)
            || is_in_prelude(module, wanted_trait);
    }

    // In trait T { .. } and in impl T for X { .. }, T can be used
    unsafe fn is_trait_around(&self, wanted_trait: u32, module: u32) -> bool {
        let mut owner = outside_item(self.item);
        if owner == 0 {
            owner = definition(module).impl_around;
        }
        if owner == 0 {
            return false;
        }
        if tree(owner).kind == Node::Trait {
            return tree(owner).other == wanted_trait;
        }
        if tree(owner).kind != Node::Impl {
            return false;
        }
        let trait_use_id = impl_trait(owner);
        return trait_use_id != 0 && type_(trait_use_id).subject == wanted_trait;
    }
}
