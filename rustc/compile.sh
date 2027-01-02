#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# Compile with the rustc of the chain: the standard library, rustc itself, or a program.
# Usage: rustc/compile.sh library
#        rustc/compile.sh rustc
#        rustc/compile.sh program SOURCE TO
# These variables say where the files are:
#   RUSTC    the command that starts this rustc, like "qemu-riscv64 -cpu rva23s64 ./rustc"
#   LINKER   the program made from linker/
#   BUILD    the directory for the crates
#   JOBS     how many crates to compile at the same time, 1 if it is not there
#   STOP_AT  after this time, in seconds like $EPOCHSECONDS, no new crate starts. It can be empty
# and SOURCE, CRATES and GENERATED, for rustc/describe.sh.
#
# BUILD has one directory for each list: library for the standard library, macros for the crates
# of rustc/macros.txt, and rustc for the ones of rustc/crates.txt. The crates of macros are
# programs, in the directory programs. The messages for a crate are in NAME.log, and NAME.done
# says that it is ready: a second start continues the work. The file stopped says that a crate did
# not start because of STOP_AT.

root=$(cd "$(dirname "$0")/.." && pwd)
export RUSTC_BOOTSTRAP=1 STD_ENV_ARCH=riscv64
library=$BUILD/library

# std must not use thread-local data of the processor: linker/ does not know it
common=(--target riscv64a23-unknown-linux-gnu -Copt-level=2 -Cpanic=abort -Zhas-thread-local=no
    -L "$library")
# rustc writes the paths of the sources in the crates. With these names in place of the real
# directories, the files are the same on every computer. If two directories match, the last one wins
common+=(
    --remap-path-prefix "$root=/bootstrap"
    --remap-path-prefix "$SOURCE=/source"
    --remap-path-prefix "$CRATES=/crates"
    --remap-path-prefix "$GENERATED=/generated"
    --remap-path-prefix "$BUILD=/build"
)
link=(-Crelocation-model=static -Ccodegen-units=1 -Clinker="$LINKER" -Clinker-flavor=ld
    -Clink-arg="$library/libruntime.rlib" -Clink-arg="$library/libinstructions.rlib")

fail() { echo "$1" >&2; exit 1; }

# The lines of a list: name edition file features crates
library_lines() {
    # rare_names is only for the tests of rust2
    grep -v '^rare_names ' "$root/tests/crates.txt" | sed "s# \([^ ]*/\)# $SOURCE/library/\1#"
    echo "runtime 2024 $root/runtime/lib.rs - core,compiler_builtins"
    echo "instructions 2024 $root/runtime/instructions.rs - core,compiler_builtins,runtime"
    echo "rustc_literal_escaper 2021 $SOURCE/library/vendor/rustc-literal-escaper-*/src/lib.rs rustc-dep-of-std core,std"
    echo "proc_macro 2024 $SOURCE/library/proc_macro/src/lib.rs rustc-dep-of-std core,std,rustc_literal_escaper"
    echo "macro_program 2024 $root/rustc/macro_program.rs - std,proc_macro"
}

lines_of() {
    [ "$1" = library ] && { library_lines; return; }
    local list=${1/#rustc/crates}
    sed "s#REPOSITORY#$root#; s#SOURCE#$SOURCE#; s#CRATES#$CRATES#" "$root/rustc/$list.txt"
}

# The names with a ! in the two lists
macro_names() { cut -d' ' -f5 "$root"/rustc/{crates,macros}.txt | tr ',' '\n' | sed -n 's/^\(.*=\)\?\(.*\)!$/\2/p' | sort -u; }

# One rule for each crate of the list $1: it needs the crates that it uses to be ready. rustc
# adds compiler_builtins to every crate, except to the ones that it needs itself. The programs
# also need runtime/ and its instructions, which no crate uses
rules_of() {
    lines_of "$1" | awk -v list="$1" '{
        is_first = $1 == "core" || $1 == "compiler_builtins"
        needed = "library/compiler_builtins.done"
        if (list != "library") needed = "library/macro_program.done library/instructions.done"
        if (is_first) needed = ""
        count = $5 == "-" ? 0 : split($5, uses, ",")
        for (i = 1; i <= count; i++) {
            directory = sub(/!$/, "", uses[i]) ? "macros" : list
            sub(/.*=/, "", uses[i])
            needed = needed " " directory "/" uses[i] ".done"
        }
        printf "%s/%s.done: | %s\n\t@$(COMPILE) crate %s %s\n", list, $1, needed, list, $1
    }'
}

