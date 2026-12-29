#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compile the crates of the standard library with our rustc, then programs that use them.
# Usage: rustc/library.sh crates
#        rustc/library.sh program SOURCE TO
# These variables say where the files are:
#   RUSTC    the command that starts our rustc, like "qemu-riscv64 -cpu rva23s64 ./rustc"
#   LINKER   the program made from linker/
#   SOURCE   the sources of rustc 1.100.0
#   LIBRARY  the directory for the crates
# The crates are the ones of tests/crates.txt, then runtime/ and its instructions.

root=$(cd "$(dirname "$0")/.." && pwd)
export RUSTC_BOOTSTRAP=1 STD_ENV_ARCH=riscv64

# std must not use thread-local data of the processor: our linker does not know it
common=(--target riscv64a23-unknown-linux-gnu -Cpanic=abort -Zhas-thread-local=no)

fail() { echo "$1" >&2; exit 1; }

compile_crate() {
    local name=$1 edition=$2 file=$3 features=$4 uses=$5 feature use
    local options=()
    [ "$features" = - ] && features=
    for feature in ${features//,/ }; do
        case $feature in
            @*) options+=(--cfg "${feature#@}") ;;
            *) options+=(--cfg "feature=\"$feature\"") ;;
        esac
    done
    [ "$uses" = - ] && uses=
    for use in ${uses//,/ }; do
        options+=(--extern "${use%=*}=$LIBRARY/lib${use#*=}.rlib")
    done
    $RUSTC "${common[@]}" --edition "$edition" --crate-name "$name" --crate-type rlib \
        --emit=metadata,link --out-dir "$LIBRARY" -L "$LIBRARY" -Cdebug-assertions=off \
        -Zforce-unstable-if-unmarked --cap-lints allow "${options[@]}" "$file" \
        > "$LIBRARY/$name.log" 2>&1 || { tail -5 "$LIBRARY/$name.log" >&2; fail "WRONG: $name"; }
    echo "compiled $name"
}

compile_crates() {
    mkdir -p "$LIBRARY"
    {
        # rare_names is only for the tests of rust2
        grep -v '^rare_names ' "$root/tests/crates.txt" | sed "s# \([^ ]*/\)# $SOURCE/library/\1#"
        echo "runtime 2024 $root/runtime/lib.rs - core,compiler_builtins"
        echo "instructions 2024 $root/runtime/instructions.rs - core,compiler_builtins,runtime"
    } | while read -r name edition file features uses; do
        # The name of a directory can have a * in place of its version
        compile_crate "$name" "$edition" "$(echo $file)" "$features" "$uses" || exit 1
    done
}

compile_program() {
    $RUSTC "${common[@]}" --edition 2024 -L "$LIBRARY" --extern "std=$LIBRARY/libstd.rlib" \
        -Crelocation-model=static -Ctarget-feature=+crt-static -Ccodegen-units=1 \
        -Clinker="$LINKER" -Clinker-flavor=ld \
        -Clink-arg="$LIBRARY/libruntime.rlib" -Clink-arg="$LIBRARY/libinstructions.rlib" \
        -o "$2" "$1"
}

case $1 in
    crates) compile_crates ;;
    program) compile_program "$2" "$3" ;;
    *) fail "Usage: rustc/library.sh crates | program SOURCE TO" ;;
esac
