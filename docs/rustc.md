# From rust2 to rustc

This page builds the real `rustc` 1.100.0 with rust2. Then this `rustc` compiles the standard library and a program. No step uses C, LLVM or cargo.

Do the steps of `rust2.md` first. This page needs two files of `/tmp/chain`: `rust2` and `options.txt`. It also needs a disk with 6 GB free, because `/tmp` is often in memory:

```
S=$PWD; mkdir -p ~/rustc_build; cd ~/rustc_build
cp /tmp/chain/{rust2,options.txt} .
```

rust2 needs 5 GB of memory to compile `rustc`. On a small computer, start each command with a limit, for example `systemd-run --user --scope -p MemoryMax=8G -p MemorySwapMax=0`.

## What is different from the official rustc

| Part | Official | Here |
| --- | --- | --- |
| Code generator | LLVM, in C++ | Cranelift, in Rust. The sources of `rustc` have the part that connects them, `rustc_codegen_cranelift`. |
| How it is loaded | `dlopen`, from another file | `rustc/main.rs` contains it. |
| Text of `asm!` | LLVM | `rustc/assembler.rs`. It knows the 9 instructions of `rustc/instructions.rs`: `nop`, `ret`, `ecall`, `ebreak`, `pause`, `mv`, `addi`, `ld` and `sd`. The library only needs `pause`. |
| Linker | `lld` or GNU `ld` | `linker/` |
| C library | glibc | `runtime/` |
| Procedural macros | `dlopen`, from a shared library | Each crate of macros is a program that `rustc` starts. See below. |
| `gen` blocks | in five files | `rustc/no_generators.patch` replaces them, because rust2 does not support `gen` and `yield`. The functions give the same values. |

## The sources

The archive of `rustc` has 251 MB. It also contains the sources of most of the crates that it uses:

