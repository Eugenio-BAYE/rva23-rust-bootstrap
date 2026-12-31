// Copyright (C) 2026 Eugenio BAYE

// The functions and constants that have a name in an impl without a trait, or in a trait. For
// a.push(1), the members with the name push are the possible functions

struct Member {
    // Impl or Trait
    owner: u32,
    tree: u32,
    next: u32,
}

static mut MEMBERS: *mut Member = 0 as *mut Member;
static mut MEMBERS_COUNT: u32 = 0;
// By name
static mut MEMBER_FIRST: *mut u32 = 0 as *mut u32;

unsafe fn first_member_with_name(name: u32) -> u32 {
    return *MEMBER_FIRST.add(name as usize);
}

unsafe fn member_with_number<'a>(number: u32) -> &'a mut Member {
    return &mut *MEMBERS.add(number as usize);
}

unsafe fn add_members(list: u32, owner: u32) {
    let mut member = tree(list).first;
    while member != 0 {
        let kind = tree(member).kind;
        if kind == Node::Items {
            add_members(member, owner);
        }
        let is_member = kind == Node::Function || kind == Node::Constant;
        if is_member {
            MEMBERS_COUNT += 1;
            let first = MEMBER_FIRST.add(tree(member).value as usize);
            *member_with_number(MEMBERS_COUNT) = Member {
                owner,
                tree: member,
                next: *first,
            };
            *first = MEMBERS_COUNT;
        }
        member = tree(member).next;
    }
}
