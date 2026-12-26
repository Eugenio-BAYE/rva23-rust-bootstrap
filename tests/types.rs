// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Compare the types of "rust2 types" with the ones of rustc. Reads the tree that
// rustc writes with -Z unpretty=thir-tree, and the file of rust2. An expression or
// a pattern is known by its place. The same place can have several types, for
// example before and after a & that rustc adds.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;

struct Reader<'a> {
    text: &'a str,
}

// Writes a type of rustc like put_type in rust2: only the last name of a path, and
// no lifetimes
impl Reader<'_> {
    fn accept(&mut self, start: &str) -> bool {
        match self.text.strip_prefix(start) {
            Some(rest) => {
                self.text = rest;
                true
            }
            None => false,
        }
    }

    fn until(&mut self, end: &str) -> String {
        let at = self.text.find(end).unwrap_or(self.text.len());
        let part = self.text[..at].to_string();
        self.text = &self.text[(at + end.len()).min(self.text.len())..];
        part
    }

    // After an open bracket, to the one that closes it
    fn skip_group(&mut self) {
        let mut depth = 1;
        for (i, c) in self.text.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                self.text = &self.text[i + 1..];
                return;
            }
        }
        self.text = "";
    }

    // After <, to the > that closes it
    fn skip_angles(&mut self) {
        let mut depth = 1;
        let at = self
            .text
            .char_indices()
            .find(|&(i, c)| {
                match c {
                    '<' => depth += 1,
                    '>' if !self.text[..i].ends_with('-') => depth -= 1,
                    _ => {}
                }
                depth == 0
            })
            .map_or(self.text.len() - 1, |(i, _)| i);
        self.text = &self.text[at + 1..];
    }

    fn lifetime(&mut self) -> bool {
        if !self.accept("'") {
            return false;
        }
        if self.accept("{erased}") {
            return true;
        }
        self.accept("^");
        let end = self
            .text
            .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
            .unwrap_or(self.text.len());
        self.text = &self.text[end..];
        if self.accept("(") {
            self.skip_group();
        }
        true
    }

    // "DefId(0:4 ~ core[ab12]::a::{impl#0}::b)" to "b"
    fn definition(&mut self) -> String {
        self.until(" ~ ");
        let path = self.until(")");
        let name = path
            .rsplit("::")
            .find(|p| !p.starts_with('{'))
            .unwrap_or("");
        name.split(['#', '[']).next().unwrap().to_string()
    }

    fn list(&mut self, end: &str) -> Vec<String> {
        let mut all = Vec::new();
        while !self.accept(end) && !self.text.is_empty() {
            if self.lifetime() {
            } else {
                all.push(self.one());
            }
            if !self.accept(", ") {
                self.accept(",");
            }
        }
        all
    }

    fn arguments(all: &[String]) -> String {
        if all.is_empty() {
            String::new()
        } else {
            format!("<{}>", all.join(", "))
        }
    }

    fn one(&mut self) -> String {
        if self.accept("&") {
            if self.lifetime() {
                self.accept(" ");
            }
            return if self.accept("mut ") {
                format!("&mut {}", self.one())
            } else {
                format!("&{}", self.one())
            };
        }
        if self.accept("*const ") {
            return format!("*const {}", self.one());
        }
        if self.accept("*mut ") {
            return format!("*mut {}", self.one());
        }
        if self.accept("[") {
            let inside = self.one();
            if self.accept("; ") {
                let count = self.one();
                self.accept("]");
                return format!("[{inside}; {count}]");
            }
            self.accept("]");
            return format!("[{inside}]");
        }
        if self.accept("(") {
            return format!("({})", self.list(")").join(", "));
        }
        if self.accept("!") {
            return "!".to_string();
        }
        if self.accept("Binder { value: ") {
            let inside = self.one();
            self.skip_group();
            return inside;
        }
        if self.accept("Trait(") {
            let inside = self.one();
            self.accept(")");
            return inside;
        }
        if self.accept("Alias(") {
            let is_opaque = self.text.contains("kind: Opaque")
                && !self.text[..self.text.find("DefId").unwrap()].contains("Projection");
            let name = self.definition();
            self.until("args: [");
            let all = self.list("]");
            self.skip_group();
            self.accept(")");
            return if is_opaque {
                "opaque".to_string()
            } else {
                name + &Self::arguments(&all)
            };
        }
        if self.accept("FnDef(") {
            let name = self.definition();
            self.until("value: [");
            let all = self.list("]");
            self.skip_group();
            self.accept(")");
            return format!("fn {name}{}", Self::arguments(&all));
        }
        if self.accept("Foreign(") {
            return self.definition();
        }
        if self.accept("Closure(") {
            self.skip_group();
            return "closure".to_string();
        }
        if self.accept("pattern_type!(") {
            let inside = self.one();
            self.skip_group();
            return inside + " is";
        }
        if self.accept("dyn [") {
            let mut all = Vec::new();
            while !self.accept("]") && !self.text.is_empty() {
                self.accept("Binder { value: ");
                if self.accept("Projection(") {
                    let name = self.definition();
                    self.until("term: Term::Ty(");
                    all.push(format!("{name}={}", self.one()));
                    self.accept("), .. })");
                } else if self.accept("AutoTrait(") {
                    all.push(self.definition());
                    self.accept(")");
                } else {
                    all.push(self.one());
                }
                self.skip_group();
                self.accept(", ");
            }
            self.accept(" + ");
            self.lifetime();
            let text = format!("dyn {}", all.join(" "));
            return text.replace("Sync Send", "Send Sync");
        }
        self.accept("unsafe ");
        if self.accept("extern ") {
            self.until(" ");
        }
        self.accept("unsafe ");
        if self.accept("fn(") {
            let all = self.list(")").join(", ");
            let result = if self.accept(" -> ") {
                self.one()
            } else {
                "()".to_string()
            };
            return format!("fn({all}) -> {result}");
        }
        if self.accept("impl ") {
            self.until("/#");
            self.number();
            return "impl".to_string();
        }
        if self.accept("<") {
            // <type as Trait>::function::Name
            self.skip_angles();
            self.accept("::");
        }
        let mut name = self.name();
        loop {
            if self.accept("/#") {
                self.number();
                return name;
            }
            if self.accept("::") {
                if self.accept("{") {
                    self.until("}");
                    continue;
                }
                if self.accept("<impl ") {
                    self.skip_angles();
                    continue;
                }
                if self.accept("<") {
                    let all = self.list(">");
                    return name + &Self::arguments(&all);
                }
                name = self.name();
                continue;
            }
            if self.accept("<") {
                let all = self.list(">");
                name += &Self::arguments(&all);
                if !self.text.starts_with("::") {
                    return name;
                }
                continue;
            }
            break;
        }
        // 4_usize
        if name.starts_with(|c: char| c.is_ascii_digit()) {
            name = name.split('_').next().unwrap().to_string();
        }
        match name.as_str() {
            "true" => "1".to_string(),
            "false" => "0".to_string(),
            "AsciiChar" => "Char".to_string(),
            _ => name,
        }
    }

    fn number(&mut self) {
        self.text = self.text.trim_start_matches(|c: char| c.is_ascii_digit());
    }

    fn name(&mut self) -> String {
        let end = self
            .text
            .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '#')
            .unwrap_or(self.text.len());
        let name = &self.text[..end];
        if end == 0 {
            // Something that is not known: go on, to finish
            let c = self.text.chars().next().map_or(0, char::len_utf8);
            self.text = &self.text[c..];
            return "?".to_string();
        }
        self.text = &self.text[end..];
        let is_place = self.text.starts_with("/#");
        if is_place {
            name.to_string()
        } else {
            name.trim_start_matches("r#").to_string()
        }
    }
}

