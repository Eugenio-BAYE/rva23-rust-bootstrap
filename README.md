# rva23-rust-bootstrap

[![RVA23 hardware](https://github.com/Eugenio-BAYE/rva23-hardware-tests/actions/workflows/hardware.yml/badge.svg)](https://github.com/Eugenio-BAYE/rva23-hardware-tests/actions/workflows/hardware.yml)

This repository builds the real `rustc` 1.100.0 for RISC-V Linux (RVA23), starting from a program of 451 bytes. Every step has source code that you can read. No step uses C, or a compiler that somebody else built.

It is a proof of concept. The whole chain works in qemu and on a real RVA23 processor, a Milk-V Jupiter 2.

## Why

A compiler is built with an older compiler, and that one with an even older one. In 1984, Ken Thompson showed that malware can hide in this chain: the compiler copies it into each new version, and the source shows nothing. This is the "trusting trust" attack. Here, the chain starts from 451 bytes that you can check by hand. You still have to trust Linux and the processor.

The rest is a matter of taste:

- Only Rust, no C. I am young, nobody sang me C as a lullaby, and I only met it during my studies. I also have a bad habit of shooting myself in the foot, and C is far too helpful with that. I hope that one day, new projects will not need it. And yes, rewriting everything in Rust is the trend.
- RISC-V: an open standard that anyone can use without paying for a license, with less legacy than x86 or Arm.
- RVA23: a fixed list of extensions, so that programs and processors agree. I think (hope) that it will matter more in the next years.

## From bytes to rustc

The chain starts with bytes written by hand. This is a part of `seed.hex`, the source of the first program:

```
    9D08                # c.addi a7, 7             ; 63, read
    73000000            # ecall
    6350A000 >fail      # blez a0, fail
```

It ends with the normal Rust compiler. This program starts a thread and writes `hello 36`:

```rust
fn main() {
    let sum: u32 = std::thread::spawn(|| (1..=8).sum()).join().unwrap();
    println!("hello {sum}");
}
```

Each tool is built with the tools above it:

| Tool | Source | Size | What it does |
| --- | --- | --- | --- |
| seed | `seed.hex` | 228 lines | Changes hexadecimal text to bytes. |
| asm | `asm.hex`, `riscv.txt` | 1,064 lines | Assembler. |
| rust0 | `rust0.txt` | 1,133 lines | Compiles a very small part of Rust. |
| rust1 | `rust1.rs` | 4,873 lines | Compiles Rust without generics or traits. |
| rust2 | `rust2/` | 38,800 lines | Compiles Rust with generics, traits and macros, and the real standard library. |
| rustc | its real sources, and `rustc/` | 304 crates | The normal compiler, with Cranelift in place of LLVM. |

`runtime/` replaces the C library, and `linker/` the linker. Both are written in Rust.

This `rustc` compiles its own source, and the result does the same again. In version 0.2.0, the second and the third `rustc` are the same file, byte by byte. [`docs/verify.md`](docs/verify.md) says what this proves, and what it does not prove.

## Try it

With `qemu-riscv64`, the first program can build itself:

```
qemu-riscv64 ./seed /tmp/seed_again seed.hex && cmp seed /tmp/seed_again && echo same
```

It writes `same`. To continue from there:

- [`docs/chain.md`](docs/chain.md) goes from `seed` to `rust1`, with commands that you can run.
- [`docs/rust2.md`](docs/rust2.md) follows a program through `rust2`, and has a guide to read its source.
- [`docs/rustc.md`](docs/rustc.md) builds `rustc`.

`tests/run.sh` runs the tests. They need `rustc` and `rust-src`, only to compare the results.

## Limits

- The only target is RISC-V Linux with RVA23.
- A panic ends the program: it cannot be caught.
- `runtime/` only has the functions of the C library that the tests and `rustc` need.
- `rust2` expects a correct program. It does not check borrows or lifetimes, and its programs are slow.

## License

GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE). The programs that you compile can have any license: see [`LICENSE-EXCEPTION`](LICENSE-EXCEPTION). The sources of Rust are not in this repository. They and the `.patch` files of `rustc/` keep the licenses of Rust.

## Origin

The idea of starting from hexadecimal text comes from [stage0](https://github.com/oriansj/stage0). The first version of this chain used modified stage0 tools.

> 451 bytes of seed, like the book about burning books. No book burned here, but I cooked my computer for several hours to test the whole chain.

I know what I am

<img src="docs/readme.png" width="250" alt="Meme: a crying nerd with a crab on his forehead says: NOOO you don't understand, I HAVE to rewrite the entire toolchain in rust for the 42 people that use RVA23">