```
curl -O https://static.rust-lang.org/dist/rustc-1.100.0-src.tar.xz
echo "90dab90b8084eb57c35ae2b1d0b70c8e5138ace6023b22c60a5a400f586f63b2  rustc-1.100.0-src.tar.xz" | sha256sum -c
tar xf rustc-1.100.0-src.tar.xz
patch -d rustc-1.100.0-src -p1 < "$S/rustc/no_generators.patch"
patch -d rustc-1.100.0-src -p1 < "$S/rustc/macro_programs.patch"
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

Cargo normally reads the files `Cargo.toml` and chooses the crates, their versions and their features. The chain has no cargo, so its choices are in two lists, with one line for each crate:

- `rustc/crates.txt` has the 258 crates of `rustc` and Cranelift.
- `rustc/macros.txt` has the 46 crates of the 17 programs with procedural macros.

This is a line of the first one. It has the name, the edition, the file, the features, and the crates that it uses:

```
thiserror 2021 SOURCE/vendor/thiserror-2.0.17/src/lib.rs default,std thiserror_impl!
```

The `!` says that `thiserror_impl` is a program with macros. If `rustc` needs two versions of a crate, the version is in the name, such as `log_0_4_28` and `log_0_4_35`.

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

`rustc` needs a linker. rust2 compiles the one in `linker/`:

```
{
    cat options.txt
    sed "s#LIBRARY#$SOURCE/library#; s#REPOSITORY#$S#; s#PROGRAM#$S/linker/main.rs#; s#^crate program 2021#crate program 2024#" "$S/runtime/std.txt"
} > linker.txt
$RUST2 build linker.txt linker
```

Then the new `rustc` compiles the crates of the library:

```
export RUSTC="$RUN $PWD/rustc" LINKER=$PWD/linker BUILD=$PWD/build
JOBS=4 "$S/rustc/compile.sh" library
```

`JOBS` is the number of crates to compile at the same time. On a recent computer, the whole library needs about 30 minutes in qemu, and `core` alone needs 20. The messages of each crate are in `build/library/NAME.log`. If you stop the command, the next one continues: `NAME.done` says that a crate is ready.

The script uses `make`, only to start the crates in the right order.

`rustc` writes the paths of the sources in the crates. The script gives it fixed names, such as `/source` and `/build`, in place of your directories. Without them, the same build in another directory gives other files. An error message also shows these names.

## A program

```
cat > hello.rs << 'END'
fn main() {
    let sum: u32 = std::thread::spawn(|| (1..=8).sum()).join().unwrap();
    println!("hello {sum}");
}
END
"$S/rustc/compile.sh" program hello.rs hello
$RUN ./hello
```

It writes `hello 36`. The command for the program gives these options to `rustc`:

| Option | Why |
| --- | --- |
| `-Copt-level=2` | The programs are faster: see below. |
| `-Cpanic=abort` | `runtime/` cannot go back through the functions after a panic. |
| `-Zhas-thread-local=no` | `linker/` does not know the data that the processor finds with `tp`. `std` uses functions of `runtime/` in place of it. |
| `-Crelocation-model=static` | `linker/` makes programs with fixed addresses. |
| `-Clinker=...`, `-Clinker-flavor=ld` | Start `linker/` directly. The normal way is to start a C compiler. |
| `-Clink-arg=...` | `runtime/`, and the first instructions of a program. |

`runtime/instructions.rs` has these first instructions. They are numbers in a `static`, because Cranelift does not compile `asm!`. rust2 does not use this file: it writes the instructions itself.

## rustc compiles rustc

```
JOBS=4 "$S/rustc/compile.sh" rustc
```

It compiles 304 crates: 46 for the macros, and the 258 of `rustc`. The result is the program `build/rustc_again`. A large crate such as `rustc_hir_analysis` needs about 20 minutes on a recent computer. Without `-Copt-level=2`, it needs 14, and the whole work needs about 2 hours and 30 minutes with `JOBS=7`. With the option, the whole work needs about 2 hours and 20 minutes on a Milk-V Jupiter 2, without qemu and with `JOBS=8`. The last step, the linker, needs about 5 minutes and 4 GB of memory.

`rustc` can use several threads for one crate: add `-Zthreads=8` at the end of `RUSTC`. With it, `rustc_ast` needs 3 minutes and not 8, and its files are the same byte by byte.

## How rustc starts a macro

`rustc` normally loads a crate of macros with `dlopen`, then calls its functions. The two sides exchange blocks of bytes, without any address inside. So the macros can also be in another program, and `rustc/macro_programs.patch` does that:

1. For a crate of macros, `rustc` asks the linker for a shared library, `libNAME.so`. `linker/` makes a normal program with this name. It keeps the section `.rustc`, where `rustc` finds the names of the macros.
2. `rustc/macro_program.rs` is in each of these programs. It has the function `main`, which waits for calls. The table of the macros has a different name in each crate, so the linker also gives it the name `macro_table`.
3. At the first call of a macro, `rustc` starts the program with a socket as its file 0. The messages are explained at the start of `library/proc_macro/src/bridge/program.rs`, in the patch.
4. The program ends when `rustc` ends, because the socket is closed.

If a macro panics, its program stops. Then `rustc` gives the normal error `proc macro panicked`, and starts a new program for the next call.

## What works, and what does not

- The programs `threads`, `collections`, `boxed_functions`, `files` and `panic` of `tests/std/` give the same output with this `rustc` and with the official one.
- After an error in a program, `rustc` writes the normal message, but it ends with the code 134 and not 1. It uses a panic to stop, and rust2 has no recovery after a panic.
- The three kinds of procedural macros work. `tests/macros/` gives the same output with this `rustc` and with the official one.
- `rustc` compiles its own source: 304 crates, then a new `rustc`. The new one compiles the 18 crates of the library again. The 36 files (`.rlib` and `.rmeta`) are the same as the ones of the first `rustc`, byte by byte. `hello` is also the same.
- With `-Copt-level=2`, the new `rustc` also compiles the 304 crates again. The third `rustc` is the same file as the second one, in qemu and on a real processor: see `verify.md`.
- Without the option, the new `rustc` is about 5 times slower than the first one: it needs 1 hour and 50 minutes for the library. With the option, both need about the same time for the 304 crates on a real processor.
- With the option for the library and for the program, `linker/` needs 0.8 seconds for a small program, and not 7.9. It writes the same file. These times are in qemu, where a call of a function is slow, so a real processor can give another difference.
- `asm!` with another instruction than these 9 stops with an error.
- On a real processor, `rustc` only compiled the library and itself. The other results of this list are from qemu.

## How it is tested

`tests/assembler.sh` compares the small assembler with the one of LLVM. The other tests of `rustc` are too long for `tests/run.sh`: do the commands of this page.
