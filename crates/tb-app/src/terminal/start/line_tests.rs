//! The command lines of the open start screen (BH-start-39, BR-start-40, BR-start-41). Every test
//! keeps its permissions in a settings folder of its own.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fs, process};

use tb_core::action::default_shortcuts;
use tb_core::geom::GridSize;
use tb_core::id::{PieceId, TemplateId, ViewId};
use tb_core::settings::Settings;
use tb_core::template::{BoxLine, LineValue, Piece, PieceKind, TextBox};
use tb_term::ShellCommand;

use crate::terminal::{Session, Spawner, Terminal};

/// An empty folder of this test's own.
fn folder(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("tb-lines-{name}-{}", process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// A start screen with a line for each of `commands` and then the text "below", above a shell
/// that says nothing. Its permissions are those in `folder`.
fn open(folder: &Path, commands: &[&str]) -> (Terminal, Settings, Receiver<ViewId>) {
    let line = |value| BoxLine {
        label: String::new(),
        value,
    };
    let mut lines: Vec<BoxLine> = commands
        .iter()
        .map(|&c| line(LineValue::Command(c.into())))
        .collect();
    lines.push(line(LineValue::Text("below".into())));
    let mut settings = Settings::default();
    let mut template = settings.find_template(&settings.template).unwrap().clone();
    template.id = TemplateId::new("mine");
    (template.medium, template.small) = (None, None);
    template.pieces = vec![Piece {
        id: PieceId::new("box"),
        visible: true,
        x: 0,
        y: 0,
        width: 60,
        height: 0,
        kind: PieceKind::Text(TextBox {
            lines,
            ..TextBox::default()
        }),
    }];
    settings.template = template.id.clone();
    settings.own_templates.push(template);

    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: Path::new("/bin/sh").into(),
            args: vec!["-c".into(), "sleep 30".into()],
            env: Vec::new(),
            cwd: None,
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(move |id| {
            let _ = sender.send(id);
        }),
        home: None,
    };
    let mut terminal = Terminal::new(spawner, GridSize::new(112, 40), default_shortcuts());
    terminal.start_refresh.settings_file = Some(folder.join("settings.json"));
    terminal.show_start_screen(&settings);
    (terminal, settings, woken)
}

fn allow(folder: &Path, command: &str) {
    tb_store::allow_command(&folder.join("settings.json"), command).unwrap();
}

fn text(terminal: &Terminal) -> String {
    let grid = &terminal.panes(true)[0].grid;
    grid.cells().iter().map(|c| c.ch).collect()
}

fn row_of(terminal: &Terminal, what: &str) -> usize {
    let at = text(terminal);
    let byte = at.find(what).unwrap_or_else(|| panic!("no {what} in {at}"));
    let columns = usize::from(terminal.panes(true)[0].grid.size().cols);
    at[..byte].chars().count() / columns
}

/// Refreshes as if at `now` until the screen is as `done` wants it.
fn wait(terminal: &mut Terminal, now: Instant, done: impl Fn(&str) -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        terminal.refresh_start_screen(now, || false);
        if done(&text(terminal)) {
            return;
        }
        assert!(Instant::now() < until, "{}", text(terminal).trim_end());
        thread::sleep(Duration::from_millis(10));
    }
}

/// Long enough for a command that was started to have written its mark.
fn settle() {
    thread::sleep(Duration::from_millis(300));
}

/// BR-start-40. Bugs: a command runs that nobody allowed; the permission for one text lets another
/// run.
#[test]
fn a_command_runs_only_as_exactly_the_text_that_was_allowed() {
    let folder = folder("not-allowed");
    let mark = folder.join("ran");
    let command = format!("printf x > '{}'; printf hi", mark.display());
    allow(&folder, &format!("{command} "));
    let (mut terminal, _, _woken) = open(&folder, &[&command]);

    terminal.refresh_start_screen(Instant::now(), || false);
    settle();
    terminal.refresh_start_screen(Instant::now(), || false);

    assert!(!mark.exists(), "it ran");
    let seen = text(&terminal);
    assert!(seen.contains("command not allowed"), "{seen}");
    fs::remove_dir_all(folder).unwrap();
}

