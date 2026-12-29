// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Write the program: the file header, one header for each part, then the parts.
//
// The program of a crate of macros also has the metadata that rustc reads. It is a section after
// the parts, so Linux does not load it. A section needs a name and a header

use crate::fail;
use crate::layout::{HEADERS_SIZE, Layout, PARTS, Part};
use crate::object::METADATA_NAME;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

const FILE_HEADER_SIZE: u16 = 64;
const PART_HEADER_SIZE: u16 = 56;
const SECTION_HEADER_SIZE: u16 = 64;
const KIND_PROGRAM: u16 = 2;
const MACHINE_RISCV: u16 = 243;
const VERSION: u32 = 1;
// The code uses compressed instructions, and gives f64 values in registers
const RISCV_FLAGS: u32 = 1 | 4;

const PART_LOADED: u32 = 1;
const CAN_RUN: u32 = 1;
const CAN_WRITE: u32 = 2;
const CAN_READ: u32 = 4;
const PAGE: u64 = 4096;

const RIGHTS_OF_THE_FILE: u32 = 0o755;

const SECTION_BYTES: u32 = 1;
const SECTION_NAMES: u32 = 3;
// The first section is always empty, then there are the metadata and the names
const SECTIONS: u16 = 3;
const NAMES_NUMBER: u16 = 2;
const SECTIONS_ALIGN: usize = 8;

// Place of the headers of the sections, and their count
struct Table {
    place: u64,
    count: u16,
    names: u16,
}

fn file_header(start: u64, sections: &Table) -> Vec<u8> {
    let mut header = b"\x7fELF\x02\x01\x01".to_vec();
    header.resize(16, 0);
    header.extend(KIND_PROGRAM.to_le_bytes());
    header.extend(MACHINE_RISCV.to_le_bytes());
    header.extend(VERSION.to_le_bytes());
    header.extend(start.to_le_bytes());
    // Place of the headers of the parts, then of the sections
    header.extend((FILE_HEADER_SIZE as u64).to_le_bytes());
    header.extend(sections.place.to_le_bytes());
    header.extend(RISCV_FLAGS.to_le_bytes());
    let sizes_and_counts = [
        FILE_HEADER_SIZE,
        PART_HEADER_SIZE,
        PARTS as u16,
        SECTION_HEADER_SIZE,
        sections.count,
        sections.names,
    ];
    for number in sizes_and_counts {
        header.extend(number.to_le_bytes());
    }
    header
}

fn part_header(part: &Part) -> Vec<u8> {
    let mut rights = CAN_READ;
    if part.is_code {
        rights |= CAN_RUN;
    }
    if part.is_writable {
        rights |= CAN_WRITE;
    }
    let mut header = Vec::new();
    header.extend(PART_LOADED.to_le_bytes());
    header.extend(rights.to_le_bytes());
    let numbers = [
        Layout::place_in_file(part.address) as u64,
        part.address,
        part.address,
        part.size_in_file,
        part.size,
        PAGE,
    ];
    for number in numbers {
        header.extend(number.to_le_bytes());
    }
    header
}

fn section_header(name: usize, kind: u32, place: usize, size: usize) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend((name as u32).to_le_bytes());
    header.extend(kind.to_le_bytes());
    // The rights, the address, the place, the size, two numbers of 32 bits, the alignment and
    // the size of an entry
    for number in [0, 0, place, size, 0, 1, 0] {
        header.extend((number as u64).to_le_bytes());
    }
    header
}

// Add the metadata at the end of the file, then its name, then the headers of the sections
fn add_metadata(image: &mut Vec<u8>, metadata: &[u8]) -> Table {
    image.resize(image.len().next_multiple_of(SECTIONS_ALIGN), 0);
    let metadata_place = image.len();
    image.extend(metadata);

    // The empty name of the first section, .rustc, and .shstrtab for the names
    let names = format!("\0{METADATA_NAME}\0.shstrtab\0");
    let metadata_name = 1;
    let names_name = metadata_name + METADATA_NAME.len() + 1;
    let names_place = image.len();
    image.extend(names.as_bytes());

    image.resize(image.len().next_multiple_of(SECTIONS_ALIGN), 0);
    let place = image.len() as u64;
    image.extend([0; SECTION_HEADER_SIZE as usize]);
    image.extend(section_header(
        metadata_name,
        SECTION_BYTES,
        metadata_place,
        metadata.len(),
    ));
    image.extend(section_header(
        names_name,
        SECTION_NAMES,
        names_place,
        names.len(),
    ));
    Table {
        place,
        count: SECTIONS,
        names: NAMES_NUMBER,
    }
}

pub fn write(path: &str, mut image: Vec<u8>, layout: &Layout, metadata: Option<&[u8]>) {
    let sections = match metadata {
        Some(metadata) => add_metadata(&mut image, metadata),
        None => Table {
            place: 0,
            count: 0,
            names: 0,
        },
    };
    let mut headers = file_header(layout.start, &sections);
    for part in &layout.parts {
        headers.extend(part_header(part));
    }
    let written = File::create(path).and_then(|mut file| {
        file.write_all(&headers)?;
        file.write_all(&image[HEADERS_SIZE as usize..])?;
        file.set_permissions(Permissions::from_mode(RIGHTS_OF_THE_FILE))
    });
    if let Err(error) = written {
        fail(format!("{path}: {error}"));
    }
}
