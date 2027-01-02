# From Rust to RISC-V in rust2

rust2 is the last compiler written for this project. After it comes the real `rustc`: see `rustc.md`. rust2 reads normal Rust, with generics, traits, macros and closures, and it writes a RISC-V program. This page follows one small program through its steps. The outputs are real, but some are cut.

## Build rust2

First do the steps of `chain.md`. They give `rust1_b` in `/tmp/chain`. Then, at the root of the repository:

```sh
S=$PWD; cd /tmp/chain
q() { timeout 60 qemu-riscv64 -cpu rv64i,c=true "$@"; }
q ./join rust2.rs "$S"/rust2/{memory,names,keywords,lexer,files,literal,tree,parser,operators,parse_paths,parse_types,parse_generics,values,patterns,statements,block_values,items,function_items,type_items,crates,definitions,find_names,imports,rules,macro_parts,match_rules,copy_rules,new_tokens,builtin,attributes,derive,derive_impls,expand,module_files,collect_items,expand_values,macro_operands,outside,macro_programs,sent_tokens,macro_answers,macro_crates,resolve,visible_names,resolve_patterns,format_names,types,generics,written_types,dyn_types,trait_names,type_constants,traits,variables,hidden_types,same_types,conditions,facts,impls,special_impls,bounds,compiler_traits,projections,signatures,infer,core_items,members,tree_types,waits,type_changes,wanted_signatures,type_errors,item_variables,struct_fields,infer_values,infer_assign,infer_literals,infer_blocks,infer_branches,infer_operators,infer_fields,infer_calls,infer_closures,infer_paths,find_members,infer_methods,infer_patterns,captures,captured_places,layout,repr,field_order,enum_layout,code,numbers,interpreter,wide,float,float_literals,final_types,shared_values,called_function,call_location,fields,arguments,lower,lower_places,lower_values,lower_assign,lower_operators,lower_branches,lower_blocks,lower_try,lower_casts,lower_patterns,lower_calls,extended_life,moved_values,scopes,drops,tables,format,intrinsics,intrinsic_names,intrinsic_numbers,intrinsic_memory,dynamic_size,riscv,registers,inline,shorten,temporaries,machine,machine_wide,machine_floats,machine_functions,elf,dump,dump_shapes,dump_names,dump_types,dump_tokens,main}.rs
timeout 60 qemu-riscv64 ./rust1_b rust2.rs rust2
```

rust1 reads only one file, so `join` first puts the 143 files together. rust1 needs about three seconds for the 38,000 lines.

## The example

```sh
cat > area.rs <<'END'
#![no_std]

struct Square(u64);
struct Rectangle(u64, u64);

trait Area {
    fn area(&self) -> u64;
}

impl Area for Square {
    fn area(&self) -> u64 {
        self.0 * self.0
    }
}

impl Area for Rectangle {
    fn area(&self) -> u64 {
        self.0 * self.1
    }
}

fn total<A: Area, B: Area>(a: A, b: B) -> u64 {
    a.area() + b.area()
}

pub unsafe fn entry(_argc: u64, _argv: *mut *mut u8) -> u64 {
    total(Square(4), Rectangle(2, 13))
}

#[panic_handler]
fn stop(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}
END
```

A trait is a list of functions that a type promises to have, and an `impl` gives these functions to one type. rust2 must find which `area` each call uses.

A program is not one file for rust2. It needs `core`, the part of the Rust library that works without an operating system. `core` is about 176,000 lines of real source with its comments, and rust2 reads it each time, in about five seconds. These sources come from the Rust project. The archive contains only source files, no binaries:

```sh
curl -O https://static.rust-lang.org/dist/rust-src-1.100.0.tar.xz
echo "107afa7819b500c573b21a160b08f1a20bc2dfd99550717e1ffbbdb09da7ec6e  rust-src-1.100.0.tar.xz" | sha256sum -c
tar xf rust-src-1.100.0.tar.xz
```

Every machine uses the same sources, but some parts have a condition, such as `#[cfg(target_pointer_width = "64")]`: "only if an address has 64 bits". So rust2 needs the list of what is true for the target machine:

