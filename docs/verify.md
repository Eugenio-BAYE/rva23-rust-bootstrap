# How to check the chain

This page explains how to run the tests, what each one proves, and what it does not prove.

## Run everything

You need Linux with `bash`, `python3`, `qemu-riscv64`, and `rustc` with its sources. The tests pass with qemu 10.2.1 and rustc 1.100.0. With `rustup`:

```
rustup component add rust-src
tests/run.sh 40
```

The test needs about four minutes with 9 cores. It also needs about 12 GB of memory, because many programs run at the same time. The last line must be `ALL OK`. The number is the count of random programs. A second number chooses other programs: `tests/run.sh 40 5000` starts at the program 5000. The same number always gives the same program.

To run only one part, give its name first:

| Command | What it tests |
| --- | --- |
| `tests/run.sh rust1 200` | rust1: wrong programs, known results, and 200 random programs |
| `tests/run.sh programs 40` | rust2: the results of the programs, with 40 random ones |
| `tests/run.sh std` | rust2: programs with `std`, procedural macros, and the linker |
| `tests/run.sh library` | rust2: the sources of `core` and `alloc`, and the test where rust2 builds itself |

Each part first builds the chain from `seed`. GitHub runs the four parts, `tests/first_tools.sh` and `tests/docs.py` for each pull request, except if it only changes `README.md` or images: see `.github/workflows/tests.yml`.

`rustc` is not part of the chain. The tests only use it to compare. Each version of `rustc` comes with another `core`, so another version can give differences.

## What you must trust

| Thing | Why |
| --- | --- |
| `seed`, 451 bytes | It starts the chain. Each byte is explained in `seed.hex`. |
| qemu and Linux | They run everything. A wrong qemu could hide or create an error. |
| the source files | Nothing checks them for you, so you must read them. The project tries to make this possible. |
| `core` and `alloc` | They are the original files of the Rust project. |

The other binary files in the repository are only there to compare. `tests/run.sh` builds each one from its source and writes `WRONG` if one byte is different.

In the tests, one step uses a tool of your computer to save time: a rust1 made by `rustc` does the first tests. At the end, the real rust1 from rust0 is compared with it, and must be the same file. `chain.md` and `rust2.md` show the chain without this help.

## What each test proves

| Part of the output | What it does | What it proves | What it does not prove |
| --- | --- | --- | --- |
| Chain from seed | Builds seed, asm and rust0 from seed | The binary files come from the sources | That the sources are correct |
| seed and asm | `tests/first_tools.sh`: all the instructions, with the limits of their numbers, and 346 errors | The same bytes as the assemblers of LLVM and GNU | seed with a distance above 256 KiB |
| rust1 compiles itself to the same file | rust1 made by `rustc` and rust1 made by rust1 give the same bytes | `rustc` and rust1 agree on the code of rust1 that runs when it compiles itself | The parts of the language that rust1 does not use itself |
| Wrong programs | 103 programs that rust1 must refuse | These errors are found | Other errors: the start of `rust1.rs` lists some |
| Programs with a known result | 120 small programs | One result for each part of the language | Combinations of these parts |
| Random programs | The same program with rust1 and `rustc`, then other programs with rust2 and `rustc` | Combinations that the written tests do not have | Shapes that the generators do not write |
| Same tokens, trees, macros, names, types | rust2 against `rustc` on the source of `core` and `alloc` | No step gives another answer than `rustc` on about 245,000 lines of real code, with their comments | Code in another style |
| Same results for the programs | `tests/programs/`, as RISC-V and in the interpreter | The result, and also the order of the drops | Speed, and memory use |
| Programs with `std` | `tests/std/`: files, directories, processes, threads, a panic, collections | The same output and exit code as `rustc`, with the C library of `runtime/` | The functions of `std` that these programs do not use |
| Small assembler | `tests/assembler.sh`: the instructions of `rustc/instructions.rs` | The same bytes as LLVM for 159 instructions, and 6 wrong lines are refused | The object file that `rustc/assembler.rs` makes: see `rustc.md` |
| Linker | `tests/linker/program.rs`, compiled by `rustc`, with the `core` of `rustc` | `rust2` builds `linker/`. The program that it makes gives the same output as the one of `rust-lld` | Shared libraries, thread-local data, and other kinds of relocations |
| Same options | The list of `rust2.md` and the one of `rustc` | The list is complete | |
| rust2 builds itself | See below | | |
| Same file as the rust1 of the tests above | rust1 from rust0 gives the same rust1 | The chain without `rustc` gives the same compiler | |

### The test where rust2 builds itself

1. rust2, made by rust1, compiles its own source. The result is `first`, and also `second` with other addresses.
2. `first` compiles the same source again. The result is `third`.
3. `second` and `third` must be the same file.

rust2 made by rust1 and rust2 made by rust2 have different instructions, but they must do the same work. If they write the same file, then the code that rust2 made gave the right result in this one large run. The parts of rust2 that this run does not use are not tested by it. An error that both have in the same way stays invisible: this is why the comparison with `rustc` is also necessary.

### The test where rustc builds the library twice

