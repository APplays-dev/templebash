Rev: 4 | Updated: 2026-12-31

# Architecture

Serves `rules/`. The bundled tools are checked by `packaging/bundle/commands`.

## Shape

One native Rust program, one GPU surface per window. The terminal is drawn on a character grid by our own renderer; Settings and the right-click menu are drawn by egui on the same surface.

Rejected: a web view for Settings (a second runtime on each system, two sources of truth for themes); egui for everything (loses the terminal look, U-23); forking an existing terminal (its window, config and renderer would all need replacing).

| Crate | Owns | Knows nothing about |
|---|---|---|
| `tb-core` | settings, themes, templates, text art, layout maths; pure, no I/O | windows, shells |
| `tb-store` | the settings file: load, validate, save atomically, undo and redo | drawing |
| `tb-term` | one view: pty, screen grid, scrollback, selection, prompt marks | tabs, windows |
| `tb-panes` | window, tab and split tree, focus, divider sizes | shells, drawing |
| `tb-render` | glyphs, borders, cursor animation, transparency | input, settings file |
| `tb-settings` | the Settings window and the right-click menu (egui) | shells |
| `tb-plugins` | the coding agents: plugins, MCP servers and skills, over their command lines and files | drawing |
| `tb-app` | event loop, input routing, command menu, first-run setup; wires the rest | |

Every settings change goes through one call, `Store::apply(Change)`. The terminal and Settings both read the same snapshot, so there is no second copy to keep in step.

## Decisions

| Topic | Decision | Why |
|---|---|---|
| Pty and grid | `portable-pty` 0.9, `alacritty_terminal` 0.26 | passed 10 of 10 checks on all three systems, unpatched |
| Window and GPU | `winit`, `wgpu`, `cosmic-text`, `egui` | all on all three systems |
| Resize | set the pty size and rely on either `stty size` or `$COLUMNS` | Git for Windows bash updates only `$COLUMNS` |
| Terminal replies | write the grid's `PtyWrite` events back to the pty | programs ask for the cursor position |
| Exit | poll `try_wait`, never wait for end of output | Windows gives no end of output until the pty closes |
| Output flood | reader thread with a bounded queue; draw at most once per frame | NF-scope-05 |
| `/` menu | shell integration marks the prompt (OSC 133); menu only at an empty prompt, never on the alternate screen | BH-term-09, BR-term-10 |
| Box, block and braille characters | drawn by the renderer, not taken from a font | JetBrains Mono has no braille; joins stay seamless at any size |
| Text art | the JSON in `docs/design-system/art` is built into the program | one source for preview and app |
| Shell on Windows | trimmed Git for Windows | 104 of 110 command checks, against 77 for the Rust tools; includes Git |
| Shell on macOS | bash and GNU tools built from source, movable folder | 109 of 110 with the same tools from Homebrew |
| Claude plugins | `claude plugin … --json`; account plugins have scope `synced` and open in the browser | they cannot be changed from the command line |
| Codex plugins | `codex plugin …`; on and off through `~/.codex/config.toml`, edited without touching the rest | there is no command for on and off |
| Plugin and MCP screens | drawn as cells in the view they were typed in; the shell under them stays | U-37 |
| MCP servers | read from the tools' saved settings; changes and checks go through `claude mcp` and `codex mcp` | listing starts no server (BR-mcp-04) |
| Template sizes (0.6.0) | the wide size stays where it was; medium and small are optional and otherwise follow it | old files and old versions keep working |
| Start screen after a resize (0.6.0) | lifted out before the grid reflows, laid back composed for the new width; its rows may change only at a marked prompt | programs place text by row number (BR-start-16) |
| Agents (0.6.0) | one table of what each can do; one adapter for each file format | no branches for an agent in screens |
| Secrets of MCP servers (0.6.0) | standard input or a file edit, never an argument | other programs can read arguments |
| Skills (0.6.0) | staged in a temporary folder, checked, copied beside the target, renamed | no half-copied skill (BR-skill-09) |
| Plugin output | an unknown format shows the tool's raw text and changes nothing | these command lines change often |

## Risks

| Risk | Plan |
|---|---|
| Blur and transparency differ per system | plain transparency everywhere, blur only where the system offers it |
| Real screens cannot be tested on GitHub machines | rendering is tested to an image; the user tries each build on a real computer |
| Old Windows 10 terminals, mouse and paste untested | covered in slice 2 |
| ConPTY may draw its whole screen again after a resize, over the start screen | proven on the Windows runner first; else 0.5.0 behaviour there |
| Facts about the new agents not confirmed | checked against the real program, or not offered (BR-agent-03) |
| Licences of the bundled tools | built and tested, but left out of releases until `packaging/bundle/legal-questions.md` is answered |

