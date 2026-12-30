# From 220 bytes to rust1

This page follows one small program through each tool of the chain. The program counts to 42 and exits with the code 42. You can run every command of this page.

## Before you start

You need `qemu-riscv64` (it runs RISC-V programs on another processor) and a shell. Start in the root of the repository and work in a copy:

```
mkdir -p /tmp/chain && cp *_riscv64c* riscv64c_defs.M1 rust1.rs /tmp/chain && cd /tmp/chain
q() { timeout 60 qemu-riscv64 -cpu rv64i,c=true "$@"; }
```

- `rv64i` is the base of 64-bit RISC-V: integers, loads, stores and branches. It has no multiplication.
- `c` is the extension with instructions of 2 bytes. Without it, each instruction has 4 bytes.
- The first tools use only these two parts, so qemu refuses anything else. RVA23, the target of the project, is a list of extensions that contains both.
- `timeout` is important. If hex0 cannot open a file, it never ends.

Three things are hidden in most RISC-V listings. This project shows them:

- Pseudo-instructions. A disassembler writes `li a7,93`, but the real instruction is `addi a7,x0,93`. The register `x0` always contains 0.
- Compression. An assembler can replace `addi sp,sp,-8` by the 2-byte `c.addi sp,-8` and say nothing. In the source files, `c.` is always written.
- Byte order. RISC-V stores the low byte first. The instruction `0x05D00893` is in the file as `93 08 D0 05`.

## Why there is no C

Most chains that start from a small binary go to a C compiler first, then to GCC. This project goes directly to Rust. That was a choice of the author, not a technical need.

- `mrustc`, the usual way to build `rustc` without `rustc`, is a C++ program. It needs a C++ compiler, so it is not used here.
- `rustc` uses LLVM, which is also C++. Here it uses Cranelift instead, which is written in Rust, and the linker of this repository, also in Rust. `rustc.md` explains this part.

The result is one compiler in three sizes: `rust0`, `rust1` and `rust2`. Each one accepts just enough Rust to compile the next one.

## Step 1: hex0, bytes written by hand

`hex0_riscv64c` is the only binary that starts the chain. It has 220 bytes, and `hex0_riscv64c.hex0` lists all of them with their meaning. hex0 reads two hexadecimal digits, writes one byte, and skips the comments. So hex0 can build itself:

```
q ./hex0_riscv64c hex0_riscv64c.hex0 hex0 && cmp hex0 hex0_riscv64c && echo same
```

If you do not trust the binary, you can type the 220 bytes with any other tool, then compare.

### The start of the file

