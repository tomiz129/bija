#!/bin/sh
# Rebuild the compiler twice without consulting the original Bija frontend.
set -eu
root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
source_file="$root/bootstrap/compiler.bija"
usage() {
    echo "usage: sh tools/selfhost.sh OUTPUT | fmt [--check] SOURCE | borrows [--stdin] SOURCE | check SOURCE | run SOURCE [-- ARGS...] | build SOURCE [-o] OUTPUT" >&2
    exit 2
}
case ${1:-} in
    borrows)
        mode=borrows
        shift
        buffer=no
        if [ "${1:-}" = --stdin ]; then buffer=yes; shift; fi
        [ "$#" -eq 1 ] || usage
        input=$1
        work=$(mktemp -d "${TMPDIR:-/tmp}/bija-borrows.XXXXXXXX")
        ;;
    fmt)
        mode=fmt
        shift
        compare=no
        if [ "${1:-}" = --check ]; then compare=yes; shift; fi
        [ "$#" -eq 1 ] || usage
        input=$1
        work=$(mktemp -d "${TMPDIR:-/tmp}/bija-fmt.XXXXXXXX")
        ;;
    check|run)
        [ "$#" -ge 2 ] || usage
        mode=$1
        input=$2
        shift 2
        if [ "$#" -gt 0 ]; then
            [ "$mode" = run ] && [ "$1" = -- ] || usage
            shift
        fi
        work=$(mktemp -d "${TMPDIR:-/tmp}/bija-run.XXXXXXXX")
        ;;
    *)
        mode=rebuild
        if [ "${1:-}" = build ]; then
            [ "$#" -ge 3 ] || usage
            mode=build
            input=$2
            shift 2
            if [ "$1" = -o ]; then shift; fi
        fi
        [ "$#" -eq 1 ] || usage
        case $1 in
            /*) out=$1 ;;
            *) out=$PWD/$1 ;;
        esac
        if [ -e "$out" ] || [ -L "$out" ]; then
            echo "output already exists: $out" >&2
            exit 1
        fi
        work=$(mktemp -d "$(dirname "$out")/.bija-host.XXXXXXXX")
        ;;
esac
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

icu=
for prefix in "${ICU_ROOT:-/opt/homebrew/opt/icu4c}" /usr/local/opt/icu4c /usr; do
    if [ -f "$prefix/include/unicode/ubrk.h" ]; then
        icu=$prefix
        break
    fi
done
native() {
    if [ -n "$icu" ]; then
        set -- "$1" "$2" -DBIJA_ICU -I"$icu/include" -L"$icu/lib" -licui18n -licuuc
    fi
    source_path=$1
    binary_path=$2
    shift 2
    "${CXX:-clang++}" -std=gnu++20 -Werror=return-type -Werror=switch -I"$root/bootstrap" "$source_path" -o "$binary_path" "$@"
}

# The frontend emits one #error CODE LINE COLUMN MESSAGE before stopping.
# Report it against the original file (or editor buffer), before invoking C++.
check_translation() (
    diagnostic=$(sed -n '/^#error E_[A-Z_]* [0-9][0-9]* [0-9][0-9]* /{p;q;}' "$2")
    [ -n "$diagnostic" ] || exit 0
    read -r marker code line column message <<END
$diagnostic
END
    printf '%s:%s:%s [%s] %s\n' "$1" "$line" "$column" "$code" "$message" >&2
    awk -v row="$line" -v col="$column" '
        NR == row {
            sub(/\r$/, "")
            caret = col - 1
            while (match($0, /\t/)) {
                width = 4 - (RSTART - 1) % 4
                if (RSTART <= caret) caret += width - 1
                sub(/\t/, sprintf("%*s", width, ""))
            }
            print
            printf "%*s^\n", caret, ""
            exit
        }
    ' < "${3:-$1}" >&2
    exit 1
)

# Emit each dependency once in postorder, so a type reached through two
# imports has one definition. Only module identifiers become path components.
dependencies() (
    sed -n 's|^// bija_import \([a-z][a-z0-9_]*\)$|\1|p' "$2" > "$2.imports"
    while IFS= read -r module; do
        case "$4" in
            *":$module:"*) echo "E_CYCLE: $4$module" >&2; exit 1 ;;
        esac
        dep="$1/$module.bija"
        if [ ! -f "$dep" ]; then
            echo "E_IMPORT: $dep" >&2
            exit 1
        fi
        unit="$5/$module.cpp"
        if [ -f "$unit" ]; then continue; fi
        "$3" --module < "$dep" > "$unit"
        check_translation "$dep" "$unit"
        dependencies "$1" "$unit" "$3" "$4$module:" "$5"
        printf 'struct Unit_%s {\n' "$module" >> "$5/all"
        cat "$unit" >> "$5/all"
        printf '};\n' >> "$5/all"
    done < "$2.imports"
)
modules() (
    check_translation "$1" "$2" "${4:-$1}"
    if ! grep -q '^// bija_import ' "$2"; then exit 0; fi
    graph=$(mktemp -d "$work/graph.XXXXXXXX")
    printf '#include "runtime.hpp"\n' > "$graph/all"
    name=$(basename "$1" .bija)
    dependencies "$(dirname "$1")" "$2" "$3" ":$name:" "$graph"
    cat "$2" >> "$graph/all"
    mv "$graph/all" "$2"
)

if [ "$mode" != rebuild ]; then
    compiler=${BIJA_BOOTSTRAP:-"$root/target/bija-native"}
    if [ ! -x "$compiler" ]; then
        echo "run sh tools/selfhost.sh target/bija-native first" >&2
        exit 1
    fi
    if [ "$mode" = fmt ]; then
        if [ "$input" = - ]; then
            input=$work/stdin
            cat > "$input"
        fi
        "$compiler" --fmt < "$input" > "$work/response"
        IFS= read -r status < "$work/response" || exit 1
        if [ "$status" != OK ]; then
            echo "$input: $status" >&2
            exit 1
        fi
        sed '1d' "$work/response" > "$work/formatted"
        if [ "$compare" = no ]; then
            cat "$work/formatted"
        elif ! cmp -s "$input" "$work/formatted"; then
            echo "$input は整形が必要です" >&2
            exit 1
        fi
        exit 0
    fi
    if [ "$mode" = borrows ]; then
        source_input=$input
        if [ "$buffer" = yes ]; then
            source_input=$work/stdin
            cat > "$source_input"
        fi
        "$compiler" --contracts < "$source_input" > "$work/program.cpp"
        sed -n 's|^// bija_borrow ||p' "$work/program.cpp" > "$work/contracts"
        modules "$input" "$work/program.cpp" "$compiler" "$source_input"
        set --
        if [ -n "$icu" ]; then set -- -DBIJA_ICU -I"$icu/include"; fi
        "${CXX:-clang++}" -std=gnu++20 -Werror=return-type -Werror=switch -I"$root/bootstrap" "$@" -fsyntax-only "$work/program.cpp"
        while IFS= read -r hint; do printf '%s:%s\n' "$input" "$hint"; done < "$work/contracts"
        exit 0
    fi
    "$compiler" < "$input" > "$work/program.cpp"
    modules "$input" "$work/program.cpp" "$compiler"
    native "$work/program.cpp" "$work/program"
    case $mode in
        build) ln "$work/program" "$out" ;;
        run) "$work/program" "$@" ;;
    esac
    exit 0
fi

if [ -n "${BIJA_BOOTSTRAP:-}" ]; then
    seed=$BIJA_BOOTSTRAP
else
    seed=$work/seed
    native "$root/bootstrap/seed.cpp" "$seed"
fi

next_stage() {
    "$1" < "$source_file" > "$work/$2.cpp"
    native "$work/$2.cpp" "$work/$2"
}

next_stage "$seed" stage1
next_stage "$work/stage1" stage2
"$work/stage2" < "$source_file" > "$work/stage3.cpp"
cmp "$work/stage1.cpp" "$work/stage2.cpp"
cmp "$work/stage2.cpp" "$work/stage3.cpp"
count=0
for path in "$root"/examples/*.bija "$root"/examples/modules/main.bija "$root"/examples/sales/main.bija; do
    name=${path#"$root"/examples/}
    case "$name" in
        longer.bija|unicode.bija) if [ -z "$icu" ]; then continue; fi ;;
    esac
    count=$((count+1))
    for compiler in "$seed" "$work/stage1" "$work/stage2"; do
        "$compiler" < "$root/examples/$name" > "$work/example.cpp"
        modules "$root/examples/$name" "$work/example.cpp" "$compiler"
        if [ "$compiler" = "$seed" ]; then
            cp "$work/example.cpp" "$work/reference.cpp"
        else
            cmp "$work/reference.cpp" "$work/example.cpp"
        fi
    done
    native "$work/example.cpp" "$work/example"
    case $name in
        modules/main.bija)
            "$work/example" > "$work/actual"
            printf '25\n' > "$work/expected"
            cmp "$work/expected" "$work/actual" ;;
        sales/main.bija)
            "$work/example" < "$root/examples/sales/sales.csv" > "$work/actual"
            printf '合計 140\n' > "$work/expected"
            cmp "$work/expected" "$work/actual" ;;
        *)
            "$work/example" > "$work/actual"
            cmp "$root/examples/${name%.*}.out" "$work/actual" ;;
    esac
done
if [ -z "$icu" ]; then
    echo "ICU unavailable: skipping Unicode grapheme tests" >&2
fi
ln "$work/stage2" "$out"
echo "Bija bootstrap: stage1 = stage2 = stage3 (C++ source), $count examples passed"
