# rva23-bootstrap

This repository builds a Rust compiler for RISC-V Linux (RVA23) from a program of 220 bytes. A person can read each step, and no step uses C. With this chain, one can build the real `rustc` 1.100.0 from source, with Cranelift in place of LLVM. This `rustc` compiles the standard library and programs that use it. It also compiles its own source: the result is a second `rustc`, which works. The next goal is that the second one makes the same file again.

## The chain

Each tool is made by the tools above it.

| Tool | Source | What it does |
| --- | --- | --- |
| hex0 | `hex0_riscv64c.hex0` | Changes hexadecimal text to bytes. |
| hex1 | `hex1_riscv64c.hex0` | Adds labels of one character. |
| hex2 | `hex2_riscv64c.hex1` | Adds long labels. |
| catm | `catm_riscv64c.hex2` | Puts files together. |
| M0 | `M0_riscv64c.hex2` | Adds names for the instructions. |
| rust0 | `rust0_riscv64c.M1` | Compiles a very small part of Rust. |
| rust1 | `rust1.rs` | Compiles a larger part of Rust, without generics or traits. |
| rust2 | `rust2/` | Compiles Rust with generics, traits, macros and closures, and the real sources of `core`, `alloc` and `std`. See Limits. |
| rustc | its real sources, and `rustc/` | The normal Rust compiler, with Cranelift, our linker and our C library in Rust. |

The binary files are only there to start the chain and to compare. The tests build each one again from its source.

## Documentation

- `docs/chain.md` follows a small program from hex0 to `rust1`, with commands that you can run.
- `docs/rust2.md` follows another one through the steps of `rust2`.
- `docs/rustc.md` builds `rustc` with `rust2`, then the standard library and a program with this `rustc`.
- `docs/verify.md` explains the tests, what they prove, and what they do not prove.

## How to read it

Start with `hex0_riscv64c.hex0`. Each line has the bytes and the instruction that they make. Then follow the table. The start of each file explains its input, its output, and its limits.

The files of `rust2/` follow the path of a program:

1. Text to tree: `lexer`, `parser`, `items`, `values`, `tree`.
2. Macros and names: `expand`, `rules`, `builtin`, `derive`, `definitions`, `resolve`.
3. Types: `types`, `traits`, `infer`, `infer_values`, `infer_calls`, `infer_patterns`, `captures`, `layout`.
4. Intermediate code: `lower`, `lower_places`, `lower_values`, `lower_patterns`, `lower_calls`, `drops`, `tables`, `format`, `intrinsics`, `code`.
5. RISC-V program: `inline`, `shorten`, `machine`, `riscv`, `elf`.

`runtime/` is our C library in Rust, for the programs that use `std`.

`rustc/` has what is necessary for the real `rustc`: its `main`, a small assembler, the lists of its crates, and the scripts that build it.

`linker/` puts object files together in one program. `rust2` does not need it, because it writes programs directly. It is for `rustc`, which writes one object file for each part of a crate. Its first file explains the steps.

`memory`, `names`, `keywords`, `literal`, `crates`, `wide` and `float` are small helpers for these steps, and `dump` writes the outputs for the tests. `main.rs` has the list of the commands. The difficult files start with an explanation and an example, so you do not need to know how a compiler works.

`rust2` has its own style, because `rust1` only accepts a small part of Rust:

- There are no generics, traits, or `Option`. The number 0 often means "nothing".
- Trees, types, and names are numbers. `tree(t)` gives the tree with the number `t`, and `type_(t)` gives the type with the number `t`.
- Tables are global. Each one has its own area of memory, and most of them only grow.
- `t` is a type or a tree, `v` is a value of the source, and `i` is a counter. All the other names are words.
- A constant gives the place of a child or of a part: `child(predicate, PREDICATE_TYPE)`, `part(signature, SIGNATURE_RESULT)`. The lists are in `tree.rs` and `types.rs`.

These words are frequent in the source:

| Word | Meaning |
| --- | --- |
| token | One word, number, or symbol of the source. |
| tree | The source after the parser: each part contains its smaller parts. |
| definition | Something that has a name, such as a function, a type, or a module. |
| impl | The code that gives the functions of a trait to a type. |
| instance | One function with real types in place of its parameters. |
| frame | The memory on the stack for one call of a function. |
| slot | The place of a value: in the frame, or at an address. |
| layout | The size of a type and the place of its fields. |
| drop | The end of a value, when it gives its memory back. |

## How to test it

You need `qemu-riscv64`, and `rustc` with its sources (`rust-src`). The tests use `rustc` only to compare results. It is not a part of the chain.

```
tests/run.sh 40
```

This command builds the chain from hex0. Then it compares `rust1` with `rustc` on small programs and 40 random ones, and `rust2` with `rustc` on the sources of `core` and `alloc`, on test programs, and on 40 other random ones. The programs of `tests/std` do this with `std`, on several threads. At the end, `rust2` builds itself two times, and the two files must be the same.

## Limits

- Nothing ran on real hardware, only in qemu.
- `rust2` compiles `std`, but `runtime/` only has the functions of the C library that the tests and `rustc` need. If one is missing, the program stops and writes its name.
- `rust2` does not support `asm!`, `async`, or unwinding: a panic ends the program.
- `rust2` expects a program that `rustc` accepts. It does not check borrows or lifetimes.
- The programs that `rust2` makes are slow, because it does not optimize them.

## License

GPL-3.0-or-later. Some of the first tools come from the work of other authors. Their names are at the start of the files.
