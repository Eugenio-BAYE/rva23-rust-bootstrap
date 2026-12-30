// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Linker: puts the object files of a program together in one program for RISC-V Linux.
//
//     linker -o program file.o library.rlib ...
//
// rustc can also start it, with -C linker=linker -C linker-flavor=ld
//
// An object file has sections, which are blocks of code or data. Their final addresses are not
// known, so it also has relocations: a list of the places where an address is missing. The
// steps are:
// 1. read all the files (object.rs, archive.rs)
// 2. from the function _start, find the sections that the program uses (symbols.rs)
// 3. give an address to each of them (layout.rs)
// 4. write the missing addresses (relocate.rs), then the file (output.rs)
//
// Only for programs without shared libraries, and for the relocations that Cranelift writes. If
// rustc asks for the shared library of a crate of macros, the result is a program too: see
// rustc/macro_program.rs.
// The program has no symbols, no debug information and no tables for unwinding
//
// Some crates ask to call a function before main, with an address in the section .init_array.
// Nothing here calls it, and there is no error. std has one, but it does not need it: lang_start
// does the same work

mod archive;
mod layout;
mod object;
mod output;
mod relocate;
mod symbols;

use object::Object;
use std::fmt::Display;

pub fn fail(message: impl Display) -> ! {
    eprintln!("linker: {message}");
    std::process::exit(1);
}

// Options of rustc that ask for what this linker always does, that are only for shared
// libraries, or that only make the file smaller (-O1)
const IGNORED: [&str; 11] = [
    "-shared",
    "--no-undefined-version",
    "-static",
    "-Bstatic",
    "-Bdynamic",
    "--as-needed",
    "--gc-sections",
    "--eh-frame-hdr",
    "--strip-all",
    "--strip-debug",
    "-O1",
];
// The next argument belongs to these options. -L gives a directory for the libraries of -l
const IGNORED_WITH_VALUE: [&str; 2] = ["-L", "-z"];
// -lc asks for the C library: runtime/ replaces it, and its file is in the arguments
const SYSTEM_LIBRARY: &str = "-l";
// Which names of a shared library the others can use
const NAMES_FOR_OTHERS: &str = "--version-script=";

struct Settings {
    output: String,
    inputs: Vec<String>,
}

fn read_settings() -> Settings {
    let mut settings = Settings {
        output: String::new(),
        inputs: Vec::new(),
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let is_ignored = IGNORED.contains(&argument.as_str())
            || argument.starts_with(SYSTEM_LIBRARY)
            || argument.starts_with(NAMES_FOR_OTHERS);
        if is_ignored {
            continue;
        }
        if argument == "-o" {
            settings.output = arguments.next().unwrap_or_default();
        } else if IGNORED_WITH_VALUE.contains(&argument.as_str()) {
            arguments.next();
        } else if argument.starts_with('-') {
            fail(format!("unknown option {argument}"));
        } else {
            settings.inputs.push(argument);
        }
    }
    let is_complete = !settings.output.is_empty() && !settings.inputs.is_empty();
    if !is_complete {
        fail("usage: linker -o program file.o library.rlib ...");
    }
    settings
}

fn read_objects(path: &str) -> Vec<Object> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => fail(format!("{path}: {error}")),
    };
    if archive::is_archive(&bytes) {
        archive::read(path, &bytes)
    } else {
        vec![Object::read(path.to_string(), bytes)]
    }
}

fn main() {
    let settings = read_settings();
    let mut objects = Vec::new();
    for path in &settings.inputs {
        objects.extend(read_objects(path));
    }
    let symbols = symbols::Symbols::new(&objects);
    let used = symbols.find_used(&objects);
    let layout = layout::Layout::new(&mut objects, &used, &symbols);
    let image = relocate::make_image(&objects, &symbols, &layout);
    let metadata = objects.iter().find_map(Object::metadata);
    output::write(&settings.output, image, &layout, metadata);
}
