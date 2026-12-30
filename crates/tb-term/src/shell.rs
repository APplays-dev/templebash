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
