// Copyright (C) 2026 Eugenio BAYE

#![no_std]
mod exported {
    // total! finds term! in its crate, although term! has no meaning where total! is called
    #[macro_export(local_inner_macros)]
    macro_rules! total {
        ($($value:expr),*) => { 0 $(+ term!($value))* };
    }
    #[macro_export]
    macro_rules! term {
        ($value:expr) => {
            $value * 10
        };
    }
}
mod user {
    pub fn sum() -> u64 {
        crate::total!(1, 2, 3)
    }
}
// The first part of the call can be missing: a comma does not start it
macro_rules! constant {
    ($($condition:meta)?, $name:ident, $value:expr) => {
        $(#[cfg($condition)])?
        const $name: u64 = $value;
    };
}
constant! { , ALWAYS, 5 }
constant! { target_pointer_width = "64", WIDE, 7 }
constant! { not(target_pointer_width = "64"), WIDE, 9 }
// $type ends before <<
macro_rules! high_bit {
    ($type:ty, $places:expr) => {
        1 as $type << $places
    };
}
// derive does not copy the default type, that is a part of the macro
macro_rules! holder {
    ($name:ident, $parameter:ident $(= $default:ty)?) => {
        #[derive(Clone, PartialEq)]
        struct $name<$parameter $(= $default)?> {
            value: $parameter,
        }
    };
}
holder!(Holder, T = (u8, u64));
holder!(PlainHolder, T);
fn held(holder: Holder) -> u64 {
    let copy = holder.clone();
    let plain = PlainHolder {
        value: copy.value.1,
    };
    (copy == holder) as u64 + plain.clone().value
}
// The place of a call is the place of the macro that wrote it
struct Places;
impl core::ops::Index<u8> for Places {
    type Output = core::panic::Location<'static>;
    #[track_caller]
    fn index(&self, _index: u8) -> &Self::Output {
        core::panic::Location::caller()
    }
}
macro_rules! place_at {
    ($places:expr, $index:expr) => {
        $places[$index]
    };
}
fn lines() -> u64 {
    let first = Places[0].line();
    let second = place_at!(Places, 1 + 1).line();
    (second - first) as u64
}
// A macro reads /// text as #[doc = "text"]
macro_rules! text_of_docs {
    ($(#[doc = $text:literal])* $name:ident) => {
        concat!($($text, "|",)* stringify!($name))
    };
}

fn docs() -> u64 {
    let text = text_of_docs! {
        /// one "#
        /** two */
        //// This one is not documentation
        name
    };
    assert!(text == " one \"#| two |name");
    text.len() as u64
}

// A value with a cfg that is false is not in the list, also when a macro gives it
macro_rules! sum_of_list {
    ($($value:expr),*) => { [$($value),*].iter().sum::<u64>() };
}

fn conditions() -> u64 {
    sum_of_list!(
        3,
        #[cfg(not(target_pointer_width = "64"))]
        100,
        #[cfg(target_pointer_width = "64")]
        4
    )
}

// A column counts the characters, not their bytes
fn column_after_accent() -> u64 {
    let (_text, column) = ("é", column!());
    column as u64
}

pub fn test() -> u64 {
    let first = user::sum() * 100 + ALWAYS * 10 + WIDE;
    let second = high_bit!(u64, 12) + held(Holder { value: (1, 20) });
    docs() * 10_000_000_000
        + first * 100000
        + second * 100
        + lines()
        + conditions()
        + column_after_accent()
}