## Slices, one small pull request each

| # | Slice | Rules | Needs |
|---|---|---|---|
| 1 | Workspace, tests on three systems, `tb-core` types | | |
| 2 | One view: shell, grid, keys, mouse, paste, scrollback | shell-01, term-12 to 14, scope-05 | 1 |
| 3 | Renderer: text, colours, box and braille, cursor animation | term-01, 08 | 1 |
| 4 | Window, tabs, bars, input wiring: **first usable terminal** | term-02, 06, 07 | 2, 3 |
| 5 | Splits, dividers, border styles | term-03 to 05 | 4 |
| 6 | Settings file, undo, themes | set-05, 07 to 09, start-11, 12 | 1 |
| 7 | Start screen, templates, art library | start-01 to 10 | 4, 6 |
| 8 | Settings frame, Themes, Cursor, Window, Shortcuts | set-01, 02, 06, 10, term-15 | 4, 6 |
| 9 | Settings: Layout, Templates, Text art, Text, image to text | set-03, 04, 11, 12, start-07 | 7, 8 |
| 10 | `/` command menu and right-click menu | term-09 to 11 | 4 |
| 11 | Claude and Codex plugins | plug-01 to 08 | 10 |
| 12 | Bundled shell on Windows and macOS, WSL profile | shell-02 to 07 | 4, bundle proof |
| 13 | First-run setup, Claude install | shell-08 to 10 | 8, 11 |
| 14 | Installers for three systems, licences, speed checks | shell-11, scope-03, 04 | all |

## Slices of 0.6.0

In pull-request order. A slice starts when the ones it needs are merged; slices whose needs are met can run at the
same time, because no two of those share a file. Paths are under `crates/`; `L/` is `tb-app/src/library/`. "Own tests"
are new test files. Types and behaviour are in `interface-contract.md`, under the name in brackets.

