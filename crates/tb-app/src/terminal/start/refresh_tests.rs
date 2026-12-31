use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use tb_core::action::default_shortcuts;
use tb_core::geom::GridSize;
use tb_core::id::{PieceId, TemplateId, ViewId};
use tb_core::settings::Settings;
use tb_core::template::{BoxLine, Field, LineValue, Piece, PieceKind, TextBox};
use tb_term::ShellCommand;

use crate::terminal::{Session, Spawner, Terminal};

/// A start screen that shows `field`, which still says `before`, above a shell that says nothing.
fn open(field: Field, before: &str) -> (Terminal, Settings, Receiver<ViewId>) {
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
            lines: vec![BoxLine {
                label: "Now".into(),
                value: LineValue::Field(field),
            }],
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
    terminal.start_values.insert(field, before.to_owned());
    terminal.show_start_screen(&settings);
    (terminal, settings, woken)
}

fn text(terminal: &Terminal) -> String {
    let grid = &terminal.panes(true)[0].grid;
    grid.cells().iter().map(|c| c.ch).collect()
}

/// BH-start-37. Bugs: the open screen keeps the values it opened with; a new value moves the
/// cursor.
#[test]
fn the_open_start_screen_takes_new_values() {
    let (mut terminal, _, woken) = open(Field::Processes, "not read");
    let cursor = terminal.panes(true)[0].grid.cursor.pos;
    assert!(text(&terminal).contains("not read"));

    let started = Instant::now();
    let due = terminal.refresh_start_screen(started, || false);
    assert_eq!(due, Some(started + Duration::from_secs(2)));
    woken.recv_timeout(Duration::from_secs(5)).unwrap();
    terminal.refresh_start_screen(started, || false);

    assert!(!text(&terminal).contains("not read"), "{}", text(&terminal));
    assert_eq!(terminal.panes(true)[0].grid.cursor.pos, cursor);
}

/// BH-start-37. Bug: the computer is read for a start screen that nobody sees.
#[test]
fn nothing_is_read_out_of_sight_minimised_or_turned_off() {
    let now = Instant::now();
    let quiet = |woken: &Receiver<ViewId>| woken.recv_timeout(Duration::from_millis(300)).is_err();

    let (mut terminal, mut settings, woken) = open(Field::Processes, "not read");
    assert_eq!(terminal.refresh_start_screen(now, || true), None);
    assert!(quiet(&woken), "minimised");

    settings.start_screen = false;
    terminal.follow_start_screen(&settings);
    assert_eq!(terminal.refresh_start_screen(now, || false), None);
    assert!(quiet(&woken), "turned off");

    let (mut terminal, _, woken) = open(Field::Processes, "not read");
    let view = terminal.tabs.active_mut().and_then(Session::view_mut);
    view.unwrap().feed_output("\r\n".repeat(60).as_bytes());
    assert_eq!(terminal.refresh_start_screen(now, || false), None);
    assert!(quiet(&woken), "scrolled away");
}
