#!/usr/bin/env bash
# Runs the AppImage without FUSE, and looks at what AppRun hands to the program.
#   appimage-smoke.sh <dist-dir> <label> <version>
set -euo pipefail
dist=$(cd "$1" && pwd) label=$2
want="templebash $3"
app=$dist/templebash-$label-x86_64.AppImage
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

chmod +x "$app"
got=$(timeout 60 "$app" --appimage-extract-and-run --version)
[[ $got == "$want" ]] || { echo "the AppImage said '$got', not '$want'" >&2; exit 1; }
echo "ok: $app"

(cd "$work" && "$app" --appimage-extract >/dev/null)
root=$work/squashfs-root
test -s "$root/usr/share/doc/templebash/licenses/THIRD-PARTY-LICENSES.txt"
test -s "$root/usr/share/doc/templebash/licenses/appimage-runtime.txt"

# A stand-in takes the program's place and prints what reaches it, then what a shell inherits.
printf '#!/bin/sh\nprintf "argument: %%s\\n" "$@"\nexec env\n' >"$root/usr/bin/templebash"
got=$(APPDIR=$root APPIMAGE=$app ARGV0=$app OWD=$work FUSERMOUNT_PROG=fusermount \
    LD_LIBRARY_PATH=/kept "$root/AppRun" 'two words')
grep -qxF 'argument: two words' <<<"$got"
grep -qxF "PATH=$PATH" <<<"$got"
grep -qxF 'LD_LIBRARY_PATH=/kept' <<<"$got"
if grep -E '^(APPDIR|APPIMAGE|ARGV0|OWD|FUSERMOUNT_PROG)=' <<<"$got"; then
    echo "AppRun let the variables above through" >&2
    exit 1
fi
echo "ok: AppRun"
