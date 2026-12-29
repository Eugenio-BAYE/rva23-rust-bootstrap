#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Test the whole chain. Usage: tests/run.sh [number of random programs] [first]
# Needs qemu-riscv64, and rustc as a reference.

count=${1:-200}
first=${2:-1}
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 1
ulimit -f 100000 # no file above 100 MB
ulimit -c 0
failures=0

small() { timeout 60 qemu-riscv64 -cpu rv64i,c=true "$@"; } # only RV64I + C
run() { timeout 10 qemu-riscv64 "$@"; }

check() { # check "text" command...
    local text=$1
    shift
    if "$@"; then echo "ok    $text"; else echo "WRONG $text"; failures=$((failures + 1)); fi
}

echo "== Chain from hex0"
small "$root/hex0_riscv64c" "$root/hex0_riscv64c.hex0" hex0
small ./hex0 "$root/hex1_riscv64c.hex0" hex1
small ./hex1 "$root/hex2_riscv64c.hex1" hex2
small ./hex2 "$root/catm_riscv64c.hex2" catm
small ./hex2 "$root/M0_riscv64c.hex2" M0
small ./catm rust0.M1 "$root/riscv64c_defs.M1" "$root/rust0_riscv64c.M1"
small ./M0 rust0.M1 rust0.x
small ./catm rust0.hex2 "$root/elf_riscv64c.hex2" rust0.x
small ./hex2 rust0.hex2 rust0
for tool in hex0 hex1 hex2 catm M0 rust0; do
    check "$tool is the file of the repository" cmp -s $tool "$root/${tool}_riscv64c"
done

# hex2, M0 and rust0 only keep the number hash = hash * 129 + c of a name
python3 -I - "$root" > same_numbers <<'END'
import glob, re, sys
words = {}
for path in glob.glob(sys.argv[1] + "/*.hex*") + glob.glob(sys.argv[1] + "/*.M1") + [sys.argv[1] + "/rust1.rs"]:
    text = open(path).read()
    # With and without the prefix of a reference, such as @ or :
    for word in text.split() + re.findall(r"\w+", text):
        number = 0
        for c in word.encode():
            number = (number * 129 + c) % 2**64
        if words.setdefault(number, word) != word:
            print(word, words[number])
END
check "all the names of the first tools have different numbers" [ ! -s same_numbers ]

# reference source output: compile a program for rust1 with rustc
reference() {
    { echo '#![allow(warnings, arithmetic_overflow)]'; cat "$1" "$root/tests/host.rs"; echo "$3"; } > "$2.host.rs"
    rustc --crate-name reference --edition 2021 -C overflow-checks=off -C debuginfo=0 -o "$2" "$2.host.rs"
}
arguments='fn main() {
    let mut a: Vec<*mut u8> = std::env::args().map(|x| (x + "\0").leak().as_mut_ptr()).collect();
    let n = a.len() as u64;
    a.push(std::ptr::null_mut());
    std::process::exit(unsafe { entry(n, a.as_mut_ptr()) } as i32)
}'
echo "== rust1"
check "rust0 compiles rust1" small ./rust0 "$root/rust1.rs" rust1.M1
small ./M0 rust1.M1 rust1.x
small ./catm rust1.hex2 "$root/elf_riscv64c.hex2" rust1.x
small ./hex2 rust1.hex2 rust1_a
# Slow with qemu, because rust0 puts variables and code in the same pages. The
# other tests use the rust1 made by rustc, and both are compared at the end
timeout 300 qemu-riscv64 ./rust1_a "$root/rust1.rs" rust1_b &
slow=$!
reference "$root/rust1.rs" rust1_host "$arguments"
./rust1_host "$root/rust1.rs" rust1
run ./rust1 "$root/rust1.rs" rust1_c
check "rust1 compiles itself to the same file" cmp -s rust1 rust1_c

echo "== Wrong programs"
while IFS= read -r line; do
    printf '%s' "$line" > wrong.rs
    run ./rust1 wrong.rs wrong 2> /dev/null
    [ $? = 1 ] || { echo "WRONG accepted: $line"; failures=$((failures + 1)); }
done < "$root/tests/errors.txt"
echo "$(wc -l < "$root/tests/errors.txt") programs"

echo "== Programs with a known result"
while read -r want line; do
    printf '%s' "$line" > right.rs
    rm -f right
    { run ./rust1 right.rs right && run ./right; } 2> /dev/null
    got=$?
    [ $got = "$want" ] || { echo "WRONG $got, not $want: $line"; failures=$((failures + 1)); }
done < "$root/tests/results.txt"
echo "$(wc -l < "$root/tests/results.txt") programs"

# A call goes further than the 1 MiB that jal can reach
{
    echo 'fn entry() -> u64 { last() }'
    for i in $(seq 40); do
        echo "fn f$i() { let mut x = 1u64;"
        yes 'x = x * 3 + 1;' | head -600
        echo '}'
    done
    echo 'fn last() -> u64 { 42 }'
} > large.rs
run ./rust1 large.rs large
run ./large
[ $? = 42 ] || { echo "WRONG call to a function that is far"; failures=$((failures + 1)); }

