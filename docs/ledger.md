# Scico rules ledger

Every rule, preference, constraint and decision the user stated, verbatim, in the order they said it.
Append-only: a changed rule gets a new row, and the old row's status becomes `superseded by U-xx`.
Kinds: business (filed where the project keeps its business rules), working (how we work; coding rules go to .claude/rules/ or .agent/rules/ when
the project uses them), constraint (scope, limits).

| id | said (verbatim) | kind | status | lives in |
|---|---|---|---|---|
| U-01 | "i want a full terminal with linux working commands for linux, windows and macos. commands will be exact like linux." | business | active | docs/ledger.md until rules are written |
| U-02 | "all features and settings like animated cursor and slash and cursor features and theme settings." | business | active | docs/ledger.md until rules are written |
| U-03 | "on settings, give a gui tab where user can add image, select template and layout for starting decorations and select different texts and different text box layouts. choose between responsive, max width and stack image and text on column centered or left aligned on small terminal window." | business | active | docs/ledger.md until rules are written |
| U-04 | "i want to use rust as main tech stack." | constraint | active | docs/ledger.md until architecture is written |
| U-05 | "i want to add a plugin library. like a user can manage all their plugins with / plugin command on computer of codex and claude and on desktop apps or cli or on accounts?" | business | active, scope being settled | docs/ledger.md until rules are written |
| U-06 | "and can we pre install claude and git with this." | business | active, method being settled | docs/ledger.md until rules are written |
| U-07 | "defaults are ok." (the 5 defaults: bundled shell and commands on Windows and macOS plus optional WSL profile; `/` opens a command menu that yields to real paths; start screen on each new tab, scrolls away, can be turned off; v1 leaves out AI features, accounts, cloud sync, terminal plugins, SSH manager; open source under the repo license, unsigned installers first) | business | active, plugins changed by U-05, start screen placement superseded by U-17, bundled shell and commands set by U-24 | docs/ledger.md until rules are written |
| U-08 | "no account and cloud sync. this terminals is offline." | constraint | active | docs/ledger.md until rules are written |
| U-09 | "give commands as / plugins codex or / plugins claude. these lists both commands of both side." | business | active, refines U-05 | docs/ledger.md until rules are written |
| U-10 | "claude installed by default and codex only when codex is installed by user." | business | active, Claude part changed by U-12 | docs/ledger.md until rules are written |
| U-11 | "user can signin with claude account into terminal only for this plugin management on account and local on one place." | business | active, narrow exception to U-08 | docs/ledger.md until rules are written |
| U-12 | "give option to user to install claude on setup with checkbox" | business | active, refines U-10 | docs/ledger.md until rules are written |
| U-13 | "we will also give themes for terminal like, daylight, midnight, organic, mars, forest with corresponding default set template and image. svg image and many images supported" | business | active, extends U-02 and U-03, default image style set by U-20 | docs/ledger.md until rules are written |
| U-14 | "keep multiple commits and keep pr small and multiple" | working | active | docs/ledger.md |
| U-15 | "yes give options for more styles like this as i have uploaded of text, such as bordered layout boxes with non bg and symbols drawn images. with bg transparency option." (screenshot: symbol-drawn logo left; Hardware, Software, Session boxes with titled thin borders and no fill; blurred see-through background) | business | active, extends U-03; "yes" approves the preview look | docs/ledger.md until rules are written |
| U-16 | "and multiple terminal windows in one window opening with divider border in between and adjustable windows by dragging window and multiple border styles with double border supported. this is like working in different terminals and views in one terminal view." | business | active | docs/ledger.md until rules are written |
| U-17 | "only main view opening shows the starter content." | business | active, supersedes "each new tab" in U-07 | docs/ledger.md until rules are written |
| U-18 | "keep setting ui minimal dark with grid box like ui" | business | active, refines U-03, drawn as a normal GUI per U-26 | docs/ledger.md until rules are written |
| U-19 | "keep default templates a little minimal." | business | active, refines U-03 and U-13 | docs/ledger.md until rules are written |
| U-20 | "i want text drawm images, not these solid images by default." | business | active, refines U-13 and U-15 | docs/ledger.md until rules are written |
| U-21 | "remove them from settings also" (the solid images) | business | active, extends U-20; image files in U-13 are now input that gets drawn as text | docs/ledger.md until rules are written |
| U-22 | "midnight means dark colors not blue mix." | business | active, refines U-13 | docs/ledger.md until rules are written |
| U-23 | "i want this type of styles for terminal. not real app like gui. it should give terminal feel." (screenshot: btop, a full-screen text interface: near-black, thin dim borders with titles and hotkeys in the border line, dotted graphs, dense aligned text, small green/red/yellow accents) | business | active for the terminal itself, settings excepted by U-26 | docs/ledger.md until rules are written |
| U-24 | "yes, go with real bash and gnu tools" (Windows and macOS; Linux uses what is installed; WSL profile stays optional) | constraint | active, sets the bundle in U-07 | docs/ledger.md until architecture is written |
| U-25 | "i want top and bottom bar minimal" | business | active, refines U-23 | docs/ledger.md until rules are written |
| U-26 | "i want settings. whole layout, templates and themes editable in normal looking gui settings when user open settings." | business | active, supersedes U-23 for settings only; U-18 and U-21 still hold there | docs/ledger.md until rules are written |
| U-27 | "double click or right click should work to open a menu for settings or new window like things" | business | active | docs/ledger.md until rules are written |
| U-28 | "enhance text based graphics library for user to select between. with more extended graohic which has more stuff to show and take more area" | business | active, extends U-13 and U-20; U-19 still holds for the defaults | docs/ledger.md until rules are written |
| U-29 | "Approve the design" (preview v7: terminal look, minimal bars, GUI settings, right-click menu, 42-piece text art library) | business | active; approves the design, not the start of the real build | docs/design-system/preview/ |
| U-30 | "Go, build it" (the 14 steps in docs/architecture/overview.md, a small pull request for each step; the user merges) | working | active, approves the plan and the real build | docs/architecture/overview.md |
| U-31 | "use sonnet for coding" | working | active, every coding agent runs on Sonnet, complex work included | docs/ledger.md |
| U-32 | "now start working on mcp and plugin library and remaining gaps." | business | promoted, scope settled by U-33 to U-37 | rules/plugins.md, rules/mcp.md, rules/shell.md |
| U-33 | "yes, go with your recommendations and start building." (order: plugin library, MCP, shell choice, Windows fixes, bundled tools; no registry search inside templebash, "Find servers" opens the browser; MCP list from saved settings, connects only on Check, keys hidden, on/off Codex only; bundled tools built last and not released before the licence check) | working | active, approves the build; "a Settings page" for MCP is replaced by U-37, Claude Code as a link only is replaced by U-36 | rules/, docs/session/state.md |
| U-34 | "give user in setup a option to install wsl." | business | promoted | rules/shell.md |
| U-35 | "do not show git checkbox as it must be installed." | business | promoted | rules/shell.md |
| U-36 | "show claude code checkbox then claude code must be installed during setup if opted in with reference link to antrophic policies for user to go if they want." | business | promoted, refines U-12 | rules/shell.md |
| U-37 | "plugin and mcp library should not open a new window or page but they should make that same terminal interactive with all functionality of faetures like claude code do when we hit claude in terminal." | business | promoted, refines U-05, U-09, U-32 | rules/plugins.md, rules/mcp.md |
| U-38 | "pr merge and release the versioned update 5.0 on github releases when work gets completed." | working | active; for this work it replaces "the user merges" in U-30. "5.0" read as 0.5.0, the next version after 0.4.1 (ASSUMED) | docs/ledger.md, docs/session/state.md |
| U-39 | "now shift the work on cloud session and make sure that after limit reset it continues." | working | active | docs/ledger.md |
| U-40 | "add a feature for more responsive design management of layouts and templates. give more good pre built templates and selected in default and well arranged templates." | business | active, extends U-13, U-20, U-26 | docs/ledger.md until rules are written |
| U-41 | "when user set things in one frame they stay for that such as wide and mid and small frame separate treated. each has its own alignment, sizes of boxes and art text etc." | business | active | docs/ledger.md until rules are written |
| U-42 | "and changing screen size when multiple apps open on window must shift the content live responsively." | business | active | docs/ledger.md until rules are written |
| U-43 | "by defauly open plugin library on installed tab, keep it first tab." | business | active | docs/ledger.md until rules are written |
| U-44 | "in mcp give option to open mcp a agent, user select one agent to see its mcp list instead of directly listing all servers directly." | business | active | docs/ledger.md until rules are written |
| U-45 | "in adding server, user must select agents for which they wanna add server or plugin by moving their target and selecting them by pick." | business | active | docs/ledger.md until rules are written |
| U-46 | "can we give json option in adding mcp or is it practical? if not so skip directly without fluff." | business | active; practicality being checked | docs/ledger.md until rules are written |
| U-47 | "can we support skills, plugins or mcp for other agents like cursor, grok, gemini, devin, copilots ?? do this. if user hass installed them, they show too in options or if possible user can install skills for them if installing big scope, later they apply to those agents on their installation." | business | active; formats being checked | docs/ledger.md until rules are written |
| U-48 | "do not do extra reviews and useless minor fixings if even found. report just in github issues and keep release on the way" | working | active; one review pass at most, minor findings become GitHub issues, 0.5.0 is not held for U-40 to U-47 | docs/ledger.md, docs/session/state.md |
| U-49 | "Go, build it. I build all seven parts in order, after the 0.5.0 fixes, and stop only for emergencies" | working | active, approves the 0.6.0 plan (three sizes, live resizing, 12 templates, library changes, JSON, new agents, skills) and its choices | rules/, docs/session/state.md |
| U-50 | "next time run subagents in sonnet 5.6 for simple to upper medium tasks" | working | active, refines U-31; opus only for really complex work | docs/ledger.md |
| U-51 | "we are less on limit. so u keep focusing on streamlined release and mainly on 0.6 release" | working | active, refines U-48 and U-49: fewer, larger agent jobs, one reviewer only, 0.6.0 first | docs/ledger.md, docs/session/state.md |
| U-52 | "now save all state bcz another agent might takeover on your limit hit" | working | active | docs/session/HANDOFF.md, docs/session/state.md |
| U-53 | "stop things and save for takeover" | working | superseded by U-54 | docs/session/HANDOFF.md |
| U-54 | "finish the remaining work" | working | active, ends the stop of U-53: 0.6.0 is finished and released | docs/ledger.md |
| U-55 | "create as many commits as practically possible and good of work" | working | active, refines U-14: many small commits, each a whole piece of work that builds and passes its tests | docs/ledger.md |
| U-56 | "dismiss check and release" (the start of the arm64 program after packaging, which an Intel Mac cannot do) | working | active for 0.6.0: its macOS files were built on an Intel Mac, and the release notes say what was not run | docs/ledger.md |
