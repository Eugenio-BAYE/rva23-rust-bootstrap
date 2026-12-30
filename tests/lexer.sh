#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compare the lexer of rust2 with the one of rustc on real sources.
# Usage: tests/lexer.sh rust2 directory...
# Files that rustc refuses, or with \r, are only read by rust2.

# Without a directory, find would read everything here
[ $# -ge 2 ] || { echo "Usage: tests/lexer.sh rust2 directory..." >&2; exit 1; }

rust2=$(realpath "$1")
shift
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
find "$@" -name '*.rs' -type f -print0 | xargs -0 realpath | sort > "$work/files"
cd "$work" || exit 1
ulimit -f 1000000 2> /dev/null # can already be lower
ulimit -c 0
RUSTC_BOOTSTRAP=1 rustc --edition 2021 -C prefer-dynamic --crate-type proc-macro --crate-name tokens "$root/tests/tokens.rs" || exit 1

# reference name edition number file...: add the results to name.reference
reference() {
    local name=$1 edition=$2
    shift 2
    while [ $# -gt 0 ]; do
        printf 'tokens::write!{ %s @\n' "$1"
        cat "$2"
        printf '\n}\n'
        shift 2
    done > "$name.rs"
    rm -f "$name.reference"
    RESULT=$name.reference timeout 60 rustc --edition "$edition" --crate-type lib --emit=metadata -o "$name.meta" --extern tokens=libtokens.so "$name.rs" 2> /dev/null
}

part() {
    local name=$1 number file
    shift
    reference "$name" 2021 "$@" && return
    # A file is refused: one by one
    : > "$name.all"
    while [ $# -gt 0 ]; do
        reference "$name" 2021 "$1" "$2" || reference "$name" 2018 "$1" "$2" || echo "$1 refused" > "$name.reference"
        cat "$name.reference" >> "$name.all"
        shift 2
    done
    mv "$name.all" "$name.reference"
}
export -f reference part
export rust2

# With \r, the places are not the same for rustc
awk '{ print NR, $0 }' files > numbered
while read -r number file; do
    if grep -q $'\r' "$file"; then echo "$number refused" >> returns; else printf '%s\0%s\0' "$number" "$file"; fi
done < numbered > arguments
xargs -0 -n 60 -P "$(nproc)" bash -c 'part "part$$" "$@"' _ < arguments
cat part*.reference returns 2> /dev/null > expected

mapfile -t files < files
printf '%s\0' "${files[@]}" | xargs -0 -n 1 -P "$(nproc)" bash -c 'echo "$1 $(timeout 60 qemu-riscv64 "$rust2" hash "$1" 2>&1)"' _ > found
awk 'FILENAME == "files" { path[FNR] = $0; next }
    FILENAME == "expected" { wanted[path[$1]] = $2; next }
    { got[$1] = $2 }
    END {
        for (n in path) {
            p = path[n]
            if (wanted[p] == "refused") refused++
            else if (wanted[p] != "" && wanted[p] == got[p]) good++
            else if (++wrong <= 20) print "WRONG", p, "rustc:", wanted[p], "rust2:", got[p]
        }
        print good + 0, "the same,", wrong + 0, "wrong,", refused + 0, "not compared"
        exit wrong > 0
    }' files expected found