struct Sources {
    starts: HashMap<String, (String, Vec<usize>)>,
    // Places of the blocks
    blocks: HashSet<String>,
}

impl Sources {
    // "a.rs:1:2: 3:4 (#0)" to "a.rs 1 20", with the places in bytes
    fn place(&mut self, text: &str) -> String {
        let text = text.split(" (#").next().unwrap();
        let Some((first, last)) = text.split_once(": ") else {
            return String::new();
        };
        let mut parts = first.rsplitn(3, ':');
        let column = parts.next().unwrap();
        let line = parts.next().unwrap_or("0");
        let name = parts.next().unwrap_or("");
        let (last_line, last_column) = last.split_once(':').unwrap_or(("0", "0"));
        let (text, starts) = self.starts.entry(name.to_string()).or_insert_with(|| {
            let text = std::fs::read_to_string(name).unwrap_or_default();
            let mut starts = vec![0];
            starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
            (text, starts)
        });
        let at = |line: &str, column: &str| {
            let line: usize = line.parse().unwrap_or(0);
            let column: usize = column.parse().unwrap_or(1);
            let start = *starts.get(line.wrapping_sub(1)).unwrap_or(&0);
            start
                + text[start..]
                    .chars()
                    .take(column - 1)
                    .map(char::len_utf8)
                    .sum::<usize>()
        };
        let first = at(line, column);
        let place = format!(
            "{} {first} {}",
            short_file(name),
            at(last_line, last_column)
        );
        let written = &text[first..];
        let is_block = written.starts_with('{') || written.starts_with("unsafe {");
        if is_block {
            self.blocks.insert(place.clone());
        }
        place
    }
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

// If a value of the type before can become a value of the type after: an array becomes a
// slice, and a reference becomes the value behind it
fn is_type_after_change(before: &str, after: &str) -> bool {
    let is_empty_array = after.starts_with('&') && before == "[T; 0]";
    let behind = before.trim_start_matches('&').trim_start_matches("mut ");
    let is_slice_of_array = before
        .split_once("; ")
        .is_some_and(|(item, _)| format!("{item}]") == after);
    is_empty_array || behind == after || is_slice_of_array
}

fn main() {
    let found = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut sources = Sources {
        starts: HashMap::new(),
        blocks: HashSet::new(),
    };
    let mut expected: HashMap<String, HashSet<String>> = HashMap::new();
    let mut known: HashMap<String, String> = HashMap::new();
    let mut input = std::io::BufReader::with_capacity(1 << 20, std::io::stdin().lock());
    let mut line = String::new();
    // Last type, and the indent of its line
    let mut last = (0, String::new());
    while input.read_line(&mut line).unwrap() > 0 {
        let text = line.trim();
        let indent = line.len() - line.trim_start().len();
        if let Some(t) = text.strip_prefix("ty: ") {
            last = (indent, t.to_string());
        } else if let Some(span) = text.strip_prefix("span: ")
            && last.0 == indent
        {
            let name = known
                .entry(std::mem::take(&mut last.1))
                .or_insert_with_key(|t| Reader { text: t }.one());
            expected
                .entry(sources.place(span))
                .or_default()
                .insert(name.clone());
            last.0 = 0;
        }
        line.clear();
    }
    let mut lines: Vec<&str> = found.lines().collect();
    lines.sort();
    lines.dedup();
    let (mut same, mut wrong, mut later, mut elsewhere) = (0, 0, 0, 0);
    for line in lines {
        let (place, name) = line.split_once('\t').unwrap();
        // The same type has two names
        let name = &name.replace("AsciiChar", "Char");
        let mut parts = place.rsplitn(3, ' ');
        let (end, start) = (parts.next().unwrap(), parts.next().unwrap());
        let place = format!("{} {start} {end}", short_file(parts.next().unwrap()));
        match expected.get(&place) {
            // rustc gives the place of the macro
            None => elsewhere += 1,
            Some(all) if all.contains(name) => same += 1,
            // Constant that rust2 does not compute yet
            Some(_) if name.contains('?') => later += 1,
            // rustc makes a..=b with a function
            Some(all)
                if name.starts_with("RangeInclusive<")
                    && all.iter().any(|t| t.starts_with("fn new<")) =>
            {
                same += 1
            }
            // The type of a block that changes is at its last value
            Some(all)
                if sources.blocks.contains(&place)
                    && all.iter().any(|other| is_type_after_change(name, other)) =>
            {
                same += 1
            }
            Some(all) if all.iter().any(|t| t.contains('?')) => later += 1,
            Some(all) => {
                wrong += 1;
                println!("wrong {place} {name}, not {all:?}");
            }
        }
    }
    println!("{same} the same, {wrong} wrong, {later} not computed, {elsewhere} at another place");
    let has_failed = wrong > 0 || expected.is_empty();
    if has_failed {
        std::process::exit(1);
    }
}