```sh
cat > options.txt << 'END'
option fmt_debug=full
option panic=unwind
option relocation_model=pic
option target_abi=
option target_arch=riscv64
option target_endian=little
option target_env=gnu
option target_family=unix
option target_feature=a
option target_feature=b
option target_feature=c
option target_feature=d
option target_feature=f
option target_feature=m
option target_feature=rva23u64
option target_feature=supm
option target_feature=v
option target_feature=za128rs
option target_feature=za64rs
option target_feature=zaamo
option target_feature=zalrsc
option target_feature=zawrs
option target_feature=zba
option target_feature=zbb
option target_feature=zbs
option target_feature=zca
option target_feature=zcb
option target_feature=zcmop
option target_feature=zfa
option target_feature=zfhmin
option target_feature=zic64b
option target_feature=zicbom
option target_feature=zicbop
option target_feature=zicboz
option target_feature=ziccamoa
option target_feature=ziccif
option target_feature=zicclsm
option target_feature=ziccrse
option target_feature=zicntr
option target_feature=zicond
option target_feature=zicsr
option target_feature=zihintntl
option target_feature=zihintpause
option target_feature=zihpm
option target_feature=zimop
option target_feature=zkt
option target_feature=zmmul
option target_feature=zvbb
option target_feature=zve32f
option target_feature=zve32x
option target_feature=zve64d
option target_feature=zve64f
option target_feature=zve64x
option target_feature=zvfhmin
option target_feature=zvkb
option target_feature=zvkt
option target_feature=zvl128b
option target_feature=zvl32b
option target_feature=zvl64b
option target_has_atomic
option target_has_atomic=16
option target_has_atomic=32
option target_has_atomic=64
option target_has_atomic=8
option target_has_atomic=ptr
option target_has_atomic_load_store
option target_has_atomic_load_store=16
option target_has_atomic_load_store=32
option target_has_atomic_load_store=64
option target_has_atomic_load_store=8
option target_has_atomic_load_store=ptr
option target_has_atomic_primitive_alignment=16
option target_has_atomic_primitive_alignment=32
option target_has_atomic_primitive_alignment=64
option target_has_atomic_primitive_alignment=8
option target_has_atomic_primitive_alignment=ptr
option target_has_reliable_f128
option target_has_reliable_f128_math
option target_has_reliable_f16
option target_has_reliable_f16_math
option target_has_threads
option target_object_format=elf
option target_os=linux
option target_pointer_width=64
option target_vendor=unknown
option unix
END
```

This list is the output of `rustc` 1.100.0 for `rustc --target riscv64a23-unknown-linux-gnu --print cfg`. You do not need `rustc` to follow this page. `tests/run.sh` compares the list with `rustc`. Four options are left out:

- `debug_assertions`, `ub_checks` and `overflow_checks` add checks to the library and make the programs slower.
- `target_thread_local` says that the compiler can give each thread its own copy of a `static`. rust2 cannot. Without this option, `std` uses functions of the C library for it. With it, all the threads share the same copy, and nothing warns you.

A text file says where everything is:

```sh
library=$PWD/rust-src-1.100.0/rust-src/lib/rustlib/src/rust/library
{
    cat options.txt
    echo "crate core 2024 $library/core/src/lib.rs"
    echo "crate program 2021 area.rs"
    echo "use core"
} > area.txt
timeout 60 qemu-riscv64 ./rust2 build area.txt area
qemu-riscv64 -cpu rva23s64 ./area; echo $?
```

The result is `42`: 4 × 4 + 2 × 13.

## Step 1: text to tokens

`lexer.rs` cuts the text in tokens: words, numbers and symbols.

```sh
qemu-riscv64 ./rust2 tokens area.rs
```

This is `struct Square(u64);` in the output:

```output
n 12 18 737472756374        struct
n 19 25 537175617265        Square
( 25 26
n 26 29 753634              u64
) 29 30
s 30 31                     ;
```

Each line has the kind (`n` is a name, `s` a symbol), the first byte, the byte after the last one, and the text in hexadecimal. For a number, it is the value in 16 bytes, the low byte first. The words at the right are added here.

## Step 2: tokens to a tree

`parser.rs`, `items.rs` and `values.rs` read the tokens and build a tree: each part contains its smaller parts.

```sh
qemu-riscv64 ./rust2 tree 2021 area.rs
```

This is `a.area() + b.area()`, at line 23:

```output
Expr Binary 23:5 23:24          the +
Expr MethodCall 23:5 23:13      a.area()
Expr Path 23:5 23:6             a
Expr MethodCall 23:16 23:24     b.area()
Expr Path 23:16 23:17           b
```

The number 2021 is the edition: the version of the Rust rules for this file. The names in the output are the ones of `rustc`, because the tests compare the two trees.

A tree is not a pointer in rust2. It is a number, the place of the tree in one large table. `tree(tree_id)` gives the content of the tree with the number `tree_id`. Other tables use the same number, for example `TREE_TYPES` has the type of each value. This style comes from rust1, which has no `Vec` and no `Box`.

