#!/usr/bin/env bash
# The bundled bash, GNU tools and Git for Windows: the pinned PortableGit, trimmed. Runs in Git
# Bash on Windows, with 7z and Python.
#   build-windows.sh <work-dir> <bundle-dir> [--open <name>]...
# <bundle-dir> must not exist; templebash looks for it as `sh` beside templebash.exe. The arguments
# after it go to the licence check, which ends the build when something is missing.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[[ $# -ge 2 ]] || { echo 'usage: build-windows.sh <work-dir> <bundle-dir> [--open <name>]...' >&2; exit 2; }
mkdir -p "$1"
# GNU tar reads `D:` as the name of another computer, so the path is made Git Bash's own.
work=$(cd "$1" && pwd) out=$2
shift 2
[[ ! -e $out ]] || { echo "$out is there already" >&2; exit 1; }
portable=PortableGit-2.56.1.2-64-bit.7z.exe
tarballs=(bash-5.3.tar.gz coreutils-9.12.tar.xz findutils-4.11.0.tar.xz sed-4.10.tar.xz
    grep-3.12.tar.xz gawk-5.4.2.tar.xz tar-1.35.tar.xz gzip-1.15.tar.xz diffutils-3.12.tar.xz
    less-710.tar.gz)
# The GNU tarballs are here for their licence texts only: PortableGit has none for these programs.
python "$here/fetch.py" "$portable" "${tarballs[@]}" --pins "$here/pins.txt" --out "$work/dl"

mkdir -p "$out"
out=$(cd "$out" && pwd)
# 7-Zip opens the self-extracting archive; the stub's own -o switch extracted nothing.
MSYS_NO_PATHCONV=1 7z x -y -bd -bso0 "-o$(cygpath -w "$out")" "$(cygpath -w "$work/dl/$portable")"
# What the archive would run after extracting itself. Away from this Git Bash's own tools. It
# ended with 1 in the proof, so its result is shown and not trusted.
(cd "$out" && MSYS_NO_PATHCONV=1 timeout 240 env -u MSYSTEM PATH=/c/Windows/System32:/c/Windows \
    cmd.exe /c post-install.bat) || echo "post-install.bat ended with $?"

