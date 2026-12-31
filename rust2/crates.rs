// Copyright (C) 2026 Eugenio BAYE

// The program: a list of crates. It is described in a text file, one word and its
// values on each line. The lines before the first crate are for all of them:
//   option unix             like --cfg of rustc
//   option feature=name
//   crate name edition file
//   macros name=program     a crate of procedural macros, already built as a program
//   use name                a crate above that this one can name
//   env NAME=text           for env!() and the macro programs

struct Crate {
    name: u32,
    edition: u32,
    path: *mut u8,
    // Definition of its first module
    root: u32,
    // Module with the names that are visible everywhere, 0 if there is none
    prelude: u32,
    // Its trees are after this one, and before the ones of the next crate
    trees: u32,
    // For a macro program, the file number to talk to it. 0 for a crate that rust2 reads
    link: u64,
    is_program: bool,
    // For a macro program, the crate of the last call
    last_caller: u32,
}

struct Setting {
    kind: Subject,
    // 0 for all the crates
    owner: u32,
    name: u32,
    // Name number of the text after =, 0 if there is none
    value: u32,
    // The setting before with the same name: its place + 1, or 0
    before: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Subject {
    Option,
    Use,
    Env,
}

static mut CRATES: *mut Crate = 0 as *mut Crate;
static mut CRATES_COUNT: u32 = 0;
// For two crates, 1 if the first one uses the second one, directly or not
static mut SEEN_CRATES: *mut u8 = 0 as *mut u8;
const CRATES_MAX: u32 = 4096;
static mut SETTINGS: *mut Setting = 0 as *mut Setting;
static mut SETTINGS_COUNT: usize = 0;
// By name: the place of the last setting + 1, or 0
static mut LAST_SETTING: *mut u32 = 0 as *mut u32;

unsafe fn setting_with_number<'a>(number: usize) -> &'a mut Setting {
    return &mut *SETTINGS.add(number);
}

unsafe fn crate_<'a>(number: u32) -> &'a mut Crate {
    return &mut *CRATES.add(number as usize);
}

unsafe fn find_crate(name: u32) -> u32 {
    let mut number = CRATES_COUNT;
    while number > 0 && crate_(number).name != name {
        number -= 1;
    }
    return number;
}

unsafe fn seen_crate<'a>(owner: u32, other: u32) -> &'a mut u8 {
    return &mut *SEEN_CRATES.add((owner * CRATES_MAX + other) as usize);
}

// A crate sees itself, and the crates that it uses, directly or not
unsafe fn can_see_crate(owner: u32, other: u32) -> bool {
    return owner == other || *seen_crate(owner, other) != 0;
}

// use name: the last crate also sees what this crate sees
unsafe fn add_seen_crate(name: u32) {
    let used = find_crate(name);
    let mut other: u32 = 1;
    while other <= used {
        if can_see_crate(used, other) {
            *seen_crate(CRATES_COUNT, other) = 1;
        }
        other += 1;
    }
}

// The crate that has a tree
unsafe fn crate_with_tree(tree_id: u32) -> u32 {
    let mut number = CRATES_COUNT;
    while number > 1 && crate_(number).trees >= tree_id {
        number -= 1;
    }
    return number;
}

// A text in TEXTS with 0 at the end, for Linux
unsafe fn copy_path(text: &[u8]) -> *mut u8 {
    let start = TEXTS.add(TEXTS_SIZE);
    add_all_text(text);
    add_text(0);
    return start;
}

unsafe fn new_setting(kind: Subject, owner: u32, name: u32, value: u32) {
    let last = &mut *LAST_SETTING.add(name as usize);
    *setting_with_number(SETTINGS_COUNT) = Setting {
        kind,
        owner,
        name,
        value,
        before: *last,
    };
    SETTINGS_COUNT += 1;
    *last = SETTINGS_COUNT as u32;
}

// NAME or NAME=VALUE, for the last crate
unsafe fn add_setting(kind: Subject, text: &[u8]) {
    let mut i: usize = 0;
    while i < text.len() && text[i] != b'=' {
        i += 1;
    }
    let mut value: u32 = 0;
    if i < text.len() {
        value = name_number(&text[i + 1..]);
    }
    new_setting(kind, CRATES_COUNT, name_number(&text[..i]), value);
}

// 0 if there is none, or its place + 1. The oldest one is used
unsafe fn find_setting(kind: Subject, owner: u32, name: u32) -> usize {
    let mut found: usize = 0;
    let mut place = *LAST_SETTING.add(name as usize) as usize;
    while place != 0 {
        let setting = setting_with_number(place - 1);
        let is_wanted = setting.kind == kind && (setting.owner == owner || setting.owner == 0);
        if is_wanted {
            found = place;
        }
        place = setting.before as usize;
    }
    return found;
}

unsafe fn has_option(owner: u32, name: u32, value: u32) -> bool {
    let mut i: usize = 0;
    while i < SETTINGS_COUNT {
        let setting = setting_with_number(i);
        let is_wanted = setting.kind == Subject::Option
            && setting.name == name
            && setting.value == value
            && (setting.owner == owner || setting.owner == 0);
        if is_wanted {
            return true;
        }
        i += 1;
    }
    return false;
}

// 2021 for b"2021"
fn year(text: &[u8]) -> u32 {
    let mut number: u32 = 0;
    let mut i: usize = 0;
    while i < text.len() {
        number = number * 10 + (text[i] - b'0') as u32;
        i += 1;
    }
    return number;
}

unsafe fn add_crate(name: &[u8], edition: u32, path: &[u8]) {
    CRATES_COUNT += 1;
    if CRATES_COUNT == CRATES_MAX {
        stop_with_message(b"too many crates");
    }
    *crate_(CRATES_COUNT) = Crate {
        name: name_number(name),
        edition,
        path: copy_path(path),
        root: 0,
        prelude: 0,
        trees: 0,
        link: 0,
        is_program: false,
        last_caller: 0,
    };
}

// name=program
unsafe fn add_macros_crate(text: &[u8]) {
    let mut end: usize = 0;
    while end < text.len() && text[end] != b'=' {
        end += 1;
    }
    if end == text.len() {
        stop_with_message(b"macros name=program expected in the description of the program");
    }
    add_crate(&text[..end], 0, &text[end + 1..]);
    crate_(CRATES_COUNT).is_program = true;
}

const WORDS_MAX: usize = 4;

// The words of one line of the description
struct Line {
    // Up to WORDS_MAX words, from starts to ends
    starts: [usize; 4],
    ends: [usize; 4],
    count: usize,
    // End of the line
    end: usize,
}

fn word_of<'a>(line: &Line, text: &'a [u8], number: usize) -> &'a [u8] {
    return &text[line.starts[number]..line.ends[number]];
}

