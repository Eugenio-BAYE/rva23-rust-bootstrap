#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# Build rustc with rust2: the files that Cranelift generates, the macro programs, then rustc.
# Usage: rustc/build.sh generated|macros|rustc
# The variables are the ones of rustc/describe.sh, and:
#   RUST2      the command that starts rust2, like "qemu-riscv64 -cpu rva23s64 ./rust2"
#   RUN        the command that starts a RISC-V program, like "qemu-riscv64 -cpu rva23s64"
# It writes in the directory of GENERATED and MACROS, and the file rustc here.

root=$(cd "$(dirname "$0")/.." && pwd)
here=$PWD
set -e

fail() { echo "$1" >&2; exit 1; }

# These crates have a module with their version in its name
write_private_modules() {
    local crate file version
    for crate in serde_core serde ref_cast thiserror; do
        file=$(sed -n "s/^$crate [0-9]* \([^ ]*\) .*/\1/p" "$root/rustc/crates.txt")
        version=$(echo "$file" | sed 's/.*-[0-9]*\.[0-9]*\.\([0-9]*\).*/\1/')
        mkdir -p "$GENERATED/$crate"
        {
            echo "#[doc(hidden)]"
            echo "pub mod __private$version {"
            echo "    #[doc(hidden)]"
            echo "    pub use crate::private::*;"
            echo "}"
            [ $crate != serde ] || echo "use serde_core::__private$version as serde_core_private;"
        } > "$GENERATED/$crate/private.rs"
    done
}

# Cargo starts a build.rs in the directory of its crate, with these variables
run_generator() {
    local name=$1 file directory
    file=$(sed -n "s/^$name [0-9]* \([^ ]*\) .*/\1/p" "$root/rustc/generators.txt")
    directory=$(cd "$(dirname "${file/CRATES/$CRATES}")" && pwd -P)
    "$root/rustc/describe.sh" generator "$name" > "generator_$name.txt"
    $RUST2 build "generator_$name.txt" "generator_$name"
    mkdir -p "$GENERATED/$name"
    (
        cd "$directory"
        export OUT_DIR=$GENERATED/$name CARGO_MANIFEST_DIR=$directory CARGO_PKG_VERSION=0.135.0
        export TARGET=riscv64gc-unknown-linux-gnu HOST=riscv64gc-unknown-linux-gnu
        export CARGO_FEATURE_RISCV64=1 CARGO_FEATURE_STD=1
        # target-lexicon asks for the version of this program. Without an answer, it takes a new one
        export RUSTC=none
        # cranelift-codegen adds the commit of the git repository around it, if there is one
        export GIT_DIR=none
        $RUN "$here/generator_$name" > "$here/generator_$name.log"
    )
    # The comments of these files have the places of the sources. rustc/compile.sh uses the same names
    find "$GENERATED/$name" -type f -exec sed -i "s#$CRATES/#/crates/#g; s#$GENERATED/#/generated/#g" {} +
    echo "generated $name"
}

# The programs that other macros use must be there first. The list has this order
build_macros() {
    local name
    for name in $(cat "$root"/rustc/{crates,macros}.txt | cut -d' ' -f5 | tr ',' '\n' | sed -n 's/^\(.*=\)\?\(.*\)!$/\2/p' | sort -u |
        grep -xFf - <(cut -d' ' -f1 "$root/rustc/macros.txt")); do
        "$root/rustc/describe.sh" macros "$name" > "$MACROS/$name.txt"
        $RUST2 build "$MACROS/$name.txt" "$MACROS/$name"
        echo "macros $name"
    done
}

mkdir -p "$GENERATED" "$MACROS"
case $1 in
    generated)
        write_private_modules
        for name in target_lexicon cranelift_assembler_x64 cranelift_codegen; do run_generator $name; done
        ;;
    macros) build_macros ;;
    rustc)
        "$root/rustc/describe.sh" rustc > rustc.txt
        $RUST2 build rustc.txt rustc
        ;;
    *) fail "Usage: rustc/build.sh generated|macros|rustc" ;;
esac
