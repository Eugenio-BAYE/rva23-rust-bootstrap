# rva23-bootstrap

This repository builds a Rust compiler for RISC-V Linux (RVA23) from a program of 220 bytes. A person can read each step, and no step uses C. The goal is to build the real `rustc` from source with this chain. The chain does not reach `rustc` yet.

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
| rust2 | `rust2/` | Compiles full Rust, with `core` and `alloc` from the real sources. |

The binary files are only there to start the chain and to compare. The tests build each one again from its source.

## How to read it

Start with `hex0_riscv64c.hex0`. Each line has the bytes and the instruction that they make. Then follow the table. The start of each file explains its input, its output, and its limits.

The files of `rust2/` follow the path of a program:

1. Text to tree: `lexer`, `parser`, `items`, `values`, `tree`.
2. Macros and names: `expand`, `rules`, `builtin`, `derive`, `definitions`, `resolve`.
3. Types: `types`, `traits`, `infer`, `captures`, `layout`.
4. Intermediate code: `lower`, `drops`, `tables`, `format`, `intrinsics`, `code`.
5. RISC-V program: `machine`, `riscv`, `elf`.

`main.rs` has the list of the commands.

## How to test it

You need `qemu-riscv64`, and `rustc` with its sources (`rust-src`). The tests use `rustc` only to compare results. It is not a part of the chain.

```
tests/run.sh 40
```

This command builds the chain from hex0. Then it compares `rust1` and `rust2` with `rustc` on the sources of `core` and `alloc`, on test programs, and on 40 random programs. At the end, `rust2` builds itself two times, and the two files must be the same.

## Limits

- Nothing ran on real hardware, only in qemu.
- `rust2` does not compile `std` yet. It does not support `asm!`, `async`, procedural macros, or unwinding.
- `rust2` expects a program that `rustc` accepts. It does not check borrows or lifetimes.
- The programs that `rust2` makes are slow, because it does not optimize them.

## License

GPL-3.0-or-later. Some of the first tools come from the work of other authors. Their names are at the start of the files.