/// Cuts a line of the description in words.
///
/// `crate core 2024 core/lib.rs` has 4 words. The other lines have 2 words, and the second one can
/// have spaces: `env TITLE=a b` is `env` and `TITLE=a b`.
unsafe fn read_line(text: &[u8], from: usize) -> Line {
    let mut line = Line {
        starts: [0; 4],
        ends: [0; 4],
        count: 0,
        end: from,
    };
    let mut at = from;
    while at < text.len() && text[at] != b'\n' {
        let start = at;
        let is_crate = text[from] == b'c';
        let has_spaces = line.count > 0 && !is_crate;
        while at < text.len() && text[at] != b'\n' && (text[at] != b' ' || has_spaces) {
            at += 1;
        }
        if line.count < WORDS_MAX {
            line.starts[line.count] = start;
            line.ends[line.count] = at;
        }
        line.count += 1;
        while at < text.len() && text[at] == b' ' {
            at += 1;
        }
    }
    line.end = at;
    return line;
}

// Read the description of a program
unsafe fn read_program(path: *mut u8) {
    let text = read_file(path);
    let mut at: usize = 0;
    while at < text.len() {
        let line = read_line(text, at);
        if line.count > 0 {
            follow_line(&line, text);
        }
        at = line.end + 1;
    }
}

unsafe fn follow_line(line: &Line, text: &[u8]) {
    let first = word_of(line, text, 0);
    let is_new_crate = same_text(first, b"crate") && line.count == 4;
    if is_new_crate {
        let name = word_of(line, text, 1);
        let edition = year(word_of(line, text, 2));
        let path = word_of(line, text, 3);
        add_crate(name, edition, path);
        return;
    }
    if line.count != 2 {
        stop_with_message(b"wrong line in the description of the program");
    }
    let second = word_of(line, text, 1);
    if same_text(first, b"macros") {
        add_macros_crate(second);
    } else if same_text(first, b"option") {
        add_setting(Subject::Option, second);
    } else if same_text(first, b"use") {
        add_setting(Subject::Use, second);
        let setting = setting_with_number(SETTINGS_COUNT - 1);
        // use name=other: the crate is other, and this crate calls it name
        let used_crate = if setting.value == 0 {
            setting.name
        } else {
            setting.value
        };
        add_seen_crate(used_crate);
    } else if same_text(first, b"env") {
        add_setting(Subject::Env, second);
    } else {
        stop_with_message(b"unknown word in the description of the program");
    }
}
