// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Copy the sections to their final places, and write the addresses that are missing.
//
// An instruction of RISC-V has 32 bits, so it cannot contain an address. The code uses two
// instructions: AUIPC adds the high part of a distance to its own address, and the next one
// adds the low 12 bits. A relocation says which part goes in which instruction

use crate::fail;
use crate::layout::Layout;
use crate::object::{Object, Relocation};
use crate::symbols::{Id, Symbols, address_of};

// Kinds of relocations, from the RISC-V ELF specification
const NUMBER_32: u32 = 1;
const NUMBER_64: u32 = 2;
// AUIPC and JALR, one after the other
const CALL: u32 = 18;
const CALL_PLT: u32 = 19;
// AUIPC, for the entry of the symbol in the table of addresses
pub const GOT_HIGH: u32 = 20;
// AUIPC, for the symbol
const DISTANCE_HIGH: u32 = 23;
// Low part, in an instruction that loads or adds, or in one that stores. The symbol is the
// place of the AUIPC, which has the relocation with the real symbol
const DISTANCE_LOW: u32 = 24;
const DISTANCE_LOW_STORE: u32 = 25;
// Two relocations at the same place, for the distance between two symbols. LLVM uses them in the
// tables of a match
const ADD_32: u32 = 35;
const SUBTRACT_32: u32 = 39;
// The instructions could be shorter: nothing to do
const RELAX: u32 = 51;
const DISTANCE_32: u32 = 57;

const LOW_BITS: u32 = 12;

struct Linker<'a> {
    objects: &'a [Object],
    symbols: &'a Symbols,
    layout: &'a Layout,
    image: Vec<u8>,
}

pub fn make_image(objects: &[Object], symbols: &Symbols, layout: &Layout) -> Vec<u8> {
    let last = layout.parts[layout.parts.len() - 1];
    let mut linker = Linker {
        objects,
        symbols,
        layout,
        image: vec![0; Layout::place_in_file(last.address + last.size_in_file)],
    };
    linker.write_table();
    for &id in &layout.sections {
        linker.write_section(id);
    }
    linker.image
}

