templebash @LABEL@ is a beta of 1.0. It adds nine start screen templates, among them four Galleries, 15 more moving pictures, picture frames, template search and a page of ready-made text boxes. The files are not signed. Automatic tests run on Linux, Windows and macOS, but Windows and macOS have not been tried by hand.

## What is in it

- Tabs, windows and split views, with a `/` command menu and a right-click menu.
- Eight themes, a start screen made of text art with a layout editor, and your own images turned into characters.
- Each start screen has a wide, a medium and a small size that you edit one by one. On Linux and macOS it rearranges while you resize. There are 27 templates.
- **New:** five start screens, Departures, Launch pad, Neon street, Waterfall and Lighthouse watch.
- **New:** four Galleries with framed, titled pictures and text. Gallery filmstrip takes the place of the old Gallery.
- **New:** fifteen more moving pictures, some of them animated lettering.
- **New:** a pickup truck drives past the Mars base in Control room, and Panorama moves. A built-in one you had chosen shows its new design, and your copies stay as they were.
- **New:** picture frames with a border, a title and colors, in Layout.
- **New:** search and filter the templates, each with a one-line note.
- **New:** a Text page with 15 ready-made text boxes to search and add.
- **New:** a change to the template, text boxes or layout shows on the open start screen at once. On Windows, open a new window to see it.
- **New:** a Linux AppImage for x86_64, which runs without installing.
- **Fixed:** from 100 to 111 columns, Moon valley and Big wordmark keep their boxes beside the picture.
- Suggestions while you type: the rest of a command from your history shows in gray, with a list of what can come next as a popover or a strip.
- Cursor effects: Sweep, Fire, Ice and Forest.
- Resize and crop pictures freely by dragging an edge or a corner in Layout.
- `clear` and Ctrl+L keep the start screen, and a setting turns this off. Ctrl+Backspace deletes the previous word in bash, zsh and fish.
- What your shell files print at the start is hidden with a gray notice, and a warning tells you when a program they start takes over a view.
- There are eight themes and 24 moving pictures.
- The built-in start screens stay at the left edge in a window of any width. You can search and filter the text art.
- `/plugins` and `/mcp` turn a view into a screen for the plugins and MCP servers of Claude Code and Codex, for MCP servers of Grok, Gemini CLI, Antigravity, Copilot CLI, Devin and Cursor, and for plugins of Gemini CLI, Antigravity and Copilot CLI.
- `/skills` lists, installs and removes skills.
- Add one plugin or MCP server to several agents at once, and add MCP servers by pasting JSON.
- A first-run setup that can install Claude Code, and WSL on Windows, when you tick their boxes, and a Settings window.

It runs the shell on your computer. On Windows that is bash from Git for Windows if it is installed, else Command Prompt. You can pick another one in Settings, Window. A built-in Bash is not in this version.

The [changelog](https://github.com/imhasnainizhar/templebash/blob/v@LABEL@/CHANGELOG.md) has the full list.

## Download

| System | File | To open it |
|---|---|---|
| Linux x86_64 | `templebash-@LABEL@-linux-x86_64.tar.gz` | Extract, then run `./templebash`, or `./install.sh` to add it to your menu. |
| Debian, Ubuntu | `templebash_@LABEL@_amd64.deb` | `sudo apt install ./templebash_@LABEL@_amd64.deb` |
| Linux x86_64, AppImage | `templebash-@LABEL@-x86_64.AppImage` | `chmod +x` it, then run it. Without FUSE, add `--appimage-extract-and-run`. |
| Windows 10 22H2 and later | `templebash-@LABEL@-windows-x86_64-setup.exe` | Run it. It installs for your user only, needs no administrator, adds a Start menu entry and can add templebash to PATH. |
| Windows, no install | `templebash-@LABEL@-windows-x86_64.zip` | Extract, run `templebash.exe`. |
| macOS 13 and later | `templebash-@LABEL@-macos-universal.dmg` | Open it, drag `templebash.app` onto Applications. |
| macOS, plain zip | `templebash-@LABEL@-macos-universal.zip` | Unzip, move `templebash.app` to Applications. |

The Linux builds need glibc @GLIBC@ or later, with X11 or Wayland.

`SHA256SUMS.txt` lists the checksum of each file: `sha256sum -c SHA256SUMS.txt --ignore-missing`, or on macOS `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`.

## The warnings you will see

The builds are not signed with a paid certificate, so Windows and macOS cannot tell who made them and warn you. Check the file against `SHA256SUMS.txt` first, then:

- **Windows** says "Windows protected your PC" when you run the setup program or the unzipped `templebash.exe`. Choose **More info**, then **Run anyway**.
- **macOS** blocks the first launch. Open templebash once and close the warning. Then open **System Settings**, **Privacy & Security**, and choose **Open Anyway** (the button stays for about an hour).

To remove it: on Windows, **Settings**, **Apps**, **Installed apps**; on macOS, move the app to the Trash; on Linux, `./install.sh --uninstall` or `sudo apt remove templebash`. Your settings are kept.

## Known limits

- Windows and macOS have not been tried by hand, and neither have the `/plugins`, `/mcp`, `/skills` and setup screens on Linux.
- `/plugins`, `/mcp`, `/skills` and the first setup can open up to about five seconds late when your shell is slow to start, without a message.
- On a Mac, characters outside ASCII that Option makes, such as `€` on a German keyboard, still cannot be typed at the prompt. The fields of `/plugins`, `/mcp` and `/skills` still drop `@ [ ] { } | \` made with Option.
- For Grok and Cursor, only listing, adding and removing MCP servers was tried with the real programs. Gemini CLI, Antigravity, Copilot CLI and Devin follow their documents and were never tried.
- Not offered: plugins of Grok, Devin and Cursor, skills of Codex and Cursor, updating Antigravity plugins, and servers with headers for any agent but Claude Code, Codex and Grok. The screen says where to do it instead.
- On Windows `clear` and Ctrl+L still leave a blank screen, and what shell files print at the start is not hidden. The same holds for `clear` in a shell that sends no prompt marks.
- Suggestions need a shell that marks its prompt, so `sh` and `dash` have none.
- On Windows, a change to the template, text boxes or layout does not show on a start screen that is already open. Open a new window to see it.
- In a wide but low window, Lighthouse watch has a gap above the sea.
- Lettering, box and block wordmarks, curves drawn in braille and very small drawings look poor when resized.
- On Windows the start screen does not rearrange after a resize. In a shell that does not mark its commands (sh, bash before 4.4 such as the one of macOS, fish before 4), it cannot grow back after a command has run.
- A skill cannot come from a private `https` git address. An `ssh` address works. A source with one broken skill is refused whole.
- The installs that the setup starts have been tested only with stand-in programs, not with the real installers.
- The `/` menu works in bash, zsh, Command Prompt and PowerShell, not in other shells.
- On Windows, the `/` menu stays closed while a background job runs.
- In Command Prompt and PowerShell, a built-in command typed while another command is still running is not seen, so the view can close without asking.
- On Windows, with a shell that sends no prompt marks, the paste question can stay off after a program ends without switching bracketed paste off.
- With WSL, templebash always asks before it closes a view, and the `/` menu needs a distribution whose shell sends prompt marks.
- Plugin changes can fail when npm's global folder is on a Windows network share.
- Some SVG images are refused: those with filter effects, patterns, markers or text references, clip paths or masks inside each other, two elements with the same ID, a path with more than 50,000 segments, or very many elements.
