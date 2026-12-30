# Known limits of 1.0.0-beta.1

- The files are unsigned, so Windows and macOS warn you.
- Windows and macOS have not been tried by hand. Only the automatic tests run there.
- The `/plugins`, `/mcp`, `/skills` and setup screens have not been tried by hand on any system yet.
- `/plugins`, `/mcp`, `/skills` and the first setup can open up to about five seconds late when your shell is slow to start, without a message.
- On a Mac, characters outside ASCII that Option makes, such as `€` on a German keyboard, still cannot be typed at the prompt. The fields of `/plugins`, `/mcp` and `/skills` still drop `@ [ ] { } | \` made with Option.
- For Grok and Cursor, only listing, adding and removing MCP servers was tried with the real programs. Gemini CLI, Antigravity, Copilot CLI and Devin follow their documents and were never tried.
- Servers with headers can be added to Claude Code, Codex and Grok only.
- A skill cannot come from a private `https` git address. An `ssh` address works. A source with one broken skill is refused whole.
- On Windows the start screen does not rearrange after a resize. In a shell that does not mark its commands (sh, bash before 4.4 such as the one of macOS, fish before 4), it cannot grow back after a command has run.
- The released files do not include a built-in Bash or GNU tools yet: their licence check is not done.
- The installs that the setup starts have been tested only with stand-in programs, not with the real installers.
- The `/` menu works in bash, zsh, Command Prompt and PowerShell, not in other shells.
- On Windows, the `/` menu stays closed while a background job runs.
- In Command Prompt and PowerShell, templebash takes Enter at a prompt as the start of a command and the next prompt as its end. A built-in command typed while another command is still running is not seen, so the view can close without asking. If you change the prompt during a session, the `/` menu stays closed there and templebash can ask before closing an idle view.
- On Windows, with a shell that sends no prompt marks, the paste question can stay off after a program ends without switching bracketed paste off.
- With WSL, templebash always asks before it closes a view, and the `/` menu needs a distribution whose shell sends prompt marks.
- Plugin changes can fail when npm's global folder is on a Windows network share.
- Some SVG images are refused: those with filter effects, patterns, markers or text references, clip paths or masks inside each other, two elements with the same ID, a path with more than 50,000 segments, or very many elements.
