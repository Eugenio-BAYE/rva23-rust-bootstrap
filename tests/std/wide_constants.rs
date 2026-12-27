// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Constants that are arguments of a type: all their bits and their sign must be kept

struct Range<const LOWEST: i128, const HIGHEST: i128>;
impl<const LOWEST: i128, const HIGHEST: i128> Range<LOWEST, HIGHEST> {
    const LENGTH: i128 = HIGHEST - LOWEST;
    const FIRST: i128 = LOWEST;
    fn show() {
        println!("{LOWEST} {HIGHEST} {}", Self::LENGTH);
    }
}

struct Mixed<const A: i8, const B: i64, const C: u128, const D: char, const E: bool>;
impl<const A: i8, const B: i64, const C: u128, const D: char, const E: bool> Mixed<A, B, C, D, E> {
    fn show() {
        println!("{A} {B} {C} {D} {E}");
    }
}

// The same type, for all the ways to write -3
struct Signed<const NUMBER: i8>;
impl Signed<-3> {
    fn name(&self) -> &'static str {
        "minus three"
    }
}
const MINUS_THREE: i8 = -3;

struct Small<const NUMBER: u8>;
impl<const NUMBER: u8> Small<NUMBER> {
    fn show() {
        println!("{NUMBER}");
    }
}

const LOW: i128 = -(1 << 95);

#[repr(i8)]
enum Signs {
    Difference = 3 - 5,
    Next,
    Negated = -MINUS_THREE,
    Lowest = i8::MIN,
}

#[repr(u8)]
enum NoSigns {
    Sum = 200 + 55,
    Cut = 300u32 as u8,
}

fn main() {
    Range::<LOW, { (1 << 95) - 1 }>::show();
    Range::<{ i64::MIN as i128 }, { i64::MAX as i128 }>::show();
    Range::<{ i128::MIN }, { -1 }>::show();
    Range::<-5, 0xffff_ffff_ffff_ffff_ffff>::show();
    Range::<{ Range::<-50, 5>::FIRST / 7 }, 0>::show();

    Mixed::<-3, { i64::MIN }, { u128::MAX }, 'é', true>::show();
    Mixed::<{ i8::MIN }, -1, 7, 'a', false>::show();

    let written = Signed::<{ -3 }>.name();
    let computed = Signed::<{ 2 - 5 }>.name();
    let named = Signed::<MINUS_THREE>.name();
    println!("{written}, {computed}, {named}");
    Small::<{ 300u32 as u8 }>::show();
    Small::<{ 'a' as u8 }>::show();

    println!("{} {}", Signs::Difference as i32, Signs::Next as i32);
    println!("{} {}", Signs::Negated as i32, Signs::Lowest as i32);
    println!("{} {}", NoSigns::Sum as i32, NoSigns::Cut as i32);
}
