#!/bin/bash
# Copyright (C) 2026 Eugenio BAYE
#
# Compare rust2 with rustc on the crates of the standard library for RVA23:
# the source after the macros, what each name means, the types of the functions,
# or the types of all the values and patterns.
# With programs, it compares the results of the programs in tests/programs, run by
# rust2 and also built for RVA23. With random, it does this with the random programs of
# generate_rust.rs. With std, it compares the output of the programs in tests/std. With
# outside, it builds the procedural macros in tests/macros, then a program that uses them.
# With linker, rust2 builds linker/, which must make a program that gives the same output as
# the one of the linker of rustc.
# With refused, rust2 must stop with the right message for the programs of refused_by_rust2.txt.
# With self, rust2 builds itself, and the result must build the same file again.
# Usage: tests/library.sh macros|names|types|values rust2 [crate...]
#        tests/library.sh programs rust2 [program...]
#        EDITION=2024 tests/library.sh programs rust2 [program...]
#        tests/library.sh random rust2 first count
#        tests/library.sh self rust2
#        tests/library.sh refused rust2
#        tests/library.sh std rust2 [program...]
#        tests/library.sh outside rust2 [macros...]
#        tests/library.sh linker rust2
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
export EDITION=${EDITION:-2021} # of the programs
target="--target riscv64a23-unknown-linux-gnu"
# The options of rustc that rust2 does not use to make programs: see docs/rust2.md
not_ours='^option (debug_assertions|ub_checks|overflow_checks|target_thread_local)$'
[ $# -gt 0 ] || set -- $(cut -d' ' -f1 "$list")

# The description of runtime/ with its places
fill() { sed "s#LIBRARY#$library#; s#REPOSITORY#$root#; s#PROGRAM#$2#" "$root/runtime/$1"; }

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
    timeout 150 qemu-riscv64 "$rust2" "$what" "$1.txt" > "$1.found" || result=1
    reference "$1" "$2" | ./compare "$1.found" > "$1.result" || result=1
    head -5 "$1.result" | grep -v 'the same,'
    echo "$1: $(tail -1 "$1.result")"
    return $result
}

compare_names() { compare_trees "$1" hir-tree; }
compare_types() { compare_trees "$1" thir-tree; }
compare_values() { compare_trees "$1" thir-tree; }

# Description of a program that uses the crates up to this one, without the checks that
# rustc only makes for debugging
describe_program() {
    describe "$1" | grep -vE "$not_ours"
    echo "crate program $EDITION $2"
    echo "use core"
    echo "use compiler_builtins"
    [ "$1" != alloc ] || echo "use alloc"
}

# Result of the function test of a program with rustc
expect_program() {
    { sed 's/^#!\[no_std\]//' "$root/tests/programs/$1.rs"; echo 'fn main() { println!("{}", test()); }'; } > "$1.rs"
    rustc -A warnings --edition "$EDITION" -C overflow-checks=off -o "$1.rustc" "$1.rs" && echo "$1 $("./$1.rustc")" > "$1.expected"
}

rva23="qemu-riscv64 -cpu rva23s64"

if [ "$what" = self ]; then
    { echo '#![no_std]'; cat "$(dirname "$rust2")/rust2.rs" "$root/tests/self.rs"; } > self.rs
    describe_program compiler_builtins self.rs > self.txt
    # The program that is made is never at the place of the one that makes it
    timeout 100 qemu-riscv64 "$rust2" build self.txt first && {
        timeout 100 qemu-riscv64 "$rust2" build self.txt second second &
        timeout 200 $rva23 ./first build self.txt third
        wait $!
    } && cmp second third && echo "same file" && exit
    exit 1
fi

limited() {
    timeout 200 "$@"
    local code=$?
    [ $code != 124 ] || echo "too long"
    return $code
}

