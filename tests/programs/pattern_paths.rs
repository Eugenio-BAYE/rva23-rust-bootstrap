// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// A path without fields in a pattern, for a value behind a reference: a variant looks through
// the reference, but a constant does not

use core::hint::black_box;

#[derive(Clone, Copy, PartialEq)]
enum Step<V, T> {
    Follow,
    Field(u32, T),
    Index(V),
}

type OwnStep<'a> = Step<u32, &'a str>;

impl<V, T> Step<V, T> {
    fn is_follow(&self) -> bool {
        matches!(self, Self::Follow)
    }

    fn starts_with_follow(steps: &[Self]) -> bool {
        matches!(steps.first(), Some(Self::Follow))
    }
}

struct Names;

impl Names {
    const FIRST: &'static str = "first";
    const SEVEN: &'static u32 = &7;

    fn is_first(name: Option<&str>) -> bool {
        matches!(name, Some(Self::FIRST))
    }

    fn is_seven(number: Option<&u32>) -> bool {
        matches!(number, Some(Self::SEVEN))
    }
}

type OtherNames = Names;

fn with_alias(steps: &[OwnStep]) -> bool {
    matches!(steps.first(), Some(OwnStep::Follow))
}

fn with_enum(steps: &[OwnStep]) -> bool {
    matches!(steps.first(), Some(Step::Follow))
}

fn with_copy(steps: &[OwnStep]) -> bool {
    matches!(steps.first().copied(), Some(OwnStep::Follow))
}

fn with_two_references(step: &&OwnStep) -> bool {
    matches!(step, OwnStep::Follow)
}

fn with_constant(name: Option<&str>) -> bool {
    matches!(name, Some(OtherNames::FIRST))
}

pub fn test() -> u64 {
    let lists: [&[OwnStep]; 4] = [
        &[],
        &[Step::Follow],
        &[Step::Field(1, "a")],
        &[Step::Index(0), Step::Follow],
    ];
    let mut result = 0u64;
    let mut add = |bit: bool| result = result * 2 + bit as u64;
    for steps in black_box(lists) {
        add(with_alias(steps));
        add(with_enum(steps));
        add(with_copy(steps));
        add(Step::starts_with_follow(steps));
        if let Some(first) = steps.first() {
            add(first.is_follow());
            add(with_two_references(&first));
        }
    }
    for name in black_box([None, Some("first"), Some("second")]) {
        add(Names::is_first(name));
        add(with_constant(name));
    }
    for number in black_box([None, Some(&7), Some(&8)]) {
        add(Names::is_seven(number));
    }
    result
}
