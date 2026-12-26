// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// dyn Trait. The table of a type for a trait has the function that drops it (or 0), its
// size, its alignment, the functions of the trait, and the tables of the traits that it
// needs
//
// With &dyn Trait, the real type of the value is not known when the program is compiled. So
// the reference has two addresses: the value, and the table of its type. A call reads the
// address of the function in the table

const TABLE_SIZE_WORD: u32 = 1;
const TABLE_ALIGN_WORD: u32 = 2;
const TABLE_FUNCTIONS: u32 = 3;

// By TraitUse whose first part is the type
static mut TABLES: *mut u64 = 0 as *mut u64;

// Main trait of dyn Trait for a type. The definition is 0 if there is none
unsafe fn main_trait(d: u32, t: u32) -> u32 {
    let start = STACK_COUNT;
    push(t);
    let mut i: u32 = 0;
    while i < type_(d).count {
        let p = part(d, i);
        let is_main =
            type_(p).is == Is::TraitUse && tree(definition(type_(p).a).tree).flags & FLAG_AUTO == 0;
        if is_main {
            push_parts(p);
            return new_type(Is::TraitUse, type_(p).a, 0, start);
        }
        i += 1;
    }
    return new_type(Is::TraitUse, 0, 0, start);
}

// Number of the function f in its trait, or the count of functions if f is 0
unsafe fn function_number(t: u32, f: u32, first: u32) -> u32 {
    let mut n = first;
    let mut m = tree(t).first;
    while m != 0 {
        if m == f {
            return n;
        }
        if tree(m).kind == Node::Function {
            n += 1;
        }
        if tree(m).kind == Node::Items {
            n = function_number(m, f, n);
            let is_found = f != 0 && n > 0 && is_inside_items(m, f);
            if is_found {
                return n;
            }
        }
        m = tree(m).next;
    }
    return n;
}

unsafe fn is_inside_items(t: u32, f: u32) -> bool {
    let mut m = tree(t).first;
    while m != 0 {
        let is_inside = m == f || tree(m).kind == Node::Items && is_inside_items(m, f);
        if is_inside {
            return true;
        }
        m = tree(m).next;
    }
    return false;
}

// A function that dyn Trait can have: with self, without types to choose, and without
// where Self: Sized
unsafe fn is_in_table(f: u32) -> bool {
    let has_own_parameters =
        has_own_code(f) || parameters_count(f) > parameters_count(outside_item(f));
    if has_own_parameters {
        return false;
    }
    let mut p = tree(child(f, FUNCTION_WHERE)).first;
    while p != 0 {
        if is_self_path(child(p, PREDICATE_TYPE)) {
            let mut b = tree(child(p, PREDICATE_BOUNDS)).first;
            while b != 0 {
                let path = bound_path(b);
                let needs_size = path != 0 && definition(tree(path).other).name == K_SIZED;
                if needs_size {
                    return false;
                }
                b = tree(b).next;
            }
        }
        p = tree(p).next;
    }
    return true;
}

unsafe fn fill_table(of: u32, t: u32, words: *mut u64, first: u32) -> u32 {
    let mut n = first;
    let mut m = tree(t).first;
    while m != 0 {
        if tree(m).kind == Node::Items {
            n = fill_table(of, m, words, n);
        }
        if tree(m).kind == Node::Function {
            if is_in_table(m) {
                let start = STACK_COUNT;
                push_parts(of);
                *words.add(n as usize) =
                    address_of(table_function(new_type(Is::FunctionItem, m, 0, start)));
            }
            n += 1;
        }
        m = tree(m).next;
    }
    return n;
}

unsafe fn table_function(t: u32) -> u32 {
    let f = type_(t).a;
    let own = parameter_type(tree(child(f, FUNCTION_PARAMETERS)).first, f);
    // The table has only the address of self
    let is_self = type_(own).is == Is::Parameter && type_(own).a == 0;
    if is_self {
        return instance(POINTER_SHIM, t, UNIT);
    }
    choose_function(t);
    return found_instance(t);
}

// The trait n that a trait needs, or 0 after the last one
unsafe fn needed_trait(of: u32, n: u32) -> u32 {
    if type_(of).a == 0 {
        return 0;
    }
    let l = trait_conditions(type_(of).a);
    let first = l.first;
    let count = l.count;
    let mut left = n;
    let mut i: u32 = 0;
    while i < count {
        let c = &*CONDITIONS.add((first + i) as usize);
        let is_trait_of_parameter = c.right == 0
            && type_(part(c.left, 0)).is == Is::Parameter
            && definition(type_(c.left).a).name != K_SIZED;
        if is_trait_of_parameter {
            if left == 0 {
                return finish(replace(c.left, of));
            }
            left -= 1;
        }
        i += 1;
    }
    return 0;
}

