//! zsh with a theme that rebuilds the prompt in a hook of its own, as powerlevel10k does.
#![cfg(unix)]

mod common;

use common::{Setup, Shell};
use tb_core::input::{Key, Modifiers};

/// What powerlevel10k does to the prompt: its hook stays the last one and sets `PS1` every time.
/// Ctrl+G stands for its redraw when the git status arrives.
const P10K: &str = r#"
_p9k_precmd() {
  PS1='$ '
  precmd_functions=(${precmd_functions:#_p9k_precmd} _p9k_precmd)
}
precmd_functions+=(_p9k_precmd)
_p9k_redraw() { PS1='$ '; zle .reset-prompt; }
zle -N _p9k_redraw
bindkey '^G' _p9k_redraw
"#;

// Bug: only the first prompt is marked, so after a command the `/` menu does not open and `clear`
// does not keep the start screen (issue 191).
#[test]
fn every_prompt_is_marked_under_a_theme_that_rebuilds_it() {
    let mut shell = Shell::start(Setup {
        program: "zsh",
        files: &[(".zshrc", P10K)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell.run("true");
    shell.run("echo again");
    // The prompt drawn again after the theme's own redraw.
    shell.key(Key::Char('g'), Modifiers::CTRL, None);
    shell.key(Key::Char('l'), Modifiers::CTRL, None);
    shell.wait("cleared screen", |s| {
        !s.screen().iter().any(|r| r == "again") && s.view.at_empty_prompt()
    });
}
