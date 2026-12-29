#!/bin/sh
# Installs templebash for the current user, under ~/.local. No root needed.
#   ./install.sh              install
#   ./install.sh --uninstall  remove
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin=$HOME/.local/bin/templebash
share=$HOME/.local/share
desktop=$share/applications/templebash.desktop
png=$share/icons/hicolor/256x256/apps/templebash.png
svg=$share/icons/hicolor/scalable/apps/templebash.svg
doc=$share/doc/templebash
hicolor=$share/icons/hicolor

# A desktop may trust an icon cache that does not list the new icon yet.
refresh_icons() {
    [ -d "$hicolor" ] || return 0
    # A cache older than its folder is not used.
    touch "$hicolor"
    # Only an existing cache is rebuilt; a new one could hide other programs' later icons.
    if [ -e "$hicolor/icon-theme.cache" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t -q "$hicolor" || echo "The icon cache could not be updated." >&2
    fi
}

case ${1:-} in
--uninstall)
    rm -f "$bin" "$desktop" "$png" "$svg"
    rm -rf "$doc"
    refresh_icons
    echo "templebash is removed. Your settings were left alone."
    ;;
"")
    install -Dm755 "$here/templebash" "$bin"
    install -Dm644 "$here/templebash.png" "$png"
    install -Dm644 "$here/templebash.svg" "$svg"
    mkdir -p "$(dirname "$desktop")" "$doc"
    # The desktop session may not have ~/.local/bin on its PATH.
    # Desktop entry escaping: a quoted argument, then a string value, then %%.
    quoted=$(printf '%s' "$bin" | sed -e 's/["`$\\]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')
    run="\"$quoted\""
    # GLib looks for the program before it turns %% into %, so a path with a
    # percent sign goes to a shell as an argument.
    # shellcheck disable=SC2016 # the shell that starts the program expands $0
    case $bin in *%*) run='/bin/sh -c "exec \\"\\$0\\"" '$run ;; esac
    { grep -v '^Exec=' "$here/templebash.desktop"; printf 'Exec=%s\n' "$run"; } >"$desktop"
    cp -R "$here/LICENSE" "$here/licenses" "$doc/"
    refresh_icons
    echo "Installed $bin"
    ;;
*)
    echo "usage: $0 [--uninstall]" >&2
    exit 2
    ;;
esac
