// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Which symbol a name means, and which sections the program uses.
//
// The files of the Rust library have thousands of functions. Only the ones that the program can
// reach from _start are kept

use crate::fail;
use crate::object::{Binding, Object, Place, Relocation};
use std::collections::{HashMap, HashSet};

const START: &str = "_start";
// The table of the macros has the number of the crate in its name, so rustc/macro_program.rs
// cannot know it. It uses the second name
const MACRO_TABLE_OF_RUSTC: &str = "__rustc_proc_macro_decls_";
const MACRO_TABLE: &str = "macro_table";

// A section or a symbol: the number of its file, then its number in this file
pub type Id = (usize, usize);

pub struct Symbols {
    // The global symbols that have a place
    by_name: HashMap<String, Id>,
}

impl Symbols {
    pub fn new(objects: &[Object]) -> Symbols {
        let mut by_name: HashMap<String, Id> = HashMap::new();
        for (file, object) in objects.iter().enumerate() {
            for (i, symbol) in object.symbols.iter().enumerate() {
                let is_for_others =
                    symbol.binding != Binding::Local && symbol.place != Place::Undefined;
                if !is_for_others {
                    continue;
                }
                let Some(&(old_file, old)) = by_name.get(&symbol.name) else {
                    by_name.insert(symbol.name.clone(), (file, i));
                    continue;
                };
                // The first file that has the symbol wins, like in the other linkers
                let is_better = objects[old_file].symbols[old].binding == Binding::Weak
                    && symbol.binding == Binding::Global;
                if is_better {
                    by_name.insert(symbol.name.clone(), (file, i));
                }
            }
        }
        let table = by_name
            .iter()
            .find(|(name, _)| name.starts_with(MACRO_TABLE_OF_RUSTC));
        if let Some((_, &id)) = table {
            by_name.insert(MACRO_TABLE.to_string(), id);
        }
        Symbols { by_name }
    }

    // The symbol that has a place, for a symbol of a file. None if it is weak and nobody has it
    pub fn find(&self, objects: &[Object], file: usize, number: usize) -> Option<Id> {
        let symbol = &objects[file].symbols[number];
        if symbol.binding == Binding::Local {
            return Some((file, number));
        }
        let found = self.by_name.get(&symbol.name).copied();
        let is_missing = found.is_none() && symbol.binding != Binding::Weak;
        if is_missing {
            fail(format!("{}: no {}", objects[file].name, symbol.name));
        }
        found
    }

    fn section_of(&self, objects: &[Object], file: usize, relocation: &Relocation) -> Option<Id> {
        let (file, number) = self.find(objects, file, relocation.symbol)?;
        match objects[file].symbols[number].place {
            Place::Section(section) => Some((file, section)),
            _ => None,
        }
    }

    // The sections that the program uses, in the order in which they are found
    pub fn find_used(&self, objects: &[Object]) -> Vec<Id> {
        let start = self.start(objects);
        let mut used = vec![start];
        let mut is_known = HashSet::from([start]);
        let mut next = 0;
        while next < used.len() {
            let (file, section) = used[next];
            next += 1;
            for relocation in &objects[file].sections[section].relocations {
                let Some(needed) = self.section_of(objects, file, relocation) else {
                    continue;
                };
                if is_known.insert(needed) {
                    used.push(needed);
                }
            }
        }
        used
    }

    fn start(&self, objects: &[Object]) -> Id {
        let Some(&(file, number)) = self.by_name.get(START) else {
            fail(format!("no {START}"));
        };
        match objects[file].symbols[number].place {
            Place::Section(section) => (file, section),
            _ => fail(format!("{START} is not in a section")),
        }
    }

    pub fn start_address(&self, objects: &[Object]) -> u64 {
        let (file, number) = self.by_name[START];
        address_of(objects, file, number)
    }
}

pub fn address_of(objects: &[Object], file: usize, number: usize) -> u64 {
    let object = &objects[file];
    let symbol = &object.symbols[number];
    match object_section(symbol.place) {
        Some(section) => object.sections[section].address + symbol.value,
        None => symbol.value,
    }
}

fn object_section(place: Place) -> Option<usize> {
    match place {
        Place::Section(section) => Some(section),
        _ => None,
    }
}
