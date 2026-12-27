// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#![no_std]
mod names {
    pub mod find {
        // use find::find takes the function, not this module
        mod find {
            pub fn number() -> u64 {
                1
            }
        }
        pub fn find() -> u64 {
            find::number() + 1
        }
        pub mod other {
            pub const NUMBER: u64 = 3;
        }
    }
    // A module, and not the macro line!
    pub mod line {
        pub const NUMBER: u64 = 4;
    }
}
mod imports {
    use super::names::line::{self};
    use super::names::*;
    use find::{find, other};
    pub fn sum() -> u64 {
        let is_macro = line!() > 0;
        find() + other::NUMBER + line::NUMBER + is_macro as u64
    }
}
mod sizes {
    pub enum Size {
        Small,
        Large,
    }
}
// use with a type of a macro
macro_rules! small {
    ($size:ty) => {{
        use $size::*;
        match Small {
            Small => 5,
            Large => 6,
        }
    }};
}
pub fn test() -> u64 {
    imports::sum() + small!(sizes::Size)
}