impl Linker<'_> {
    fn write(&mut self, address: u64, bytes: &[u8]) {
        let place = Layout::place_in_file(address);
        self.image[place..place + bytes.len()].copy_from_slice(bytes);
    }

    fn read_32(&self, address: u64) -> u32 {
        let place = Layout::place_in_file(address);
        u32::from_le_bytes(self.image[place..place + 4].try_into().unwrap())
    }

    // Set the bits of an instruction that are in mask
    fn change_instruction(&mut self, address: u64, mask: u32, bits: u32) {
        let old = self.read_32(address);
        self.write(address, &(old & !mask | bits & mask).to_le_bytes());
    }

    fn write_table(&mut self) {
        for (&symbol, &entry) in &self.layout.table {
            let address = symbol.map_or(0, |(file, number)| address_of(self.objects, file, number));
            self.write(entry, &address.to_le_bytes());
        }
    }

    fn write_section(&mut self, (file, number): Id) {
        let object = &self.objects[file];
        let section = &object.sections[number];
        let Some(start) = section.start else {
            return;
        };
        let Some(bytes) = object.bytes.get(start..start + section.size as usize) else {
            fail(format!("{}: the file is not complete", object.name));
        };
        self.write(section.address, bytes);
        for relocation in &section.relocations {
            self.relocate((file, number), relocation);
        }
    }

    // Address of the symbol of a relocation. A weak symbol that nobody has is at 0
    fn target(&self, file: usize, relocation: &Relocation) -> u64 {
        let symbol = self.symbols.find(self.objects, file, relocation.symbol);
        let address = symbol.map_or(0, |(file, number)| address_of(self.objects, file, number));
        address.wrapping_add_signed(relocation.added)
    }

    // From the place of the relocation to its target
    fn distance(&self, (file, section): Id, relocation: &Relocation) -> i32 {
        let object = &self.objects[file];
        let from = object.sections[section].address + relocation.offset;
        let to = if relocation.kind == GOT_HIGH {
            let symbol = self.symbols.find(self.objects, file, relocation.symbol);
            self.layout.table[&symbol].wrapping_add_signed(relocation.added)
        } else {
            self.target(file, relocation)
        };
        let distance = to.wrapping_sub(from) as i64;
        match distance.try_into() {
            Ok(distance) => distance,
            Err(_) => fail(format!("{}: a symbol is too far", object.name)),
        }
    }

    // The distance that the AUIPC of a low part has
    fn distance_of_high(&self, (file, section): Id, low: &Relocation) -> i32 {
        let object = &self.objects[file];
        let place = object.symbols[low.symbol].value;
        let high = object.sections[section].relocations.iter().find(|other| {
            other.offset == place && (other.kind == GOT_HIGH || other.kind == DISTANCE_HIGH)
        });
        match high {
            Some(high) => self.distance((file, section), high),
            None => fail(format!("{}: a low part without its high part", object.name)),
        }
    }

    // The low part is a number with a sign, from -2048 to 2047, so the high part is rounded
    fn write_high(&mut self, address: u64, distance: i32) {
        const HIGH_BITS: u32 = !0 << LOW_BITS;
        let rounded = distance.wrapping_add(1 << (LOW_BITS - 1));
        self.change_instruction(address, HIGH_BITS, rounded as u32);
    }

    fn write_low(&mut self, address: u64, distance: i32) {
        const LOAD_BITS: u32 = 0xfff << 20;
        self.change_instruction(address, LOAD_BITS, (distance as u32) << 20);
    }

    // An instruction that stores has the 12 bits in two pieces: 7 bits, then 5 bits
    fn write_low_store(&mut self, address: u64, distance: i32) {
        const HIGH_PIECE: u32 = 0x7f << 25;
        const LOW_PIECE: u32 = 0x1f << 7;
        let distance = distance as u32;
        let bits = (distance << 20) & HIGH_PIECE | (distance << 7) & LOW_PIECE;
        self.change_instruction(address, HIGH_PIECE | LOW_PIECE, bits);
    }

    fn relocate(&mut self, id: Id, relocation: &Relocation) {
        let (file, section) = id;
        let object = &self.objects[file];
        let address = object.sections[section].address + relocation.offset;
        match relocation.kind {
            NUMBER_64 => self.write(address, &self.target(file, relocation).to_le_bytes()),
            NUMBER_32 => match u32::try_from(self.target(file, relocation)) {
                Ok(target) => self.write(address, &target.to_le_bytes()),
                Err(_) => fail(format!("{}: an address of more than 32 bits", object.name)),
            },
            DISTANCE_32 => self.write(address, &self.distance(id, relocation).to_le_bytes()),
            CALL | CALL_PLT => {
                let distance = self.distance(id, relocation);
                self.write_high(address, distance);
                self.write_low(address + 4, distance);
            }
            GOT_HIGH | DISTANCE_HIGH => {
                self.write_high(address, self.distance(id, relocation));
            }
            DISTANCE_LOW => self.write_low(address, self.distance_of_high(id, relocation)),
            DISTANCE_LOW_STORE => {
                self.write_low_store(address, self.distance_of_high(id, relocation));
            }
            // The sum of the two is the distance, even if each one does not fit in 32 bits
            ADD_32 | SUBTRACT_32 => {
                let target = self.target(file, relocation) as u32;
                let old = self.read_32(address);
                let new = if relocation.kind == ADD_32 {
                    old.wrapping_add(target)
                } else {
                    old.wrapping_sub(target)
                };
                self.write(address, &new.to_le_bytes());
            }
            RELAX => {}
            kind => fail(format!("{}: unknown relocation {kind}", object.name)),
        }
    }
}
