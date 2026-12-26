// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Reference for the parser of rust2. Reads the tree that rustc writes with
// -Z unpretty=ast-tree, and writes the lines of "rust2 tree". The tree is found
// with the spaces at the start of the lines.

use std::io::{BufRead, Write};

struct Part {
    indent: usize,
    name: &'static str,
    kind: String,
    place: String,
    is_hidden: bool,
}

// "a.rs:1:2: 3:4 (#0)," to "1:2 3:4"
fn place(text: &str) -> Option<String> {
    let text = text.split(" (#").next()?;
    let (rest, end) = text.rsplit_once(": ")?;
    let mut parts = rest.rsplitn(3, ':');
    let (column, line) = (parts.next()?, parts.next()?);
    Some(format!("{line}:{column} {end}"))
}

fn main() {
    let input = std::io::stdin().lock();
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let mut parts: Vec<Part> = Vec::new();
    // Indent of a list of attributes: what is inside is not compared
    let mut attributes = None;
    for line in input.lines() {
        let line = line.unwrap();
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if let Some(start) = attributes {
            if indent == start {
                attributes = None;
            }
            continue;
        }
        if text == "attrs: [" {
            attributes = Some(indent);
            continue;
        }
        let is_end =
            text.starts_with('}') && parts.last().is_some_and(|part| part.indent == indent);
        if is_end {
            let part = parts.pop().unwrap();
            // Parts that are not written in the source
            let is_hidden = part.is_hidden
                || matches!(part.kind.as_str(), "ImplicitSelf" | "Infer" | "Missing");
            if part.kind == "ImplicitSelf" {
                // &self is a reference for rustc
                if let Some(parent) = parts.last_mut().filter(|parent| parent.kind == "Ref") {
                    parent.is_hidden = true;
                }
            }
            let is_written = !is_hidden && !part.place.is_empty();
            if is_written {
                let space = if part.kind.is_empty() { "" } else { " " };
                writeln!(output, "{}{space}{} {}", part.name, part.kind, part.place).unwrap();
            }
            continue;
        }
        if let Some(part) = parts.last_mut() {
            if indent == part.indent + 4 {
                if let Some(kind) = text.strip_prefix("kind: ") {
                    part.kind = kind
                        .split(|c: char| !c.is_alphanumeric())
                        .next()
                        .unwrap()
                        .to_string();
                    // A type in a trait has another name
                    let is_type_alias = part.name == "Item" && part.kind == "Type";
                    if is_type_alias {
                        part.kind = "TyAlias".to_string();
                    }
                } else if let Some(span) = text.strip_prefix("span: ") {
                    part.place = place(span).unwrap_or_default();
                }
            }
            let is_self = part.name == "Pat" && indent == part.indent + 8 && text == "self#0,";
            if is_self {
                part.is_hidden = true;
            }
        }
        let opened = text
            .strip_suffix(" {")
            .map(|text| text.rsplit(' ').next().unwrap());
        let name = ["Item", "Ty", "Pat", "Stmt", "Expr", "Block"]
            .into_iter()
            .find(|name| opened == Some(name));
        if let Some(name) = name {
            parts.push(Part {
                indent,
                name,
                kind: String::new(),
                place: String::new(),
                is_hidden: false,
            });
        }
    }
}
