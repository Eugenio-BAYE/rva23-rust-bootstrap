#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# The longest test: rustc makes itself. It needs several hours, in this order:
#   1. The chain of docs/chain.md, rust2.md and rustc.md makes the first rustc, from seed.
#   2. The first rustc compiles the library and its own source: this is the second rustc.
#   3. The second rustc does the same work again, at the same paths: this is the third rustc.
#   4. The files of 2 and 3 must be the same, byte by byte.
# At the end, it writes the SHA-256 sums of the files in DIRECTORY/sums.txt, to compare them with
# the ones of another computer.
# Usage: tests/proof.sh DIRECTORY
# JOBS says how many crates to compile at the same time, 1 if it is not there.
#
# If you stop it, the next start continues: DIRECTORY/done has one file for each step that is
# finished, and rustc/compile.sh has one for each crate. DIRECTORY/sources can be deleted between
# two starts. Needs curl, patch, make, 16 GB of memory and 20 GB on the disk, and qemu-riscv64 if
# the computer is not a RISC-V one.
#
# STOP_AT can give a time, in seconds like $EPOCHSECONDS. After it, no new step and no new crate
# starts. The ones that run finish, then the exit code is 75: start again to continue.

set -e
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"/{done,sources}
cd "$1"
here=$PWD
run="qemu-riscv64 -cpu rva23s64"
[ "$(uname -m)" != riscv64 ] || run=
NO_MORE_TIME=75

export SOURCE=$here/sources/rustc-1.100.0-src CRATES=$here/sources/crates
export OPTIONS=$here/options.txt GENERATED=$here/generated MACROS=$here/macros
export RUN=$run RUST2="$run $here/rust2" LINKER=$here/linker BUILD=$here/build
# The rustc of the chain must not speak to the make that starts it
export RUSTC="env -u MAKEFLAGS -u MAKELEVEL $run $here/rustc"

stop_here() {
    echo "no more time: start again to continue"
    exit $NO_MORE_TIME
}

# rustc/compile.sh writes build/stopped if it did not start a crate because of STOP_AT
rm -f build/stopped
trap 'if [ -e build/stopped ]; then stop_here; fi' EXIT

step() { # step name command...: only if it is not done
    local name=$1 start=$SECONDS
    shift
    [ ! -e "done/$name" ] || { echo "done before: $name"; return; }
    if [ -n "$STOP_AT" ] && [ $EPOCHSECONDS -ge "$STOP_AT" ]; then stop_here; fi
    echo "== $name, at $(date +%T)"
    "$@"
    touch "done/$name"
    echo "ok    $name in $((SECONDS - start)) s"
}

download() { # download address file sum
    # Another name until the end, so that the next start does not use half of a file
    if [ ! -e "$2" ]; then
        curl -sSf --retry 5 --retry-all-errors -o "$2.part" "$1"
        mv "$2.part" "$2"
    fi
    echo "$3  $2" | sha256sum --quiet -c
}

get_sources() {
    local archive=rustc-1.100.0-src.tar.xz name version sum crate
    [ ! -e sources/ready ] || return 0
    rm -rf "$SOURCE" "$CRATES"
    mkdir -p "$CRATES"
    download "https://static.rust-lang.org/dist/$archive" "sources/$archive" \
        90dab90b8084eb57c35ae2b1d0b70c8e5138ace6023b22c60a5a400f586f63b2
    # The sources of LLVM are not necessary, and they need 1.4 GB
    tar xf "sources/$archive" -C sources --exclude=rustc-1.100.0-src/src/llvm-project
    rm "sources/$archive"
    patch -s -d "$SOURCE" -p1 < "$root/rustc/no_generators.patch"
    patch -s -d "$SOURCE" -p1 < "$root/rustc/macro_programs.patch"
    while read -r name version sum; do
        # Two versions of the same crate can be in the list
        crate=$name-$version.crate
        download "https://static.crates.io/crates/$name/$crate" "$CRATES/$crate" "$sum"
        tar xf "$CRATES/$crate" -C "$CRATES"
    done < <(grep -v '^#' "$root/rustc/downloads.txt")
    touch sources/ready
}

make_rust2() {
    local files
    $run "$root/seed" asm "$root/asm.hex"
    $run ./asm rust0 "$root/riscv.txt" "$root/elf.txt" "$root/rust0.txt"
    $run ./rust0 "$root/rust1.rs" rust1.txt
    $run ./asm rust1_a "$root/riscv.txt" "$root/elf.txt" rust1.txt
    $run ./rust1_a "$root/rust1.rs" rust1
    $run ./rust1 "$root/join.rs" join
    # The list of the files is in the documentation, and also the options
    IFS=, read -ra files < <(grep -oE '\{memory,[^}]*\}' "$root/docs/rust2.md" | tr -d '{}')
    files=("${files[@]/#/$root/rust2/}")
    $run ./join rust2.rs "${files[@]/%/.rs}"
    $run ./rust1 rust2.rs rust2_a
    grep '^option ' "$root/docs/rust2.md" > options.txt
    # rust2 made by rust2 is faster than rust2 made by rust1
    { echo '#![no_std]'; cat rust2.rs "$root/tests/self.rs"; } > self.rs
    {
        cat options.txt
        sed "/^crate alloc/,\$d; s#LIBRARY#$SOURCE/library#" "$root/runtime/std.txt"
        printf '%s\n' "crate program 2021 self.rs" "use core" "use compiler_builtins"
    } > self.txt
    $run ./rust2_a build self.txt rust2
}

make_linker() {
    {
        cat options.txt
        sed "s#LIBRARY#$SOURCE/library#; s#REPOSITORY#$root#; s#PROGRAM#$root/linker/main.rs#; s#^crate program 2021#crate program 2024#" "$root/runtime/std.txt"
    } > linker.txt
    $RUST2 build linker.txt linker
}

# The second rustc takes the place of the first one, so that all the paths are the same
use_second_rustc() {
    [ -d build_first ] || mv build build_first
    cp build_first/rustc_again rustc
    $run ./rustc --version
}

compare() { # compare list...: the crates of these lists, and the programs that they make
    local file name count=0 different=0
    while read -r file; do
        name=${file#build_first/}
        count=$((count + 1))
        cmp "$file" "build/$name" || different=$((different + 1))
    done < <(find "$@" -type f \( -name '*.rlib' -o -name '*.rmeta' -o -name '*.so' -o -name rustc_again \) | sort)
    echo "$count files, $different different"
    [ $count -gt 0 ] && [ $different = 0 ]
}

# One line for each file, always in the same order
write_sums() {
    (
        cd build
        find . -type f \( -name '*.rlib' -o -name '*.rmeta' -o -name '*.so' -o -name rustc_again \) |
            LC_ALL=C sort | xargs sha256sum
    ) > sums.txt
    grep rustc_again sums.txt
    sha256sum sums.txt
}

if [ ! -e done/same_rustc ]; then get_sources; fi
step rust2 make_rust2
step generated_files "$root/rustc/build.sh" generated
step macro_programs "$root/rustc/build.sh" macros
step first_rustc "$root/rustc/build.sh" rustc
step linker make_linker
step first_library "$root/rustc/compile.sh" library
step second_rustc "$root/rustc/compile.sh" rustc
step use_second_rustc use_second_rustc
step second_library "$root/rustc/compile.sh" library
step same_library compare build_first/library
step third_rustc "$root/rustc/compile.sh" rustc
step same_rustc compare build_first
step sums write_sums
echo "ALL OK: rustc makes itself"
