// Copyright (C) 2026 Eugenio BAYE

// Read an object file. Its format is ELF, with 64 bits and the low byte first:
//
// - the file header, with the place of the list of sections
// - for each section: its name, its kind, its place in the file, its size
// - two special sections: the symbols, and the relocations of each section
//
// The numbers of this file are the places of the fields, from the ELF specification

use crate::fail;

const MAGIC: &[u8] = b"\x7fELF\x02\x01";
const KIND_OBJECT: u16 = 1;
const MACHINE_RISCV: u16 = 243;

const SECTION_HEADER_SIZE: usize = 64;
const SYMBOL_SIZE: usize = 24;
const RELOCATION_SIZE: usize = 24;

const SECTION_SYMBOLS: u32 = 2;
const SECTION_RELOCATIONS: u32 = 4;
const SECTION_WITHOUT_BYTES: u32 = 8;

const PLACE_UNDEFINED: u16 = 0;
const PLACE_RESERVED: u16 = 0xff00;
const PLACE_ABSOLUTE: u16 = 0xfff1;
// The number of the section does not fit in 16 bits
const PLACE_IN_TABLE: u16 = 0xffff;
const SECTION_LARGE_NUMBERS: u32 = 18;

// Code that is written as data in a Rust file has no mark, only this name
const CODE_NAME: &str = ".text";
// What rustc must know about a crate of procedural macros, in the file of this crate
pub const METADATA_NAME: &str = ".rustc";

pub struct Object {
    pub name: String,
    pub bytes: Vec<u8>,
    pub sections: Vec<Section>,
    pub symbols: Vec<Symbol>,
}

pub struct Section {
    pub is_writable: bool,
    pub is_code: bool,
    pub is_metadata: bool,
    pub align: u64,
    pub size: u64,
    // Place in the file. None if all the bytes are 0
    pub start: Option<usize>,
    pub relocations: Vec<Relocation>,
    // Chosen by layout.rs
    pub address: u64,
}

