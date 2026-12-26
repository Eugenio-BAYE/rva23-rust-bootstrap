// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]

// Macros between the members of an impl or of a trait. Their names come from imports, so they
// are only known after all the items are read once

mod first {
    use super::{late as add_one, one};

    pub struct Thing;

    pub trait Named {
        add_one! {}

        fn twice() -> u64 {
            Self::one() * 2
        }
    }

    impl Named for Thing {}

    impl Thing {
        add_one! {}
    }
}

// Not the function that the macro adds in Thing and in Named
fn one() -> u64 {
    9
}

macro_rules! early {
    () => {
        fn one() -> u64 {
            5
        }

        fn outside() -> u64 {
            (0..2).map(|_| one()).sum()
        }
    };
}
pub(crate) use early as late;

struct Second;

impl Second {
    early! {}
}

pub fn test() -> u64 {
    let named = <first::Thing as first::Named>::twice();
    named * 10_000 + Second::outside() * 100 + Second::one() * 10 + one()
}