## Step 3: macros and names

`expand.rs` replaces each macro by the code that it makes. `rules.rs` does it for `macro_rules!`, `builtin.rs` for macros such as `format_args!`, and `derive.rs` for `#[derive]`. `outside.rs` does it for procedural macros, which are explained below. The example has no macro, but `core` has thousands.

`resolve.rs` then finds what each name means. The `a` of `a.area()` is the parameter of `total`. The `Area` of `A: Area` is the trait of line 6. A name such as `area` after a point is not found here, because it depends on the type of `a`.

## Step 4: types

`infer.rs` and the files next to it give a type to each value.

```sh
qemu-riscv64 ./rust2 values area.txt
```

These lines are in the output. The two numbers are the first byte and the byte after the last one in the file:

```output
area.rs 329 333    fn area<A>
area.rs 327 335    u64
area.rs 327 328    A
area.rs 327 328    &A
area.rs 416 421    fn total<Square, Rectangle>
area.rs 429 430    u64
```

- `a` has two types. Its own type is `A`, but `area` wants `&self`, a reference. Rust adds the `&` and does not say it. rust2 writes this hidden change here, so the next step has no question.
- In `total`, the compiler does not know more than "some type `A` with the trait `Area`". At the call, it knows that `A` is `Square` and `B` is `Rectangle`.
- The `4` of `Square(4)` has no type in the source. It is a `u64` because `Square` contains one. When nothing is known yet, rust2 gives a variable in place of the type, and finds it later.

`traits.rs` answers the questions about traits: "does `Square` have `Area`, and with which `impl`?" This is the most difficult part of the compiler. Its first lines have an example.

`captures.rs` finds what each closure keeps from the function around it. This function gives a closure that is used after the function ends:

```rust
fn adder(counter: &Counter) -> impl Fn(u64) -> u64 + '_ {
    |number| add(counter, number)
}
```

The variable `counter` ends with the function, so its address is not valid after. The closure must keep the reference that is in the variable, which is the address of `*counter`. If it keeps the address of the variable, the program reads other data, without an error message. `tests/std/captured_references.rs` has the cases.

## Step 5: intermediate code

`lower.rs` changes the tree of a function to a flat list of small instructions, such as "add the 8 bytes at this place and the 8 bytes at that place". `code.rs` lists the 52 instructions.

There is one list for each instance: a function with real types. `total<Square, Rectangle>` is one instance, and `total<Square, Square>` would be another one. So nothing is generic after this step, and each call has one known target.

Two other jobs are done here:

- `layout.rs` computes the size of each type and the place of its fields, with the same rules as `rustc`.
- `scopes.rs` decides where each value ends, `moved_values.rs` notes the values that moved, and `drops.rs` calls the `Drop` code of the others. The order has many rules. Most of the bugs that random programs found were in these files.

The same intermediate code can run in an interpreter (`interpreter.rs`), with `rust2 run`, for a program that has a function `test`. rust2 needs it to compute the constants of a program. The tests also use it to compare the two results.

## Step 6: RISC-V

Before the machine code, two files change the intermediate code. The interpreter does not use these changes: it runs the code of step 5.

`inline.rs` puts the code of a small function in the place of its call. Rust programs call many functions of one line, and a call takes more instructions than such a function. In the example, `entry` contains `total` and the two `area`, so the program has no call to them.

`shorten.rs` removes copies. Step 5 gives a new place to each value, so it writes many copies such as "b = a, c = b". If nothing else reads `b`, only "c = a" stays. A value that has an address does not change, because any pointer can read it. The start of the file explains the three steps.

`temporaries.rs` gives a register to the values that are needed only for a short time: made, then read in the same block, with no call between. A block is a list of instructions without a jump inside. These values are never in memory. The other ones, such as the variables that a loop changes, stay in the frame of the function.

`machine.rs` then changes each intermediate instruction to a few RISC-V instructions. This is the code of `Square::area` in `entry`:

```
101000016c:  addi  s2,sp,48       the address of the Square, for &self
1010000170:  ld    s3,0(s2)       self.0
1010000174:  ld    s4,0(s2)       self.0 again
1010000178:  mul   s2,s3,s4       the result
```

And this is the `+` of `total`:

```
1010000190:  add   a2,s2,s5       result of a.area() + result of b.area()
1010000194:  sd    a2,96(sp)      result of entry
```

The registers `s2` to `s11` are only for these values. `a0` to `a7` are for the work inside one intermediate instruction. No function saves the registers of the function that called it, so nothing stays in a register during a call.

