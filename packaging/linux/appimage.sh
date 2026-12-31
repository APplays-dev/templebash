#!/usr/bin/env bash
# Packs target/release/templebash into an AppImage. Needs the network: it fetches appimagetool
# and the runtime that becomes the first part of the AppImage.
#   appimage.sh <label> <licences-dir> <out-dir>
set -euo pipefail
cd "$(dirname "$0")/../.."
label=$1 licenses=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Releases of the AppImage project. Each sha256 is the digest GitHub lists for that file.
tool=$work/appimagetool
runtime=$work/runtime
fetch() {
    curl -sSfL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c
}
fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 "$tool"
fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$runtime"
chmod +x "$tool"

dir=$work/templebash.AppDir
doc=$dir/usr/share/doc/templebash
install -Dm755 packaging/linux/AppRun "$dir/AppRun"
install -Dm755 target/release/templebash "$dir/usr/bin/templebash"
install -Dm644 packaging/linux/templebash.desktop "$dir/templebash.desktop"
install -Dm644 packaging/icon/templebash.png "$dir/templebash.png"
install -Dm644 packaging/linux/templebash.desktop "$dir/usr/share/applications/templebash.desktop"
install -Dm644 packaging/icon/templebash.png "$dir/usr/share/icons/hicolor/256x256/apps/templebash.png"
install -Dm644 packaging/icon/templebash.svg "$dir/usr/share/icons/hicolor/scalable/apps/templebash.svg"
install -Dm644 LICENSE "$doc/copyright"
cp -R "$licenses" "$doc/licenses"
install -m644 packaging/licenses/appimage-runtime.txt "$doc/licenses/"

# appimagetool is an AppImage itself, and the runner may have no FUSE.
ARCH=x86_64 "$tool" --appimage-extract-and-run --no-appstream --runtime-file "$runtime" \
    "$dir" "$out/templebash-$label-x86_64.AppImage"
