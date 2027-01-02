// Copyright (C) 2026 Eugenio BAYE

// Several places at the left of =
#![no_std]
struct Four(u64, u8, u64, u64);
struct Pair {
    left: u64,
    right: u64,
}
static mut DROPS: u64 = 0;
struct Loud(u64);
impl Drop for Loud {
    fn drop(&mut self) {
        unsafe { DROPS = DROPS * 10 + self.0 }
    }
}
struct Louds {
    a: Loud,
    b: Loud,
    c: Loud,
}
// The parts without a place are dropped before the old value of the places
fn drops_unused_first() {
    let mut kept = Loud(1);
    (.., kept, _) = (Loud(2), Loud(3), Loud(4));
    Louds { b: kept, a: _, .. } = Louds {
        a: Loud(5),
        b: Loud(6),
        c: Loud(7),
    };
    let _ = kept.0;
}
// A variable keeps the parts without a place, and drops them at its end
fn keeps_unused_in_variable(takes_inside: bool) -> u64 {
    unsafe { DROPS = 0 }
    {
        let values = (Loud(1), (Loud(2), Loud(3)), [Loud(4), Loud(5)]);
        let mut kept = Loud(6);
        if takes_inside {
            (_, (kept, _), _) = values;
        } else {
            (kept, ..) = values;
            let (_, still_there) = &values.1;
            unsafe { DROPS = DROPS * 10 + still_there.0 }
        }
        unsafe { DROPS = DROPS * 10 + kept.0 }
    }
    unsafe { DROPS }
}
struct Group {
    pair: (u64, u8),
    list: [u64; 4],
}
fn takes_parts_of_fields() -> u64 {
    let (first, second, last);
    Group {
        pair: (first, ..),
        list: [second, .., last],
    } = Group {
        pair: (1, 2),
        list: [3, 4, 5, 6],
    };
    first * 100 + second * 10 + last
}
fn exchanges_parts_of_itself() -> u64 {
    let mut pair = (7u64, 8u64);
    (pair.1, pair.0) = pair;
    pair.0 * 10 + pair.1
}
pub fn test() -> u64 {
    let from_variables = keeps_unused_in_variable(true) * 3 + keeps_unused_in_variable(false);
    unsafe { DROPS = 0 }
    drops_unused_first();
    let first_drops = unsafe { DROPS };
    unsafe { DROPS = 0 }
    let (mut a, mut b, mut c) = (1u64, 2u64, 3u64);
    (a, b) = (b, a);
    let mut s = a * 10 + b;
    (a, .., b) = (4, 'x', "y", 5);
    s = s * 31 + a * 10 + b;
    (.., c) = (6u8, c + 7);
    (.., b, _) = (0, 8, 9);
    s = s * 31 + a + b * 10 + c * 100;
    [a, .., b] = [1, 2, 3, 4];
    [.., c, _] = [5, 6, 7];
    [a, b, ..] = [b, a];
    s = s * 31 + a * 100 + b * 10 + c;
    Four(a, ..) = Four(1, 2, 3, 4);
    Four(.., b, _) = Four(5, 6, 7, 8);
    Pair { right: c, .. } = Pair { left: 2, right: 3 };
    s = s * 31 + a * 100 + b * 10 + c;
    let mut list = [0u64; 3];
    ((list[0], ..), [.., list[2]]) = ((3, 'x'), [1, 2]);
    (list[1], ..) = (list[0] + list[2], Loud(1), Loud(2));
    (_, ..) = (Loud(3), Loud(4));
    (..) = (1, 2);
    for x in list {
        s = s * 31 + x;
    }
    s * 10000
        + unsafe { DROPS }
        + first_drops * 7
        + from_variables * takes_parts_of_fields()
        + exchanges_parts_of_itself()
}