A better compiler also keeps variables in registers for a whole function. rust2 does not: it must choose which ones, and save them around the calls. With the simple rule, you can check one block without reading the others.

`registers.rs` removes some of the reads from memory. It remembers which places of the frame are still in a register. The write to memory stays, so it is always correct to forget a register. rust2 forgets all of them after a call and at the target of a jump, and it forgets the places after a write with any other pointer than `sp`.

`machine.rs` makes each function two times. The first time, it does not know the distance of the jumps, so it uses the longest instructions. The second time, it knows them, and it uses one short instruction for a near target.

To see this code, use any RISC-V disassembler, for example the `objdump` of the GNU tools. The file has no list of sections, so you must give the place of the code by hand: it starts at byte 8192 of the file, and at the address `0x1010000000`.

```
dd if=area of=area.code bs=4096 skip=2 count=1
riscv64-linux-gnu-objdump -D -b binary -m riscv:rv64 --adjust-vma=0x1010000000 area.code
```

Some lines are `.insn`: this `objdump` command does not know the vector instructions. rust2 uses them to copy and compare memory. They are in RVA23. This small program contains them but does not run them. Larger programs do, so the commands always use `-cpu rva23s64`.

`elf.rs` writes the file. The program starts at `0x1000000000` and its code at `0x1010000000`. Other addresses are possible, with one condition. rust2 computes the constants of the program at their final addresses, in its own memory, so these addresses must be free in rust2 itself.

## A program with `std`

`std` is the full library: files, threads, `println!`, `HashMap`. To speak to Linux, it calls the functions of the C library, such as `write` or `malloc`. This chain has no C, so `runtime/` has these functions, written in Rust. rust2 connects a call to the function with the same name.

```sh
cat > hello.rs << 'END'
fn main() {
    let sum: u32 = std::thread::spawn(|| (1..=4).sum()).join().unwrap();
    println!("hello {sum}");
}
END
{
    cat options.txt
    sed "s#LIBRARY#$library#; s#REPOSITORY#$S#; s#PROGRAM#hello.rs#" "$S/runtime/std.txt"
} > hello.txt
timeout 60 qemu-riscv64 ./rust2 build hello.txt hello
qemu-riscv64 -cpu rva23s64 ./hello
```

It writes `hello 10`. `runtime/std.txt` lists the crates in the order that rust2 needs: a crate is after the ones that it uses. The crate `start` is the last one. Its function `entry` starts `std`, and `std` calls `main`.

Three functions of `runtime/` have no Rust code, because only an instruction can do their work. rust2 writes this instruction:

| Function | Work |
| --- | --- |
| `linux_call` | Ask Linux for something, with `ecall`. |
| `new_thread` | The same for a new thread. It starts with an empty stack, so the address of its first function is in a register. |
| `thread_pointer` | Read the register `tp`. Each thread has its own value there: the address of its data. |

`runtime/` only has the functions that the tests and `rustc` need. If one is missing, the program stops with the code 101 and writes the name of the function.

## A program with procedural macros

A procedural macro is a Rust function that reads tokens and gives other tokens. The compiler must run this function to continue its work. `serde` and `rustc` itself use many of them.

rust2 cannot run the code of the crate that it reads. So a crate of macros is built first, as a program:

```sh
cat > shapes.rs << 'END'
use proc_macro::{TokenStream, TokenTree};

#[proc_macro_derive(Name)]
pub fn derive_name(input: TokenStream) -> TokenStream {
    let mut words = input.into_iter().skip_while(|t| t.to_string() != "struct");
    let Some(TokenTree::Ident(name)) = words.nth(1) else { panic!("not a struct") };
    format!("impl {name} {{ const NAME: &'static str = \"{name}\"; }}").parse().unwrap()
}
END
{
    cat options.txt
    sed '/^crate runtime/,$d' "$S/runtime/std.txt" | sed "s#LIBRARY#$library#"
    sed "s#LIBRARY#$library#; s#REPOSITORY#$S#; s#PROGRAM#shapes.rs#" "$S/runtime/macros.txt"
} > shapes.txt
timeout 100 qemu-riscv64 ./rust2 build shapes.txt shapes
```

Then a line `macros name=program` gives this program to rust2. It takes the place of a crate:

```sh
cat > circle.rs << 'END'
#[derive(shapes::Name)]
struct Circle;

fn main() {
    println!("{}", Circle::NAME);
}
END
{
    cat options.txt
    echo "macros shapes=./shapes"
    sed "s#LIBRARY#$library#; s#REPOSITORY#$S#; s#PROGRAM#circle.rs#" "$S/runtime/std.txt" |
        sed '/^crate start/i use shapes'
} > circle.txt
timeout 100 qemu-riscv64 ./rust2 build circle.txt circle
qemu-riscv64 -cpu rva23s64 ./circle
```