| Slice | Branch | Owned files | Rules | Depends on | Done when |
|---|---|---|---|---|---|
| S1 Size types and file form (Sizes) | `scico/06-size-types` | `tb-core/src/{template,layout,start,builtin}.rs`, `tb-settings/src/{layout_screen,layout_art}.rs` and `tb-app/src/terminal/start.rs` (constructor calls, `without_art` and `drop_lowest` over all sizes), own tests | start-05, 13, 14, 18 | | a 0.5.0 file loads and saves unchanged; a template with an own size goes round; automatic draws as 0.5.0 |
| A1 Agent table (Agents) | `scico/06-agent-table` | `tb-plugins/src/{agent,lib,find}.rs`, `L/{state,view}.rs` (names and missing texts from the table) | agent-01 to 03 | | eight values in `Tool`; the table holds only facts that are known, the rest is `Elsewhere` or left out; no match on `Tool` in screens; screens as before for Claude and Codex |
| S2 Edits by size (Sizes) | `scico/06-size-edits` | `tb-core/src/change.rs`, `tb-store/src/edit.rs`, `tb-settings/src/{layout,layout_canvas,text_art,templates}.rs` (`At(Wide, …)` only), own tests | start-13, 14, set-05, 08 | S1 | editing one size leaves the others; reset and undo work; an older version keeps the template |
| A2 Shared types and empty modules (Agents, Pasted servers, Skills) | `scico/06-agent-modules` | `tb-plugins/src/{lib,agent,mcp,mcp_claude,process}.rs`, `mcp_codex.rs` renamed to `mcp_toml.rs`; new and empty, or answering "not supported": `{saved_file,json_edit,mcp_file,mcp_json,plugin_cli}.rs`, `skills/{mod,source,git,install}.rs`; `L/state.rs` (`WebTransport`) | agent-04 | A1 | every public type of the contract exists, and `holds`; the lists of adapters ask each module for its agents, so later slices do not touch `lib.rs` or `mcp.rs`; `process::Call` takes variables and runs programs that are not agents |
| S3 Settings: Wide, Medium, Small | `scico/06-size-settings` | `tb-settings/src/{layout,layout_screen,layout_canvas,layout_art,text_art,templates}.rs`, own tests | set-04, start-13, 14 | S2 | every edit goes to the chosen size; "Automatic", "Edited" and Reset show |
| S4 Twelve templates (Built-in choices) | `scico/06-templates` | `tb-core/src/builtin.rs`, new `tb-core/src/builtin_templates.rs`, own test | start-17, 10, 18 | S1 | 12, each with three sizes that fit 112, 76 and 44 columns; themes have new defaults; old ids look the same at wide |
| S5 Live start screen, Unix (The start screen in the grid) | `scico/06-live-start` | `tb-term/src/{opening,lib}.rs`, `tb-app/src/terminal/start.rs`, own tests | start-15, 16 | S1 | with bash, fish and zsh: no output row lost, repeated or reordered over many widths, at a prompt, while typing and while a program prints |
| S6 Live start screen, Windows | `scico/06-live-start-windows` | `tb-term/src/opening.rs`, own test | start-15, 16 | S5 | the Windows runner proves Held, or Windows keeps 0.5.0 and the report says so |
| A3 Shared file editing (Agents) | `scico/06-saved-file` | `tb-plugins/src/{saved_file,json_edit,codex}.rs`, own tests | mcp-16 | A2 | all but the entry stays byte for byte; a bad file is untouched; Codex changes go through `saved_file` |
| A4 JSON agents: MCP | `scico/06-mcp-json-agents` | `tb-plugins/src/mcp_file.rs`, own test | mcp-03, 04, 06, 07, 15, 16 | A3 | list, add and remove for each JSON agent in the table, over sample files |
| A5 TOML agents: MCP | `scico/06-mcp-toml-agents` | `tb-plugins/src/mcp_toml.rs`, own test | mcp-03, 06, 07, 16 | A3 | Codex as before; Grok through the same code |
| A6 Plugins of the new agents | `scico/06-plugin-agents` | `tb-plugins/src/plugin_cli.rs`, own test | agent-03, plug-07, 20 | A2 | known actions run; an unknown list changes nothing |
| A7 JSON reader (Pasted servers) | `scico/06-json-reader` | `tb-plugins/src/mcp_json.rs`, own test | mcp-13 to 15 | A2 | three forms read; no error or `Debug` text holds a value |
| K1 Skills: list, folder, install, remove (Skills) | `scico/06-skills` | `tb-plugins/src/skills/{mod,source,install}.rs`, own test | skill-02, 05 to 09 | A2 | a stopped or failed copy leaves nothing; outside links refused |
| K2 Skills from git | `scico/06-skills-git` | `tb-plugins/src/skills/git.rs`, own test | skill-03, 08 | K1 | a local test repository is staged; prompts, hooks, submodules and passwords in addresses are refused |
| A8 Checked facts (Agents) | `scico/06-agent-facts` | `tb-plugins/src/{agent,mcp_file,mcp_toml,plugin_cli}.rs`, `skills/mod.rs` | agent-01, 03, skill-06 | A4, A5, A6, K1 | every CHECK of the contract is tried on the real program, or stays "not offered". It holds up no other slice |
| L1 One change, several agents | `scico/06-library-batch` | `L/{mod,jobs,state,view}.rs`, `tb-app/src/terminal/screens.rs` | plug-16, 17, 20, mcp-17 | A2 | one permit for all; a result for each agent; cancel marks the rest |
| L2 Plugin tabs and target list | `scico/06-library-targets` | `L/{state,view,input,draw}.rs`, new `L/targets.rs` | plug-18, 19 | L1 | opens on Installed; nothing is added before a tick |
| L3 `/mcp` agent list and agent words | `scico/06-mcp-agents` | `L/{mod,state,view,input,jobs}.rs`, new `L/agents.rs`, `tb-app/src/terminal/{slash,screens}.rs` | mcp-01, 03, agent-02 | L2 | `/mcp`, `/mcp <agent>`, `/plugins <agent>` work for every installed agent |
| L4 Targets when adding a server | `scico/06-mcp-targets` | `L/{state,view,input,targets}.rs` | mcp-07, 12, 15, 17 | L3, A4, A5 | one form adds to every ticked agent; the review names those that cannot |
| L5 Paste JSON | `scico/06-mcp-paste` | `L/{state,view,input}.rs`, new `L/json_step.rs` | mcp-13, 14 | L4, A7 | several lines pasted fill the form; no value reaches a snapshot |
| L6 `/skills`: list and remove | `scico/06-skills-screen` | `L/{mod,state,view,input,jobs}.rs`, new `L/skills.rs`, `tb-app/src/{keys,terminal}.rs`, `tb-app/src/terminal/{slash,screens}.rs` | skill-01, 02, 06, 07 | L5, K1 | the list names place and agents; remove asks first |
| L7 `/skills`: add | `scico/06-skills-add` | `L/{skills,state,view,input,jobs}.rs` | skill-03 to 05, 07, 09 | L6, K2 | preview, targets and results; a same name asks |
| R1 Notes and version | `scico/06-release` | `CHANGELOG.md`, `README.md`, `Cargo.toml`, `Cargo.lock` | scope | all | version 0.6.0; what is not offered on Windows or for an agent is said |

At the same time: S1 with A1; then S2, S4 and S5 with A2; then S3 and S6 with A3, A6, A7, K1 and L1; then A4 with A5, K2 and
the next L slice, and A8 when the real programs are at hand. L1 to L7 run one after the other, because they share the library's files.
