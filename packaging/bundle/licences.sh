#!/usr/bin/env bash
# The licence text, exact version and source address of each bundled program (BR-shell-11).
#   licences.sh write <bundle> <name> <version> <source-address> [licence-file...]
#   licences.sh check <bundle> <list> [--open <name>]...
# <list> names one program per line, with the licence files it must have. A source address of OPEN
# is a missing one. --open lets a named program through with what it lacks, for test builds that
# are not handed to anybody; the release build passes none.
set -euo pipefail

usage() {
    echo 'usage: licences.sh write|check <bundle> ...' >&2
    exit 2
}
[[ $# -ge 2 ]] || usage
mode=$1 bundle=$2
shift 2

case $mode in
write)
    [[ $# -ge 3 ]] || usage
    name=$1 version=$2 source=$3
    shift 3
    dir=$bundle/licenses/$name
    mkdir -p "$dir"
    printf 'name: %s\nversion: %s\nsource: %s\n' "$name" "$version" "$source" >"$dir/SOURCE"
    for file in "$@"; do cp "$file" "$dir/"; done
    ;;
check)
    [[ $# -ge 1 ]] || usage
    list=$1
    shift
    open=' '
    while [[ $# -gt 0 ]]; do
        [[ $1 == --open && $# -ge 2 ]] || usage
        open+="$2 "
        shift 2
    done
    failed=0 seen=0
    while read -r name files; do
        [[ -n $name && $name != '#'* ]] || continue
        seen=$((seen + 1))
        dir=$bundle/licenses/$name
        missing=()
        for file in $files; do
            [[ -s $dir/$file ]] || missing+=("licence text $file")
        done
        for field in version source; do
            value=$(sed -n "s/^$field: //p" "$dir/SOURCE" 2>/dev/null || true)
            [[ -n $value && $value != OPEN ]] || missing+=("$field")
        done
        ((${#missing[@]})) || continue
        printf -v what '%s, ' "${missing[@]}"
        if [[ $open == *" $name "* ]]; then
            echo "OPEN: $name has no ${what%, }"
        else
            echo "licences.sh: $name has no ${what%, }" >&2
            failed=1
        fi
    done <"$list"
    # An empty or unreadable list would pass everything.
    ((seen)) || { echo "licences.sh: $list names no program" >&2; exit 1; }
    exit "$failed"
    ;;
*) usage ;;
esac
