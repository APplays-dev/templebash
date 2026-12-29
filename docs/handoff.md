# Handoff (written 2026-12-30, for an agent on this machine)

Read in this order: this file, `docs/ledger.md`, `docs/session/state.md`, `docs/session/findings.md`.
`docs/session/` is ignored by git, so it exists only in this folder.

## Where things stand
The plugin library, MCP screens, shell choice, installs in setup, Windows fixes and bundled tools
are built. The suite passed on Linux at 47c1764 (240 tests). Review is done. The review fixes were
cut off part way. Nothing after 47c1764 has been checked by the full suite or reviewed.

## Branches, stacked in this order
| branch | checked out in |
|---|---|
| scico/mcp-adapters | - |
| scico/in-terminal-library | main folder |
| scico/setup-installs | .claude/worktrees/agent-a56412aaae020a4ec |
| scico/windows-prompts | .claude/worktrees/agent-a192747f4949746a3 |
| scico/bundled-tools | .claude/worktrees/agent-ac22f5ae33ad63fcd |

`scico/fix-plugins` (.claude/worktrees/agent-ac2a4cddd1411d163) holds fix group P and is not yet
merged into the library branch.

## Next steps
1. Check findings.md groups P, L and S one by one against the code. The `wip` commits and
   fix-plugins may cover only part of a group.
2. Merge fix-plugins into in-terminal-library, then merge down the stack. In fetch.py
   (bundled-tools) also retry on `http.client.HTTPException`, if not already done.
3. Run the affected tests, the full suite, clippy and fmt at the tip.
4. Review the fix diff (47c1764..tip), including the touched screens.
5. Release prep: 0.5.0, CHANGELOG, packaging/release-notes.md, README, docs/index.md, overview.md.
6. Small stacked PRs in the order above, then release. CI green on Linux, Windows and macOS;
   bundle.yml must run before bundled-tools merges.
7. Merge and publish 0.5.0 as a pre-release (ledger U-38), with the `bundle` input OFF.

## Never
- Never push local `main` or `refs/backup/*`: they hold the history from before main was rewritten.
- Never merge origin/main into these branches as they were before the restack; use
  `git rebase --onto` (see state.md).

## Open with the user
- "5.0" is read as 0.5.0 (assumed).
- Anthropic's terms for the Claude Code checkbox are unsettled.
- A later request, the skills.sh library mode, is recorded only on the old cloud branch
  `claude/adoring-clarke-rhcb08` (its ledger row U-55, `docs/architecture/library.md`). Local copy:
  `docs/session/cloud/`. That branch has the pre-rewrite history: do not merge it. Its ledger
  numbers clash with ours.
- The cloud session started for U-39 may still be working. Check before both push.
