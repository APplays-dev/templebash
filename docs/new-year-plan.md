# Plan: from beta 3 to the New Year update

Status: parts 1 and 3 are built and go into 1.0.0, except where the tables say otherwise. Part 2, with the Windows test by hand, is left. Proposed 2027-01-01. The order comes from the beta 3 release notes: bug fixes, final consolidation, then the New Year update.

## 1. Bug fixes

Issue 208:

| Item | State |
|---|---|
| 1. A misspelled field name is ignored without a word | Fixed on `scico/fix-issue-208` |
| 2. The GPU name is the long `lspci` text | Fixed on `scico/fix-issue-208` |
| 3. A label lands on a later line of its value | Not reproduced. Needs the reporter's template |
| 4. No usage, temperature or network readings | Built, on Linux |
| 5. Custom text does not update | Built, not on Windows |
| 6. `templebash.log` is never created | Fixed on `scico/fix-issue-208`: settings problems are logged too |

From the bug hunt, issues 172 to 207, in this order:

1. 191, the only one of high severity: with powerlevel10k, the `/` menu and suggestions stop after the first command.
2. Wrong results on Linux and macOS: 178, 179, 184, 185, 186, 187, 188, 189, 198, 199, 202, 204, 173.
3. PowerShell: 172, 174. Best done together with the Windows test below.
4. The rest, all of low severity.

## 2. Final consolidation

- Test Windows by hand: install, uninstall, Command Prompt, PowerShell, Git Bash and WSL. It is the one system left.
- Try the `/plugins`, `/mcp`, `/skills` and setup screens by hand.
- Go through the review follow-ups in issues 152, 159 and 164: fix or close each.
- Bring `known-limits.md`, the guide and the rules in line with what is true then.
- Done when no high or medium bug is open and all three systems have been tried by hand.

## 3. The New Year update

| Part | What | Watch out for |
|---|---|---|
| Live system readings (208, item 4) | Fields for CPU and GPU usage and temperature, network speed and totals, and the disk name | Read once, a speed or usage says little, so this needs the refresh below. Linux first: the sources differ on macOS and Windows, and a field with no value is left out as today. Reading local counters keeps BR-scope-01 (no network use) |
| Values that refresh (208, item 5) | The start screen updates its readings while it is in view | Must not disturb text being typed or use the processor when out of view. On Windows an open start screen cannot be redrawn yet |
| A value from a command (208, item 5) | A line shows what a command of yours prints | A shared template could then run a program. Commands must be off until the user allows them, with a time limit |
| Scrollbar (163) | One scrollbar in views, plugin screens, Settings and menus | Must not change the number of columns |
| Scroll speed (162) | A setting, and a good default on Linux | Find out first what feels wrong, and on which desktop |

Suggested order: refresh, readings, scroll speed, scrollbar, commands last.

An older templebash leaves out a template with a field it does not know. From the fix for 208 on, it says so.

## Decided on 2027-01-01

- The New Year update is part of 1.0.0.
- A value from a command is wanted. A command runs only after the user allows its exact text on this computer.
