# From 451 bytes to rust1

This page follows one small program through each tool of the chain. The program counts to 42 and exits with the code 42. You can run every command on this page.

## Before you start

You need `qemu-riscv64` (it runs RISC-V programs on another processor) and a shell. Start at the root of the repository and work in a copy:

```sh
mkdir -p /tmp/chain && cp seed seed.hex asm.hex riscv.txt elf.txt rust0.txt rust1.rs join.rs /tmp/chain && cd /tmp/chain
q() { timeout 60 qemu-riscv64 -cpu rv64i,c=true "$@"; }
```

- `rv64i` is the base of 64-bit RISC-V: integers, loads, stores and branches. It has no multiplication.
- `c` is the extension with instructions of 2 bytes. Without it, each instruction has 4 bytes.
- The first tools use only these two parts, so qemu refuses anything else. RVA23, the target of the project, is a list of extensions that contains both.
- `timeout` stops a program that never ends, for example after a mistake in your own code.

Three things are hidden in most RISC-V listings:

- Pseudo-instructions. A disassembler writes `li a7,93`, but the real instruction is `addi a7,zero,93`. The register `zero` always contains 0. The comments of `seed.hex` and `asm.hex` use these short names, and `seed.hex` lists them.
- Compression. An assembler can replace `addi sp,sp,-8` by the 2-byte `c.addi sp,-8` and say nothing. In the source files, `c.` is always written.
- Byte order. RISC-V stores the low byte first. The instruction `0x05D00893` is in the file as `93 08 D0 05`.

## Why there is no C

Most chains that start from a small binary go to a C compiler first, then to GCC. This project goes directly to Rust. C would also work, but the goal is a chain with only Rust after the assembler.

- `mrustc`, the usual way to build `rustc` without `rustc`, is a C++ program. It needs a C++ compiler, so it is not used here.
- `rustc` uses LLVM, which is also C++. Here it uses Cranelift instead, which is written in Rust, and the linker of this repository, also in Rust. `rustc.md` explains this part.

So there are three Rust compilers, from small to large: `rust0`, `rust1` and `rust2`. Each one accepts just enough Rust to compile the next one.

## Step 1: seed, bytes written by hand

`seed` is the only binary that starts the chain. It has 451 bytes, and `seed.hex` lists all of them with their meaning. seed reads two hexadecimal digits, writes one byte, and skips the comments. It also computes the distance of the jumps, as step 2 explains. seed can build itself:

```sh
q ./seed seed_again seed.hex && cmp seed seed_again && echo same
```

If you do not trust the binary, you can make the 451 bytes with any other tool, then compare. You must compute the distance of each jump yourself.

### The start of the file

