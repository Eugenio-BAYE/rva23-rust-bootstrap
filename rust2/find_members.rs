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
    let mut i = tree(attribute).other as usize + 2;
    while token(i).kind == TokenKind::Name || is_symbol(i, b',') {
        let text = token_text(token(i));
        if same_text(text, name) {
            return true;
        }
        i += 1;
    }
    return false;
}

unsafe fn is_stable_for(member: u32, root: u32) -> bool {
    let place = find_attribute(member, K_UNSTABLE);
    // The functions of the crate itself
    let owner = definition(root).owner;
    let is_in_crate = member > crate_(owner).trees
        && (owner == CRATES_COUNT || member <= crate_(owner + 1).trees);
    if is_in_crate {
        return true;
    }
    let is_always_stable = place == 0 || token(place + 1).value != K_FEATURE;
    if is_always_stable {
        return true;
    }
    let name = text_value(token(place + 3).kind, token_text(token(place + 3)));
    let mut attribute = attributes_of(definition(root).tree);
    while attribute != 0 {
        let is_allowed = meta_name(attribute) == K_FEATURE && has_feature(attribute, name);
        if is_allowed {
            return true;
        }
        attribute = tree(attribute).next;
    }
    return false;
}

impl Body {
    // If a member can be used in this pass of find_member
    unsafe fn is_in_pass(&self, member: &Member, pass: u32, type_id: u32, module: u32) -> bool {
        let is_trait = tree(member.owner).kind == Node::Trait;
        if pass == 0 {
            return if is_trait {
                has_rigid(type_id)
            } else {
                can_see_member(member, module)
            };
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
            let is_trait = tree(member.owner).kind == Node::Trait;
            let has_self = tree(member.tree).kind == Node::Function
                && tree(first_parameter(member.tree)).kind == Node::SelfParameter;
            let can_use = !is_method || has_self;
            let is_stable = ALLOWS_UNSTABLE || is_stable_for(member.tree, crate_of(module).root);
            let is_tried_now =
                can_use && is_stable && self.is_in_pass(member, pass, type_id, module);
            if is_tried_now {
                let waits = WAITS_COUNT;
                let answer = self.try_member(member.owner, member.tree, type_id, is_method);
                WAITS_COUNT = waits;
                let is_bound = is_trait && FOUND_BOUND && is_rigid(MEMBER_SELF);
                go_back(before);
                let is_possible = answer != NO && (pass > 0 || !is_trait || is_bound);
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
        // First the impls without trait, and the traits in the conditions
        let mut pass: u32 = 0;
        while pass < 2 {
            let best = self.best_member(type_id, name, module, is_method, pass);
            if best.number != 0 {
                let member = member_with_number(best.number);
                self.try_member(member.owner, member.tree, type_id, is_method);
                let is_only_type_sure =
                    best.answer == MAYBE && tree(member.owner).kind == Node::Trait;
                if is_only_type_sure {
                    // Only the type is sure, not the arguments of the trait
                    go_back(before);
                    self.unify_member(member.owner, member.tree, type_id, is_method);
                }
                return member.tree;
            }
            pass += 1;
        }
        return 0;
    }

    unsafe fn unify_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> bool {
        let own = self_type(owner);
        let written = if is_method {
            self_parameter_type(first_parameter(member), member)
        } else {
            own
        };
        // Most members with this name are for other types. This says it without new variables
        if !may_match(written, type_id) {
            return false;
        }
        let arguments = new_arguments(parameters_count(owner));
        MEMBER_ARGUMENTS = arguments;
        MEMBER_SELF = without_trait_names(replace_parameters(own, arguments));
        if !is_method {
            return make_types_equal(MEMBER_SELF, type_id);
        }
        // The type of self can have parameters of the function
        let all = parameters_count(member);
        let start = STACK_COUNT;
        push_parts(arguments);
        while ((STACK_COUNT - start) as u32) < all {
            push_type(new_variable(ANY));
        }
        let with_own = new_type(TypeKind::Tuple, 0, 0, start);
        METHOD_ARGUMENTS = with_own;
        return make_types_equal(
            without_trait_names(replace_parameters(written, with_own)),
            type_id,
        );
    }

    // If a member is for this type: YES, NO, or MAYBE
    unsafe fn try_member(&self, owner: u32, member: u32, type_id: u32, is_method: bool) -> u32 {
        FOUND_BOUND = false;
        if !self.unify_member(owner, member, type_id, is_method) {
            return NO;
        }
        let arguments = MEMBER_ARGUMENTS;
        let method_arguments = METHOD_ARGUMENTS;
        let own = MEMBER_SELF;
        if tree(owner).kind == Node::Trait {
            let is_self_unknown = is_unknown(resolve_variable(own));
            if is_self_unknown {
                return NO;
            }
            let start = STACK_COUNT;
            push_parts(arguments);
            let trait_use_id = new_type(TypeKind::TraitUse, tree(owner).other, 0, start);
            return solve(trait_use_id);
        }
        let list = &mut *ITEM_LISTS.add(owner as usize);
        if !list.is_ready {
            list.is_ready = true;
            list.first = CONDITIONS_COUNT;
            add_conditions(owner);
            list.count = CONDITIONS_COUNT - list.first;
        }
        let first = list.first;
        let count = list.count;
        let mut i: u32 = 0;
        while i < count {
            let condition = condition_with_number(first + i);
            let is_condition_false = if condition.right == 0 {
                solve(replace_parameters(condition.left, arguments)) == NO
            } else {
                !can_be_equal(condition, arguments)
            };
            if is_condition_false {
                return NO;
            }
            i += 1;
        }
        let has_no_result = is_method && !self.can_have_result(member, method_arguments);
        return if has_no_result { NO } else { YES };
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
    unsafe fn is_in_scope(&self, meaning: u32, module: u32) -> bool {
        let mut owner = outside_item(self.item);
        if owner == 0 {
            owner = definition(module).impl_around;
        }
        if owner != 0 {
            let is_own_trait = tree(owner).kind == Node::Trait && tree(owner).other == meaning;
            if is_own_trait {
                return true;
            }
            let trait_use_id = if tree(owner).kind == Node::Impl {
                impl_trait(owner)
            } else {
                0
            };
            let is_trait_of_impl = trait_use_id != 0 && type_(trait_use_id).subject == meaning;
            if is_trait_of_impl {
                return true;
            }
        }
        let mut around = module;
        while around != 0 {
            let mut inside = first_binding_inside(around);
            while inside != 0 {
                let binding_info = binding_with_number(inside);
                if binding_info.definition == meaning {
                    return true;
                }
                inside = binding_info.after;
            }
            let mut unnamed = first_unnamed_import_of(around);
            while unnamed != 0 {
                let import_info = import_with_number(unnamed);
                if import_info.definition == meaning {
                    return true;
                }
                unnamed = import_info.after;
            }
            if definition(around).kind == Def::Module {
                break;
            }
            around = definition(around).parent;
        }
        let prelude = crate_of(module).prelude;
        if prelude == 0 {
            return false;
        }
        let inside = find_binding(prelude, TYPES, definition(meaning).name);
        return inside != 0 && bound_definition(inside) == meaning;
    }
}
