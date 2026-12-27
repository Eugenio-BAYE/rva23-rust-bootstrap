// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The texts of the errors of Linux.

const TEXTS: &[(i32, &str)] = &[
    (1, "Operation not permitted"),
    (2, "No such file or directory"),
    (4, "Interrupted system call"),
    (5, "Input/output error"),
    (9, "Bad file descriptor"),
    (10, "No child processes"),
    (11, "Resource temporarily unavailable"),
    (12, "Cannot allocate memory"),
    (13, "Permission denied"),
    (16, "Device or resource busy"),
    (17, "File exists"),
    (18, "Invalid cross-device link"),
    (20, "Not a directory"),
    (21, "Is a directory"),
    (22, "Invalid argument"),
    (24, "Too many open files"),
    (26, "Text file busy"),
    (27, "File too large"),
    (28, "No space left on device"),
    (29, "Illegal seek"),
    (30, "Read-only file system"),
    (32, "Broken pipe"),
    (36, "File name too long"),
    (38, "Function not implemented"),
    (39, "Directory not empty"),
    (40, "Too many levels of symbolic links"),
];

const ERROR_TOO_SMALL: i32 = 34;

// Write the text of an error, then 0
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __xpg_strerror_r(error: i32, to: *mut u8, size: usize) -> i32 {
    let known = TEXTS.iter().find(|(number, _)| *number == error);
    let text = known.map_or("Unknown error", |(_, text)| text);
    if text.len() >= size {
        return ERROR_TOO_SMALL;
    }
    unsafe {
        to.copy_from_nonoverlapping(text.as_ptr(), text.len());
        *to.add(text.len()) = 0;
    }
    0
}
