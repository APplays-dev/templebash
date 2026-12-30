Rev: 5 | Updated: 2026-12-31

# Shell and commands (U-01, U-06, U-07, U-12, U-24, U-33 to U-36)

- BR-shell-01 On Linux, a view runs the user's own installed shell and commands.
- BR-shell-02 On Windows and macOS, a view runs real bash and the GNU tools that come with templebash; nothing else has to be installed.
- BR-shell-03 The command test in `packaging/bundle/commands` gives the same output as Linux, except for the differences listed in "Known differences".
- BR-shell-04 The bundled tools never replace or change the system's own tools outside templebash.
- BR-shell-05 Git works on a fresh Windows install without a separate Git install. On Linux and macOS the installed Git is used; if there is none, setup says how to get it. ASSUMED 2026-12-28
- BR-shell-06 On Windows, a WSL profile is offered only when WSL is installed. It is never the default unless the user picks it.
- BR-shell-07 The user can pick another installed shell as the default. ASSUMED 2026-12-28
- BH-shell-08 First-run setup asks for theme, start screen, "Install Claude Code" (a checkbox) and, on Windows without WSL, "Install WSL" (a checkbox). Every question can be skipped, and setup can be run again.
- BR-shell-09 Claude Code is installed during setup when its box is ticked, and only then, with Anthropic's own unmodified installer. A link to Anthropic's policies stands beside the box.
- BR-shell-12 Both boxes start unticked. ASSUMED 2026-12-30
- BR-shell-13 Git is required, so setup shows no checkbox for it. When Git is missing, setup says so and starts the system's own way of installing it. ASSUMED 2026-12-30: the way of installing
- BH-shell-14 WSL is installed with Windows' own `wsl --install`. Setup says before it starts that Windows asks for administrator rights and may need a restart.
- BH-shell-10 If the Claude or WSL install fails, for example without internet, setup says so, finishes anyway, and offers it again later.
- BR-shell-11 Bundled GPL tools ship as separate programs with their licence texts and a way to get their source. NEEDS-REVIEW (legal check before release)
- BR-shell-15 A shell in templebash does not see that another terminal program (kitty, WezTerm, Warp, tmux, VS Code and so on) started templebash or is the default: their variables are removed. The user's own settings, such as `STARSHIP_CONFIG`, stay. (U-63)
- BH-shell-16 In every view, also in new tabs and splits without a start screen, a banner of 4 rows or more that the shell's own files print before the first prompt is taken off the screen at that prompt, and one gray line says so. Fewer rows stay, because they are often errors. A setting, on by default, turns this off. Questions the files ask stay visible until answered. (U-63) ASSUMED: 4 rows
- BR-shell-17 When the shell's files open a full-screen program (tmux, zellij) before the first prompt, templebash does not stop it and shows a warning that says what took over the view. templebash never edits the user's shell files. (U-63)

## Known differences
Windows: file permission bits, `ln -s` may copy instead of link, "not executable" exit code, `env -i` with some programs, width of some emoji.
macOS: `grep -P` is not available, and `cut -c` counts characters where older Linux versions count bytes. ASSUMED 2026-12-30