Linux needs an ELF file: a header, then a list of the parts to load. The format comes from the [ELF specification](https://gabi.xinuos.com/), and the RISC-V values come from the [RISC-V ELF document](https://github.com/riscv-non-isa/riscv-elf-psabi-doc). The smallest file has a header of 64 bytes and one entry of 56 bytes, so the code starts at byte 120, or `0x78`.

These values are choices of the project:

| Value | Where | Why |
| --- | --- | --- |
| `0x600000` | address of the file in memory | Any free address is correct. hex2 uses the same one. |
| `07 00 00 00` | rights: read, write, execute | With one part for code and data, the header stays short. |
| `01 00 00 00` | flags: the program has 2-byte instructions | RISC-V value for the extension C. |

hex0 has no way to compute a size, so you must count the bytes. Our program has 24 bytes of code, and 120 + 24 = 144 = `0x90`. This command takes the header of hex0 and changes its size, `DC` (220), to `90`:

```
sed -n '/^7F 45/,/p_align/p' hex0_riscv64c.hex0 | sed 's/^DC/90/' > header
```

### The program

```
cat > code <<'END'
13 05 00 00   # addi a0,x0,0       ; the counter
93 07 A0 02   # addi a5,x0,42
13 05 15 00   # addi a0,a0,1       ; address 0x600080
E3 4E F5 FE   # blt a0,a5,-4       ; back to 0x600080 while a0 < 42
93 08 D0 05   # addi a7,x0,93      ; 93 = exit
73 00 00 00   # ecall              ; call Linux
END
cat header code > count.hex0
q ./hex0 count.hex0 count0; q ./count0; echo $?
```

The result is `42`. On Linux, `a7` contains the number of the call and `a0` contains its first argument, here the exit code. The number 93 comes from the [list of Linux](https://github.com/torvalds/linux/blob/master/include/uapi/asm-generic/unistd.h) for all recent processors.

### One instruction in detail

The branch `E3 4E F5 FE` is the hard one. Read it from the last byte to the first: `0xFEF54EE3`. The [RISC-V manual](https://docs.riscv.org/reference/isa/unpriv/rv32.html) calls this shape the type B:

| Bits | Value | Meaning |
| --- | --- | --- |
| 31 to 25 | `1111111` | bits 12 and 10 to 5 of the distance |
| 24 to 20 | `01111` | second register, 15 = `a5` |
| 19 to 15 | `01010` | first register, 10 = `a0` |
| 14 to 12 | `100` | `blt`: branch if the first is less than the second |
| 11 to 7 | `11101` | bits 4 to 1, then bit 11 of the distance |
| 6 to 0 | `1100011` | a branch |

The distance is -4, from the branch at `0x600084` to `0x600080`. The distance is cut in two so that the registers stay at the same place in every type of instruction. Its bits are out of order so that most of them, and the sign, are at the same place as in the other types. This is good for the processor and bad for a person: if you add one instruction in the loop, you must compute the four bytes again. The next tools remove this work.

## Step 2: hex1, labels of one character

```
q ./hex0 hex1_riscv64c.hex0 hex1
sed 's/^13 05 15 00/:l\n&/; s/^E3 4E F5 FE/@l 63 40 F5 00/' code | cat header - > count.hex1
q ./hex1 count.hex1 count1 && cmp count0 count1 && echo same
```

`:l` gives the name `l` to the next address. `@l` computes the distance to `l` and puts its bits in the next instruction. The branch is now `63 40 F5 00`: the same instruction with a distance of 0.

- hex1 reads the file two times. A label can come after its use, and only the first reading knows all of them.
- hex1 combines the distance with the next bytes with XOR. A XOR with 0 gives the value itself, so the bytes of the instruction must have 0 at the place of the distance.
- Each instruction shape has its own character, because each one has the bits of its distance in another order. The start of `hex1_riscv64c.hex0` lists them.

## Step 3: hex2, long labels

```
q ./hex1 hex2_riscv64c.hex1 hex2
sed 's/^13 05 15 00/:loop\n&/; s/^E3 4E F5 FE/@loop 63 40 F5 00/' code | cat header - > count.hex2
q ./hex2 count.hex2 count2 && cmp count0 count2 && echo same
```

hex2 also adds `&name` for an address and `%end>start` for a size. With them, the header no longer needs a count by hand: `elf_riscv64c.hex2` is a header that works for all the next programs.

hex2 does not store the names. It stores a number of 64 bits computed from each name, `hash = hash * 129 + character`. Two names with the same number would be mixed up without a message. The comment in the source computes how unlikely that is.

## Step 4: catm and M0, names for the instructions

`catm` puts files together. It is necessary because the tools read only one file, and because the chain must not depend on the `cat` of your computer. Its first argument is the output. The output must not be one of the inputs: catm empties it first, and then it can read what it writes and never end.

M0 replaces words by other words. The names and the bits of the instructions and of the registers are in `riscv64c_defs.M1`, not in M0. M0 only knows where three types of instructions keep their number:

```
q ./hex2 catm_riscv64c.hex2 catm
q ./hex2 M0_riscv64c.hex2 M0
cat > count.M1 <<'END'
:_start
rd_a0 !0 addi
rd_a5 !42 addi
:loop
rd_a0 rs1_a0 !1 addi
rs1_a0 rs2_a5 @loop blt
rd_a7 !93 addi
ecall
:ELF_end
END
q ./catm all.M1 riscv64c_defs.M1 count.M1
q ./M0 all.M1 count.x
q ./catm count3.hex2 elf_riscv64c.hex2 count.x
q ./hex2 count3.hex2 count3 && cmp count0 count3 && echo same
```

`!42` is the number of an instruction of type I, such as `addi`. `:ELF_end` marks the end of the program, and the header computes the size from it.

The order of the words is unusual: the registers and the numbers come first, and the instruction comes last. The file `count.x` shows the reason. This is the branch:

```
.00000500        rs1_a0, the first register
.0000F000        rs2_a5, the second register
@loop            the distance, for hex2
63400000         blt, with 0 for the registers
```

A `.` tells hex2 to keep these four bytes and to combine them with the next instruction by XOR. So a register is only a value with some bits, and an instruction is a value without registers. XOR puts them together, as it does for the distance. M0 stays small (542 bytes) because it knows only words, and three places for a number.

## Step 5: rust0, the first compiler

`rust0_riscv64c.M1` has 1,054 lines. It is the longest program of the chain in assembly.

```
q ./catm rust0.M1 riscv64c_defs.M1 rust0_riscv64c.M1
q ./M0 rust0.M1 rust0.x
q ./catm rust0.hex2 elf_riscv64c.hex2 rust0.x
q ./hex2 rust0.hex2 rust0 && cmp rust0 rust0_riscv64c && echo same
cat > count.rs <<'END'
fn entry(argc: u64, argv: *mut *mut u8) -> u64 {
    let mut x: u64 = 0;
    while x < 42 {
        x = x + 1;
    }
    return x;
}
END
q ./rust0 count.rs count4.M1
q ./M0 count4.M1 count4.x
q ./catm count4.hex2 elf_riscv64c.hex2 count4.x
q ./hex2 count4.hex2 count4; q ./count4; echo $?
```

The result is `42` again, but the file now has 282 bytes, not 144. rust0 does not try to make good code. It uses one rule for all values: put the result in `a0`, and save it on the stack if another value must be computed. This is the code for `x < 42`, at the start of each loop turn. It comes from a disassembler, which hides `c.` and writes pseudo-instructions such as `bnez` and `j`:

```
riscv64-linux-gnu-objdump -D -b binary -m riscv:rv64 --adjust-vma=0x600000 --start-address=0x6000bc count4
```

```
6000bc:  ld     a0,-24(s0)       x, from its place in the frame
6000c0:  addi   sp,sp,-8
6000c2:  sd     a0,0(sp)         save x
6000c4:  lui    a0,0x0
6000c8:  addiw  a0,a0,42         42 is now in a0
6000cc:  ld     a1,0(sp)         x again, in a1
6000ce:  addi   sp,sp,8
6000d0:  sltu   a0,a1,a0         a0 = 1 if x < 42, or 0
6000d4:  bnez   a0,0x6000da      go on if it is 1
6000d6:  j      0x6000fa         or go to the end of the loop
```

The frame is the memory on the stack for one call of a function, and `s0` contains its address. Our `blt` became `sltu`, `bnez` and `j`. The `lui` with 0 looks useless. It is there because rust0 writes the same two instructions for every number, small or large. The `bnez` jumps over a `j` because `bnez` in 2 bytes reaches only 256 bytes, and `j` reaches 1 MiB.

rust0 accepts only what `rust1.rs` needs: functions, `if`, `while`, integers, pointers and `static`. Every `let` needs its type. It does not check the types. This is not a danger here, because the real `rustc` also accepts `rust1.rs`, and the tests check it.

## Step 6: rust1, a compiler in Rust

```
q ./rust0 rust1.rs rust1.M1
q ./M0 rust1.M1 rust1.x
q ./catm rust1.hex2 elf_riscv64c.hex2 rust1.x
q ./hex2 rust1.hex2 rust1_a
timeout 300 qemu-riscv64 ./rust1_a rust1.rs rust1_b
timeout 60 qemu-riscv64 ./rust1_b rust1.rs rust1_c
cmp rust1_b rust1_c && echo same
```

There are three files for one source:

- `rust1_a` is `rust1.rs` compiled by rust0. It has 86,406 bytes.
- `rust1_b` is `rust1.rs` compiled by `rust1_a`. It has 94,976 bytes, because rust1 and rust0 do not write the same code.
- `rust1_c` is `rust1.rs` compiled by `rust1_b`. It is equal to `rust1_b`.

This last comparison is the important one. `rust1_a` and `rust1_b` are the same program in different instructions. If both compile the same source to the same bytes, then the code of rust0 and the code of rust1 do the same thing, at least for the parts that this run uses.

rust1 writes an ELF file directly, so `M0` and `hex2` are not used after this step. From here, qemu runs without the limit on the extensions, because rust1 can write the multiplication of the extension M in the programs that it makes.

`rust1_a` needs about 50 seconds in qemu, and `rust1_b` does the same work in less than one second. The reason is not the instructions. rust0 puts the variables and the code in the same part of the file. qemu translates the code page by page, and it must translate a page again after each write in it. rust1 puts them in two parts, and the problem disappears.

rust1 adds what `rust2` needs: structs, enums, `match`, references, slices, and `let` without a type. The start of `rust1.rs` lists what it refuses and what it does not check. `rust2.md` explains the next step.

## Choices that changed on the way

- hex0 started from the published version for RISC-V, which has only 4-byte instructions. RVA23 always has the extension C, so the version here uses it and is smaller.
- One reading of the source is not enough for a compiler. A call needs the result type of a function that can come later, so rust0 and rust1 read their source several times.
- `rust1.rs` cannot have the usual style of Rust. `const` does not exist in rust0, so the constants of `rust1.rs` are `static mut`. This is why the file does not look like normal Rust.