`tests/run.sh` does not do this test, because it needs more than 4 hours. The commands are in `rustc.md`.

This is the result of 30 December 2026, without `-Copt-level=2`:

1. The first `rustc`, made by rust2, compiles the library and `hello`. Then it compiles its own source. The result is a second `rustc`.
2. Move the directory `build` to another place, and use `build/rustc_again` from it as the new `rustc`.
3. The second `rustc` compiles the library and `hello` again, with the same paths. All the files must be the same.

The two `rustc` have different instructions, because rust2 made one and Cranelift made the other. They gave the same 36 files for the library, and the same `hello`. An error of rust2 or Cranelift that changes these files in only one of the two is therefore visible. The parts of `rustc` that this work does not use are not tested. In this test, the second `rustc` does not compile `rustc` again. The proof below does it.

### The test for a real processor

`tests/hardware.sh` runs on a RISC-V computer with RVA23. It does not use qemu or `rustc`, so it has fewer comparisons than `tests/run.sh`:

1. It builds the chain from `seed` to rust2.
2. It runs the 120 small programs with a known result.
3. rust2 builds itself, with the same comparison as above.
4. It runs `tests/programs/` with the processor and with the interpreter of rust2. The results must be the same.
5. It runs a program with `std` and 8 threads, 51 times.

It writes the time of each step. Step 4 does not find an error that is before the machine code, because the processor and the interpreter use the same intermediate code.

### The proof that rustc makes itself

`tests/proof.sh DIRECTORY` goes further than the test above. The second `rustc` compiles the library and also its own source, and this gives a third `rustc`. All the files made on the way to the second and to the third one must be the same, and the two programs too.

It needs many hours. If you stop it, the next start continues. GitHub can also run it: `.github/workflows/proof.yml` does the work in several jobs, one after the other, and you start it by hand. On a RISC-V computer, the script does not use qemu. To share the computer with other people, give a time in `STOP_AT`: the script then stops between two crates.

The proof finished two times on 2 January 2027, with the same result:

| Where | Commit | Result |
| --- | --- | --- |
| GitHub, in qemu: [log](https://github.com/Eugenio-BAYE/rva23-rust-bootstrap/actions/runs/53147933868) | `8556f76` | `626 files, 0 different` |
| Milk-V Jupiter 2, a real RVA23 processor: [log](https://github.com/Eugenio-BAYE/rva23-hardware-tests/actions/runs/53286485528) | `bf3aad9` | `626 files, 0 different` |

The second commit has a correction that real processors need: a program now writes 0 in the register `tp` at its start. On the board, every step ran on the board itself, from `seed`. GitHub deletes the logs after 90 days.

The second and the third `rustc` are the same file, so `rustc` makes itself. This does not prove that the compiler has no error: an error that gives the same wrong file each time stays invisible. The parts of `rustc` that this work does not use are not tested.

### The test of the documentation

`python3 tests/docs.py` runs the commands of `chain.md` and `rust2.md` in their order, and compares the results with the ones on the pages. A command that uses `rustc` is an error. The test downloads the sources of Rust, as the page says. It does not run the commands of `rustc.md`, because they need several hours, and it does not check the RISC-V instructions that `rust2.md` shows.

### How to read the counts

The comparison with `rustc` writes lines such as this one:

```
core: 170686 the same, 0 wrong, 483 not computed, 15001 at another place
```

- `the same`: the same type for the same place in the source.
- `wrong`: another type. It must be 0.
- `not computed`: a part of the type is written `?`, by rust2 or by `rustc`. Most often it is a constant, such as the length of an array, that is not computed yet at this step.
- `at another place`: rust2 has a type for a place where `rustc` writes nothing. For code from a macro, `rustc` gives the place of the macro. These lines are not checked one by one.

## Test one thing

From the root of the repository:

```
tests/library.sh programs /tmp/chain/rust2 drops patterns
tests/library.sh random /tmp/chain/rust2 5000 100
tests/library.sh values /tmp/chain/rust2 alloc
```

`/tmp/chain/rust2` is the compiler that you built with `rust2.md`. The start of `tests/library.sh` lists the other commands. If you find a program that gives another result than `rustc`, add it to `tests/programs/`: a file there has a function `test` that returns a number.

## Known limits

- Most tests only run in qemu. On a real RISC-V processor, only `tests/hardware.sh` and `tests/proof.sh` ran, on one board: a Milk-V Jupiter 2.
- The programs of the tests are correct Rust. `tests/run.sh` checks that the parser of rust2 refuses 35 lines with a syntax error. Nothing checks what rust2 does with a wrong type, name or borrow.
- The random programs only have the shapes that `tests/generate.rs` (for rust1) and `tests/generate_rust.rs` (for rust2) write. The programs for rust2 never use threads, raw pointers, or input.
- rust0 knows a name only by a number computed from it. Two names with the same number would be mixed up without a message. `tests/run.sh` computes the number of every word of `rust1.rs`, and no two are equal. seed only knows the last 8 characters of a label.
- The limits of each compiler are at the start of `rust0.txt`, at the start of `rust1.rs`, and at the end of `rust2.md`.
