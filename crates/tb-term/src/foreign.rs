//! What other terminals and multiplexers leave in the environment. A shell in templebash must not
//! see that one of them started it (BR-shell-15).

use std::ffi::{OsStr, OsString};
use std::path::Path;

use portable_pty::CommandBuilder;

const PREFIXES: &[&str] = &[
    "KITTY_",
    "WEZTERM_",
    "GHOSTTY_",
    "WARP_",
    "ALACRITTY_",
    "KONSOLE_",
    "ITERM_",
    "GNOME_TERMINAL_",
    "VSCODE_",
    "ZELLIJ",
    "TILIX_",
];

const NAMES: &[&str] = &[
    "VTE_VERSION",
    "LC_TERMINAL",
    "LC_TERMINAL_VERSION",
    "TERM_SESSION_ID",
    "TERMINAL_EMULATOR",
    "WT_SESSION",
    "WT_PROFILE_ID",
    "TMUX",
    "TMUX_PANE",
    "STY",
];

/// The folders in which those terminals keep their own files.
const FOLDERS: &[&str] = &[
    "kitty",
    "wezterm",
    "ghostty",
    "warp",
    "alacritty",
    "konsole",
    "iterm",
    "iterm2",
    "vscode",
    "visual studio code",
    "zellij",
    "tilix",
];

/// Where a terminal that points `ZDOTDIR` at its shell integration keeps the user's own.
const USERS_ZDOTDIR: &[&str] = &["KITTY_ORIG_ZDOTDIR", "GHOSTTY_ZSH_ZDOTDIR", "USER_ZDOTDIR"];

/// Takes what another terminal set out of the environment that `builder` inherited.
pub(crate) fn scrub(builder: &mut CommandBuilder) {
    for (name, value) in std::env::vars_os() {
        if name.to_str().is_some_and(|n| is_foreign(n, &value)) {
            builder.env_remove(&name);
        }
    }
    match zdotdir(|name| std::env::var_os(name)) {
        Some(dir) => builder.env("ZDOTDIR", dir),
        None => builder.env_remove("ZDOTDIR"),
    }
    builder.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
}

fn is_foreign(name: &str, value: &OsStr) -> bool {
    let name = if cfg!(windows) {
        name.to_ascii_uppercase()
    } else {
        name.to_owned()
    };
    if name == "TERMINFO" {
        return in_terminal_folder(Path::new(value));
    }
    // Where the user's own settings are, such as `WEZTERM_CONFIG_FILE`.
    if name.contains("CONFIG") {
        return false;
    }
    NAMES.contains(&name.as_str()) || PREFIXES.iter().any(|p| name.starts_with(p))
}

fn in_terminal_folder(path: &Path) -> bool {
    path.iter().any(|part| {
        let part = part.to_string_lossy().to_lowercase();
        FOLDERS.contains(&part.strip_suffix(".app").unwrap_or(&part))
    })
}

/// The user's own `ZDOTDIR`, from the variables that `var` gives.
pub(crate) fn zdotdir(var: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    let dir = var("ZDOTDIR")?;
    let path = Path::new(&dir);
    let integration = path.iter().any(|p| p == "shell-integration") && in_terminal_folder(path);
    // VS Code's is a folder of its own in the temporary one.
    let vscode = var("VSCODE_INJECTION").is_some() && dir.to_string_lossy().ends_with("-zsh");
    if integration || vscode {
        USERS_ZDOTDIR.iter().find_map(|&name| var(name))
    } else {
        Some(dir)
    }
}
