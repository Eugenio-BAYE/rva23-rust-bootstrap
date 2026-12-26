// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

// The three forms of procedural macros, only with the crate proc_macro

extern crate proc_macro;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

// The text of the call without spaces, and the count of its tokens
#[proc_macro]
pub fn describe(input: TokenStream) -> TokenStream {
    let text = input.to_string().replace(' ', "");
    let count = count_tokens(input);
    format!("({text:?}, {count})").parse().unwrap()
}

fn count_tokens(input: TokenStream) -> usize {
    input
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) => 1 + count_tokens(group.stream()),
            _ => 1,
        })
        .sum()
}

// let name = value; that the call can see, and one that it cannot see
#[proc_macro]
pub fn make_variables(input: TokenStream) -> TokenStream {
    let mut result = TokenStream::new();
    for tree in input {
        let TokenTree::Ident(name) = tree else {
            continue;
        };
        let visible = Ident::new(&name.to_string(), Span::call_site());
        let hidden = Ident::new("hidden", Span::mixed_site());
        for name in [hidden, visible] {
            let value = Literal::i32_unsuffixed(-7);
            result.extend([
                TokenTree::from(Ident::new("let", Span::call_site())),
                name.into(),
                Punct::new('=', Spacing::Alone).into(),
                value.into(),
                Punct::new(';', Spacing::Alone).into(),
            ]);
        }
    }
    result
}

// A function with the names of the fields and the text of each attribute #[note(...)]
#[proc_macro_derive(Fields, attributes(note))]
pub fn derive_fields(input: TokenStream) -> TokenStream {
    let mut name = String::new();
    let mut fields = Vec::new();
    let mut trees = input.into_iter().peekable();
    while let Some(tree) = trees.next() {
        match tree {
            TokenTree::Ident(word) if word.to_string() == "struct" => {
                name = trees.next().unwrap().to_string();
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                fields = field_names(group);
            }
            _ => {}
        }
    }
    format!("impl {name} {{ pub const FIELDS: &'static [&'static str] = &{fields:?}; }}")
        .parse()
        .unwrap()
}

fn field_names(group: Group) -> Vec<String> {
    let mut names = Vec::new();
    let mut before = None;
    for tree in group.stream() {
        match &tree {
            TokenTree::Punct(symbol) if symbol.as_char() == ':' => {
                names.extend(before.as_ref().map(TokenTree::to_string));
            }
            TokenTree::Group(attribute) => names.push(attribute.to_string()),
            _ => {}
        }
        before = Some(tree);
    }
    names
}

// The function, and another one that calls it as many times as the attribute says
#[proc_macro_attribute]
pub fn repeat(count: TokenStream, item: TokenStream) -> TokenStream {
    let name = item
        .clone()
        .into_iter()
        .skip_while(|tree| tree.to_string() != "fn")
        .nth(1)
        .unwrap();
    let more: TokenStream =
        format!("pub fn {name}_repeated() -> u32 {{ (0..{count}).map(|_| {name}()).sum() }}")
            .parse()
            .unwrap();
    item.into_iter().chain(more).collect()
}
