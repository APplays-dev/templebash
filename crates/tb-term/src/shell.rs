//! Which shell a view runs, and the keys that depend on it.

use alacritty_terminal::term::TermMode;
use tb_core::input::{Key, KeyEvent, Modifiers};

use crate::{ShellCommand, input, integration};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShellKind {
    Bash,
    Zsh,
    Fish,
    PowerShell,
    Cmd,
    #[default]
    Other,
}

impl ShellKind {
    pub(crate) fn of(command: &ShellCommand) -> Self {
        match integration::name(command).as_str() {
            "bash" => Self::Bash,
            "zsh" => Self::Zsh,
            "fish" => Self::Fish,
            "powershell" | "pwsh" => Self::PowerShell,
            "cmd" => Self::Cmd,
            _ => Self::Other,
        }
    }
}

/// The bytes for a key press in a view of this shell.
///
/// At a shell, Ctrl+Backspace is sent as Alt+Backspace, which deletes the previous word there
/// (BH-term-17). ConPTY reads `0x08` as Ctrl+Backspace for Windows' own shells, and full-screen
/// programs have their own bindings for it.
pub(crate) fn key(shell: ShellKind, mode: TermMode, event: &KeyEvent) -> Option<Vec<u8>> {
    let word = event.key == Key::Backspace
        && event.mods.contains(Modifiers::CTRL)
        && !event.mods.contains(Modifiers::SUPER)
        && !mode.contains(TermMode::ALT_SCREEN)
        && !matches!(shell, ShellKind::Cmd | ShellKind::PowerShell);
    if word {
        return Some(b"\x1b\x7f".to_vec());
    }
    input::key(mode, event)
}

/// What `event` says about where the text typed next goes, at a prompt. `Some(true)`: the shell
/// may now read something other than its command line, such as a history search, with the cursor
/// still where the line starts. `Some(false)`: it is back at an empty line. `None`: neither.
pub(crate) fn reads_aside(shell: ShellKind, event: &KeyEvent) -> Option<bool> {
    let ctrl = event.mods.contains(Modifiers::CTRL);
    // AltGr counts as Ctrl with Alt on Windows and types text; either one alone makes a chord.
    let chord = ctrl != event.mods.contains(Modifiers::ALT);
    match event.key {
        // The Windows shells clear the line on Escape.
        Key::Escape => Some(!matches!(shell, ShellKind::Cmd | ShellKind::PowerShell)),
        Key::Char(c) if chord => match c.to_ascii_lowercase() {
            'c' | 'u' if ctrl => Some(false),
            // These only move, delete, give up or draw again.
            'a' | 'b' | 'd' | 'e' | 'f' | 'g' | 'h' | 'k' | 'l' | 'w' if ctrl => None,
            'b' | 'd' | 'f' if !ctrl => None,
            _ => Some(true),
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: Ctrl+Backspace stops deleting a word in an editor, Command Prompt or PowerShell.
    #[test]
    fn full_screen_programs_and_windows_shells_keep_ctrl_backspace() {
        let event = KeyEvent {
            key: Key::Backspace,
            mods: Modifiers::CTRL,
            text: None,
            repeat: false,
        };
        for (shell, mode) in [
            (ShellKind::Bash, TermMode::ALT_SCREEN),
            (ShellKind::Cmd, TermMode::empty()),
            (ShellKind::PowerShell, TermMode::empty()),
        ] {
            assert_eq!(key(shell, mode, &event), Some(vec![0x08]), "{shell:?}");
        }
    }
}