pub struct Relocation {
    pub offset: u64,
    pub kind: u32,
    pub symbol: usize,
    pub added: i64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    // In another file
    Undefined,
    Absolute,
    Section(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Binding {
    // Only for its own file
    Local,
    Global,
    // A Global one with the same name wins. If there is none, its address is 0
    Weak,
}

pub struct Symbol {
    pub name: String,
    pub binding: Binding,
    pub place: Place,
    pub value: u64,
}

fn number<const SIZE: usize>(bytes: &[u8], position: usize) -> [u8; SIZE] {
    match bytes.get(position..position + SIZE) {
        Some(found) => found.try_into().unwrap(),
        None => fail("an object file is not complete"),
    }
}

fn read_16(bytes: &[u8], position: usize) -> u16 {
    u16::from_le_bytes(number(bytes, position))
}

fn read_32(bytes: &[u8], position: usize) -> u32 {
    u32::from_le_bytes(number(bytes, position))
}

fn read_64(bytes: &[u8], position: usize) -> u64 {
    u64::from_le_bytes(number(bytes, position))
}

// The text at this place, that ends with a 0
fn read_text(bytes: &[u8], position: usize) -> String {
    let rest = &bytes[position..];
    let end = rest.iter().position(|&byte| byte == 0);
    String::from_utf8_lossy(&rest[..end.unwrap_or(rest.len())]).into_owned()
}

struct Header {
    name: usize,
    kind: u32,
    flags: u64,
    start: usize,
    size: usize,
    link: usize,
    target: usize,
    align: u64,
}

fn read_header(bytes: &[u8], position: usize) -> Header {
    Header {
        name: read_32(bytes, position) as usize,
        kind: read_32(bytes, position + 4),
        flags: read_64(bytes, position + 8),
        start: read_64(bytes, position + 24) as usize,
        size: read_64(bytes, position + 32) as usize,
        link: read_32(bytes, position + 40) as usize,
        target: read_32(bytes, position + 44) as usize,
        align: read_64(bytes, position + 48),
    }
}

fn read_headers(bytes: &[u8]) -> Vec<Header> {
    let table = read_64(bytes, 40) as usize;
    let first = read_header(bytes, table);
    // A count that does not fit in 16 bits is in the first header
    let count = match read_16(bytes, 60) {
        0 => first.size,
        count => count as usize,
    };
    (0..count)
        .map(|i| read_header(bytes, table + i * SECTION_HEADER_SIZE))
        .collect()
}

fn read_section(bytes: &[u8], header: &Header, names: usize) -> Section {
    const WRITABLE: u64 = 1;
    const CODE: u64 = 4;
    let name = read_text(bytes, names + header.name);
    let is_code = header.flags & CODE != 0 || name.starts_with(CODE_NAME);
    let has_bytes = header.kind != SECTION_WITHOUT_BYTES;
    Section {
        is_writable: header.flags & WRITABLE != 0 && !is_code,
        is_code,
        is_metadata: name == METADATA_NAME,
        align: header.align.max(1),
        size: header.size as u64,
        start: has_bytes.then_some(header.start),
        relocations: Vec::new(),
        address: 0,
    }
}

fn read_relocations(bytes: &[u8], header: &Header) -> Vec<Relocation> {
    (header.start..header.start + header.size)
        .step_by(RELOCATION_SIZE)
        .map(|at| Relocation {
            offset: read_64(bytes, at),
            kind: read_32(bytes, at + 8),
            symbol: read_32(bytes, at + 12) as usize,
            added: read_64(bytes, at + 16) as i64,
        })
        .collect()
}

// large_numbers: place of the numbers of sections that do not fit in 16 bits
fn read_symbols(bytes: &[u8], headers: &[Header], header: &Header) -> Vec<Symbol> {
    let names = headers[header.link].start;
    let large_numbers = headers
        .iter()
        .find(|other| other.kind == SECTION_LARGE_NUMBERS)
        .map_or(0, |other| other.start);
    let read_symbol = |i: usize| {
        let at = header.start + i * SYMBOL_SIZE;
        let place = match read_16(bytes, at + 6) {
            PLACE_UNDEFINED => Place::Undefined,
            PLACE_ABSOLUTE => Place::Absolute,
            PLACE_IN_TABLE => Place::Section(read_32(bytes, large_numbers + i * 4) as usize),
            other if other >= PLACE_RESERVED => fail(format!("unknown place {other} of a symbol")),
            section => Place::Section(section as usize),
        };
        let binding = match bytes[at + 4] >> 4 {
            0 => Binding::Local,
            2 => Binding::Weak,
            _ => Binding::Global,
        };
        Symbol {
            name: read_text(bytes, names + read_32(bytes, at) as usize),
            binding,
            place,
            value: read_64(bytes, at + 8),
        }
    };
    (0..header.size / SYMBOL_SIZE).map(read_symbol).collect()
}

impl Object {
    pub fn metadata(&self) -> Option<&[u8]> {
        let section = self.sections.iter().find(|section| section.is_metadata)?;
        let start = section.start?;
        self.bytes.get(start..start + section.size as usize)
    }

    pub fn read(name: String, bytes: Vec<u8>) -> Object {
        let is_right_kind = bytes.starts_with(MAGIC)
            && read_16(&bytes, 16) == KIND_OBJECT
            && read_16(&bytes, 18) == MACHINE_RISCV;
        if !is_right_kind {
            fail(format!("{name}: not an object file for RISC-V"));
        }
        let headers = read_headers(&bytes);
        let names_number = match read_16(&bytes, 62) {
            PLACE_IN_TABLE => headers[0].link,
            section => section as usize,
        };
        let names = headers[names_number].start;
        let mut sections: Vec<Section> = headers
            .iter()
            .map(|header| read_section(&bytes, header, names))
            .collect();
        let mut symbols = Vec::new();
        for header in &headers {
            if header.kind == SECTION_RELOCATIONS {
                sections[header.target].relocations = read_relocations(&bytes, header);
            }
            if header.kind == SECTION_SYMBOLS {
                symbols = read_symbols(&bytes, &headers, header);
            }
        }
        Object {
            name,
            bytes,
            sections,
            symbols,
        }
    }
}
