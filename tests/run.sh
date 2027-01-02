#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# Test the whole chain. Needs qemu-riscv64, and rustc as a reference.
# Usage: tests/run.sh [part] [number of random programs] [first]
# Without a part, it runs all of them. Each part starts with the chain from seed:
#   rust1     rust1 on wrong programs, known results and random programs
#   programs  programs made by rust2 and by rustc give the same results
#   std       the same for programs with std, for procedural macros, and for the linker
#   library   rust2 and rustc agree on the sources of core and alloc, and rust2 builds itself

part=all
case $1 in rust1 | programs | std | library) part=$1; shift;; esac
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

is_wanted() { [ "$part" = all ] || [ "$part" = "$1" ]; }

echo "== Chain from seed"
small "$root/seed" seed "$root/seed.hex"
small ./seed asm "$root/asm.hex"
small ./asm rust0 "$root/riscv.txt" "$root/elf.txt" "$root/rust0.txt"
for tool in seed asm rust0; do
    check "$tool is the file of the repository" cmp -s $tool "$root/$tool"
done

# rust0 only keeps the number hash = hash * 129 + c of a name
find_same_numbers() { python3 -I - "$root" > same_numbers <<'END'
import re, sys
words = {}
for word in re.findall(r"\w+", open(sys.argv[1] + "/rust1.rs").read()):
    number = 0
    for c in word.encode():
        number = (number * 129 + c) % 2**64
    if words.setdefault(number, word) != word:
        print(word, words[number])
END
}
has_no_same_numbers() { find_same_numbers && [ ! -s same_numbers ]; }
check "all the names of rust1 have different numbers for rust0" has_no_same_numbers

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
check "rust0 compiles rust1" small ./rust0 "$root/rust1.rs" rust1.txt
small ./asm rust1_a "$root/riscv.txt" "$root/elf.txt" rust1.txt
run ./rust1_a "$root/rust1.rs" rust1
reference "$root/rust1.rs" rust1_host "$arguments"
./rust1_host "$root/rust1.rs" rust1_b
check "rust1 made by rust0 and rust1 made by rustc make the same file" cmp -s rust1 rust1_b
run ./rust1 "$root/rust1.rs" rust1_c
run ./rust1 "$root/join.rs" join
check "rust1 compiles itself to the same file" cmp -s rust1 rust1_c

test_rust1() {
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
        # A refusal of rust1 has the exit code 1, which is also the result of some programs
        { run ./rust1 right.rs right && run ./right; } 2> /dev/null
        got=$?
        [ -e right ] || got=refused
        [ $got = "$want" ] || { echo "WRONG $got, not $want: $line"; failures=$((failures + 1)); }
    done < "$root/tests/results.txt"
    echo "$(wc -l < "$root/tests/results.txt") programs"

    # A call goes further than the 1 MiB that jal can reach
    {
        echo 'fn entry() -> u64 { last() }'
        for i in $(seq 40); do
            echo "fn f$i() { let mut x = 1u64;"
            for i in {1..600}; do echo 'x = x * 3 + 1;'; done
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
}

build_rust2() {
    echo "== rust2"
    # The list of the files is in the documentation
    local files
    IFS=, read -ra files < <(grep -oE '\{memory,[^}]*\}' "$root/docs/rust2.md" | tr -d '{}')
    files=("${files[@]/#/$root/rust2/}")
    run ./join rust2.rs "${files[@]/%/.rs}"
    # This takes 5 seconds on a recent computer, and more than 10 on a slow one
    check "rust1 compiles rust2" timeout 60 qemu-riscv64 ./rust1 rust2.rs rust2
}

# Both programs must also succeed: two empty results are the same
same_output() {
    run ./rust2 "$@" > output.rust2 && ./rust2_host "$@" > output.host && cmp -s output.rust2 output.host
}

test_syntax() {
    reference rust2.rs rust2_host "$arguments"
    check "rust2 made by rustc finds the same tokens" same_output tokens rust2.rs "$root/rust1.rs"
    check "rust2 made by rustc finds the same tree" same_output tree 2021 rust2.rs "$root/rust1.rs"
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
}

core=$(rustc --print sysroot)/lib/rustlib/src/rust/library/core
library() { "$root/tests/library.sh" "$1" rust2 "${@:2}" > "$1.log" 2>&1; }

test_same_syntax() {
    check "same tokens as rustc in the sources of core and alloc" "$root/tests/lexer.sh" rust2 "$core" "$core/../alloc" "$root/tests/rare_tokens.rs"
    check "same trees as rustc in the sources of core and alloc" "$root/tests/trees.sh" rust2 "$core" "$core/../alloc" "$root/tests/rare_syntax.rs"
    sed -n '/^option /p' "$root/docs/rust2.md" > options
    RUSTC_BOOTSTRAP=1 rustc --target riscv64a23-unknown-linux-gnu --print cfg | sed 's/"//g; s/^/option /' | grep -vE '(debug_assertions|ub_checks|overflow_checks|target_thread_local)$' > options.rustc
    check "same options as rustc in the documentation" cmp options options.rustc
}

# The checks of a part run at the same time, because rustc needs some seconds for each. The
# parts do not: together they need more than 12 GB of memory, and each program becomes too slow
test_programs() {
    library programs & programs=$!
    library random "$first" "$count" & random=$!
    library refused & refused=$!
    EDITION=2024 "$root/tests/library.sh" programs rust2 temporaries unfinished once assignments > new_edition.log 2>&1 & new_edition=$!
    check "same results as rustc for the programs" wait $programs
    check "same results as rustc for the programs of the edition 2024" wait $new_edition
    check "same results as rustc for $count random programs" wait $random
    check "rust2 refuses the programs that it cannot make" wait $refused
    cat programs.log new_edition.log random.log refused.log
}

test_std() {
    library std & std=$!
    library outside & outside=$!
    library linker & linker=$!
    check "same results as rustc for the programs with std" wait $std
    check "same results as rustc for a program with procedural macros" wait $outside
    check "same result as the linker of rustc" wait $linker
    cat std.log outside.log linker.log
}

test_library() {
    library self & self=$!
    library macros alloc core & macros=$!
    library names alloc core rare_names & names=$!
    library types alloc core & types=$!
    library values alloc core & values=$!
    check "same macros as rustc in core and alloc" wait $macros
    check "same meaning of names as rustc in core, in alloc and in rare cases" wait $names
    check "same types of functions as rustc in core and alloc" wait $types
    check "same types of values as rustc in core and alloc" wait $values
    check "rust2 builds itself for RVA23, then again to the same file" wait $self
    cat self.log macros.log names.log types.log values.log
}

if is_wanted rust1; then test_rust1; fi
if [ "$part" != rust1 ]; then
    build_rust2
    if is_wanted library; then test_syntax; fi
    if [ -d "$core" ]; then
        if is_wanted library; then test_same_syntax; fi
        if is_wanted programs; then test_programs; fi
        if is_wanted std; then test_std; fi
        if is_wanted library; then test_library; fi
    elif [ "$part" = all ]; then
        echo "      no sources of core here, rust2 is not compared with rustc"
    else
        check "the sources of core are here (rustup component add rust-src)" false
    fi
fi

if [ $failures = 0 ]; then echo "ALL OK"; else echo "$failures WRONG"; exit 1; fi
