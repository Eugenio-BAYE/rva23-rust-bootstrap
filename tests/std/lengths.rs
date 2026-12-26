// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
struct C([u8; 3]);
macro_rules! from_array {
    ($a:ty, $d:expr, $s:path) => {
        const fn from_array<const N: usize>(arr: [$a; N]) -> [Self; N] {
            let mut result = [$d; N];
            let mut i = 0;
            while i < N {
                result[i] = $s(arr[i]);
                i += 1;
            }
            result
        }
    };
    ($a:ty, $d:expr) => {
        from_array!($a, $d, Self::from_aligned);
    };
}
impl C {
    const fn from_aligned(c: char) -> Self {
        let [a, b, d, _] = (c as u32).to_le_bytes();
        Self([a, b, d])
    }
    from_array!(char, Self([0; 3]));
}
#[derive(Clone, Copy, Debug)]
struct R<const N: usize>([u8; N]);
macro_rules! imp {
    ($b:ty, $s:expr) => {
        impl R<$s> {
            const fn from_aligned(v: $b) -> Self {
                Self(v.to_le_bytes())
            }
            from_array!($b, R([0; $s]));
        }
    };
}
imp!(u16, 2);
imp!(u32, { 2 + 2 });
imp!(u64, { size_of::<u64>() });
fn main() {
    println!(
        "{:?} {:?} {:?}",
        C::from_array(['a', 'é']),
        R::<2>::from_array([1, 515]),
        R::<4>::from_array([7])
    );
    println!("{:?}", R::<8>::from_array([9]));
}
