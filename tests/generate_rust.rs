// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// Write random programs for rust2, that use much more of Rust than generate.rs.
// Usage: generate_rust first count > programs.rs
// Each program is a module with a function test, that mixes its results in one number.

use std::fmt::Write;

const INTEGERS: [&str; 12] = [
    "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "usize", "isize", "u128", "i128",
];

#[derive(Clone, PartialEq, Debug)]
enum Type {
    Integer(usize),
    Bool,
    Char,
    Float(u32),
    Text,
    // It writes in LOG when it is dropped
    Loud,
    Tuple(Vec<Type>),
    Array(Box<Type>, u64),
    Maybe(Box<Type>),
    Boxed(Box<Type>),
    List(Box<Type>),
    Pair(Box<Type>, Box<Type>),
    Struct(usize),
    Enum(usize),
}

struct Variable {
    name: String,
    kind: Type,
    is_mut: bool,
}

struct Function {
    arguments: Vec<Type>,
    result: Type,
}

struct Program {
    random: u64,
    names: usize,
    variables: Vec<Variable>,
    functions: Vec<Function>,
    structs: Vec<Vec<Type>>,
    enums: Vec<Vec<Vec<Type>>>,
    // If ? can be written here
    is_in_try: bool,
}

use Type::*;

impl Program {
    fn random(&mut self, limit: u64) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 20) % limit
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.random(count) == 0
    }

    fn name(&mut self) -> String {
        self.names += 1;
        format!("v{}", self.names)
    }

    fn some_type(&mut self, depth: u32) -> Type {
        let simple = if depth == 0 { 8 } else { 20 };
        match self.random(simple) {
            0..=4 => Integer(self.random(12) as usize),
            5 => Bool,
            6 => Char,
            7 => Float(if self.one_in(2) { 32 } else { 64 }),
            8 => Text,
            9 => {
                let count = 1 + self.random(3);
                Tuple((0..count).map(|_| self.some_type(depth - 1)).collect())
            }
            10 => Array(Box::new(self.some_type(depth - 1)), 1 + self.random(4)),
            11 | 12 => Maybe(Box::new(self.some_type(depth - 1))),
            13 => Boxed(Box::new(self.some_type(depth - 1))),
            14 => List(Box::new(self.some_type(depth - 1))),
            15 => Pair(
                Box::new(self.some_type(depth - 1)),
                Box::new(self.some_type(depth - 1)),
            ),
            16 if !self.structs.is_empty() => {
                Struct(self.random(self.structs.len() as u64) as usize)
            }
            17 if !self.enums.is_empty() => Enum(self.random(self.enums.len() as u64) as usize),
            18 | 19 => Loud,
            _ => Integer(self.random(12) as usize),
        }
    }

    fn write_type(&self, t: &Type) -> String {
        match t {
            Integer(n) => INTEGERS[*n].to_string(),
            Bool => "bool".to_string(),
            Char => "char".to_string(),
            Float(n) => format!("f{n}"),
            Text => "String".to_string(),
            Loud => "Loud".to_string(),
            Tuple(all) => format!("({},)", self.write_types(all)),
            Array(of, count) => format!("[{}; {count}]", self.write_type(of)),
            Maybe(of) => format!("Option<{}>", self.write_type(of)),
            Boxed(of) => format!("Box<{}>", self.write_type(of)),
            List(of) => format!("Vec<{}>", self.write_type(of)),
            Pair(a, b) => format!("Pair<{}, {}>", self.write_type(a), self.write_type(b)),
            Struct(n) => format!("S{n}"),
            Enum(n) => format!("E{n}"),
        }
    }

    fn write_types(&self, all: &[Type]) -> String {
        all.iter()
            .map(|t| self.write_type(t))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn values(&mut self, all: &[Type], depth: u32) -> String {
        all.iter()
            .map(|t| self.value(t, depth))
            .collect::<Vec<_>>()
            .join(", ")
    }

    // A variable of this type
    fn variable(&mut self, t: &Type, is_mut: bool) -> Option<String> {
        let all: Vec<String> = self
            .variables
            .iter()
            .filter(|v| v.kind == *t && (v.is_mut || !is_mut))
            .map(|v| v.name.clone())
            .collect();
        if all.is_empty() {
            None
        } else {
            Some(all[self.random(all.len() as u64) as usize].clone())
        }
    }

    fn literal(&mut self, t: &Type) -> String {
        match t {
            Integer(n) => {
                let name = INTEGERS[*n];
                match self.random(5) {
                    0 => format!("{name}::MAX"),
                    1 => format!("{name}::MIN"),
                    2 => format!("(0x{:x}u64 as {name})", self.random(u64::MAX)),
                    _ => format!("{}{name}", self.random(100)),
                }
            }
            Bool => {
                if self.one_in(2) {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Char => {
                ["'a'", "'\\n'", "'é'", "'\\u{1f600}'", "'0'"][self.random(5) as usize].to_string()
            }
            Float(n) => format!("{}.{}f{n}", self.random(1000), self.random(1000)),
            Text => format!(
                "String::from({})",
                ["\"\"", "\"abc\"", "\"é\\\"\"", "\"longer text\""][self.random(4) as usize]
            ),
            Loud => format!("Loud({})", self.random(100)),
            _ => self.make(t, 0),
        }
    }

    // A value from its parts
    fn make(&mut self, t: &Type, depth: u32) -> String {
        match t {
            Tuple(all) => format!("({},)", self.values(all, depth)),
            Array(of, count) => format!(
                "[{}]",
                (0..*count)
                    .map(|_| self.value(of, depth))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Maybe(of) => {
                if self.one_in(3) {
                    format!("None::<{}>", self.write_type(of))
                } else {
                    format!("Some({})", self.value(of, depth))
                }
            }
            Boxed(of) => format!("Box::new({})", self.value(of, depth)),
            List(of) => {
                let count = self.random(4);
                let all = (0..count)
                    .map(|_| self.value(of, depth))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Vec::<{}>::from([{all}])", self.write_type(of))
            }
            Pair(a, b) => format!(
                "(Pair {{ a: {}, b: {} }})",
                self.value(a, depth),
                self.value(b, depth)
            ),
            Struct(n) => {
                let fields = self.structs[*n].clone();
                let all: Vec<String> = fields
                    .iter()
                    .enumerate()
                    .map(|(i, f)| format!("f{i}: {}", self.value(f, depth)))
                    .collect();
                format!("(S{n} {{ {} }})", all.join(", "))
            }
            Enum(n) => {
                let which = self.random(self.enums[*n].len() as u64) as usize;
                let parts = self.enums[*n][which].clone();
                if parts.is_empty() {
                    format!("E{n}::K{which}")
                } else {
                    format!("E{n}::K{which}({})", self.values(&parts, depth))
                }
            }
            _ => self.literal(t),
        }
    }

    // A value in a closure
    fn inner_value(&mut self, t: &Type, depth: u32) -> String {
        let outside = std::mem::replace(&mut self.is_in_try, false);
        let text = self.value(t, depth);
        self.is_in_try = outside;
        text
    }

    // Two references in the branches of a let, or a value that can stop in the middle
    fn rare_value(&mut self, t: &Type, depth: u32) -> String {
        let kind = self.write_type(t);
        match self.random(6) {
            0 => format!(
                "{{ let x = if {} {{ &{} }} else {{ let _n = Loud(1); &{} }}; let _n = Loud(2); x.clone() }}",
                self.value(&Bool, depth),
                self.value(t, depth),
                self.value(t, depth)
            ),
            1 => format!(
                "{{ let x: &{kind} = match {} {{ 0..=20 => &{}, 21..=99 => {{ let y = {}; &y.clone() }} _ => &{} }}; x.clone() }}",
                self.value(&Integer(0), depth),
                self.value(t, depth),
                self.value(t, depth),
                self.value(t, depth)
            ),
            2 => {
                let outside = std::mem::replace(&mut self.is_in_try, true);
                let inside = self.make(t, depth);
                self.is_in_try = outside;
                format!(
                    "(|| -> Option<{kind}> {{ Some({inside}) }})().unwrap_or({})",
                    self.value(t, depth)
                )
            }
            3 => {
                // The closure owns a and b, and it uses only them
                let other = self.some_type(1);
                let given = self.value(t, depth);
                let other_given = self.value(&other, depth);
                let use_other = ["b.mix(h);", "drop(b);", ""][self.random(3) as usize];
                format!("{{ let (a, b, c) = ({given}, {other_given}, Loud(3)); once(move || {{ let _c = &c; {use_other} a }}) }}")
            }
            4 => {
                let from = self.some_type(1);
                let given = self.value(&from, depth);
                let from_kind = self.write_type(&from);
                let name = self.name();
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: from,
                    is_mut: false,
                });
                let body = self.inner_value(t, depth);
                self.variables.pop();
                format!("{{ let a = {given}; let mut f: Box<dyn FnMut({from_kind}) -> {kind}> = Box::new(|{name}| {body}); f(a) }}")
            }
            _ => {
                let of = self.some_type(1);
                let (first, second) = (self.value(&of, depth), self.value(&of, depth));
                let name = self.name();
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: of,
                    is_mut: false,
                });
                let test = self.value(&Bool, depth.min(1));
                let found = self.value(t, depth);
                self.variables.pop();
                format!(
                    "(match (Some({first}), ({second}, Loud(4))) {{ (Some({name}), _) | (_, ({name}, _)) if {test} => {found}, _ => {} }})",
                    self.value(t, depth)
                )
            }
        }
    }

    fn value(&mut self, t: &Type, depth: u32) -> String {
        if self.is_in_try && self.one_in(6) {
            let maybe = Maybe(Box::new(t.clone()));
            return format!("{}?", self.value(&maybe, depth.min(1)));
        }
        if depth == 0 {
            if let Some(v) = self.variable(t, false) {
                return format!("{v}.clone()");
            }
            return self.literal(t);
        }
        let next = depth - 1;
        match self.random(18) {
            0 | 1 => {
                if let Some(v) = self.variable(t, false) {
                    return format!("{v}.clone()");
                }
            }
            2 => {
                return format!(
                    "(if {} {{ {} }} else {{ {} }})",
                    self.value(&Bool, next),
                    self.value(t, next),
                    self.value(t, next)
                )
            }
            3 => return self.block(t, next),
            4 => {
                let possible: Vec<usize> = (0..self.functions.len())
                    .filter(|i| self.functions[*i].result == *t)
                    .collect();
                if !possible.is_empty() {
                    let number = possible[self.random(possible.len() as u64) as usize];
                    let arguments = self.functions[number].arguments.clone();
                    return format!("g{number}({})", self.values(&arguments, next));
                }
            }
            5 | 6 => return self.matching(t, next),
            7 => {
                return format!(
                    "choose({}, {}, {})",
                    self.value(&Bool, next),
                    self.value(t, next),
                    self.value(t, next)
                )
            }
            8 => {
                let from = self.some_type(1);
                let name = self.name();
                let given = self.value(&from, next);
                let kind = self.write_type(&from);
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: from,
                    is_mut: false,
                });
                let body = self.inner_value(t, next);
                self.variables.pop();
                return format!("{{ let a = {given}; (|{name}: {kind}| {body})(a) }}");
            }
            9 => {
                return format!(
                    "{}.unwrap_or({})",
                    self.value(&Maybe(Box::new(t.clone())), next),
                    self.value(t, next)
                )
            }
            10 => {
                let boxed = Boxed(Box::new(t.clone()));
                return format!("(*{})", self.value(&boxed, next));
            }
            11 => {
                let pair_type = Pair(Box::new(t.clone()), Box::new(t.clone()));
                let pair = self.value(&pair_type, next);
                let part = if self.one_in(2) { "swap().a" } else { "b" };
                return format!("{pair}.{part}");
            }
            12 => {
                let label = self.name();
                let first = self.value(t, next);
                let test = self.value(&Bool, next);
                return format!(
                    "'{label}: {{ if {test} {{ break '{label} {first}; }} {} }}",
                    self.value(t, next)
                );
            }
            13 | 14 => return self.rare_value(t, next),
            _ => {}
        }
        match t {
            Integer(n) => self.integer(*n, next),
            Float(n) => self.float(*n, next),
            Bool => self.test(next),
            Char => format!("char::from({})", self.value(&Integer(0), next)),
            Text => match self.random(4) {
                0 => {
                    let of = self.some_type(2);
                    format!(
                        "format!(\"{}\", {})",
                        if self.one_in(2) { "{:?}" } else { "{:#?}" },
                        self.value(&of, next)
                    )
                }
                1 => format!("({} + &{})", self.value(t, next), self.value(t, next)),
                2 => {
                    let integer = self.random(12) as usize;
                    let how = [
                        "{}", "{:>9}", "{:<+7}|", "{:^12}", "{:#x}", "{:08b}", "{:#o}",
                    ][self.random(7) as usize];
                    format!(
                        "format!(\"{how}\", {})",
                        self.value(&Integer(integer), next)
                    )
                }
                _ => format!("{}.chars().rev().collect::<String>()", self.value(t, next)),
            },
            Maybe(of) if self.one_in(2) => {
                let from = self.some_type(1);
                let name = self.name();
                let given_type = Maybe(Box::new(from.clone()));
                let given = self.value(&given_type, next);
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: from,
                    is_mut: false,
                });
                let is_map = self.one_in(2);
                let body = self.inner_value(if is_map { of } else { t }, next);
                self.variables.pop();
                format!(
                    "{given}.{}(|{name}| {body})",
                    if is_map { "map" } else { "and_then" }
                )
            }
            List(of) if self.one_in(2) => {
                let name = self.name();
                let given = self.value(t, next);
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: (**of).clone(),
                    is_mut: false,
                });
                let body = self.inner_value(of, next);
                self.variables.pop();
                let how = ["", ".rev()", ".skip(1)", ".take(2)"][self.random(4) as usize];
                format!("{given}.into_iter(){how}.map(|{name}| {body}).collect::<Vec<_>>()")
            }
            _ => self.make(t, next),
        }
    }

    fn integer(&mut self, n: usize, depth: u32) -> String {
        let t = Integer(n);
        let name = INTEGERS[n];
        match self.random(17) {
            0..=4 => {
                let op = ["+", "-", "*", "&", "|", "^"][self.random(6) as usize];
                format!("({} {op} {})", self.value(&t, depth), self.value(&t, depth))
            }
            5 => {
                let op = ["wrapping_div", "wrapping_rem"][self.random(2) as usize];
                format!(
                    "{}.{op}({} | 1)",
                    self.value(&t, depth),
                    self.value(&t, depth)
                )
            }
            6 => {
                let op = ["<<", ">>"][self.random(2) as usize];
                format!(
                    "({} {op} ({} & ({name}::BITS - 1)))",
                    self.value(&t, depth),
                    self.value(&Integer(4), depth)
                )
            }
            7 | 8 => {
                let from = match self.random(6) {
                    0 => Float(32),
                    1 => Float(64),
                    2 => Bool,
                    3 => Char,
                    _ => Integer(self.random(12) as usize),
                };
                format!("({} as {name})", self.value(&from, depth))
            }
            9 => {
                let op = [
                    "saturating_add",
                    "saturating_sub",
                    "saturating_mul",
                    "wrapping_mul",
                    "max",
                    "min",
                ][self.random(6) as usize];
                format!("{}.{op}({})", self.value(&t, depth), self.value(&t, depth))
            }
            10 => {
                let op = ["checked_add", "checked_sub", "checked_mul", "checked_div"]
                    [self.random(4) as usize];
                format!(
                    "{}.{op}({}).unwrap_or({})",
                    self.value(&t, depth),
                    self.value(&t, depth),
                    self.value(&t, depth)
                )
            }
            11 => {
                let op = ["count_ones()", "leading_zeros()", "trailing_zeros()"]
                    [self.random(3) as usize];
                format!("({}.{op} as {name})", self.value(&t, depth))
            }
            12 => {
                let op = [
                    "swap_bytes()",
                    "reverse_bits()",
                    "rotate_left(3)",
                    "rotate_right(5)",
                    "wrapping_neg()",
                ][self.random(5) as usize];
                format!("{}.{op}", self.value(&t, depth))
            }
            13 => format!("(!{})", self.value(&t, depth)),
            14 => {
                let list_type = List(Box::new(t.clone()));
                let list = self.value(&list_type, depth);
                let name = self.name();
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: t.clone(),
                    is_mut: false,
                });
                let test = self.inner_value(&Bool, depth.min(1));
                self.variables.pop();
                format!("{list}.into_iter().filter(|{name}| {test}).fold({}, |a, b| a.wrapping_mul(31).wrapping_add(b))", self.literal(&t))
            }
            15 => {
                let of = self.some_type(1);
                format!(
                    "({}.len() as {name})",
                    self.value(&List(Box::new(of)), depth)
                )
            }
            _ => {
                let of = self.some_type(2);
                format!("(shape(&{}) as {name})", self.value(&of, depth))
            }
        }
    }

    fn float(&mut self, n: u32, depth: u32) -> String {
        let t = Float(n);
        match self.random(9) {
            0..=3 => {
                let op = ["+", "-", "*", "/", "%"][self.random(5) as usize];
                format!("({} {op} {})", self.value(&t, depth), self.value(&t, depth))
            }
            4 => {
                let from = if self.one_in(3) {
                    Float(96 - n)
                } else {
                    Integer(self.random(12) as usize)
                };
                format!("({} as f{n})", self.value(&from, depth))
            }
            5 => format!("(-{})", self.value(&t, depth)),
            6 => format!(
                "{}.{}()",
                self.value(&t, depth),
                ["abs", "to_floor", "to_ceil", "to_trunc", "to_round", "to_sqrt"]
                    [self.random(6) as usize]
            ),
            7 => format!(
                "{}.fused({}, {})",
                self.value(&t, depth),
                self.value(&t, depth),
                self.value(&t, depth)
            ),
            _ => format!(
                "{}.{}({})",
                self.value(&t, depth),
                ["max", "min", "copysign"][self.random(3) as usize],
                self.value(&t, depth)
            ),
        }
    }

    fn test(&mut self, depth: u32) -> String {
        match self.random(5) {
            0 => format!("(!{})", self.value(&Bool, depth)),
            1 => format!(
                "({} {} {})",
                self.value(&Bool, depth),
                ["&&", "||", "^"][self.random(3) as usize],
                self.value(&Bool, depth)
            ),
            _ => {
                let of = self.some_type(2);
                let op = ["==", "!=", "<", "<=", ">", ">="][self.random(6) as usize];
                format!(
                    "({} {op} {})",
                    self.value(&of, depth),
                    self.value(&of, depth)
                )
            }
        }
    }

    // A pattern for a type. The names that it makes become variables. A pattern that can
    // fail is only written if it is wanted
    fn has_loud(&self, t: &Type) -> bool {
        match t {
            Loud => true,
            Tuple(all) => all.iter().any(|x| self.has_loud(x)),
            Array(of, _) | Maybe(of) | List(of) | Boxed(of) => self.has_loud(of),
            Pair(a, b) => self.has_loud(a) || self.has_loud(b),
            Struct(n) => self.structs[*n].iter().any(|x| self.has_loud(x)),
            Enum(n) => self.enums[*n].iter().flatten().any(|x| self.has_loud(x)),
            _ => false,
        }
    }

    fn pattern(&mut self, t: &Type, depth: u32, can_fail: bool) -> String {
        if depth > 0 {
            match t {
                Tuple(all) => {
                    return format!(
                        "({},)",
                        all.iter()
                            .map(|x| self.pattern(x, depth - 1, can_fail))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
                Pair(a, b) => {
                    return format!(
                        "Pair {{ a: {}, b: {} }}",
                        self.pattern(a, depth - 1, can_fail),
                        self.pattern(b, depth - 1, can_fail)
                    )
                }
                Struct(n) => {
                    let field = self.structs[*n][0].clone();
                    return format!(
                        "S{n} {{ f0: {}, .. }}",
                        self.pattern(&field, depth - 1, can_fail)
                    );
                }
                // If an arm of a match can never be used, rust2 can drop the items of an
                // array in another order than rustc
                Array(of, count) if *count > 1 && !(can_fail && self.has_loud(of)) => {
                    let first = self.pattern(of, depth - 1, can_fail);
                    return if self.one_in(2) {
                        format!("[{first}, ..]")
                    } else {
                        format!("[.., {first}]")
                    };
                }
                Maybe(of) if can_fail => {
                    return format!("Some({})", self.pattern(of, depth - 1, true))
                }
                Enum(n) if can_fail => {
                    let which = self.random(self.enums[*n].len() as u64) as usize;
                    let parts = self.enums[*n][which].clone();
                    if parts.is_empty() {
                        return format!("E{n}::K{which}");
                    }
                    return format!(
                        "E{n}::K{which}({})",
                        parts
                            .iter()
                            .map(|x| self.pattern(x, depth - 1, true))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                Integer(n) if can_fail && self.one_in(2) => {
                    let name = INTEGERS[*n];
                    return ["0..=9", "1 | 3 | 100..", "..=50", "0"][self.random(4) as usize]
                        .replace("100..", &format!("100..={name}::MAX"));
                }
                Bool if can_fail && self.one_in(2) => return "true".to_string(),
                Char if can_fail && self.one_in(2) => return "'a'..='z'".to_string(),
                _ => {}
            }
        }
        if self.one_in(4) {
            return "_".to_string();
        }
        let name = self.name();
        self.variables.push(Variable {
            name: name.clone(),
            kind: t.clone(),
            is_mut: false,
        });
        name
    }

    fn matching(&mut self, t: &Type, depth: u32) -> String {
        let of = self.some_type(3);
        let given = self.value(&of, depth);
        let mut text = format!("(match {given} {{ ");
        for _ in 0..1 + self.random(3) {
            let before = self.variables.len();
            let pattern = self.pattern(&of, 3, true);
            let _ = write!(text, "{pattern}");
            if self.one_in(3) {
                let _ = write!(text, " if {}", self.value(&Bool, depth.min(1)));
            }
            let _ = write!(text, " => {}, ", self.value(t, depth));
            self.variables.truncate(before);
        }
        let _ = write!(text, "_ => {} }})", self.value(t, depth));
        text
    }

    fn block(&mut self, t: &Type, depth: u32) -> String {
        let before = self.variables.len();
        let mut text = "{ ".to_string();
        for _ in 0..1 + self.random(3) {
            let one = self.statement(depth);
            text.push_str(&one);
        }
        let last = self.value(t, depth);
        self.variables.truncate(before);
        format!("{text}let r: {} = {last}; r }}", self.write_type(t))
    }

    fn body(&mut self, count: u64, depth: u32) -> String {
        let before = self.variables.len();
        let text = (0..count)
            .map(|_| self.statement(depth))
            .collect::<String>();
        self.variables.truncate(before);
        text
    }

    fn statement(&mut self, depth: u32) -> String {
        let next = depth.saturating_sub(1);
        match self.random(13) {
            0 | 1 => {
                let t = self.some_type(2);
                if let Some(v) = self.variable(&t, true) {
                    return format!("{v} = {}; ", self.value(&t, depth));
                }
            }
            2 => {
                let t = Integer(self.random(12) as usize);
                if let Some(v) = self.variable(&t, true) {
                    let op = ["+=", "-=", "*=", "^=", "|=", "&="][self.random(6) as usize];
                    return format!("{v} {op} {}; ", self.value(&t, depth));
                }
            }
            3 if depth > 0 => {
                let name = self.name();
                let given = self.random(6);
                self.variables.push(Variable {
                    name: name.clone(),
                    kind: Integer(5),
                    is_mut: false,
                });
                let body = self.body(2, next);
                self.variables.pop();
                return format!(
                    "for {name} in 0..{given}i32 {{ {body}if {name} == {} {{ {}; }} }} ",
                    self.random(6),
                    ["break", "continue"][self.random(2) as usize]
                );
            }
            4 if depth > 0 => {
                let of = self.some_type(2);
                let given = self.value(&of, next);
                let before = self.variables.len();
                let pattern = self.pattern(&of, 3, true);
                let body = self.body(2, next);
                self.variables.truncate(before);
                return format!(
                    "if let {pattern} = {given} {{ {body}}} else {{ {}}} ",
                    self.body(1, next)
                );
            }
            5 => {
                // The type of the element is given by the list
                let lists: Vec<(String, Type)> = self
                    .variables
                    .iter()
                    .filter(|v| v.is_mut)
                    .filter_map(|v| {
                        if let List(of) = &v.kind {
                            Some((v.name.clone(), (**of).clone()))
                        } else {
                            None
                        }
                    })
                    .collect();
                if !lists.is_empty() {
                    let (name, of) = lists[self.random(lists.len() as u64) as usize].clone();
                    return match self.random(4) {
                        0 => format!("{name}.pop(); "),
                        1 => format!("{name}.reverse(); "),
                        2 => format!(
                            "{{ let y = {}; if let Some(x) = {name}.first_mut() {{ *x = y; }} }} ",
                            self.value(&of, 1)
                        ),
                        _ => format!("{{ let x = {}; {name}.push(x); }} ", self.value(&of, depth)),
                    };
                }
            }
            6 => {
                let of = self.some_type(3);
                let given = self.value(&of, depth);
                let pattern = self.pattern(&of, 2, false);
                return format!("let {pattern} = {given}; ");
            }
            7 => return format!("let _noise = Noise(h, {}); ", self.random(1000)),
            8 => {
                // A closure that changes a variable
                let t = Integer(self.random(12) as usize);
                if let Some(v) = self.variable(&t, true) {
                    let (a, b) = (self.value(&t, next), self.value(&t, next));
                    let name = self.name();
                    return format!("{{ let (a, b) = ({a}, {b}); let mut {name} = |x| {{ {v} = {v}.wrapping_mul(7) ^ x; {v} }}; {name}(a); let r = twice(&mut {name}, b); r.mix(h); }} ");
                }
            }
            10 => {
                let (t, other) = (self.some_type(2), self.some_type(1));
                if let Some(v) = self.variable(&t, true) {
                    let (value, skipped) = (self.value(&t, next), self.value(&other, next));
                    return if self.one_in(2) {
                        format!("({v}, ..) = ({value}, {skipped}); ")
                    } else {
                        format!("(.., {v}, _) = ({skipped}, {value}, 1u8); ")
                    };
                }
            }
            9 => {
                let of = self.some_type(2);
                return format!(
                    "{{ let x: &dyn Mix = &{}; x.mix(h); }} ",
                    self.value(&of, depth)
                );
            }
            _ => {}
        }
        let t = self.some_type(3);
        let given = self.value(&t, depth);
        let name = self.name();
        let kind = self.write_type(&t);
        self.variables.push(Variable {
            name: name.clone(),
            kind: t,
            is_mut: true,
        });
        format!("let mut {name}: {kind} = {given}; {name}.mix(h); ")
    }

    fn program(&mut self) -> String {
        let mut text = COMMON.to_string();
        for n in 0..2 {
            let fields: Vec<Type> = (0..1 + self.random(4)).map(|_| self.some_type(2)).collect();
            let all: Vec<String> = fields
                .iter()
                .enumerate()
                .map(|(i, f)| format!("f{i}: {}", self.write_type(f)))
                .collect();
            let mixes: String = (0..fields.len())
                .map(|i| format!("self.f{i}.mix(h); "))
                .collect();
            let place = ["", "", "#[repr(C)]", "#[repr(align(16))]"][self.random(4) as usize];
            let _ = writeln!(text, "#[derive(Clone, Debug, PartialEq, PartialOrd)]\n{place} pub struct S{n} {{ {} }}\nimpl Mix for S{n} {{ fn mix(&self, h: &Cell<u64>) {{ {mixes}}} }}", all.join(", "));
            self.structs.push(fields);
        }
        for n in 0..2 {
            let mut kinds: Vec<Vec<Type>> = Vec::new();
            for _ in 0..1 + self.random(5) {
                let parts = (0..self.random(3)).map(|_| self.some_type(2)).collect();
                kinds.push(parts);
            }
            let mut all = String::new();
            let mut mixes = String::new();
            for (i, parts) in kinds.iter().enumerate() {
                let names: Vec<String> = (0..parts.len()).map(|k| format!("x{k}")).collect();
                let list = if parts.is_empty() {
                    String::new()
                } else {
                    format!("({})", self.write_types(parts))
                };
                let pattern = if parts.is_empty() {
                    String::new()
                } else {
                    format!("({})", names.join(", "))
                };
                let _ = write!(all, "K{i}{list}, ");
                let _ = write!(
                    mixes,
                    "E{n}::K{i}{pattern} => {{ {i}u8.mix(h); {}}} ",
                    names
                        .iter()
                        .map(|x| format!("{x}.mix(h); "))
                        .collect::<String>()
                );
            }
            let place = [
                "",
                "",
                "",
                "#[repr(C)]",
                "#[repr(u16)]",
                "#[repr(align(8))]",
            ][self.random(6) as usize];
            let _ = writeln!(text, "#[derive(Clone, Debug, PartialEq, PartialOrd)]\n{place} pub enum E{n} {{ {all}}}\nimpl Mix for E{n} {{ fn mix(&self, h: &Cell<u64>) {{ match self {{ {mixes}}} }} }}");
            self.enums.push(kinds);
        }
        for n in 0..4 {
            let arguments: Vec<Type> = (0..self.random(4)).map(|_| self.some_type(2)).collect();
            let result = self.some_type(2);
            let mut list = Vec::new();
            for t in &arguments {
                let name = self.name();
                list.push(format!("mut {name}: {}", self.write_type(t)));
                self.variables.push(Variable {
                    name,
                    kind: t.clone(),
                    is_mut: true,
                });
            }
            let mut body = String::new();
            for _ in 0..3 {
                body.push_str(&self.statement(2));
                body.push_str("\n    ");
            }
            let last = self.value(&result, 3);
            self.variables.clear();
            let _ = writeln!(
                text,
                "fn g{n}({}) -> {} {{\n    let h = &Cell::new(0u64);\n    {body}{last}\n}}",
                list.join(", "),
                self.write_type(&result)
            );
            self.functions.push(Function { arguments, result });
        }
        let mut body = String::new();
        for _ in 0..6 {
            body.push_str(&self.statement(3));
            body.push_str("\n    ");
        }
        for _ in 0..6 {
            let of = self.some_type(3);
            let of = self.write_type(&of);
            let _ = write!(
                body,
                "sizes::<{of}>().mix(h); sizes::<Option<Option<{of}>>>().mix(h);\n    "
            );
        }
        let _ = writeln!(text, "pub fn test() -> u64 {{\n    let hash = Cell::new(1u64);\n    let h = &hash;\n    {{\n    {body}}}\n    hash.get() ^ log()\n}}");
        text
    }
}

// The start of each program
const COMMON: &str = "use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::cell::Cell;
pub trait Mix {
    fn mix(&self, h: &Cell<u64>);
    fn size(&self) -> usize { 1 }
}
macro_rules! mix_integers { ($($t:ty)*) => { $(impl Mix for $t { fn mix(&self, h: &Cell<u64>) { let x = *self as u128; h.set((h.get().rotate_left(5) ^ x as u64 ^ (x >> 64) as u64).wrapping_mul(0x9e3779b97f4a7c15)); } })* } }
mix_integers!(u8 i8 u16 i16 u32 i32 u64 i64 usize isize u128 i128 bool char);
impl Mix for f32 { fn mix(&self, h: &Cell<u64>) { if self.is_nan() { 7u8.mix(h) } else { self.to_bits().mix(h) } } }
impl Mix for f64 { fn mix(&self, h: &Cell<u64>) { if self.is_nan() { 7u8.mix(h) } else { self.to_bits().mix(h) } } }
impl Mix for String { fn mix(&self, h: &Cell<u64>) { for b in self.bytes() { b.mix(h); } } fn size(&self) -> usize { self.len() } }
impl<T: Mix> Mix for Option<T> { fn mix(&self, h: &Cell<u64>) { match self { Some(x) => x.mix(h), None => 3u8.mix(h) } } }
impl<T: Mix> Mix for Box<T> { fn mix(&self, h: &Cell<u64>) { (**self).mix(h) } fn size(&self) -> usize { (**self).size() + 1 } }
impl<T: Mix> Mix for Vec<T> { fn mix(&self, h: &Cell<u64>) { self.len().mix(h); self.iter().for_each(|x| x.mix(h)) } fn size(&self) -> usize { self.iter().map(Mix::size).sum() } }
impl<T: Mix, const N: usize> Mix for [T; N] { fn mix(&self, h: &Cell<u64>) { for x in self { x.mix(h); } } fn size(&self) -> usize { N } }
impl<A: Mix> Mix for (A,) { fn mix(&self, h: &Cell<u64>) { self.0.mix(h) } }
impl<A: Mix, B: Mix> Mix for (A, B) { fn mix(&self, h: &Cell<u64>) { self.0.mix(h); self.1.mix(h) } }
impl<A: Mix, B: Mix, C: Mix> Mix for (A, B, C) { fn mix(&self, h: &Cell<u64>) { let (a, b, c) = self; a.mix(h); b.mix(h); c.mix(h) } }
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub struct Pair<A, B> { a: A, b: B }
impl<A, B> Pair<A, B> { fn swap(self) -> Pair<B, A> { Pair { a: self.b, b: self.a } } }
impl<A: Mix, B: Mix> Mix for Pair<A, B> { fn mix(&self, h: &Cell<u64>) { self.b.mix(h); self.a.mix(h) } fn size(&self) -> usize { self.a.size() * 3 + self.b.size() } }
static mut LOG: u64 = 0;
fn note(x: u64) { unsafe { LOG = (LOG.rotate_left(7) ^ x).wrapping_mul(0x9e3779b97f4a7c15) } }
fn log() -> u64 { unsafe { LOG } }
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub struct Loud(u64);
impl Drop for Loud { fn drop(&mut self) { note(self.0) } }
impl Mix for Loud { fn mix(&self, h: &Cell<u64>) { self.0.mix(h) } }
fn once<T>(f: impl FnOnce() -> T) -> T { let r = f(); note(200); r }
struct Noise<'a>(&'a Cell<u64>, u64);
impl Drop for Noise<'_> { fn drop(&mut self) { self.1.mix(self.0) } }
trait Real: Sized { fn to_floor(self) -> Self; fn to_ceil(self) -> Self; fn to_trunc(self) -> Self; fn to_round(self) -> Self; fn to_sqrt(self) -> Self; fn fused(self, a: Self, b: Self) -> Self; }
macro_rules! real { ($($t:ident)*) => { $(impl Real for $t {
    fn to_floor(self) -> Self { core::$t::math::floor(self) }
    fn to_ceil(self) -> Self { core::$t::math::ceil(self) }
    fn to_trunc(self) -> Self { core::$t::math::trunc(self) }
    fn to_round(self) -> Self { core::$t::math::round(self) }
    fn to_sqrt(self) -> Self { core::$t::math::sqrt(self) }
    fn fused(self, a: Self, b: Self) -> Self { core::$t::math::mul_add(self, a, b) }
})* } }
real!(f32 f64);
fn choose<T: Clone>(first: bool, a: T, b: T) -> T { let all = [a, b]; all[!first as usize].clone() }
fn shape<T: Mix + ?Sized>(x: &T) -> usize { x.size() * 8 + core::mem::size_of_val(x) }
fn sizes<T>() -> usize { core::mem::size_of::<T>() * 1000 + core::mem::align_of::<T>() }
fn twice<T: Copy>(f: &mut dyn FnMut(T) -> T, x: T) -> T { let y = f(x); f(y) }
";

fn main() {
    let numbers: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let (first, count) = (numbers[0], numbers[1]);
    for n in first..first + count {
        let mut program = Program {
            random: (n + 1).wrapping_mul(0x9e3779b97f4a7c15),
            names: 0,
            variables: Vec::new(),
            functions: Vec::new(),
            structs: Vec::new(),
            enums: Vec::new(),
            is_in_try: false,
        };
        println!("mod p{n} {{\n{}}}", program.program());
    }
    println!("const PROGRAMS: &[(&str, fn() -> u64)] = &[");
    for n in first..first + count {
        println!("(\"{n}\", p{n}::test),");
    }
    println!("];");
}
