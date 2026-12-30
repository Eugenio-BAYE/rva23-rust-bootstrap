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
    let mut i: usize = 0;
    while i < text.len() {
        add_text(text[i]);
        i += 1;
    }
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
    let value = if i < text.len() {
        name_number(&text[i + 1..])
    } else {
        0
    };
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
        let step = setting_with_number(i);
        let is_wanted = step.kind == Subject::Option
            && step.name == name
            && step.value == value
            && (step.owner == owner || step.owner == 0);
        if is_wanted {
            return true;
        }
        i += 1;
    }
    return false;
}

fn year(text: &[u8]) -> u32 {
    let mut index: u32 = 0;
    let mut i: usize = 0;
    while i < text.len() {
        index = index * 10 + (text[i] - b'0') as u32;
        i += 1;
    }
    return index;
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

// Read the description of a program: a line for each crate, with its name, its edition and
// the path of its first file, and lines for its settings
unsafe fn read_program(path: *mut u8) {
    let text = read_file(path);
    let mut at: usize = 0;
    // Start and end of the words of a line. The last one goes to the end of the line
    let mut starts: [usize; 4] = [0; 4];
    let mut ends: [usize; 4] = [0; 4];
    while at < text.len() {
        let mut count: usize = 0;
        while at < text.len() && text[at] != b'\n' {
            if count < 4 {
                starts[count] = at;
            }
            let is_crate = count > 0 && text[starts[0]] == b'c';
            while at < text.len()
                && text[at] != b'\n'
                && (text[at] != b' ' || count > 0 && !is_crate)
            {
                at += 1;
            }
            if count < 4 {
                ends[count] = at;
            }
            count += 1;
            while at < text.len() && text[at] == b' ' {
                at += 1;
            }
        }
        at += 1;
        if count == 0 {
            continue;
        }
        let word = &text[starts[0]..ends[0]];
        let is_new_crate = same_text(word, b"crate") && count == 4;
        if is_new_crate {
            let edition = year(&text[starts[2]..ends[2]]);
            add_crate(
                &text[starts[1]..ends[1]],
                edition,
                &text[starts[3]..ends[3]],
            );
        } else if count != 2 {
            stop_with_message(b"wrong line in the description of the program");
        } else if same_text(word, b"macros") {
            add_macros_crate(&text[starts[1]..ends[1]]);
        } else if same_text(word, b"option") {
            add_setting(Subject::Option, &text[starts[1]..ends[1]]);
        } else if same_text(word, b"use") {
            add_setting(Subject::Use, &text[starts[1]..ends[1]]);
            let setting = setting_with_number(SETTINGS_COUNT - 1);
            add_seen_crate(if setting.value == 0 {
                setting.name
            } else {
                setting.value
            });
        } else if same_text(word, b"env") {
            add_setting(Subject::Env, &text[starts[1]..ends[1]]);
        } else {
            stop_with_message(b"unknown word in the description of the program");
        }
    }
}
