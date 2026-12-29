# Open questions for the licence check of the bundled tools (BR-shell-11)

The bundle is not released until these are answered. The release build fails on 1 and 2 by itself.

1. `msys-2.0.dll` (Windows, the MSYS2/Cygwin runtime): the PortableGit folder holds no licence text for it. Which licence applies, which text must ship, and where is the source of this build? Put the text in `licenses/msys2-runtime/COPYING` and the address in `windows-components.txt`.
2. Windows bash and GNU tools: where is the exact source of these builds, and are they patched? `etc/package-versions.txt` in the bundle lists the package revisions. Put each address in `windows-components.txt` in place of `OPEN`.
3. Their licence texts are copied from the pinned GNU tarballs, not from the packages of these builds, and the versions differ for some (coreutils). Is that enough?
4. The Windows folder also ships programs and libraries with no entry in `windows-components.txt` (OpenSSH, curl, OpenSSL, nano, file and others). Some have a text under `usr/share/licenses` or `ucrt64/share/licenses`; none has a recorded source address. What must be added?
5. How is the source offered with a release: a link to the publisher, or a copy on our release page? For how long?
6. Is shipping these as separate programs beside the MIT-licensed app, in one installer and one app bundle, acceptable as built?
