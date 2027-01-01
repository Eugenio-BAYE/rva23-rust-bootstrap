# rva23-rust-bootstrap

[![RVA23 hardware](https://github.com/Eugenio-BAYE/rva23-hardware-tests/actions/workflows/hardware.yml/badge.svg)](https://github.com/Eugenio-BAYE/rva23-hardware-tests/actions/workflows/hardware.yml)

This repository builds a Rust compiler for RISC-V Linux (RVA23), starting from a program of 451 bytes. Every step has readable source code, and no step uses C.

This is a proof of concept. The chain from the seed to `rust2` also works on a real RVA23 processor, a Milk-V Jupiter 2. The next step, `rustc`, only ran in qemu.

At the end of the chain, you get the real `rustc` 1.100.0, built from source with Cranelift instead of LLVM. It compiles the standard library and programs that use it. It also compiles its own source. The second `rustc` that comes out builds the same standard library as the first one, byte by byte. The next goal is that the second `rustc` compiles `rustc` again and gives exactly the same file.

## The chain

Each tool is built with the tools above it.

| Tool | Source | What it does |
| --- | --- | --- |
| seed | `seed.hex` | Changes hexadecimal text to bytes, and computes the distances of the jumps. |
| asm | `asm.hex`, `riscv.txt` | Assembler. The second file is its table of instructions. |
| rust0 | `rust0.txt` | Compiles a very small part of Rust. |
| rust1 | `rust1.rs` | Compiles a larger part of Rust, without generics or traits. |
| rust2 | `rust2/` | Compiles Rust with generics, traits, macros and closures, and the real sources of `core`, `alloc` and `std`. See Limits. |
| rustc | its real sources, and `rustc/` | The normal Rust compiler, with Cranelift, and with the linker and the C library of this repository, both in Rust. |

The repository also contains the binaries of `seed`, `asm` and `rust0`. Only `seed` is needed to start. The other two are there to compare, and the tests rebuild all three from source.

## Documentation

- [`docs/chain.md`](docs/chain.md) follows a small program from `seed` to `rust1`, with commands that you can run.
- [`docs/rust2.md`](docs/rust2.md) follows another one through the steps of `rust2`.
- [`docs/rustc.md`](docs/rustc.md) builds `rustc` with `rust2`, then the standard library and a program with this `rustc`.
- [`docs/verify.md`](docs/verify.md) explains the tests, what they prove, and what they do not prove.

## How to read it

Start with `seed.hex`. Each line has the bytes and the instruction that they make. Then follow the table. The start of each file explains its input, its output, and its limits.

The files of `rust2/` follow the path of a program:

1. Text to tree: `files`, `lexer`, `parser`, `operators`, `parse_paths`, `parse_types`, `parse_generics`, `items`, `function_items`, `type_items`, `values`, `patterns`, `statements`, `block_values`, `tree`.
2. Macros and names: `expand`, `collect_items`, `module_files`, `expand_values`, `macro_operands`, `rules`, `macro_parts`, `match_rules`, `copy_rules`, `new_tokens`, `builtin`, `attributes`, `derive`, `derive_impls`, `outside`, `macro_programs`, `sent_tokens`, `macro_answers`, `macro_crates`, `definitions`, `find_names`, `imports`, `resolve`, `visible_names`, `resolve_patterns`, `format_names`.
3. Types: `types`, `written_types`, `generics`, `trait_names`, `dyn_types`, `type_constants`, `variables`, `same_types`, `infer`, `infer_values`, `infer_assign`, `infer_literals`, `infer_blocks`, `infer_branches`, `infer_operators`, `infer_fields`, `infer_calls`, `infer_closures`, `infer_paths`, `infer_methods`, `find_members`, `infer_patterns`, `captures`, `captured_places`. These use `core_items`, `members`, `tree_types`, `waits`, `type_changes`, `wanted_signatures`, `type_errors`, `item_variables`, `struct_fields`. For the size of each type: `layout`, `repr`, `field_order`, `enum_layout`. For the traits: `traits`, `conditions`, `facts`, `impls`, `special_impls`, `bounds`, `compiler_traits`, `projections`, `signatures`, `hidden_types`.
4. Intermediate code: `lower`, then the files `lower_*` for each kind of value. `lower_places` finds where a value is, and `lower_calls` makes the calls with `called_function`, `arguments` and `call_location`. `scopes`, `moved_values`, `extended_life` and `drops` are for the end of the values. `final_types`, `fields`, `shared_values`, `tables`, `format`, `dynamic_size` and the files `intrinsic*` help them. `code` lists the instructions, and `interpreter` runs them with `numbers`.
5. RISC-V program: `inline`, `shorten`, `temporaries`, `machine` and the files `machine_*`, `registers`, `riscv`, `elf`.

`runtime/` is a C library written in Rust, for the programs that use `std`.

`rustc/` has what the real `rustc` needs: its `main`, a small assembler, the lists of its crates, and the scripts that build it.

`linker/` joins object files into one program. `rust2` writes programs directly and does not need it, but `rustc` writes one object file for each part of a crate. `linker/main.rs` explains the steps.

`memory`, `names`, `keywords`, `literal`, `crates`, `wide`, `float` and `float_literals` are small helpers for these steps, and the files `dump*` write the outputs for the tests. `main.rs` has the list of the commands. The difficult files start with an explanation and an example, so you do not need to know how a compiler works.

`rust2` has its own style, because `rust1` only accepts a small part of Rust:

- There are no generics, traits, or `Option`. The number 0 often means "nothing".
- Trees, types, and names are numbers. `tree(tree_id)` gives the tree with this number, and `type_(type_id)` gives the type with this number. In the same way, `capture_with_number(3)` gives the capture number 3.
- Tables are global. Each one has its own area of memory, and most of them only grow.
- `type_id`, `tree_id` and `token_id` are the numbers of a type, a tree and a token. `value_tree` is the tree of a value, for example `a + 1`. `i` is a counter.
- The first word of a function says which step it belongs to. For an `if`, `read_if_value` reads the source and makes the tree, `resolve_tree` finds what the names in it mean, `infer_if_value` finds its type, and `write_if` writes its instructions.
- A constant gives the place of a child or of a part: `child(predicate, PREDICATE_TYPE)`, `type_part(signature, SIGNATURE_RESULT)`. The lists are in `tree.rs` and `types.rs`.

You will see these words often in the source:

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

You need `qemu-riscv64`, and `rustc` with its sources (`rust-src`). The tests use `rustc` only to compare results. It is not part of the chain.

```
tests/run.sh 40
```

This command builds the chain from `seed`. Then it compares `rust1` with `rustc` on small programs and 40 random ones, and `rust2` with `rustc` on the sources of `core` and `alloc`, on test programs, and on 40 other random ones. The programs of `tests/std` do this with `std`, on several threads. At the end, `rust2` builds itself two times, and the two files must be the same.

## Limits

- `rustc` is only tested in qemu. The steps before it are also tested on a real processor, with fewer tests: see `docs/verify.md`.
- `rust2` compiles `std`, but `runtime/` only has the functions of the C library that the tests and `rustc` need. If one is missing, the program stops and writes its name.
- `rust2` does not support `asm!`, `async`, or unwinding: a panic ends the program.
- `rust2` expects a program that `rustc` accepts. It does not check borrows or lifetimes.
- The programs that `rust2` makes are slower than the ones of `rustc`. It only does a few simple optimizations, and most variables stay in memory.

## License

GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE). The programs that you compile can have any license, because [`LICENSE-EXCEPTION`](LICENSE-EXCEPTION) covers the code that the tools copy into them.

The sources of Rust are not in this repository, and they keep their own licenses. The `.patch` files of `rustc/` change these sources, and they have the same licenses as the files that they change.

## Origin

The idea of starting from hexadecimal text comes from [stage0](https://github.com/oriansj/stage0). The first version of this chain used modified stage0 tools. `docs/chain.md` explains what replaced them.

> 451 bytes of seed, like the book about burning books. No book burned here, but I cooked my computer for several hours to test the whole chain.
