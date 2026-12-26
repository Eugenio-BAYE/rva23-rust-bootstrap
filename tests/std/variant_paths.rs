// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

mod a {
    #[derive(Debug, PartialEq)]
    pub enum E {
        Bad,
    }
}
#[derive(Debug, PartialEq, Clone, Copy)]
enum K {
    A,
    B,
}
struct V(u32);
impl TryFrom<&V> for K {
    type Error = a::E;
    fn try_from(v: &V) -> Result<Self, Self::Error> {
        Ok(match v.0 {
            0 => K::A,
            1 => {
                if v.0 > 3 {
                    return Err(Self::Error::Bad);
                }
                K::B
            }
            _ => Err(Self::Error::Bad)?,
        })
    }
}
impl TryFrom<V> for K {
    type Error = a::E;
    fn try_from(v: V) -> Result<Self, Self::Error> {
        if v.0 == 9 {
            return Err(Self::Error::Bad);
        }
        Self::try_from(&v)
    }
}
fn main() {
    println!("{:?} {:?}", K::try_from(&V(1)), K::try_from(V(5)));
}
