//! What real shells tell about themselves.
#![cfg(unix)]

mod common;

use common::{Setup, Shell, plain};
use tb_term::ShellKind;

/// Values with what would break a list that used lines or spaces to part them.
const ALIASES: &str = "alias ll='ls -la'\nalias say='echo \"a b\"\nc'\n";

#[track_caller]
fn tells(program: &str, extra: &str, kind: ShellKind, history: &str) {
    let (file, prompt) = plain(program);
    let start = format!("{prompt}{extra}");
    let mut shell = Shell::start(Setup {
        program,
        files: &[(file, &start)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    let facts = shell.view.shell_facts();
    assert_eq!(facts.kind, kind);
    assert_eq!(facts.history_file, Some(shell.path(history)));
    let alias = |name: &str| {
        let found = facts.aliases.iter().find(|(n, _)| n == name);
        found.map(|(_, value)| value.as_str())
    };
    assert_eq!(alias("ll"), Some("ls -la"), "{:?}", facts.aliases);
    assert_eq!(facts.own_ghost, kind == ShellKind::Fish);
    if kind != ShellKind::Fish {
        assert_eq!(alias("say"), Some("echo \"a b\"\nc"));
    }
}

// Bugs: suggestions read another history file than the shell's, offer no aliases, or draw a second
// gray suggestion over fish's own.
#[test]
fn bash_tells_its_history_file_and_aliases() {
    let extra = format!("HISTFILE=~/mine\n{ALIASES}");
    tells("bash", &extra, ShellKind::Bash, "mine");
}

#[test]
fn zsh_tells_its_history_file_and_aliases() {
    let extra = format!("HISTFILE=~/mine\n{ALIASES}");
    tells("zsh", &extra, ShellKind::Zsh, "mine");
}

#[test]
fn fish_tells_its_history_file_and_aliases() {
    let extra = "set -g fish_history mine\nalias ll 'ls -la'\n";
    tells(
        "fish",
        extra,
        ShellKind::Fish,
        ".local/share/fish/mine_history",
    );
}
