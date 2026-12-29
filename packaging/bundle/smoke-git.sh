#!/bin/bash
# Run by the bundled bash with only the bundle on PATH: git works from where the folder was moved
# to. The last step needs the network, for the certificates.
set -euo pipefail
work=$(mktemp -d)
trap 'cd / && rm -rf "$work"' EXIT
cd "$work"
git --version
git init -q repo
cd repo
echo hi >a.txt
git add a.txt
git -c user.name=t -c user.email=t@example.invalid commit -q -m first
git clone -q . ../clone
test -s ../clone/a.txt
echo more >>a.txt
git -c user.name=t -c user.email=t@example.invalid stash -q
git ls-remote --exit-code https://github.com/imhasnainizhar/templebash >/dev/null
echo ok