It writes `Circle`. rust2 starts `shapes` itself, so Linux must know how to run a RISC-V program. On a computer that is not RISC-V, the package `qemu-user-binfmt` of Ubuntu does this.

`outside.rs` starts the program once, and keeps it until the end. For each call it sends the tokens and reads the result. Both sides use one socket, which is a link for bytes in both directions. The macros use the crate `proc_macro` of the Rust library, compiled from its source. This crate has a part that asks questions, such as "make a token", and it needs another part that answers. In `rustc` the compiler answers. Here `runtime/macros.rs` answers, in the same program as the macros. It only asks rust2 two things: to cut a text in tokens, and the place of a token in its file.

Each token that rust2 sends has a number. A macro that gives a token back also gives this number, so rust2 still knows where the token was in the source, and which variable it means.

Three things differ from `rustc`:

- `to_string()` writes `a :: b` where `rustc` writes `a::b`, if the text comes directly from the source.
- `Span::join` always gives `None`.
- If a macro panics, rust2 stops at the first one.

## How to read the source

The files of `rust2/` follow the path of a program:

1. Text to tree: `files`, `lexer`, `parser`, `operators`, `parse_paths`, `parse_types`, `parse_generics`, `items`, `function_items`, `type_items`, `values`, `patterns`, `statements`, `block_values`, `tree`.
2. Macros and names: `expand`, `collect_items`, `module_files`, `expand_values`, `macro_operands`, `rules`, `macro_parts`, `match_rules`, `copy_rules`, `new_tokens`, `builtin`, `attributes`, `derive`, `derive_impls`, `outside`, `macro_programs`, `sent_tokens`, `macro_answers`, `macro_crates`, `definitions`, `find_names`, `imports`, `resolve`, `visible_names`, `resolve_patterns`, `format_names`.
3. Types: `types`, `written_types`, `generics`, `trait_names`, `dyn_types`, `type_constants`, `variables`, `same_types`, `infer`, `infer_values`, `infer_assign`, `infer_literals`, `infer_blocks`, `infer_branches`, `infer_operators`, `infer_fields`, `infer_calls`, `infer_closures`, `infer_paths`, `infer_methods`, `find_members`, `infer_patterns`, `captures`, `captured_places`. These use `core_items`, `members`, `tree_types`, `waits`, `type_changes`, `wanted_signatures`, `type_errors`, `item_variables`, `struct_fields`. For the size of each type: `layout`, `repr`, `field_order`, `enum_layout`. For the traits: `traits`, `conditions`, `facts`, `impls`, `special_impls`, `bounds`, `compiler_traits`, `projections`, `signatures`, `hidden_types`.
4. Intermediate code: `lower`, then the files `lower_*` for each kind of value. `lower_places` finds where a value is, and `lower_calls` makes the calls with `called_function`, `arguments` and `call_location`. `scopes`, `moved_values`, `extended_life` and `drops` are for the end of the values. `final_types`, `fields`, `shared_values`, `tables`, `format`, `dynamic_size` and the files `intrinsic*` help them. `code` lists the instructions, and `interpreter` runs them with `numbers`.
5. RISC-V program: `inline`, `shorten`, `temporaries`, `machine` and the files `machine_*`, `registers`, `riscv`, `elf`.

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

## What rust2 does not do

- It does not check borrows and lifetimes. It expects a program that `rustc` accepts. A wrong program can be compiled without an error.
- It does not support `asm!`, `async`, and the recovery after a panic.
- It does not check that a program asks for the unstable parts of the language that it uses. For example, `[first, ..]` is accepted for a `Vec` without `#![feature(deref_patterns)]`.
- A number that is too large does not stop the program: `255u8 + 1` gives 0, like in `rustc` with `-C overflow-checks=off`.
- It ignores `impl !Send for X`. It then finds that `Rc<u8>` is `Send`, and can choose a method that `rustc` does not choose.
- It does not make code as fast as `rustc` does. It only has the simple optimizations of step 6.
- With `type X = impl Trait`, the function that gives the real type must use the same names for its type parameters as `X`.
- With `impl X<{ length }>`, rust2 only computes simple lengths, such as `2 + 2` or `size_of::<u32>()`. For another one, it stops with an error.
- If a `match` has an arm that can never be used, and the arm takes a part of an array, the items of the array can be dropped in another order than with `rustc`. `rustc` gives a warning for such an arm.
