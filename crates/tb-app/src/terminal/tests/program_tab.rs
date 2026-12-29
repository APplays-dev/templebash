//! A tab that runs one program and not a shell: the Git install on Linux uses one.

use super::*;

// Bugs: closing the tab kills the running program unasked; the tab goes away with the program and
// nobody sees what it said.
#[cfg(unix)]
#[test]
fn a_program_tab_is_guarded_while_it_runs_and_stays_when_done() {
    let mut window = Window::open();
    // The stand-in waits for a line, so it runs until the test says so.
    let script = "read line; echo stand-in ran";
    let command = ShellCommand {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        env: Vec::new(),
        cwd: None,
    };
    let report = Report::Says {
        done: "stand-in done",
        failed: "stand-in failed",
    };
    window.terminal.run_in_new_tab(command, "", report);

    window.act(Action::CloseView);
    let seen = window.screen();
    assert!(seen.contains("still running in this tab"), "{seen}");
    window.press(Key::Char('n'), Modifiers::empty(), Some("n"));

    window.press(Key::Enter, Modifiers::empty(), None);
    window.shows("stand-in ran");
    window.wait("report", |w| w.screen().contains("stand-in done"));
    assert_eq!(window.terminal.tabs.len(), 2, "{}", window.screen());
}
