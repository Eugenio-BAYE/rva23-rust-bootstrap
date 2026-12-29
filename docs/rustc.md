# From rust2 to rustc

This page builds the real `rustc` 1.100.0 with rust2. Then this `rustc` compiles the standard library and a program. No step uses C, LLVM or cargo.

Do the steps of `rust2.md` first. This page needs two files of `/tmp/chain`: `rust2` and `options.txt`. It also needs a disk with 5 GB free, because `/tmp` is often in memory:

```
S=$PWD; mkdir -p ~/rustc_build; cd ~/rustc_build
cp /tmp/chain/{rust2,options.txt} .
```

The memory is important: rust2 needs 5 GB for `rustc`. On a small computer, start each command with a limit, for example `systemd-run --user --scope -p MemoryMax=8G -p MemorySwapMax=0`.

## What is different from the official rustc

| Part | Official | Here |
| --- | --- | --- |
| Code generator | LLVM, in C++ | Cranelift, in Rust. The sources of `rustc` have the part that connects them, `rustc_codegen_cranelift`. |
| How it is loaded | `dlopen`, from another file | `rustc/main.rs` contains it. |
| Text of `asm!` | LLVM | `rustc/assembler.rs`, which knows 12 instructions. The library only needs one, `pause`. |
| Linker | `lld` or GNU `ld` | `linker/` |
| C library | glibc | `runtime/` |
| `gen` blocks | in five files | `rustc/no_generators.patch` replaces them, because rust2 does not support `gen` and `yield`. The functions give the same values. |

## The sources

The archive of `rustc` has 251 MB. It also contains the sources of most of the crates that it uses:

```
curl -O https://static.rust-lang.org/dist/rustc-1.100.0-src.tar.xz
echo "90dab90b8084eb57c35ae2b1d0b70c8e5138ace6023b22c60a5a400f586f63b2  rustc-1.100.0-src.tar.xz" | sha256sum -c
tar xf rustc-1.100.0-src.tar.xz
patch -d rustc-1.100.0-src -p1 < "$S/rustc/no_generators.patch"
```

It does not contain the 34 crates of Cranelift. `rustc/downloads.txt` has their versions and their SHA-256:

```
mkdir -p crates
grep -v '^#' "$S/rustc/downloads.txt" | while read -r name version sum; do
    curl -s -o "crates/$name.crate" "https://static.crates.io/crates/$name/$name-$version.crate"
    echo "$sum  crates/$name.crate" | sha256sum -c && tar xf "crates/$name.crate" -C crates
done
```

## The list of crates

Cargo normally reads the files `Cargo.toml` and chooses the crates, their versions and their features. We do not have cargo, so the result is in two lists, with one line for each crate:

- `rustc/crates.txt` has the 258 crates of `rustc` and Cranelift.
- `rustc/macros.txt` has the 46 crates of the 17 programs with procedural macros.

This is a line of the first one. It has the name, the edition, the file, the features, and the crates that it uses:

```
thiserror 2021 SOURCE/vendor/thiserror-2.0.17/src/lib.rs default,std thiserror_impl!
```

The `!` says that `thiserror_impl` is a program with macros. If two versions of a crate are necessary, the version is in the name, such as `log_0_4_28` and `log_0_4_35`.

The lists come from cargo: from `cargo build --unit-graph` for the version 1.100.0. You can check a line with the `Cargo.toml` of the crate. `rustc/describe.sh` changes the lists to a description for rust2, like the ones of `rust2.md`.

## The commands

These variables say where everything is. The scripts explain them at their start:

```
export SOURCE=$PWD/rustc-1.100.0-src CRATES=$PWD/crates OPTIONS=$PWD/options.txt
export GENERATED=$PWD/generated MACROS=$PWD/macros
export RUN="qemu-riscv64 -cpu rva23s64"
export RUST2="$RUN $PWD/rust2"
```

### The generated files

Some crates have a `build.rs`: a program that writes a part of their source. The largest one is in Cranelift. It reads the rules that change the intermediate code to instructions, and writes 14 MB of Rust. These programs are in Rust too, so rust2 compiles them:

```
"$S/rustc/build.sh" generated
```

For the other crates, `build.rs` only chooses some conditions. They are in the lists, with a `@`.

### The macros

```
"$S/rustc/build.sh" macros
```

Each one is a program that rust2 starts when a crate uses it. `rust2.md` explains how. On a computer that is not RISC-V, Linux must know how to start them: see the package `qemu-user-binfmt` there.

### rustc

```
"$S/rustc/build.sh" rustc
$RUN ./rustc --version
```

It writes `rustc 1.100.0`.

## The standard library

`rustc` needs a linker. rust2 compiles ours:

```
{
    cat options.txt
    sed "s#LIBRARY#$SOURCE/library#; s#REPOSITORY#$S#; s#PROGRAM#$S/linker/main.rs#; s#^crate program 2021#crate program 2024#" "$S/runtime/std.txt"
} > linker.txt
$RUST2 build linker.txt linker
```

Then our `rustc` compiles the crates of the library:

```
export RUSTC="$RUN $PWD/rustc" LINKER=$PWD/linker LIBRARY=$PWD/library
"$S/rustc/library.sh" crates
```

`core` is the longest one, about 17 minutes. All the crates need about 35 minutes. The messages of each crate are in `library/NAME.log`.

## A program

```
cat > hello.rs << 'END'
fn main() {
    let sum: u32 = std::thread::spawn(|| (1..=8).sum()).join().unwrap();
    println!("hello {sum}");
}
END
"$S/rustc/library.sh" program hello.rs hello
$RUN ./hello
```

It writes `hello 36`. The command for the program gives these options to `rustc`:

| Option | Why |
| --- | --- |
| `-Cpanic=abort` | `runtime/` cannot go back through the functions after a panic. |
| `-Zhas-thread-local=no` | Our linker does not know the data that the processor finds with `tp`. `std` uses functions of `runtime/` in place of it. |
| `-Crelocation-model=static` | Our linker makes programs with fixed addresses. |
| `-Clinker=...`, `-Clinker-flavor=ld` | Start our linker directly. The normal way is to start a C compiler. |
| `-Clink-arg=...` | `runtime/`, and the first instructions of a program. |

`runtime/instructions.rs` has these first instructions. They are numbers in a `static`, because Cranelift does not compile `asm!`. rust2 does not use this file: it writes the instructions itself.

## What works, and what does not

- The programs `threads`, `collections`, `boxed_functions`, `files` and `panic` of `tests/std/` give the same output with this `rustc` and with the official one.
- After an error in a program, `rustc` writes the normal message, but it ends with the code 134 and not 1. It uses a panic to stop, and rust2 has no recovery after a panic.
- `rustc` cannot load procedural macros, because `runtime/` has no `dlopen`. So it cannot compile its own source yet.
- `asm!` with another instruction than the 12 ones stops with an error.
- Nothing ran on real hardware, only in qemu.

## How it is tested

`tests/assembler.sh` compares the small assembler with the one of LLVM. The other tests of `rustc` are too long for `tests/run.sh`: do the commands of this page.
