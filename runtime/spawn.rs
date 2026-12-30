// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// posix_spawn is another way to start a program. std never calls these functions: with the
// answer of gnu_get_libc_version, it uses fork and execvp. They are here because a program that
// starts another one has their addresses. If something calls them, they give an error.

const ERROR_NOT_DONE: i32 = 38;

// Unlike most C functions, the result is the number of the error
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnp(
    _process: *mut i32,
    _name: *const u8,
    _file_actions: *const u8,
    _attributes: *const u8,
    _arguments: *const *const u8,
    _variables: *const *const u8,
) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawn_file_actions_init(_file_actions: *mut u8) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawn_file_actions_destroy(_file_actions: *mut u8) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawn_file_actions_adddup2(
    _file_actions: *mut u8,
    _file: i32,
    _wanted: i32,
) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_init(_attributes: *mut u8) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_destroy(_attributes: *mut u8) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_setflags(_attributes: *mut u8, _flags: i16) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_setpgroup(_attributes: *mut u8, _group: i32) -> i32 {
    ERROR_NOT_DONE
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_setsigdefault(
    _attributes: *mut u8,
    _signals: *const [u64; 16],
) -> i32 {
    ERROR_NOT_DONE
}
