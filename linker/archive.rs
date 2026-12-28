// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// An archive (.a or .rlib) is a list of files. Each one has a header of 60 bytes in text:
//
//     name (16)  date (12)  user (6)  group (6)  mode (8)  size (10)  "`\n"
//
// A name of more than 15 bytes is in the special file "//", and the header has "/" and its
// place there. A file starts at an even place

use crate::fail;
use crate::object::Object;

const MAGIC: &[u8] = b"!<arch>\n";
const HEADER_SIZE: usize = 60;
const NAME_SIZE: usize = 16;
const SIZE_PLACE: std::ops::Range<usize> = 48..58;
const LONG_NAMES: &str = "//";

pub fn is_archive(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or("").trim_end()
}

fn full_name(name: &str, long_names: &[u8]) -> String {
    let Some(Ok(place)) = name.strip_prefix('/').map(str::parse::<usize>) else {
        return name.trim_end_matches('/').to_string();
    };
    let rest = &long_names[place..];
    let end = rest.iter().position(|&byte| byte == b'\n');
    text(&rest[..end.unwrap_or(rest.len())])
        .trim_end_matches('/')
        .to_string()
}

// The object files of an archive. A .rlib also has the metadata of rustc, which is not code
pub fn read(path: &str, bytes: &[u8]) -> Vec<Object> {
    let mut objects = Vec::new();
    let mut long_names: &[u8] = &[];
    let mut place = MAGIC.len();
    while place + HEADER_SIZE <= bytes.len() {
        let header = &bytes[place..place + HEADER_SIZE];
        let name = text(&header[..NAME_SIZE]);
        let Ok(size) = text(&header[SIZE_PLACE]).parse::<usize>() else {
            fail(format!("{path}: wrong size of a file at byte {place}"));
        };
        let start = place + HEADER_SIZE;
        let Some(content) = bytes.get(start..start + size) else {
            fail(format!("{path}: the archive is not complete"));
        };
        place = (start + size).next_multiple_of(2);
        if name == LONG_NAMES {
            long_names = content;
            continue;
        }
        let name = full_name(name, long_names);
        if name.ends_with(".o") {
            objects.push(Object::read(format!("{path}({name})"), content.to_vec()));
        }
    }
    objects
}
