#!/usr/bin/env bash
# A bundle that lacks a licence text, a version or a source address must fail the build.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
list=$work/list
printf '# comment\nbash COPYING\nless COPYING LICENSE\n' >"$list"
echo text >"$work/COPYING"
echo text >"$work/LICENSE"

# A whole bundle in a path with a space.
whole() {
    rm -rf "$work/a bundle"
    "$here/licences.sh" write "$work/a bundle" bash 5.3 https://example.invalid/bash.tar.gz "$work/COPYING"
    "$here/licences.sh" write "$work/a bundle" less 'less 710' https://example.invalid/less.tar.gz \
        "$work/COPYING" "$work/LICENSE"
}
passes() {
    "$here/licences.sh" check "$work/a bundle" "$list" "${@:2}" >/dev/null 2>&1 ||
        { echo "FAIL: $1 did not pass" >&2; exit 1; }
}
fails() {
    ! "$here/licences.sh" check "$work/a bundle" "$list" "${@:2}" >/dev/null 2>&1 ||
        { echo "FAIL: $1 passed" >&2; exit 1; }
}

whole
passes 'a whole bundle'
rm "$work/a bundle/licenses/less/LICENSE"
fails 'a missing second licence text'
passes 'a program named as open' --open less
fails 'another program named as open' --open bash
whole
: >"$work/a bundle/licenses/bash/COPYING"
fails 'an empty licence text'
whole
rm -r "$work/a bundle/licenses/bash"
fails 'a program with nothing'
whole
sed -i.bak 's/^version: .*/version: /' "$work/a bundle/licenses/bash/SOURCE"
fails 'an empty version'
whole
sed -i.bak 's/^source: .*/source: OPEN/' "$work/a bundle/licenses/bash/SOURCE"
fails 'an open source address'
whole
: >"$list"
fails 'an empty list'
echo ok
