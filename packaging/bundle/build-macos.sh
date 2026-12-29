#!/bin/bash
# The bundled bash and GNU tools for macOS, built from the pinned official tarballs for both
# processors and joined into one universal folder. Runs on an Apple silicon Mac with Rosetta.
#   build-macos.sh <work-dir> <bundle-dir>
# <bundle-dir> must not exist; templebash looks for it as Contents/Resources/sh in the app.
# <work-dir>: no spaces. A finished package in it is not built again.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[[ $# == 2 ]] || { echo 'usage: build-macos.sh <work-dir> <bundle-dir>' >&2; exit 2; }
mkdir -p "$1"
work=$(cd "$1" && pwd) out=$2
[[ $work != *[[:space:]]* ]] || { echo "configure cannot build in a path with a space: $work" >&2; exit 2; }
[[ ! -e $out ]] || { echo "$out is there already" >&2; exit 1; }

# name  tarball  configure arguments
packages=(
    "bash bash-5.3.tar.gz --disable-nls --without-bash-malloc --with-curses --without-installed-readline"
    "coreutils coreutils-9.12.tar.xz --disable-nls --disable-acl --disable-xattr --without-selinux --without-gmp --without-openssl --disable-libcap --enable-no-install-program=stdbuf"
    "findutils findutils-4.11.0.tar.xz --disable-nls --without-selinux"
    "sed sed-4.10.tar.xz --disable-nls --without-selinux --disable-acl"
    "grep grep-3.12.tar.xz --disable-nls --disable-perl-regexp"
    "gawk gawk-5.4.2.tar.xz --disable-nls --without-readline --without-mpfr --disable-extensions"
    "tar tar-1.35.tar.xz --disable-nls --without-selinux --without-posix-acls --without-xattrs LIBS=-liconv"
    "gzip gzip-1.15.tar.xz"
    "diffutils diffutils-3.12.tar.xz --disable-nls"
    "less less-710.tar.gz --with-regex=posix"
)
tarballs=()
for package in "${packages[@]}"; do
    read -r _ tarball _ <<<"$package"
    tarballs+=("$tarball")
done
python3 "$here/fetch.py" "${tarballs[@]}" --pins "$here/pins.txt" --out "$work/dl"

export MACOSX_DEPLOYMENT_TARGET=11.0
export CFLAGS="-O2 -mmacosx-version-min=11.0"
export LDFLAGS="-mmacosx-version-min=11.0"
export MAKEINFO=: HELP2MAN=:
jobs=$(sysctl -n hw.ncpu)

for arch in arm64 x86_64; do
    prefix=$work/$arch/prefix
    mkdir -p "$prefix/.built"
    # On the other processor every tool, configure tests included, runs under Rosetta.
    run=()
    [[ $arch == "$(uname -m)" ]] || run=(arch "-$arch")
    for package in "${packages[@]}"; do
        read -ra fields <<<"$package"
        name=${fields[0]} tarball=${fields[1]} args=("${fields[@]:2}")
        [[ ! -e $prefix/.built/$name ]] || { echo "== $arch $name: built before"; continue; }
        echo "== $arch $name"
        src=$work/$arch/src build=$work/$arch/build log=$work/$arch/$name
        rm -rf "$src" "$build" && mkdir -p "$src" "$build"
        tar -xf "$work/dl/$tarball" -C "$src" --strip-components=1
        (
            cd "$build"
            export CC="clang -arch $arch"
            # The system's bash is 3.2, where an empty array is an unset one.
            ${run[@]+"${run[@]}"} "$src/configure" --prefix="$prefix" ${args[@]+"${args[@]}"} >"$log.configure.log" 2>&1 ||
                { tail -n 40 "$log.configure.log"; exit 1; }
            ${run[@]+"${run[@]}"} make -j"$jobs" >"$log.make.log" 2>&1 || { tail -n 40 "$log.make.log"; exit 1; }
            ${run[@]+"${run[@]}"} make install >"$log.install.log" 2>&1 || { tail -n 40 "$log.install.log"; exit 1; }
        )
        rm -rf "$src" "$build"
        : >"$prefix/.built/$name"
    done

    # Trim a copy, so that the built prefix stays whole for the next run. lib/bash and include/bash
    # are bash's loadable examples.
    trimmed=$work/$arch/trimmed
    rm -rf "$trimmed"
    cp -R "$prefix" "$trimmed"
    rm -rf "$trimmed/.built" "$trimmed/share/man" "$trimmed/share/info" "$trimmed/share/doc" \
        "$trimmed/share/locale" "$trimmed/share/bash-completion" "$trimmed/share/gawk" "$trimmed/include" \
        "$trimmed/lib/pkgconfig" "$trimmed/lib/gawk" "$trimmed/lib/bash" "$trimmed/bin/bashbug" \
        "$trimmed/bin/gawkbug" "$trimmed"/bin/gawk-[0-9]*
    find "$trimmed" -name '*.a' -delete
    find "$trimmed" -type d -empty -delete
    [[ -e $trimmed/bin/awk ]] || ln -s gawk "$trimmed/bin/awk"
    [[ -e $trimmed/bin/sh ]] || ln -s bash "$trimmed/bin/sh"
    echo "files that hold the build prefix ($arch):"
    grep -rlF "$prefix" "$trimmed" || true
done

arm=$work/arm64/trimmed intel=$work/x86_64/trimmed
diff <(cd "$arm" && find . | sort) <(cd "$intel" && find . | sort) ||
    { echo 'the two builds have different files' >&2; exit 1; }
mkdir -p "$(dirname "$out")"
cp -R "$arm" "$out"
(cd "$arm" && find . -type f) | while read -r file; do
    file -b "$arm/$file" | grep -q 'Mach-O' || continue
    lipo -create -output "$out/$file" "$arm/$file" "$intel/$file"
    strip -x "$out/$file"
    # strip and lipo end the signature; arm64 runs nothing unsigned.
    codesign --force --sign - "$out/$file"
done
lipo "$out/bin/bash" -verify_arch arm64 x86_64
links=$(find "$out" -type l -lname '/*')
[[ -z $links ]] || { echo "links out of the folder: $links" >&2; exit 1; }
# Nothing may need a library that a Mac does not have.
needs=$(find "$out" -type f -exec sh -c 'file -b "$1" | grep -q Mach-O && otool -L "$1"' _ {} \; |
    awk '/^\t/ {print $1}' | grep -v -E '^(/usr/lib/|/System/Library/)' | sort -u || true)
[[ -z $needs ]] || { echo "needs libraries that are not the system's: $needs" >&2; exit 1; }

texts=$work/texts
for package in "${packages[@]}"; do
    read -r name tarball _ <<<"$package"
    version=${tarball%.tar.*}
    version=${version#"$name"-}
    url=$(awk -v file="/$tarball" 'substr($2, length($2) - length(file) + 1) == file {print $2}' "$here/pins.txt")
    sha=$(awk -v url="$url" '$2 == url {print $1}' "$here/pins.txt")
    rm -rf "$texts" && mkdir -p "$texts"
    files=(COPYING)
    [[ $name != less ]] || files+=(LICENSE)
    for file in "${files[@]}"; do
        tar -xOf "$work/dl/$tarball" "${tarball%.tar.*}/$file" >"$texts/$file"
    done
    "$here/licences.sh" write "$out" "$name" "$version" "$url (sha256 $sha)" "$texts"/*
done
# The source that goes with these binaries includes how they were configured.
cp "$here/build-macos.sh" "$out/licenses/"
"$here/licences.sh" check "$out" "$here/macos-licences.txt"