# Compare the results of all.rs, that has all the programs so that core is read only once,
# with the ones in the file expected
compare_programs() {
    local result=0
    describe_program alloc all.rs > build.txt
    # With the checks of core
    { describe alloc; grep -A9 '^crate program' build.txt; } > run.txt
    limited qemu-riscv64 "$rust2" run run.txt > run.found 2>&1 &
    limited qemu-riscv64 "$rust2" build build.txt all > build.found 2>&1 && timeout 60 $rva23 ./all > build.found 2>&1
    wait
    if diff expected build.found > difference; then echo "same for RVA23: $(wc -l < expected) programs"; else
        echo "WRONG for RVA23:"
        head -5 difference
        result=1
    fi
    awk '{ print $2 }' expected | python3 -Ic 'import sys; n = 0
for x in sys.stdin: n = (n * 1000003 + int(x)) % 2**64
print(n)' > run.expected
    cmp -s run.found run.expected && echo "same in the interpreter" || { echo "WRONG in the interpreter: $(tail -c 300 run.found)"; result=1; }
    return $result
}

if [ "$what" = random ]; then
    rustc -O --edition 2021 -o generate "$root/tests/generate_rust.rs" && ./generate "$1" "$2" > programs.rs || exit 1
    { echo '#![feature(core_float_math)]'; echo 'extern crate alloc;'; cat programs.rs; echo 'fn main() { for (n, p) in PROGRAMS { println!("{n} {}", p()); } }'; } > reference.rs
    rustc -A warnings -A arithmetic_overflow --edition 2021 -C overflow-checks=off -o reference reference.rs && ./reference > expected || exit 1
    { echo '#![no_std]'; echo '#![feature(core_float_math)]'; echo 'extern crate alloc;'; cat programs.rs "$root/tests/entry.rs" "$root/tests/heap.rs"; } > all.rs
    compare_programs
    exit
fi

# A program of one line with the message that rust2 must give, in the directory $1
check_refused() {
    local message=$2 program=$3
    mkdir "$1"
    { echo '#![no_std]'; echo "$program"; echo '#[panic_handler] fn stop(_: &core::panic::PanicInfo) -> ! { loop {} }'; } > "$1/main.rs"
    describe_program core "$1/main.rs" > "$1/build.txt"
    limited qemu-riscv64 "$rust2" build "$1/build.txt" "$1/program" > "$1/found" 2>&1
    grep -qF "$message" "$1/found" && [ ! -e "$1/program" ] && return
    echo "WRONG, without the message \"$message\": $program"
    return 1
}

