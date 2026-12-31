<p align="center">
  <img src="packaging/icon/templebash.svg" width="128" alt="templebash logo: a green temple made of blocks, with a prompt cursor in its doorway">
</p>

<h1 align="center">templebash</h1>

<p align="center">A Bash-like terminal with customizable themes, split views and a start screen you can design.</p>

<p align="center">
  <img src="docs/images/start-gallery.png" width="800" alt="The Gallery triptych start screen in the Midnight theme: three framed pictures drawn in characters, a rocket lifting off, a waterfall and a windmill under two moons on Mars, each with a short caption, above the prompt">
</p>

templebash runs the shell that is already on your computer. Around it you get a start screen made of text art, a `/` command menu, and a Settings window for the parts you would otherwise edit by hand.

**1.0.0-beta.3 is a beta.** The files are not signed. Automatic tests run on Linux, Windows and macOS, and we have tested this beta by hand on Linux and macOS. Windows is still left to test. Read the [known limits](docs/known-limits.md) before you rely on it.

## Start screens and themes

Two of the filled start screens, in Midnight, the black theme, and in Organic, the warm light one. In the app the antenna sends its signal, the planet turns and the train rolls.

| | Midnight | Organic |
|---|---|---|
| **Control room**, with the Mars station | <img src="docs/images/start-mars-midnight.png" width="400" alt="Control room in Midnight, on black: a pickup truck driving past a Mars base with two domes, solar panels and an antenna sending radio waves, beside boxes for system, load and chips"> | <img src="docs/images/start-mars-organic.png" width="400" alt="Control room in Organic, on cream: the same truck, Mars base and boxes in dark, olive and clay colors"> |
| **Magazine**, with the train | <img src="docs/images/start-train-midnight.png" width="400" alt="Magazine in Midnight, on black: a train crossing a bridge under the moon and a ringed planet, among boxes for commands, keys, system and load"> | <img src="docs/images/start-train-organic.png" width="400" alt="Magazine in Organic, on cream: the same train, planet and boxes in dark, olive and clay colors"> |

##### AND MUCH MORE!

## Install

Download a file from the [releases page](https://github.com/imhasnainizhar/templebash/releases).

| System | File | To install |
|---|---|---|
| Debian and Ubuntu | `templebash_1.0.0-beta.3_amd64.deb` | `sudo apt install ./templebash_1.0.0-beta.3_amd64.deb` |
| Other Linux, x86_64 | `templebash-1.0.0-beta.3-linux-x86_64.tar.gz` | Extract it and run `./install.sh`. |
| Linux x86_64, without installing | `templebash-1.0.0-beta.3-x86_64.AppImage` | `chmod +x` the file, then run it. |
| Windows 10 22H2 or later | `templebash-1.0.0-beta.3-windows-x86_64-setup.exe` | Run it. For Linux commands, install [Git for Windows](https://git-scm.com/download/win) first. |
| macOS 13 or later | `templebash-1.0.0-beta.3-macos-universal.dmg` | Open it and drag templebash onto **Applications**. |

Windows and macOS warn you the first time, because the files are not signed. [Install, check and remove](docs/install.md) shows how to check your download, open it anyway, run it without installing, and build it from source.

## What you can do

- **Design the start screen.** 28 templates, each with a wide, a medium and a small size, a drag-and-drop editor, text art that moves, and your own images turned into characters. Resize and crop any picture by dragging its edges and corners.
- **Pick a theme.** Midnight, Daylight, Organic, Mars, Forest, Ocean, Dusk and Blossom, or a copy with your own colors.
- **See suggestions while you type.** The rest of a command from your history in gray, and a list of what can come next.
- **Choose a cursor effect.** Sweep, Fire, Ice or Forest.
- **Split a tab** into views, each with its own shell.
- **Type `/` on an empty prompt** for the command menu, or right-click.
- **Manage your coding agents.** `/plugins`, `/mcp` and `/skills` open screens for Claude Code, Codex, Gemini CLI, Antigravity, Copilot CLI, Grok, Devin and Cursor. [Not every agent has all three](docs/guide.md#plugins-mcp-servers-and-skills-of-your-agents).

<p align="center">
  <img src="docs/images/splits.png" width="800" alt="One tab split into three views: a source file on the left, git log at the top right and another file at the bottom right">
</p>

templebash uses the shell of your system: `$SHELL` on Linux and macOS, and bash from Git for Windows, or else Command Prompt, on Windows. You can pick another one in Settings.

## Documentation

- [Guide](docs/guide.md): first steps, every feature, settings and the log
- [Keyboard shortcuts](docs/shortcuts.md)
- [Known limits](docs/known-limits.md)
- [Install, check and remove](docs/install.md), and build from source
- [Changelog](CHANGELOG.md)

## Privacy

templebash has no account, no tracking and no network code of its own. Programs you run in it, including the plugin tools, use the network as usual.

## License

templebash is under the [MIT License](LICENSE). The built-in JetBrains Mono font is under the SIL Open Font License, and its text comes with every download.
