// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Write the program: the file header, one header for each part, then the parts

use crate::fail;
use crate::layout::{HEADERS_SIZE, Layout, PARTS, Part};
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

fn file_header(start: u64) -> Vec<u8> {
    let mut header = b"\x7fELF\x02\x01\x01".to_vec();
    header.resize(16, 0);
    header.extend(KIND_PROGRAM.to_le_bytes());
    header.extend(MACHINE_RISCV.to_le_bytes());
    header.extend(VERSION.to_le_bytes());
    header.extend(start.to_le_bytes());
    // Place of the headers of the parts, then of the sections: there are none
    header.extend((FILE_HEADER_SIZE as u64).to_le_bytes());
    header.extend(0u64.to_le_bytes());
    header.extend(RISCV_FLAGS.to_le_bytes());
    let sizes_and_counts = [
        FILE_HEADER_SIZE,
        PART_HEADER_SIZE,
        PARTS as u16,
        SECTION_HEADER_SIZE,
        0,
        0,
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

pub fn write(path: &str, image: &[u8], layout: &Layout) {
    let mut headers = file_header(layout.start);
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
