// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Compare what the names mean in "rust2 names" and in rustc. Reads the tree
// that rustc writes with -Z unpretty=hir-tree, and the file of rust2.
// Each path is found with the place of its first character. In a macro, the
// same place can have several meanings.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;

struct Path {
    indent: usize,
    place: String,
    meaning: String,
    names: Vec<String>,
    is_in_meaning: bool,
}

struct Sources {
    starts: HashMap<String, (String, Vec<usize>)>,
}

impl Sources {
    // "a.rs:1:2: 3:4 (#0)," to "a.rs 1", with the place in bytes
    fn place(&mut self, text: &str) -> String {
        let mut parts = text.split(": ").next().unwrap().rsplitn(3, ':');
        let column: usize = parts.next().unwrap().parse().unwrap_or(0);
        let line: usize = parts.next().unwrap_or("0").parse().unwrap_or(0);
        let name = parts.next().unwrap_or("");
        if line == 0 || column == 0 {
            return String::new();
        }
        let (text, starts) = self.starts.entry(name.to_string()).or_insert_with(|| {
            let text = std::fs::read_to_string(name).unwrap_or_default();
            let mut starts = vec![0];
            starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
            (text, starts)
        });
        let Some(&start) = starts.get(line - 1) else {
            return String::new();
        };
        let before: usize = text[start..]
            .chars()
            .take(column - 1)
            .map(char::len_utf8)
            .sum();
        format!("{} {}", short_file(name), start + before)
    }
}

// If the names are in the source at this place. rustc also adds names: self is
// self: Self, and a? is a match
fn is_written(sources: &Sources, place: &str, names: &str) -> bool {
    let (file, at) = place.rsplit_once(' ').unwrap();
    let Some((_, (text, _))) = sources
        .starts
        .iter()
        .find(|(name, _)| short_file(name) == file)
    else {
        return false;
    };
    let text = &text[at.parse::<usize>().unwrap()..];
    let first = names.split("::").next().unwrap();
    let is_whole = |t: &str| !t.starts_with(|c: char| c.is_alphanumeric() || c == '_');
    let second = names.split("::").nth(1).unwrap_or("");
    text.starts_with('<') && !second.is_empty()
        || text.strip_prefix(first).is_some_and(|t| {
            is_whole(t)
                && t.trim_start_matches("::")
                    .trim_start_matches('<')
                    .starts_with(second)
        })
}

// ref x, mut x, &self
fn is_pattern(sources: &Sources, place: &str) -> bool {
    ["ref", "mut", "&"]
        .iter()
        .any(|word| is_written(sources, place, word))
}

// derive uses the name after struct, enum or union
fn is_definition(sources: &Sources, place: &str) -> bool {
    let (file, at) = place.rsplit_once(' ').unwrap();
    let Some((_, (text, _))) = sources
        .starts
        .iter()
        .find(|(name, _)| short_file(name) == file)
    else {
        return false;
    };
    let before = &text[..at.parse::<usize>().unwrap()];
    ["struct ", "enum ", "union ", "type "]
        .iter()
        .any(|word| before.ends_with(word))
}

// Without a/../
fn short_file(name: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in name.split('/') {
        if part == ".." {
            parts.pop();
        } else if part != "." {
            parts.push(part);
        }
    }
    parts.join("/")
}

// "DefId(0:4 ~ core[ab12]::mem::{impl#2}::X#1)" to "core::mem::X"
fn definition(text: &str) -> String {
    let Some(at) = text.find(" ~ ") else {
        return text.to_string();
    };
    let path = text[at + 3..].split(')').next().unwrap();
    let parts: Vec<&str> = path
        .split("::")
        .filter(|p| !p.starts_with('{'))
        .map(|p| p.split(['[', '#']).next().unwrap())
        .collect();
    parts.join("::")
}

fn between<'a>(text: &'a str, start: &str) -> &'a str {
    let at = text.find(start).map_or(0, |i| i + start.len());
    &text[at..]
}