# Licence texts inside the doc folders move to share/licenses before the docs go.
for share in usr/share ucrt64/share; do
    docs=$out/$share/doc
    [[ -d $docs ]] || continue
    find "$docs" -type f \( -name 'COPYING*' -o -name 'LICENSE*' -o -name 'LICENCE*' -o -name 'COPYRIGHT*' \
        -o -name 'CYGWIN_LICENSE*' -o -name 'NOTICE*' -o -name 'UNLICENSE*' \) -print0 |
        while IFS= read -r -d '' file; do
            rel=${file#"$docs"/}
            mkdir -p "$out/$share/licenses/${rel%%/*}"
            cp -n "$file" "$out/$share/licenses/${rel%%/*}/"
        done
done

# What a terminal does not need.
trim=(
    # The distribution's own launchers and notes.
    git-bash.exe git-cmd.exe post-install.bat ReleaseNotes.html README.portable
    # A terminal emulator and editors: templebash is the terminal.
    usr/bin/mintty.exe usr/share/mintty usr/bin/vim.exe usr/bin/vimdiff.exe usr/bin/vi.exe
    usr/bin/view.exe usr/bin/ex.exe usr/bin/rvim.exe usr/bin/rview.exe usr/bin/xxd.exe usr/share/vim
    # Documentation, manual pages, translations.
    usr/share/doc usr/share/man usr/share/info usr/share/locale usr/share/bash-completion
    ucrt64/share/doc ucrt64/share/man ucrt64/share/info ucrt64/share/locale
    # Tcl/Tk programs (git gui, gitk).
    ucrt64/share/git-gui ucrt64/share/gitk ucrt64/share/gitweb ucrt64/bin/gitk ucrt64/bin/git-gui.exe
    ucrt64/libexec/git-core/git-gui ucrt64/libexec/git-core/git-gui--askpass
    ucrt64/libexec/git-core/git-citool 'ucrt64/lib/tcl8*' 'ucrt64/lib/tk8*' 'ucrt64/lib/tcl*.dll'
    'ucrt64/bin/wish*.exe' 'ucrt64/bin/tcl*.dll' 'ucrt64/bin/tk*.dll'
    'ucrt64/libexec/git-core/tcl*.dll' 'ucrt64/libexec/git-core/tk*.dll'
    # Perl and the git commands written in it.
    'usr/bin/perl*.exe' 'usr/bin/*perl*' usr/lib/perl5 usr/share/perl5 ucrt64/lib/perl5 ucrt64/share/perl5
    ucrt64/libexec/git-core/git-add--interactive ucrt64/libexec/git-core/git-archimport
    ucrt64/libexec/git-core/git-cvsexportcommit ucrt64/libexec/git-core/git-cvsimport
    ucrt64/libexec/git-core/git-cvsserver ucrt64/libexec/git-core/git-send-email
    ucrt64/libexec/git-core/git-svn ucrt64/libexec/git-core/git-instaweb
    # Commit signing and git-lfs.
    'usr/bin/gpg*.exe' 'usr/bin/dirmngr*.exe' usr/bin/keyboxd.exe usr/bin/kbxutil.exe
    usr/bin/watchgnupg.exe ucrt64/bin/git-lfs.exe
    # Git Credential Manager with its UI libraries, and git's servers.
    'ucrt64/bin/git-credential-manager*' 'ucrt64/libexec/git-core/git-credential-manager*'
    ucrt64/bin/libSkiaSharp.dll ucrt64/libexec/git-core/libSkiaSharp.dll
    ucrt64/bin/libHarfBuzzSharp.dll ucrt64/libexec/git-core/libHarfBuzzSharp.dll
    ucrt64/bin/av_libglesv2.dll ucrt64/libexec/git-core/av_libglesv2.dll
    ucrt64/bin/msalruntime.dll ucrt64/libexec/git-core/msalruntime.dll
    ucrt64/libexec/git-core/git-daemon.exe ucrt64/libexec/git-core/git-http-backend.exe
    ucrt64/libexec/git-core/git-http-push.exe ucrt64/libexec/git-core/git-imap-send.exe
    ucrt64/libexec/git-core/git-remote-ftp.exe ucrt64/libexec/git-core/git-remote-ftps.exe
    ucrt64/bin/scalar.exe ucrt64/libexec/git-core/scalar.exe
)
shopt -s nullglob
for item in "${trim[@]}"; do
    [[ -n $item && $item != *[[:space:]]* ]] || { echo "bad trim item: '$item'" >&2; exit 1; }
    # Unquoted so that the patterns match.
    for match in "$out"/$item; do rm -rf -- "$match"; done
done
shopt -u nullglob

# The credential helper's program is gone, so its setting goes too.
git=$out/ucrt64/bin/git.exe
"$git" config --system --unset-all credential.helper || true
! "$git" config --system --get credential.helper || { echo 'credential.helper is still set' >&2; exit 1; }

# Licences: each program's own version line, its text, and where its source is.
first_line() {
    local text
    text=$("$@" </dev/null)
    text=${text%%$'\n'*}
    printf '%s' "${text%$'\r'}"
}
texts=$work/texts
while read -r name program source tarball; do
    [[ -n $name && $name != '#'* ]] || continue
    ask=--version
    [[ $name != msys2-runtime ]] || ask=-r
    version=$(first_line "$out/$program" "$ask")
    rm -rf "$texts" && mkdir -p "$texts"
    case $tarball in
    git) cp "$out/LICENSE.txt" "$texts/" ;;
    # Nothing pinned has its text; a legal check adds it here (legal-questions.md).
    -) [[ ! -d $here/licenses/$name ]] || cp "$here/licenses/$name"/* "$texts/" ;;
    *)
        for file in COPYING LICENSE; do
            [[ $file == COPYING || $name == less ]] || continue
            tar -xOf "$work/dl/$tarball" "${tarball%.tar.*}/$file" >"$texts/$file"
        done
        ;;
    esac
    shopt -s nullglob
    "$here/licences.sh" write "$out" "$name" "$version" "$source" "$texts"/*
    shopt -u nullglob
done <"$here/windows-components.txt"
"$here/licences.sh" check "$out" "$here/windows-licences.txt" "$@"
