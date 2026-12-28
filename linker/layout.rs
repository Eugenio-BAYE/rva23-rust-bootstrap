// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Give an address to each section that the program uses.
//
// The program has 3 parts, because Linux gives the same rights to a whole page of 4096 bytes:
// the data that only is read, the code, and the data that can change. The last part ends with
// the sections that have only zeros, which are not in the file.
//
// The part that can change starts with the table of addresses. The code of Cranelift does not
// have the address of a symbol of another file: it reads it in this table, called GOT

use crate::object::{Object, Section};
use crate::relocate::GOT_HIGH;
use crate::symbols::{Id, Symbols};
use std::collections::HashMap;

const FIRST_ADDRESS: u64 = 0x10000;
const PAGE: u64 = 4096;
// The headers of the file, at the start of the first part
pub const HEADERS_SIZE: u64 = 64 + PARTS as u64 * 56;
pub const PARTS: usize = 3;
const ENTRY_SIZE: u64 = 8;

#[derive(Clone, Copy)]
pub struct Part {
    pub address: u64,
    pub size: u64,
    // The rest of the part has only zeros
    pub size_in_file: u64,
    pub is_code: bool,
    pub is_writable: bool,
}

pub struct Layout {
    pub parts: [Part; PARTS],
    pub sections: Vec<Id>,
    pub start: u64,
    // Address of the entry for a symbol. The key is None for the weak ones without a place
    pub table: HashMap<Option<Id>, u64>,
}

impl Layout {
    // The place in the file is the same as the place in memory, after FIRST_ADDRESS
    pub fn place_in_file(address: u64) -> usize {
        (address - FIRST_ADDRESS) as usize
    }

    pub fn new(objects: &mut [Object], used: &[Id], symbols: &Symbols) -> Layout {
        let mut address = FIRST_ADDRESS + HEADERS_SIZE;
        let read_only = place_sections(objects, used, &mut address, |section| {
            !section.is_code && !section.is_writable
        });
        let read_only_start = FIRST_ADDRESS;

        address = address.next_multiple_of(PAGE);
        let code_start = address;
        let code = place_sections(objects, used, &mut address, |section| section.is_code);
        let code_end = address;

        address = address.next_multiple_of(PAGE);
        let data_start = address;
        let table = place_table(objects, used, symbols, &mut address);
        let data = place_sections(objects, used, &mut address, |section| {
            section.is_writable && section.start.is_some()
        });
        let data_end = address;
        let zeros = place_sections(objects, used, &mut address, |section| {
            section.is_writable && section.start.is_none()
        });

        let read_only_end = read_only.end;
        let part = |start: u64, end: u64, end_in_file: u64, is_code, is_writable| Part {
            address: start,
            size: end - start,
            size_in_file: end_in_file - start,
            is_code,
            is_writable,
        };
        Layout {
            parts: [
                part(read_only_start, read_only_end, read_only_end, false, false),
                part(code_start, code_end, code_end, true, false),
                part(data_start, address, data_end, false, true),
            ],
            sections: [
                read_only.sections,
                code.sections,
                data.sections,
                zeros.sections,
            ]
            .concat(),
            start: symbols.start_address(objects),
            table,
        }
    }
}

struct Placed {
    sections: Vec<Id>,
    end: u64,
}

fn place_sections(
    objects: &mut [Object],
    used: &[Id],
    address: &mut u64,
    is_chosen: impl Fn(&Section) -> bool,
) -> Placed {
    let mut sections = Vec::new();
    for &(file, number) in used {
        let section = &mut objects[file].sections[number];
        if !is_chosen(section) {
            continue;
        }
        *address = address.next_multiple_of(section.align);
        section.address = *address;
        *address += section.size;
        sections.push((file, number));
    }
    Placed {
        sections,
        end: *address,
    }
}

fn place_table(
    objects: &[Object],
    used: &[Id],
    symbols: &Symbols,
    address: &mut u64,
) -> HashMap<Option<Id>, u64> {
    let mut table = HashMap::new();
    for &(file, section) in used {
        for relocation in &objects[file].sections[section].relocations {
            if relocation.kind != GOT_HIGH {
                continue;
            }
            let symbol = symbols.find(objects, file, relocation.symbol);
            table.entry(symbol).or_insert_with(|| {
                let entry = *address;
                *address += ENTRY_SIZE;
                entry
            });
        }
    }
    table
}