fn meaning(text: &str) -> String {
    let text = text.trim_start_matches("res: ");
    if text.starts_with("Local(") {
        return format!(
            "local {}",
            between(text, "Local(").trim_end_matches([',', ')'])
        );
    }
    if text.starts_with("PrimTy(") {
        let word = text
            .split(['(', ')', ','])
            .filter(|w| !w.is_empty())
            .last()
            .unwrap();
        return format!("primitive {}", word.to_lowercase());
    }
    if text.starts_with("Self") {
        return "Self".to_string();
    }
    if text.starts_with("Def(TyParam") || text.starts_with("Def(ConstParam") {
        return format!(
            "local {}",
            between(text, "DefId(").split(')').next().unwrap()
        );
    }
    if text.starts_with("Def(Ctor") {
        return format!("value {}", definition(text));
    }
    if text.starts_with("Def(") {
        return format!("item {}", definition(text));
    }
    String::new()
}

// A macro can use the same word for a type and for a value, and rustc gives
// another place to one of them
fn is_other_use(place: &str, found: &str, expected: &str) -> bool {
    expected == format!("local {place}") || found.split(' ').next() != expected.split(' ').next()
}

// In the names of rust2, * is one or more names of functions
fn is_same(found: &str, expected: &str) -> bool {
    match found.split_once("::*") {
        None => found == expected,
        Some((start, end)) => {
            let end = end.rsplit("*").next().unwrap();
            expected.starts_with(start) && expected.ends_with(end)
        }
    }
}