echo "== $count random programs"
run ./rust1 "$root/tests/generate.rs" generate
one() {
    run ./generate "$1" > "$1.rs" || { echo "WRONG $1: generate"; return; }
    run ./rust1 "$1.rs" "$1.out" 2> "$1.err" || { echo "WRONG $1: rust1: $(cat "$1.err")"; return; }
    reference "$1.rs" "$1.ref" 'fn main() { unsafe { entry(); } }' 2> "$1.err" || { echo "WRONG $1: rustc: $(grep -m1 -A6 ^error "$1.err")"; return; }
    run "./$1.out" > "$1.a"
    "./$1.ref" > "$1.b"
    if [ "$(stat -c %s "$1.b")" = 8 ] && cmp -s "$1.a" "$1.b"; then echo "ok $1"; else echo "WRONG $1: different result"; fi
    rm -f "$1".*
}
export -f one run reference
export root
seq "$first" $((first + count - 1)) | xargs -P "$(nproc)" -I{} bash -c 'one {}' > results
grep WRONG results | head -20
good=$(grep -c '^ok' results)
echo "$good of $count give the same result as rustc"
failures=$((failures + count - good))

echo "== rust2"
cat "$root"/rust2/{memory,names,keywords,lexer,literal,tree,parser,values,items,crates,definitions,rules,builtin,derive,expand,outside,resolve,types,traits,infer,infer_values,infer_calls,infer_patterns,captures,layout,code,wide,float,lower,lower_places,lower_values,lower_patterns,lower_calls,drops,tables,format,intrinsics,riscv,inline,shorten,machine,elf,dump,main}.rs > rust2.rs
check "rust1 compiles rust2" run ./rust1 rust2.rs rust2
reference rust2.rs rust2_host "$arguments"
check "rust2 made by rustc finds the same tokens" cmp -s <(run ./rust2 tokens rust2.rs "$root/rust1.rs") <(./rust2_host tokens rust2.rs "$root/rust1.rs")
check "rust2 made by rustc finds the same tree" cmp -s <(run ./rust2 tree 2021 rust2.rs "$root/rust1.rs") <(./rust2_host tree 2021 rust2.rs "$root/rust1.rs")
while IFS= read -r line; do
    printf '%s' "$line" > wrong.rs
    run ./rust2 tree 2021 wrong.rs > /dev/null 2>&1
    [ $? = 1 ] || { echo "WRONG accepted: $line"; failures=$((failures + 1)); }
done <<'END'
fn f() { (1, 2 }
fn f() { 1
}
"abc
"abc\
'\n
b'a
r#"abc"
br##"abc"#
/* a /* b */
'1
fn \ f
`a`
fn f( { }
fn f() { let a = ; }
fn f() { a b }
fn f() { a + }
fn f() { if a b }
fn f() { match a { b c } }
fn f() { match a { b => c d => e } }
fn f() { a.; }
fn f() { let = 1; }
fn f() { let a = 1 }
fn if() { }
fn f(a) { }
struct S { a }
struct S(u8)
enum E { A B }
impl { }
use a::;
const A = 1;
a
trait T { a }
fn f() -> { }
fn f<T(a: T) { }
END
check "same bytes as LLVM for the instructions of rustc/assembler.rs" "$root/tests/assembler.sh"
core=$(rustc --print sysroot)/lib/rustlib/src/rust/library/core
if [ -d "$core" ]; then
    check "same tokens as rustc in the sources of core and alloc" "$root/tests/lexer.sh" rust2 "$core" "$core/../alloc" "$root/tests/rare_tokens.rs"
    check "same trees as rustc in the sources of core and alloc" "$root/tests/trees.sh" rust2 "$core" "$core/../alloc" "$root/tests/rare_syntax.rs"
    sed -n '/^option /p' "$root/docs/rust2.md" > options
    RUSTC_BOOTSTRAP=1 rustc --target riscv64a23-unknown-linux-gnu --print cfg | sed 's/"//g; s/^/option /' | grep -vE '(debug_assertions|ub_checks|overflow_checks|target_thread_local)$' > options.rustc
    check "same options as rustc in the documentation" cmp options options.rustc
    # At the same time, because rustc needs some seconds for each
    library() { "$root/tests/library.sh" "$1" rust2 "${@:2}" > "$1.log" 2>&1; }
    library programs & programs=$!
    library random "$first" "$count" & random=$!
    EDITION=2024 "$root/tests/library.sh" programs rust2 temporaries unfinished once assignments > new_edition.log 2>&1 & new_edition=$!
    library self & self=$!
    library std & std=$!
    library outside & outside=$!
    library linker & linker=$!
    library macros alloc core & macros=$!
    library names alloc core rare_names & names=$!
    library types alloc core & types=$!
    library values alloc core & values=$!
    check "same macros as rustc in core and alloc" wait $macros
    check "same meaning of names as rustc in core, in alloc and in rare cases" wait $names
    check "same types of functions as rustc in core and alloc" wait $types
    check "same types of values as rustc in core and alloc" wait $values
    check "same results as rustc for the programs" wait $programs
    check "same results as rustc for the programs with std" wait $std
    check "same results as rustc for a program with procedural macros" wait $outside
    check "same result as the linker of rustc" wait $linker
    check "same results as rustc for the programs of the edition 2024" wait $new_edition
    check "same results as rustc for $count random programs" wait $random
    check "rust2 builds itself for RVA23, then again to the same file" wait $self
    cat programs.log std.log outside.log linker.log new_edition.log random.log self.log macros.log names.log types.log values.log
else
    echo "      no sources of core here, rust2 is not compared with rustc"
fi

echo "== rust1 made by rust0"
wait $slow
check "same file as the rust1 of the tests above" cmp -s rust1 rust1_b

if [ $failures = 0 ]; then echo "ALL OK"; else echo "$failures WRONG"; exit 1; fi
