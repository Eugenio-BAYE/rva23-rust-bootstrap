#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# Run the chain on a RISC-V computer with RVA23, without qemu and without rustc.
# It writes the time of each step.
# Usage: tests/hardware.sh [directory of the library in the sources of Rust]
# Without the directory, it downloads the sources: it needs curl, sha256sum, tar and xz.

rust_source=rust-src-1.100.0
rust_source_sum=107afa7819b500c573b21a160b08f1a20bc2dfd99550717e1ffbbdb09da7ec6e

root=$(cd "$(dirname "$0")/.." && pwd)
library=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 1
ulimit -c 0
failures=0

check() { # check "text" command...
    local text=$1 start=$EPOCHREALTIME end
    shift
    if timeout 600 "$@"; then
        end=$EPOCHREALTIME
        echo "ok    $text: $(((${end/[.,]/} - ${start/[.,]/}) / 1000)) ms"
    else
        echo "WRONG $text"
        failures=$((failures + 1))
    fi
}

echo "== Computer"
uname -srm
grep -m1 '^isa' /proc/cpuinfo

echo "== Chain from seed"
check "seed makes seed" "$root/seed" seed "$root/seed.hex"
check "seed makes asm" ./seed asm "$root/asm.hex"
check "asm makes rust0" ./asm rust0 "$root/riscv.txt" "$root/elf.txt" "$root/rust0.txt"
for tool in seed asm rust0; do
    check "$tool is the file of the repository" cmp $tool "$root/$tool"
done
check "rust0 compiles rust1" ./rust0 "$root/rust1.rs" rust1.txt
check "asm makes rust1" ./asm rust1_a "$root/riscv.txt" "$root/elf.txt" rust1.txt
check "rust1 compiles itself" ./rust1_a "$root/rust1.rs" rust1
check "rust1 compiles itself again" ./rust1 "$root/rust1.rs" rust1_again
check "the two files are the same" cmp rust1 rust1_again
check "rust1 compiles join" ./rust1 "$root/join.rs" join
# The list of the files is in the documentation
IFS=, read -ra files < <(grep -oE '\{memory,[^}]*\}' "$root/docs/rust2.md" | tr -d '{}')
files=("${files[@]/#/$root/rust2/}")
check "join puts the files of rust2 together" ./join rust2.rs "${files[@]/%/.rs}"
check "rust1 compiles rust2" ./rust1 rust2.rs rust2

echo "== rust1: programs with a known result"
programs=0
while read -r want line; do
    printf '%s' "$line" > right.rs
    rm -f right
    # A refusal of rust1 has the exit code 1, which is also the result of some programs
    { ./rust1 right.rs right && timeout 10 ./right; } 2> /dev/null
    got=$?
    [ -e right ] || got=refused
    [ $got = "$want" ] || { echo "WRONG $got, not $want: $line"; failures=$((failures + 1)); }
    programs=$((programs + 1))
done < "$root/tests/results.txt"
echo "$programs programs"

if [ -z "$library" ]; then
    echo "== Sources of Rust"
    curl -sSfO "https://static.rust-lang.org/dist/$rust_source.tar.xz" || exit 1
    echo "$rust_source_sum  $rust_source.tar.xz" | sha256sum -c || exit 1
    tar xf "$rust_source.tar.xz" || exit 1
    library=$work/$rust_source/rust-src/lib/rustlib/src/rust/library
fi

# The parts of a description that rust2 reads: see docs/rust2.md
options() { grep '^option ' "$root/docs/rust2.md"; }
fill() { sed "s#LIBRARY#$library#; s#REPOSITORY#$root#; s#PROGRAM#$1#" "$root/runtime/std.txt"; }
# core, compiler_builtins and alloc are the first crates of the list. The programs of the tests
# also calculate with f16 and f128, and compiler_builtins has these functions only with two options
library_without_std() {
    fill | sed '/^crate rustc_std_workspace_core/,$d; s/^option feature=mem$/&\noption f16_enabled\noption f128_enabled/'
}

echo "== rust2 compiles itself"
{ echo '#![no_std]'; cat rust2.rs "$root/tests/self.rs"; } > self.rs
{
    options
    library_without_std
    printf '%s\n' "crate program 2021 self.rs" "use core" "use compiler_builtins"
} > self.txt
check "rust2 made by rust1 compiles rust2" ./rust2 build self.txt first
# At other addresses, because a program is never at the place of the one that makes it
check "the same, at other addresses" ./rust2 build self.txt second second
check "rust2 made by rust2 compiles rust2" ./first build self.txt third
check "the two files are the same" cmp second third

echo "== rust2: the processor and the interpreter give the same results"
{
    names=$(cd "$root/tests/programs" && ls | sed 's/\.rs$//')
    echo '#![no_std]'
    grep -h '^#!\[feature' "$root"/tests/programs/*.rs
    for name in $names; do echo "#[path = \"$root/tests/programs/$name.rs\"] mod program_$name;"; done
    echo 'const PROGRAMS: &[(&str, fn() -> u64)] = &['
    for name in $names; do echo "(\"$name\", program_$name::test),"; done
    echo '];'
    cat "$root/tests/entry.rs"
} > all.rs
{
    options
    library_without_std
    printf '%s\n' "crate program 2021 all.rs" "use core" "use compiler_builtins" "use alloc"
} > all.txt
check "rust2 compiles the programs" ./rust2 build all.txt all
check "the processor runs them" sh -c './all > results'
check "the interpreter runs them" sh -c './rust2 run all.txt > interpreter_result'
# The interpreter gives one number for all the results: see the end of tests/entry.rs
all_results=0
while read -r _ result; do all_results=$((all_results * 1000003 + result)); done < results
printf '%u\n' "$all_results" > processor_result
check "the results of the $(wc -l < results) programs are the same" cmp processor_result interpreter_result

echo "== A program with std and threads"
cat > threads.rs << 'END'
use std::sync::{Mutex, atomic::{AtomicU64, Ordering::Relaxed}};

fn main() {
    let (count, sum) = (AtomicU64::new(0), Mutex::new(0u64));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for number in 0..100_000 {
                    count.fetch_add(1, Relaxed);
                    *sum.lock().unwrap() += number;
                }
            });
        }
    });
    println!("{} {}", count.into_inner(), sum.into_inner().unwrap());
}
END
{ options; fill threads.rs; } > threads.txt
check "rust2 compiles it" ./rust2 build threads.txt threads
check "8 threads run" sh -c './threads > threads_result'
# A wrong start of the program only stops some of the runs
check "50 more runs" sh -c 'for run in $(seq 50); do ./threads > more_result && cmp more_result threads_result || exit 1; done'
# 8 times 100,000, and 8 times the sum of the numbers below 100,000
echo "800000 39999600000" > threads_expected
check "the result is right" cmp threads_result threads_expected

if [ $failures = 0 ]; then echo "ALL OK"; else echo "$failures WRONG"; exit 1; fi