unsafe fn table(of: u32) -> u64 {
    let at = TABLES.add(of as usize);
    if *at != 0 {
        return *at;
    }
    let d = type_(of).a;
    let t = part(of, 0);
    let functions = if d == 0 {
        0
    } else {
        function_number(definition(d).tree, 0, 0)
    };
    let mut needed: u32 = 0;
    while needed_trait(of, needed) != 0 {
        needed += 1;
    }
    let words = new_memory((TABLE_FUNCTIONS + functions + needed) as u64 * 8, 8) as *mut u64;
    *at = words as u64;
    let l = layout(t);
    *words.add(TABLE_SIZE_WORD as usize) = l.size;
    *words.add(TABLE_ALIGN_WORD as usize) = l.align;
    if needs_drop(t) {
        *words = address_of(instance(DROP, t, UNIT));
    }
    if d != 0 {
        fill_table(of, definition(d).tree, words, TABLE_FUNCTIONS);
    }
    let mut i: u32 = 0;
    while i < needed {
        *words.add((TABLE_FUNCTIONS + functions + i) as usize) = table(needed_trait(of, i));
        i += 1;
    }
    return *at;
}

unsafe fn is_needed(of: u32, wanted: u32, depth: u32) -> bool {
    if of == wanted {
        return true;
    }
    if depth > 20 {
        return false;
    }
    let mut i: u32 = 0;
    loop {
        let one = needed_trait(of, i);
        if one == 0 {
            return false;
        }
        if is_needed(one, wanted, depth + 1) {
            return true;
        }
        i += 1;
    }
}

impl Builder {
    unsafe fn table_word(&mut self, table_at: u32, word: u32, to: u32) {
        let at = self.space(8, 8);
        self.emit(Op::Move, 8, 0, at, table_at, word * 8);
        self.emit(Op::Load, 0, 0, to, at, 8);
    }

    // Place in the frame of the table for wanted, from the table for a trait that needs it
    unsafe fn find_table(&mut self, table_at: u32, of: u32, wanted: u32) -> u32 {
        if of == wanted {
            return table_at;
        }
        let functions = if type_(of).a == 0 {
            0
        } else {
            function_number(definition(type_(of).a).tree, 0, 0)
        };
        let mut i: u32 = 0;
        loop {
            let one = needed_trait(of, i);
            if one == 0 {
                fail_type(b"no table for ", wanted);
            }
            if is_needed(one, wanted, 0) {
                let at = self.space(8, 8);
                self.table_word(table_at, TABLE_FUNCTIONS + functions + i, at);
                return self.find_table(at, one, wanted);
            }
            i += 1;
        }
    }

    // The arguments are ready. The first one has the address of the value and its table
    unsafe fn call_table(&mut self, t: u32, start: usize, to: u32, result: u32) {
        let f = type_(t).a;
        let owner = outside_item(f);
        let first = STACK_COUNT;
        let mut i: u32 = 0;
        while i < parameters_count(owner) {
            push(part(t, i));
            i += 1;
        }
        let of = new_type(Is::TraitUse, tree(owner).other, 0, first);
        let own = ARGUMENTS[start];
        let table_at = self.find_table(own + 8, main_trait(part(t, 0), part(t, 0)), of);
        let function = self.space(8, 8);
        self.table_word(
            table_at,
            TABLE_FUNCTIONS + function_number(owner, f, 0),
            function,
        );
        ARGUMENTS[start + 1] = primitive(K_USIZE);
        let passed = pass(start, to, result);
        self.emit(Op::CallPointer, 0, 0, function, passed, 0);
    }

    // Call dyn Fn. The arguments become a tuple
    unsafe fn call_dyn(&mut self, p: &Slot, start: usize, to: u32, result: u32) {
        let of = main_trait(p.kind, p.kind);
        let owner = definition(type_(of).a).tree;
        let is_not_function = type_(of).a == 0 || !is_function_trait(type_(of).a);
        if is_not_function {
            fail_type(b"call that is not done: ", p.kind);
        }
        let mut f = tree(owner).first;
        while tree(f).kind != Node::Function {
            f = tree(f).next;
        }
        let tuple_kind = part(of, 1);
        let tuple = self.temporary(tuple_kind);
        let mut i: u32 = 0;
        while i < type_(tuple_kind).count {
            self.copy(
                tuple + field_offset(tuple_kind, 0, i) as u32,
                ARGUMENTS[start + i as usize * 2],
                layout(part(tuple_kind, i)).size,
            );
            i += 1;
        }
        ARGUMENTS_COUNT = start;
        let at = self.space(16, 8);
        self.address(p, at);
        if definition(type_(of).a).name == K_FNONCE {
            self.move_out(p);
        }
        push_argument(at, type_of(Is::Pointer, 1, p.kind));
        push_argument(tuple, tuple_kind);
        let first = STACK_COUNT;
        push_parts(of);
        self.call_table(new_type(Is::FunctionItem, f, 0, first), start, to, result);
    }

    // Function that calls another one, for what has no address of its own
    unsafe fn shim_code(&mut self, t: u32, is_pointer: bool) {
        let signature = finish(function_signature(t));
        let result = part(signature, 1);
        let types = part(signature, 0);
        let to = self.temporary(result);
        let start = begin_arguments();
        let mut i: u32 = 0;
        while i < type_(types).count {
            let one = part(types, i);
            let is_pointer_self = i == 0 && is_pointer;
            push_argument(
                if is_pointer_self {
                    self.space(8, 8)
                } else {
                    self.temporary(one)
                },
                one,
            );
            i += 1;
        }
        self.arguments_end = self.top;
        if is_pointer {
            let p = new_place(true, ARGUMENTS[start], ARGUMENTS[start + 1]);
            let own = self.temporary(p.kind);
            self.load(&p, own);
            ARGUMENTS[start] = own;
        }
        self.call_function(t, start, to, result);
    }
}