/// BH-start-39. Bugs: an allowed command never shows; a screen without readings is not brought up
/// to date; the prompt waits for the command.
#[test]
fn an_allowed_command_shows_its_first_line() {
    let folder = folder("first-line");
    let command = "printf 'first\\nsecond'";
    allow(&folder, command);
    let (mut terminal, _, woken) = open(&folder, &[command]);
    let seen = text(&terminal);
    assert!(
        seen.contains('…') && !seen.contains("not allowed"),
        "{seen}"
    );

    let now = Instant::now();
    let due = terminal.refresh_start_screen(now, || false);
    assert_eq!(due, Some(now + Duration::from_secs(2)));
    woken.recv_timeout(Duration::from_secs(5)).unwrap();
    wait(&mut terminal, now, |seen| seen.contains("first"));

    let seen = text(&terminal);
    assert!(!seen.contains("second") && !seen.contains('…'), "{seen}");
    fs::remove_dir_all(folder).unwrap();
}

/// BR-start-40. Bugs: a command keeps running after its permission is taken back; allowing it
/// again needs a restart.
#[test]
fn permission_counts_at_the_next_run() {
    let folder = folder("taken-back");
    let runs = folder.join("runs");
    let command = format!("printf . >> '{}'; printf hi", runs.display());
    allow(&folder, &command);
    let (mut terminal, _, _woken) = open(&folder, &[&command]);
    let start = Instant::now();
    wait(&mut terminal, start, |seen| seen.contains("hi"));

    tb_store::take_back_command(&folder.join("settings.json"), &command).unwrap();
    let later = start + Duration::from_secs(30);
    terminal.refresh_start_screen(later, || false);
    settle();
    let seen = text(&terminal);
    assert!(seen.contains("command not allowed"), "{seen}");
    assert_eq!(fs::read_to_string(&runs).unwrap(), ".");

    allow(&folder, &command);
    let again = later + Duration::from_secs(30);
    wait(&mut terminal, again, |seen| {
        seen.contains("hi") && fs::read_to_string(&runs).unwrap() == ".."
    });
    fs::remove_dir_all(folder).unwrap();
}

/// BR-start-38, BR-start-41. Bugs: a command that fails leaves its old value on screen; clearing it
/// moves the rows below; its line stays at the next layout.
#[test]
fn a_command_that_fails_clears_its_value_in_place() {
    let folder = folder("fails");
    let flag = folder.join("flag");
    let command = format!(
        "test -e '{0}' && exit 1; printf x > '{0}'; printf hi",
        flag.display()
    );
    allow(&folder, &command);
    let (mut terminal, settings, _woken) = open(&folder, &[&command]);
    let start = Instant::now();
    wait(&mut terminal, start, |seen| seen.contains("hi"));
    let below = row_of(&terminal, "below");

    let later = start + Duration::from_secs(30);
    wait(&mut terminal, later, |seen| !seen.contains("hi"));
    let seen = text(&terminal);
    assert!(
        !seen.contains('…') && !seen.contains("not allowed"),
        "{seen}"
    );
    assert_eq!(row_of(&terminal, "below"), below, "{seen}");

    terminal.redraw_start_screen(&settings);
    assert_eq!(row_of(&terminal, "below"), below - 1, "{}", text(&terminal));
    fs::remove_dir_all(folder).unwrap();
}

/// BR-start-41. Bug: a command runs for a start screen that nobody sees.
#[test]
fn no_command_runs_out_of_view() {
    let folder = folder("unseen");
    let mark = folder.join("ran");
    let command = format!("printf x > '{}'", mark.display());
    allow(&folder, &command);
    let (mut terminal, _, _woken) = open(&folder, &[&command]);
    assert_eq!(
        terminal.refresh_start_screen(Instant::now(), || true),
        None,
        "minimised"
    );
    let view = terminal.tabs.active_mut().and_then(Session::view_mut);
    view.unwrap().feed_output("\r\n".repeat(60).as_bytes());

    assert_eq!(
        terminal.refresh_start_screen(Instant::now(), || false),
        None
    );
    settle();
    assert!(!mark.exists(), "it ran");
    fs::remove_dir_all(folder).unwrap();
}
