#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compare the macros of rust2 with the ones of rustc, on the crates of the
# standard library for RVA23.
# Usage: tests/expand.sh rust2 [crate...]
# tests/crates.txt has on each line: name edition file features crates

rust2=$(realpath "$1")
shift
root=$(cd "$(dirname "$0")/.." && pwd)
library=$(rustc --print sysroot)/lib/rustlib/src/rust/library
list=$root/tests/crates.txt
work=$(mktemp -d)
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
        echo "crate $name $edition $(echo $library/$path)"
        [ "$features" = - ] || for f in ${features//,/ }; do
            case $f in @*) echo "option ${f#@}";; *) echo "option feature=$f";; esac
        done
        [ "$uses" = - ] || for u in ${uses//,/ }; do echo "use $u"; done
        echo "env STD_ENV_ARCH=riscv64"
        [ "$name" != "$1" ] || break
    done < "$list"
}

# What rustc has after the macros. The next crates need its metadata
reference() {
    local arguments=()
    [ "$4" = - ] || for f in ${4//,/ }; do
        case $f in @*) arguments+=(--cfg "${f#@}");; *) arguments+=(--cfg "feature=\"$f\"");; esac
    done
    [ "$5" = - ] || for u in ${5//,/ }; do arguments+=(--extern "${u%=*}=lib${u#*=}.rmeta"); done
    local command=(rustc $target --edition "$2" --crate-type rlib --crate-name "$1" -L . $library/$3 --cap-lints allow -Z force-unstable-if-unmarked "${arguments[@]}")
    [ "$1" = "$last" ] || "${command[@]}" --emit=metadata -o "lib$1.rmeta" 2> /dev/null
    # Only rustc writes the types of pattern_type!() like "u8 is const 1..", so
    # they are replaced. The comments have such words too
    "${command[@]}" -Z unpretty=expanded 2> /dev/null | sed -E 's#(\*(const|mut) )?\b[TU] is !null#m!()#g; /^ *\/\//d; s/(char|[ui](8|16|32|64|128|size)) is (\.\.const|const|!null)[^;>),]*/m!()/' > "$1.rs"
}

compare() {
    local edition
    edition=$(grep "^$1 " "$list" | cut -d' ' -f2)
    describe "$1" > "$1.txt"
    timeout 60 qemu-riscv64 "$rust2" expand "$1.txt" > "$1.found"
    timeout 60 qemu-riscv64 "$rust2" shape "$edition" "$1.rs" > "$1.expected"
    # rustc adds a function for alloc_error_handler in std
    local allowed=0
    [ "$1" = std ] && allowed=39
    local count
    count=$(diff "$1.found" "$1.expected" | grep -c '^[<>]')
    if [ "$count" -gt "$allowed" ] || [ ! -s "$1.expected" ]; then
        echo "WRONG $1: $count lines"
        diff "$1.found" "$1.expected" | head -5
        return 1
    fi
    echo "same $1: $(wc -l < "$1.expected") parts"
}

last=${!#}
while read -r name edition path features uses; do
    reference "$name" "$edition" "$path" "$features" "$uses"
    [ "$name" != "$last" ] || break
done < "$list"
result=0
jobs=()
for name; do
    compare "$name" & jobs+=($!)
done
for job in "${jobs[@]}"; do wait "$job" || result=1; done
exit $result
