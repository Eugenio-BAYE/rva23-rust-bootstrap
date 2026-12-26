#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compare rust2 with rustc on the crates of the standard library for RVA23:
# the source after the macros, what each name means, the types of the functions,
# or the types of all the values and patterns.
# With programs, it compares the results of the programs in tests/programs.
# Usage: tests/library.sh macros|names|types|values rust2 [crate...]
#        tests/library.sh programs rust2 [program...]
# tests/crates.txt has on each line: name edition file features crates. The
# file is in the library of rustc, or in the repository if it starts with ./

what=$1
rust2=$(realpath "$2")
shift 2
root=$(cd "$(dirname "$0")/.." && pwd)
library=$(rustc --print sysroot)/lib/rustlib/src/rust/library
work=$(mktemp -d)
list=$work/list
sed "s# \./# $root/#; t; s# \([^ ]*/\)# $library/\1#" "$root/tests/crates.txt" > "$list"
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 1
ulimit -c 0
export RUSTC_BOOTSTRAP=1 STD_ENV_ARCH=riscv64
target="--target riscv64a23-unknown-linux-gnu"
[ $# -gt 0 ] || set -- $(cut -d' ' -f1 "$list")

# Description of the program up to a crate, for rust2
describe() {
    rustc $target --print cfg | sed 's/"//g; s/^/option /'
    while read -r name edition path features uses; do
        echo "crate $name $edition $(echo $path)"
        [ "$features" = - ] || for f in ${features//,/ }; do
            case $f in @*) echo "option ${f#@}";; *) echo "option feature=$f";; esac
        done
        [ "$uses" = - ] || for u in ${uses//,/ }; do echo "use $u"; done
        echo "env STD_ENV_ARCH=riscv64"
        [ "$name" != "$1" ] || break
    done < "$list"
}

# Command of rustc for a crate, and its metadata for the next crates
prepare() {
    local arguments=()
    [ "$4" = - ] || for f in ${4//,/ }; do
        case $f in @*) arguments+=(--cfg "${f#@}");; *) arguments+=(--cfg "feature=\"$f\"");; esac
    done
    [ "$5" = - ] || for u in ${5//,/ }; do arguments+=(--extern "${u%=*}=lib${u#*=}.rmeta"); done
    local command=(rustc $target --edition "$2" --crate-type rlib --crate-name "$1" -L . $3 --cap-lints allow -Z force-unstable-if-unmarked "${arguments[@]}")
    printf '%q ' "${command[@]}" > "$1.command"
    [ "$1" = "$last" ] || "${command[@]}" --emit=metadata -o "lib$1.rmeta" 2> /dev/null
}

# What rustc has after a step of its work
reference() {
    bash -c "$(cat "$1.command") -Z unpretty=$2" 2> "$1.errors"
}

compare_macros() {
    local edition count allowed=0
    edition=$(grep "^$1 " "$list" | cut -d' ' -f2)
    # Only rustc writes the types of pattern_type!() like "u8 is const 1..", so
    # they are replaced. The comments have such words too
    reference "$1" expanded | sed -E 's#(\*(const|mut) )?\b[TU] is !null#m!()#g; /^ *\/\//d; s/(char|[ui](8|16|32|64|128|size)) is (\.\.const|const|!null)[^;>),]*/m!()/' > "$1.rs"
    timeout 60 qemu-riscv64 "$rust2" expand "$1.txt" > "$1.found"
    timeout 60 qemu-riscv64 "$rust2" shape "$edition" "$1.rs" > "$1.expected"
    # rustc adds a function for alloc_error_handler in std
    [ "$1" = std ] && allowed=39
    count=$(diff "$1.found" "$1.expected" | grep -c '^[<>]')
    if [ "$count" -gt "$allowed" ] || [ ! -s "$1.expected" ]; then
        echo "WRONG $1: $count lines"
        diff "$1.found" "$1.expected" | head -5
        return 1
    fi
    echo "same $1: $(wc -l < "$1.expected") parts"
}

# With the step of rustc to compare with
compare_trees() {
    local result=0
    timeout 60 qemu-riscv64 "$rust2" "$what" "$1.txt" > "$1.found" || result=1
    reference "$1" "$2" | ./compare "$1.found" > "$1.result" || result=1
    head -5 "$1.result" | grep -v 'the same,'
    echo "$1: $(tail -1 "$1.result")"
    return $result
}

compare_names() { compare_trees "$1" hir-tree; }
compare_types() { compare_trees "$1" thir-tree; }
compare_values() { compare_trees "$1" thir-tree; }

# Result of the function test of a program
run_program() {
    local file=$root/tests/programs/$1.rs last=core
    ! grep -q '^extern crate alloc' "$file" || last=alloc
    { describe $last; echo "crate program 2021 $file"; echo "use core"; [ $last = core ] || echo "use alloc"; } > "$1.txt"
    { grep -v '^#!\[no_std\]' "$file"; echo 'fn main() { println!("{}", test()); }'; } > "$1.rs"
    rustc -A warnings --edition 2021 -C overflow-checks=off -o "$1.rustc" "$1.rs" && "./$1.rustc" > "$1.expected" || return 1
    timeout 60 qemu-riscv64 "$rust2" run "$1.txt" > "$1.found" 2>&1
    cmp -s "$1.found" "$1.expected" && echo "same $1" || { echo "WRONG $1: $(tail -c 300 "$1.found")"; return 1; }
}

if [ "$what" = programs ]; then
    [ -f "$root/tests/programs/$1.rs" ] || set -- $(cd "$root/tests/programs" && ls | sed 's/\.rs$//')
    export -f run_program describe
    export root rust2 list target
    printf '%s\n' "$@" | xargs -P 8 -I{} bash -c 'run_program {}'
    exit
fi

[ "$what" = macros ] || rustc -O --edition 2024 -o compare "$root/tests/${what/values/types}.rs" || exit 1
last=$(cut -d' ' -f1 "$list" | grep -xF "$(printf '%s\n' "$@")" | tail -1)
while read -r name edition path features uses; do
    prepare "$name" "$edition" "$path" "$features" "$uses"
    describe "$name" > "$name.txt"
    [ "$name" != "$last" ] || break
done < "$list"
result=0
jobs=()
for name; do
    "compare_$what" "$name" & jobs+=($!)
done
for job in "${jobs[@]}"; do wait "$job" || result=1; done
exit $result