Linux needs an ELF file: a header, then a list of the parts to load. The format comes from the [ELF specification](https://gabi.xinuos.com/), and the RISC-V values come from the [RISC-V ELF document](https://github.com/riscv-non-isa/riscv-elf-psabi-doc). The smallest file has a header of 64 bytes and one entry of 56 bytes, so the code starts at byte 120, or `0x78`.

These values are specific to this chain:

| Value | Where | Why |
| --- | --- | --- |
| `0x600000` | address of the file in memory | Any free address is correct. asm uses the same one. |
| `07 00 00 00` | rights: read, write, execute | With one part for code and data, the header stays short. |
| `01 00 00 00` | flags: the program has 2-byte instructions | RISC-V value for the extension C. |

seed does not compute the size of the file, so you must count the bytes. The program below has 24 bytes of code, and 120 + 24 = 144 = `0x90`. This command takes the header of seed and changes its size in the file, `C3 01` (451), and its size in memory:

```sh
sed -n '/^7F 45/,/# alignment/p' seed.hex | sed 's/^C3 01/90 00/; s/^00 00 A0/90 00 00/' > header
```

### The program

```sh
cat > code <<'END'
13050000   # addi a0, zero, 0       the counter
9307A002   # addi a5, zero, 42
13051500   # addi a0, a0, 1         address 0x600080
E34EF5FE   # blt a0, a5, -4         back to 0x600080 while a0 < 42
9308D005   # addi a7, zero, 93      93 = exit
73000000   # ecall                  call Linux
END
cat header code > count.hex
q ./seed count0 count.hex; q ./count0; echo $?
```

The result is `42`. On Linux, `a7` contains the number of the call and `a0` contains its first argument, here the exit code. The number 93 comes from the [list of Linux](https://github.com/torvalds/linux/blob/master/include/uapi/asm-generic/unistd.h) for all recent processors.

### One instruction in detail

The branch `E34EF5FE` is the hard one. Read it from the last byte to the first: `0xFEF54EE3`. The [RISC-V manual](https://docs.riscv.org/reference/isa/unpriv/rv32.html) calls this shape the type B:

| Bits | Value | Meaning |
| --- | --- | --- |
| 31 to 25 | `1111111` | bits 12 and 10 to 5 of the distance |
| 24 to 20 | `01111` | second register, 15 = `a5` |
| 19 to 15 | `01010` | first register, 10 = `a0` |
| 14 to 12 | `100` | `blt`: branch if the first is less than the second |
| 11 to 7 | `11101` | bits 4 to 1, then bit 11 of the distance |
| 6 to 0 | `1100011` | a branch |

The distance is -4, from the branch at `0x600084` to `0x600080`. The distance is cut in two so that the registers stay at the same place in every type of instruction. Its bits are out of order so that most of them, and the sign, are at the same place as in the other types. This helps the processor, but it is painful by hand: if you add one instruction in the loop, you must compute the four bytes again. Labels remove this work.

## Step 2: the labels of seed

```sh
sed 's/^13051500/=loop\n&/; s/^E34EF5FE/6340F500 >loop/' code | cat header - > count1.hex
q ./seed count1 count1.hex && cmp count0 count1 && echo same
```

`=loop` gives the name `loop` to the next address. The branch is now `6340F500`: the same instruction with a distance of 0. `>loop` completes the instruction just before it.

- seed reads the text two times. A label can come after its use, and only the first reading knows all of them.
- There is one form of reference for all the instructions. seed looks at the bits of the instruction to know its type, then moves the bits of the distance to their places. The list of these moves is at the end of `seed.hex`.
- seed only knows the jumps of 4 bytes, and the address of data. This is enough to write asm, and it keeps seed small.

## Step 3: asm, names for the instructions

```sh
q ./seed asm asm.hex
cat > count.txt <<'END'
_start:
    addi a0, zero, 0
    addi a5, zero, 42
loop:
    addi a0, a0, 1
    blt a0, a5, loop
    addi a7, zero, 93
    ecall
end_of_file:
END
q ./asm count2 riscv.txt elf.txt count.txt && cmp count0 count2 && echo same
```

asm is an assembler of 1,816 bytes. It reads all its inputs as one text, so you do not need another tool to join them.

- `riscv.txt` has the names and the bits of the registers and of the instructions. They are not in asm, so you can compare this table with the RISC-V manual line by line.
- `elf.txt` is a header that works for all the next programs. It uses the labels `_start` and `end_of_file`, so you do not have to count bytes any more.

This is how the table describes `addi`:

```
.define operand rd      register  from 0 31 1            move 0 5 7
.define operand rs1     register  from 0 31 1            move 0 5 15
.define operand imm12   number    from -2048 2047 1      move 0 12 20
.define instruction addi   4 0x00000013 rd rs1 imm12
```

`addi` has 4 bytes, the fixed bits `0x13`, and three operands. `imm12` is a number from -2048 to 2047, by steps of 1. Its 12 bits, from bit 0, go to bit 20 of the instruction. A number that is too large is an error.

### The language of asm

| Text | Meaning |
| --- | --- |
| `name:` | a label |
| `addi a0, a1, -1` | an instruction. Spaces, commas and parentheses only separate the words. |
| `.hex 7F45 4C46` | bytes |
| `.byte`, `.word`, `.quad` | numbers of 1, 4 and 8 bytes. The last two also accept a label, or `label - label`. |
| `.asciz "text"` | the text, then a 0. It accepts `\n \t \r \0 \\ \"`. |
| `.balign 4` | zeros up to a multiple of 4 |
| `li a0, 42` | always `lui` then `addiw` |
| `la a0, name` | the address of a label: always `auipc` then `addi` |

A number is decimal, hexadecimal with `0x`, or a character such as `'a'`. Other assemblers choose the shortest form of `li` and of each instruction. asm never chooses: `c.addi` is 2 bytes and `addi` is 4 bytes. After an error, asm writes the number of the line in the whole text, with the lines of `riscv.txt` and `elf.txt`.

## Step 4: rust0, the first compiler

`rust0.txt` is the longest program of the chain in assembly, with about 1,100 lines.

```sh
q ./asm rust0 riscv.txt elf.txt rust0.txt
cat > count.rs <<'END'
fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    let mut x: u64 = 0;
    while x < 42 {
        x = x + 1;
    }
    return x;
}
END
q ./rust0 count.rs count3.txt
q ./asm count3 riscv.txt elf.txt count3.txt; q ./count3; echo $?
```

The result is `42` again, but the file now has 4,258 bytes, not 144. The code starts at the byte 4,096, and step 5 explains why. rust0 does not try to make good code. It uses one rule for all values: put the result in `a0`, and save it on the stack if another value must be computed. rust0 writes text for asm, so you can read it. This is the code for `x < 42`, at the start of each loop turn:

```sh
sed -n '/^0000:/,/^jal/p' count3.txt
```

```output
0000:
addi sp, s0, -0x0018
ld a0, -0x0018(s0)
c.addi sp, -8
c.sdsp a0, 0(sp)
li a0, 42
c.ldsp a1, 0(sp)
c.addi sp, 8
sltu a0, a1, a0
.hex 19E1 # c.bnez a0, over the next jump
jal zero, 0001
```

The frame is the memory on the stack for one call of a function, and `s0` contains its address. `addi sp, s0, -0x0018` removes the values of the last loop turn from the stack. The `blt` became `sltu`, `c.bnez` and `jal`. rust0 writes the same two instructions for every number: here `li` is `lui` with 0, then `addiw`. The `c.bnez` jumps over a `jal` because `c.bnez` reaches only 256 bytes, and `jal` reaches 1 MiB. Its bytes are written directly, because asm has no name for "the instruction after the next one".

rust0 accepts only what `rust1.rs` needs: functions, `if`, `while`, integers, pointers and `static`. Every `let` needs its type. It does not check the types. This is fine here, because the real `rustc` also accepts `rust1.rs`, and the tests check it.

## Step 5: rust1, a compiler in Rust

```sh
q ./rust0 rust1.rs rust1.txt
q ./asm rust1_a riscv.txt elf.txt rust1.txt
timeout 60 qemu-riscv64 ./rust1_a rust1.rs rust1_b
timeout 60 qemu-riscv64 ./rust1_b rust1.rs rust1_c
cmp rust1_b rust1_c && echo same
```

There are three files for one source:

- `rust1_a` is `rust1.rs` compiled by rust0. It has 90,428 bytes.
- `rust1_b` is `rust1.rs` compiled by `rust1_a`. It has 97,232 bytes, because rust1 and rust0 do not write the same code.
- `rust1_c` is `rust1.rs` compiled by `rust1_b`. It is equal to `rust1_b`.

This last comparison is the important one. `rust1_a` and `rust1_b` are the same program in different instructions. If both compile the same source to the same bytes, then the code of rust0 and the code of rust1 do the same thing, at least for the parts that this run uses.

rust1 writes an ELF file directly, so `asm` is not used after this step. From here, qemu runs without the limit on the extensions, because rust1 can write the multiplication of the extension M in the programs that it makes.

rust0 puts all the variables at the start of the file, and the code in the next page. A page is 4,096 bytes of memory. qemu translates the code page by page, and it must translate a page again after each write in it. The first rust0 put the variables between the functions, in the same pages. `rust1_a` then needed 75 seconds for its work. Now it needs less than one second.

rust1 reads only one file, and `rust2` has 143. So `join.rs` is a small program that puts files together. The chain must not depend on the `cat` of your computer:

```sh
timeout 60 qemu-riscv64 ./rust1_b join.rs join
```

rust1 adds what `rust2` needs: structs, enums, `match`, references, slices, and `let` without a type. The start of `rust1.rs` lists what it refuses and what it does not check. `rust2.md` explains the next step.

## Choices that changed on the way

- The first version of the chain had five small tools before rust0: hex0, hex1, hex2, catm and M0. They were modified versions of tools from [stage0](https://github.com/oriansj/stage0), and the idea of starting from hexadecimal text comes from there too. seed and asm replace them. They are new programs, written from a description and not from the code of stage0. There are fewer tools and formats to read, but seed is larger than hex0, which had 220 bytes.
- rust0 wrote hexadecimal text for M0. It now writes normal assembly. The rust1 that it makes did not change by one byte.
- One reading of the source is not enough for a compiler. A call needs the result type of a function that can come later, so rust0 reads its source two times, and rust1 reads it several times.
- `rust1.rs` cannot have the usual style of Rust. `const` does not exist in rust0, so the constants of `rust1.rs` are `static mut`. This is why the file does not look like normal Rust.
