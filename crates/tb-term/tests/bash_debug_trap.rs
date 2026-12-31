//! The user's DEBUG trap in bash, with command timers and titles made from `BASH_COMMAND`.
#![cfg(unix)]

mod common;

use std::thread;
use std::time::Duration;

use common::{Setup, Shell};

/// Without the `PROMPT_COMMAND` of the system's files, which would differ from machine to machine.
fn bash(bashrc: &str) -> Shell {
    let bashrc = format!("unset PROMPT_COMMAND\n{bashrc}");
    let mut shell = Shell::start(Setup {
        files: &[(".bashrc", &bashrc)],
        ..Setup::default()
    });
    shell.wait_empty_prompt();
    shell
}

// Bug: our hook after the user's `PROMPT_COMMAND` sets the trap off, so a command timer counts the
// time spent at the prompt (issue 142).
#[test]
fn a_command_timer_does_not_count_the_time_at_the_prompt() {
    let timer = "timer_start() { timer=${timer:-$SECONDS}; }\n\
                 timer_stop() { timer_show=$((SECONDS - timer)); unset timer; }\n";
    let kept = "PS1='[last: ${timer_show}s] $ '\nPROMPT_COMMAND=timer_stop\n";
    let rebuilt = "rebuild() { timer_stop; PS1=\"[last: ${timer_show}s] \\$ \"; }\n\
                   PROMPT_COMMAND=rebuild\n";
    let trap = "trap timer_start DEBUG";
    for (rc, typed) in [
        (format!("{timer}{kept}{trap}\n"), None),
        (format!("{timer}{rebuilt}{trap}\n"), None),
        // Set after the start, as bash-preexec sets its own at the first prompt.
        (format!("{timer}{kept}"), Some(trap)),
    ] {
        let mut shell = bash(&rc);
        if let Some(line) = typed {
            shell.run(line);
        }
        thread::sleep(Duration::from_millis(2500));
        shell.run("echo ran");
        let screen = shell.screen();
        let prompt = screen.iter().rfind(|r| !r.is_empty()).unwrap();
        assert!(
            prompt == "[last: 0s] $" || prompt == "[last: 1s] $",
            "{rc}{screen:#?}"
        );
    }
}

// Bug: the title at rest names our own hook (issue 142).
#[test]
fn a_title_from_the_command_shows_only_the_users_commands() {
    let title = "PS1='$ '\ntrap 'printf \"\\033]0;%s\\007\" \"$BASH_COMMAND\"' DEBUG\n";
    let idle = "PROMPT_COMMAND='printf \"\\033]0;idle\\007\"'\n";
    for (rc, at_rest) in [(format!("{title}{idle}"), "idle"), (title.into(), "true")] {
        let mut shell = bash(&rc);
        shell.run("true");
        assert_eq!(shell.view.title(), Some(at_rest), "{rc}");
    }
}
