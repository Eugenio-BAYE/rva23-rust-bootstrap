// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Names: each different word has a number, from 1

struct Name {
    text: *mut u8,
    size: u32,
    // Next name in the same list, 0 at the end
    next: u32,
}

const NAME_LISTS: usize = 0x100000;

static mut NAMES: *mut Name = 0 as *mut Name;
static mut NAMES_COUNT: u32 = 0;
// First name of each list. Names with the same hash are in the same list
static mut NAME_FIRST: *mut u32 = 0 as *mut u32;

unsafe fn same_text(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < left.len() {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    return true;
}

unsafe fn name_text<'a>(name: u32) -> &'a [u8] {
    let name_place = NAMES.add(name as usize);
    return bytes((*name_place).text, (*name_place).size as usize);
}

// The text must stay in memory
unsafe fn name_number(text: &[u8]) -> u32 {
    let mut hash: u64 = 0;
    let mut i: usize = 0;
    while i < text.len() {
        hash = (hash ^ text[i] as u64) * 0x9E3779B97F4A7C15;
        hash ^= hash >> 32;
        i += 1;
    }
    let first = NAME_FIRST.add(hash as usize % NAME_LISTS);
    let mut name = *first;
    while name != 0 {
        if same_text(name_text(name), text) {
            return name;
        }
        name = (*NAMES.add(name as usize)).next;
    }
    NAMES_COUNT += 1;
    *NAMES.add(NAMES_COUNT as usize) = Name {
        text: text.as_ptr() as *mut u8,
        size: text.len() as u32,
        next: *first,
    };
    *first = NAMES_COUNT;
    return NAMES_COUNT;
}