fn main() {
    let found = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut sources = Sources {
        starts: HashMap::new(),
    };
    let mut open: Vec<Path> = Vec::new();
    let mut paths: HashSet<(String, String, String)> = HashSet::new();
    let mut locals: HashMap<String, String> = HashMap::new();
    let mut parameter = String::new();
    // Variables that wait for the place of their pattern
    let mut variables: Vec<(usize, String)> = Vec::new();
    let mut in_binding = false;
    let mut input = std::io::BufReader::with_capacity(1 << 20, std::io::stdin().lock());
    let mut line = String::new();
    let mut has_input = false;
    loop {
        line.clear();
        if input.read_line(&mut line).unwrap() == 0 {
            break;
        }
        has_input = true;
        let text = line.trim();
        let indent = line.len() - line.trim_start().len();
        while let Some(p) = open.last() {
            if indent > p.indent {
                break;
            }
            let p = open.pop().unwrap();
            if !p.place.is_empty() && !p.meaning.is_empty() {
                paths.insert((p.place, p.names.join("::"), meaning(&p.meaning)));
            }
        }
        if text == "Path {" || text.ends_with(": Path {") {
            open.push(Path {
                indent,
                place: String::new(),
                meaning: String::new(),
                names: Vec::new(),
                is_in_meaning: false,
            });
            continue;
        }
        if let Some(p) = open.last_mut() {
            if indent == p.indent + 4 {
                p.is_in_meaning = text.starts_with("res: ");
                if let Some(span) = text.strip_prefix("span: ") {
                    p.place = sources.place(span);
                }
            }
            if p.is_in_meaning {
                p.meaning.push_str(text);
            }
            if indent == p.indent + 12 && text.starts_with("ident: ") {
                let name = text[7..].split('#').next().unwrap();
                // For ::a, there is a first name
                if name != "{{root}}" {
                    p.names.push(name.to_string());
                }
            }
        }
        if text == "kind: Binding(" {
            in_binding = true;
        }
        if in_binding && text.starts_with("HirId(") {
            variables.push((indent - 4, text.trim_end_matches([',', ')']).to_string()));
            in_binding = false;
        }
        if let Some(id) = text.strip_prefix("def_id: DefId(") {
            parameter = id.split(')').next().unwrap().to_string();
        }
        if let Some(span) = text.strip_prefix("span: ") {
            if variables.last().is_some_and(|v| v.0 == indent) {
                // In A(x) | B(x), the first one counts
                let place = sources.place(span);
                locals.entry(variables.pop().unwrap().1).or_insert(place);
            } else if !parameter.is_empty() {
                locals.insert(std::mem::take(&mut parameter), sources.place(span));
            }
        }
    }
    let mut expected: HashMap<String, HashSet<(String, String)>> = HashMap::new();
    let mut by_name: HashMap<String, HashSet<String>> = HashMap::new();
    for (place, names, meaning) in paths {
        let meaning = match meaning.strip_prefix("local ") {
            // When the pattern is made from parts of a macro and of its call, rustc
            // gives the place of the macro
            Some(id) => match locals.get(id) {
                Some(p) if is_written(&sources, p, &names) || is_pattern(&sources, p) => {
                    format!("local {p}")
                }
                _ => "local ?".to_string(),
            },
            None => meaning,
        };
        by_name
            .entry(names.clone())
            .or_default()
            .insert(meaning.clone());
        expected.entry(place).or_default().insert((names, meaning));
    }
    let (mut same, mut elsewhere, mut unknown, mut wrong) = (0, 0, 0, 0);
    let mut texts: HashSet<(String, String)> = HashSet::new();
    let mut places = HashSet::new();
    let mut lines: Vec<&str> = found.lines().collect();
    lines.sort();
    lines.dedup();
    for line in lines {
        let mut parts = line.split('\t');
        let place = parts.next().unwrap();
        let names = parts.next().unwrap();
        let mut meaning = parts.next().unwrap().to_string();
        if let Some(at) = meaning.strip_prefix("local ") {
            let (file, at) = at.rsplit_once(' ').unwrap();
            meaning = format!("local {} {at}", short_file(file));
        }
        let is_local = meaning.starts_with("local ");
        let is_equal =
            |n: &str, m: &str| n == names && (is_same(&meaning, m) || is_local && m == "local ?");
        // Variable in a text: only the text has a place
        if place == "text" {
            if by_name
                .get(names)
                .is_some_and(|a| a.iter().any(|m| is_equal(names, m)))
            {
                texts.insert((names.to_string(), meaning.clone()));
                same += 1;
            } else {
                wrong += 1;
                println!("wrong text {names}: {meaning}");
            }
            continue;
        }
        let (file, at) = place.rsplit_once(' ').unwrap();
        let place = format!("{} {at}", short_file(file));
        match expected.get(&place) {
            // rustc gives another place if a part of the path is from a macro
            all if all.is_none_or(|a| {
                a.iter()
                    .all(|(n, m)| n != names || is_other_use(&place, &meaning, m))
            }) && by_name
                .get(names)
                .is_some_and(|a| a.iter().any(|m| is_equal(names, m))) =>
            {
                elsewhere += 1
            }
            None => {
                unknown += 1;
                println!("unknown {place} {names}: {meaning}");
            }
            Some(all) if all.iter().any(|(n, m)| is_equal(n, m)) => same += 1,
            Some(all) => {
                wrong += 1;
                println!("wrong {place} {names}: {meaning}, not {all:?}");
            }
        }
        places.insert(place);
    }
    let mut missing = 0;
    for (place, all) in &expected {
        if places.contains(place) {
            continue;
        }
        for (names, meaning) in all {
            // Names of use have no meaning. A parameter is not a use of itself
            if meaning.is_empty()
                || *meaning == format!("local {place}")
                || texts
                    .iter()
                    .any(|(n, m)| n == names && (is_same(m, meaning) || meaning == "local ?"))
                || is_definition(&sources, place)
                || !is_written(&sources, place, names)
            {
                continue;
            }
            missing += 1;
            println!("missing {place} {names}: {meaning}");
        }
    }
    println!("{same} the same, {elsewhere} the same at another place, {wrong} wrong, {unknown} only in rust2, {missing} only in rustc");
    if wrong + unknown + missing > 0 || !has_input {
        std::process::exit(1);
    }
}
