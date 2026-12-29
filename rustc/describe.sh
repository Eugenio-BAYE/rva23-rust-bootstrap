#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Write the description of rustc, or of one of its macro programs, for rust2.
# Usage: rustc/describe.sh rustc > rustc.txt
#        rustc/describe.sh generator NAME > NAME.txt
#        rustc/describe.sh macros NAME > NAME.txt
#        rustc/describe.sh variables NAME FILE
# These variables say where the files are. docs/rustc.md explains how to get them:
#   OPTIONS    the file options.txt of docs/rust2.md
#   SOURCE     the sources of rustc 1.100.0
#   CRATES     the crates of Cranelift, that are not in the sources of rustc
#   GENERATED  the files that the generators write, in one directory for each crate
#   MACROS     the macro programs
#
# Each line of crates.txt, generators.txt and macros.txt is one crate:
#   name edition file features crates
# A feature with @ is a condition that the build.rs of the crate gives. A crate with ! at the
# end is a macro program. The crates are in the order that rust2 needs.

root=$(cd "$(dirname "$0")/.." && pwd)
library=$SOURCE/library
RUSTC_VERSION=1.100.0

places() { sed "s#LIBRARY#$library#; s#REPOSITORY#$root#; s#SOURCE#$SOURCE#; s#CRATES#$CRATES#"; }

fail() { echo "$1" >&2; exit 1; }

# The version is in the name of the directory: serde-1.0.228/src/lib.rs
version_of() {
    [[ $1 =~ -([0-9]+\.[0-9]+\.[0-9]+)[^/]*/(src/)?[a-z]+\.rs$ ]] && echo "${BASH_REMATCH[1]}" || echo 0.0.0
}

# The variables of the environment for the crate $1, with the file $2
crate_variables() {
    local version=$(version_of "$2")
    echo "CARGO_PKG_VERSION=$version"
    echo "CARGO_PKG_VERSION_PATCH=${version##*.}"
    if [ -d "$GENERATED/$1" ]; then
        echo "OUT_DIR=$GENERATED/$1"
        echo "ISLE_DIR=$GENERATED/$1"
    fi
    # What the build of rustc says to its crates
    echo "CFG_VERSION=$RUSTC_VERSION"
    echo "CFG_RELEASE=$RUSTC_VERSION"
    echo "CFG_RELEASE_CHANNEL=stable"
    echo "RUSTC_INSTALL_BINDIR=bin"
    echo "CFG_COMPILER_HOST_TRIPLE=riscv64a23-unknown-linux-gnu"
    echo "CFG_DEFAULT_CODEGEN_BACKEND=cranelift"
}

describe_crate() {
    local name=$1 edition=$2 file=$3 features=$4 uses=$5 feature use
    echo "crate $name $edition $file"
    [ "$features" = - ] && features=
    for feature in ${features//,/ }; do
        case $feature in
            @*) echo "option ${feature#@}" ;;
            *) echo "option feature=$feature" ;;
        esac
    done
    printf 'use %s\n' std core alloc $EXTRA_CRATE
    [ "$uses" = - ] && uses=
    for use in ${uses//,/ }; do echo "use ${use%!}"; done
    crate_variables "$name" "$file" | sed 's/^/env /'
}

# The lines of the crate $2 in the list $1, and of all the crates that it needs
needed_lines() {
    awk -v wanted="$2" '
        { line[NR] = $0; number[$1] = NR; uses[$1] = $5 }
        function keep(name,    parts, count, i) {
            if (!(name in number) || kept[name]) return
            kept[name] = 1
            count = split(uses[name], parts, ",")
            for (i = 1; i <= count; i++) {
                if (parts[i] ~ /!$/) continue
                sub(/.*=/, "", parts[i])
                keep(parts[i])
            }
        }
        END { keep(wanted); for (i = 1; i <= NR; i++) { split(line[i], words, " "); if (kept[words[1]]) print line[i] } }
    ' "$1"
}

# std without the part that is after it in the list
standard_library() { sed '/^crate runtime/,$d' "$root/runtime/std.txt"; }

# The macro programs that the lines $1 use
macro_programs() {
    cut -d' ' -f5 "$1" | tr ',' '\n' | sed -n 's/^\(.*=\)\?\(.*\)!$/\2/p' | sort -u |
        while read -r name; do echo "macros $name=$MACROS/$name"; done
}

describe_crates() {
    while read -r line; do describe_crate $line; done < <(places < "$1")
}

# For rustc/compile.sh
if [ "$1" = variables ]; then
    crate_variables "$2" "$3"
    exit
fi

[ -f "$OPTIONS" ] || fail "OPTIONS must be the file options.txt of docs/rust2.md"
[ -d "$library" ] || fail "SOURCE must have the sources of rustc"
lines=$(mktemp)
trap 'rm -f "$lines"' EXIT
cat "$OPTIONS"

case $1 in
    rustc | generator)
        list=$root/rustc/crates.txt
        main=rustc_main
        [ "$1" = generator ] && list=$root/rustc/generators.txt main=$2
        needed_lines "$list" "$main" > "$lines"
        [ -s "$lines" ] || fail "unknown crate: $main"
        standard_library | places
        macro_programs "$lines"
        describe_crates "$lines"
        sed -n '/^crate runtime/,/^crate program/p' "$root/runtime/std.txt" | sed '$d' | places
        sed -n '/^crate start/,$p' "$root/runtime/std.txt" | sed "s/^use program$/use program=$main/" | places
        ;;
    macros)
        needed_lines "$root/rustc/macros.txt" "$2" > "$lines"
        [ -s "$lines" ] || fail "unknown macros: $2"
        standard_library | places
        sed '/^crate program/,$d' "$root/runtime/macros.txt" | places
        macro_programs "$lines"
        EXTRA_CRATE=proc_macro describe_crates "$lines"
        sed -n '/^crate start/,$p' "$root/runtime/macros.txt" | sed "s/^use program$/use program=$2/" | places
        ;;
    *) fail "Usage: rustc/describe.sh rustc | generator NAME | macros NAME | variables NAME FILE" ;;
esac