if [ "$what" = refused ]; then
    jobs=()
    while IFS='|' read -r message program; do
        check_refused "refused${#jobs[@]}" "$message" "$program" & jobs+=($!)
    done < "$root/tests/refused_by_rust2.txt"
    [ ${#jobs[@]} -gt 0 ] || exit 1
    result=0
    for job in "${jobs[@]}"; do wait "$job" || result=1; done
    echo "${#jobs[@]} programs"
    exit $result
fi

# The programs of tests/std, with std and the C library of runtime/: same output and same exit code
compare_std() {
    { cat options.txt; fill std.txt "$root/tests/std/$1.rs"; } > "$1.build"
    # Without unwinding, like rust2
    rustc -A warnings --edition 2021 -C panic=abort -o "$1.rustc" "$root/tests/std/$1.rs"
    mkdir -p "$1.a" "$1.b"
    (cd "$1.a" && ../"$1.rustc" one two; echo "exit $?") > "$1.expected" 2> /dev/null
    limited qemu-riscv64 "$rust2" build "$1.build" "$1.program" && (cd "$1.b" && timeout 60 $rva23 ../"$1.program" one two; echo "exit $?") > "$1.found" 2> "$1.errors"
    cmp -s "$1.found" "$1.expected" && echo "same $1" && return
    echo "WRONG $1: $(diff "$1.found" "$1.expected" | head -5) $(tail -c 300 "$1.errors")"
    return 1
}

if [ "$what" = std ]; then
    [ -f "$root/tests/std/$1.rs" ] || set -- $(cd "$root/tests/std" && ls | sed 's/\.rs$//')
    rustc $target --print cfg | sed 's/"//g; s/^/option /' | grep -vE "$not_ours" > options.txt
    export -f compare_std fill limited
    export root library rust2 rva23
    # One program for each processor: with more, each one takes too long
    printf '%s\n' "$@" | xargs -P "$(nproc)" -I{} bash -c 'compare_std {}'
    exit
fi

# tests/macros/a.rs has macros and use_a.rs uses them: same output as with rustc
compare_outside() {
    local macros=$root/tests/macros/$1.rs use=$root/tests/macros/use_$1.rs
    rustc -A warnings --edition 2021 --crate-type proc-macro --crate-name "$1" -o "lib$1.so" "$macros"
    rustc -A warnings --edition 2021 --extern "$1=lib$1.so" -o "$1.rustc" "$use" && "./$1.rustc" > "$1.expected"
    { cat options.txt; fill std.txt | sed '/^crate runtime/,$d'; fill macros.txt "$macros"; } > "$1.txt"
    { cat options.txt; echo "macros $1=./$1.macros"; fill std.txt "$use" | sed "/^crate start/i use $1"; } > "use_$1.txt"
    limited qemu-riscv64 "$rust2" build "$1.txt" "$1.macros" 2> "$1.errors" && limited qemu-riscv64 "$rust2" build "use_$1.txt" "$1.program" 2>> "$1.errors" && timeout 60 $rva23 "./$1.program" > "$1.found" 2>> "$1.errors"
    cmp -s "$1.found" "$1.expected" && echo "same $1" && return
    echo "WRONG $1: $(diff "$1.found" "$1.expected" | head -5) $(tail -c 300 "$1.errors")"
    return 1
}

if [ "$what" = outside ]; then
    [ -f "$root/tests/macros/$1.rs" ] || set -- $(cd "$root/tests/macros" && ls | grep -v '^use_' | sed 's/\.rs$//')
    rustc $target --print cfg | sed 's/"//g; s/^/option /' | grep -vE "$not_ours" > options.txt
    result=0
    for name; do compare_outside "$name" || result=1; done
    exit $result
fi

if [ "$what" = linker ]; then
    general="--target riscv64gc-unknown-linux-gnu"
    libraries=$(dirname "$(rustc $general --print target-libdir)")/lib
    [ -d "$libraries" ] || { echo "no core for riscv64gc here, the linker is not tested"; exit 0; }
    rustc $target --print cfg | sed 's/"//g; s/^/option /' | grep -vE "$not_ours" > linker.txt
    fill std.txt "$root/linker/main.rs" | sed 's/^crate program 2021/crate program 2024/' >> linker.txt
    compile() { rustc -A warnings $general --edition 2024 -O -C panic=abort -C relocation-model=static "$@" "$root/tests/linker/program.rs"; }
    compile --emit=obj -o program.o
    compile -C linker=rust-lld -C linker-flavor=ld.lld -o expected
    limited qemu-riscv64 "$rust2" build linker.txt linker || exit 1
    # With some options that rustc gives to a linker
    timeout 60 $rva23 ./linker -static --gc-sections -L . -z now -lc -o found program.o "$libraries"/lib{core,compiler_builtins}-*.rlib || exit 1
    for name in found expected; do timeout 10 $rva23 "./$name" one two > "$name.output"; echo "code $?" >> "$name.output"; done
    cmp found.output expected.output && grep -q "code 42" found.output && echo "same output with linker/"
    exit
fi

if [ "$what" = programs ]; then
    [ -f "$root/tests/programs/$1.rs" ] || set -- $(cd "$root/tests/programs" && ls | sed 's/\.rs$//')
    export -f expect_program
    export root
    printf '%s\n' "$@" | xargs -P 8 -I{} bash -c 'expect_program {}'
    for name; do cat "$name.expected"; done > expected
    {
        echo '#![no_std]'
        for name; do grep -h '^#!\[feature' "$root/tests/programs/$name.rs"; done
        for name; do echo "#[path = \"$root/tests/programs/$name.rs\"] mod program_$name;"; done
        echo 'const PROGRAMS: &[(&str, fn() -> u64)] = &['
        for name; do echo "(\"$name\", program_$name::test),"; done
        echo '];'
        cat "$root/tests/entry.rs"
    } > all.rs
    compare_programs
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
