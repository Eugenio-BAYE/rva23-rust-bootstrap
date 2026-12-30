#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compare the parser of rust2 with the one of rustc on real sources.
# Usage: tests/trees.sh rust2 directory...
# Files that rustc refuses are not compared.

# Without a directory, find would read everything here
[ $# -ge 2 ] || { echo "Usage: tests/trees.sh rust2 directory..." >&2; exit 1; }

rust2=$(realpath "$1")
shift
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export rust2 work
ulimit -c 0
rustc -O --edition 2021 -o "$work/trees" "$root/tests/trees.rs" || exit 1

compare() {
    local file name edition directory cargo
    for file; do
        directory=$(dirname "$file")
        while [ ! -f "$directory/Cargo.toml" ] && [ "$directory" != / ]; do directory=$(dirname "$directory"); done
        # 2015 is the edition of a package that does not give it
        edition=2015
        [ -f "$directory/Cargo.toml" ] || edition=2024
        cargo=$(sed -n 's/^edition *= *"\(20..\)".*/\1/p' "$directory/Cargo.toml" 2> /dev/null | head -1)
        edition=${cargo:-$edition}
        name=$work/$BASHPID
        RUSTC_BOOTSTRAP=1 timeout 60 rustc --edition "$edition" --crate-type lib -Z unpretty=ast-tree "$file" 2> /dev/null > "$name.tree"
        if [ "${PIPESTATUS[0]}" != 0 ] || [ ! -s "$name.tree" ]; then echo "refused $file"; continue; fi
        "$work/trees" < "$name.tree" | sort > "$name.reference"
        timeout 60 qemu-riscv64 "$rust2" tree "$edition" "$file" 2> "$name.errors" | grep -v '^Ty Infer ' | sort > "$name.found"
        if [ -s "$name.errors" ]; then echo "wrong $(head -1 "$name.errors")"
        elif cmp -s "$name.found" "$name.reference"; then echo "same $file"
        else echo "wrong $file:$(diff "$name.found" "$name.reference" | grep '^[<>]' | sort -k 4V | head -2 | tr '\n' ' ')"; fi
    done
}
export -f compare
find "$@" -name '*.rs' -type f -print0 | xargs -0 realpath -z | xargs -0 -n 20 -P "$(nproc)" bash -c 'compare "$@"' _ > "$work/results"
grep '^wrong' "$work/results" | sort | head -"${SHOW:-20}"
awk '{ count[$1]++ } END { print count["same"] + 0, "the same,", count["wrong"] + 0, "wrong,", count["refused"] + 0, "not compared"; exit count["wrong"] > 0 }' "$work/results"