# Compile the crate $2 of the list $1
compile_crate() {
    local list=$1 name edition file features uses feature use crate
    if [ -n "$STOP_AT" ] && [ $EPOCHSECONDS -ge "$STOP_AT" ]; then
        touch "$BUILD/stopped"
        fail "no more time for $list/$2"
    fi
    read -r name edition file features uses < <(lines_of "$list" | grep "^$2 ")
    # The name of a directory can have a * in place of its version
    file=$(echo $file)
    local to=$BUILD/$list
    # libc_0_2_189 is the crate libc. Its file keeps the version in its name
    local version=$(grep -oE '(_[0-9]+){3}$' <<< "$name")
    local options=("${common[@]}" --edition "$edition" --crate-name "${name%"$version"}" --cap-lints allow
        -Zforce-unstable-if-unmarked -Cdebug-assertions=off -Cmetadata="$list/$name")

    [ "$features" = - ] && features=
    for feature in ${features//,/ }; do
        case $feature in
            @*=*) options+=(--cfg "$(sed 's/@\(.*\)=\(.*\)/\1="\2"/' <<< "$feature")") ;;
            @*) options+=(--cfg "${feature#@}") ;;
            *) options+=(--cfg "feature=\"$feature\"") ;;
        esac
    done
    [ "$uses" = - ] && uses=
    for use in ${uses//,/ }; do
        crate=${use#*=}
        case $crate in
            *!) options+=(--extern "$(sed 's/[=!].*//' <<< "$use")=$BUILD/programs/lib${crate%!}.so") ;;
            *) options+=(--extern "${use%=*}=$to/lib$crate.rlib") ;;
        esac
    done

    local variables=()
    [ -z "$version" ] || options+=(-Cextra-filename="$version")
    if [ "$list" != library ]; then
        options+=(-L "$to" -L "$BUILD/programs")
        mapfile -t variables < <("$root/rustc/describe.sh" variables "$name" "$file")
    fi
    if [ "$name" = rustc_main ]; then
        options+=("${link[@]}" -Ctarget-feature=+crt-static -o "$BUILD/rustc_again")
    elif [ "$list" = macros ] && macro_names | grep -qxF "$name"; then
        options+=("${link[@]}" -Clink-arg="$library/libmacro_program.rlib"
            --crate-type proc-macro --extern proc_macro --out-dir "$BUILD/programs")
    else
        options+=(--crate-type rlib --emit=metadata,link --out-dir "$to")
    fi

    local start=$SECONDS
    env "${variables[@]}" $RUSTC "${options[@]}" "$file" > "$to/$name.log" 2>&1 ||
        { tail -5 "$to/$name.log" >&2; fail "WRONG: $list/$name"; }
    touch "$to/$name.done"
    echo "compiled $list/$name in $((SECONDS - start)) s"
}

compile_all() {
    mkdir -p "$BUILD"/{library,macros,rustc,programs}
    {
        echo "library: $(library_lines | sed 's#\([^ ]*\) .*#library/\1.done#' | tr '\n' ' ')"
        for list in library macros rustc; do rules_of "$list"; done
    } > "$BUILD/Makefile"
    make -C "$BUILD" --no-print-directory -r -j "${JOBS:-1}" COMPILE="$root/rustc/compile.sh" "$1"
}

case $1 in
    library) compile_all library ;;
    rustc) compile_all rustc/rustc_main.done ;;
    crate) compile_crate "$2" "$3" ;;
    program)
        $RUSTC "${common[@]}" --edition 2024 "${link[@]}" --extern "std=$library/libstd.rlib" \
            -Ctarget-feature=+crt-static -o "$3" "$2"
        ;;
    *) fail "Usage: rustc/compile.sh library | rustc | program SOURCE TO" ;;
esac
