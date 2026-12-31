#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::mpsc::Receiver;
#[cfg(unix)]
use std::{env, fs, process};

#[cfg(unix)]
use rustix::process::{Pid, test_kill_process};

use super::*;

/// Bug: a command's colours, window title or direction marks reach the start screen.
#[test]
fn only_the_text_of_the_first_line_is_kept() {
    let output = b"\x1b]0;title\x07\x1b]8;;http://x\x1b\\\x1b[1;31mred\x1b[0m\x1b(B\t\
        a\xc2\x9b2Jb\xc2\x9d0;t\xc2\x9cc\xe2\x80\xae\xe2\x81\xa6\xd8\x9c\x07\x00d \xff\r\nsecond";
    assert_eq!(
        plain_first_line(output).as_deref(),
        Some("red abcd \u{fffd}")
    );
}

/// Bug: an empty line is shown as a value, or the second line takes its place.
#[test]
fn an_empty_first_line_is_no_value() {
    for output in [&b""[..], b"\nsecond", b" \x1b[2J \n", b"\x1b]0;unended"] {
        assert_eq!(plain_first_line(output), None, "{output:?}");
    }
}

#[cfg(unix)]
fn allowed(text: &str) -> Allowed {
    Allowed::check(text, |_| true).unwrap()
}

/// What `text` gives, and how long it took.
#[cfg(unix)]
fn timed(text: &str) -> (Option<String>, Duration) {
    let started = Instant::now();
    let value = run(&allowed(text), &AtomicBool::new(false));
    (value, started.elapsed())
}

/// Whether the process is gone, or goes within a second: init takes a moment to reap an orphan.
#[cfg(unix)]
fn gone(pid: &str) -> bool {
    let pid = Pid::from_raw(pid.trim().parse().unwrap()).unwrap();
    let until = Instant::now() + Duration::from_secs(1);
    while test_kill_process(pid).is_ok() {
        if Instant::now() > until {
            return false;
        }
        thread::sleep(TICK);
    }
    true
}

#[cfg(unix)]
fn scratch(name: &str) -> PathBuf {
    env::temp_dir().join(format!("tb-command-{name}-{}", process::id()))
}

/// Bug: a program that the command started in the background runs on, or its open output holds the
/// value back until the limit.
#[cfg(unix)]
#[test]
fn what_a_command_starts_is_stopped_when_it_ends() {
    let (value, took) = timed("sleep 30 & echo $!");
    assert!(took < LIMIT, "{took:?}");
    assert!(gone(&value.unwrap()));
}

/// Bug: a command that hangs keeps running, or leaves its background program, after the limit.
#[cfg(unix)]
#[test]
fn a_command_over_the_limit_leaves_no_process() {
    let file = scratch("limit");
    let text = format!(
        "sleep 30 & echo $! > '{}'; echo early; sleep 30",
        file.display()
    );
    let (value, took) = timed(&text);
    let pid = fs::read_to_string(&file).unwrap();
    fs::remove_file(&file).unwrap();
    assert_eq!(value, None);
    assert!(took >= LIMIT && took < LIMIT * 2, "{took:?}");
    assert!(gone(&pid));
}

/// Bug: a program that left the group, and so is not stopped, keeps the reader waiting with the
/// output it holds open. It ends by itself after a second.
#[cfg(target_os = "linux")]
#[test]
fn a_program_that_keeps_the_output_open_holds_nobody_up() {
    let (value, took) = timed("setsid sleep 1 & sleep 0.2; echo hi");
    assert_eq!(value.as_deref(), Some("hi"));
    assert!(took < Duration::from_millis(900), "{took:?}");
}

/// Bug: a command that never stops printing is read for ever, or gives nothing.
#[cfg(unix)]
#[test]
fn endless_output_ends_once_enough_is_read() {
    let (value, took) = timed("yes");
    assert_eq!(value.as_deref(), Some("y"));
    assert!(took < LIMIT, "{took:?}");
}

/// Bug: what a failed command printed is shown as if it were a value.
#[cfg(unix)]
#[test]
fn a_failed_command_has_no_value() {
    assert_eq!(timed("echo half; exit 1").0, None);
}

/// Starts `text` as if at `now`, and says when its value is there.
#[cfg(unix)]
fn start(commands: &mut Commands, text: &str, now: Instant) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    commands.start(&allowed(text), now, move || {
        let _ = wake.send(());
    });
    woken
}

/// Bug: a command runs again at every reading, or twice side by side when it is slow.
#[cfg(unix)]
#[test]
fn a_command_runs_once_in_thirty_seconds_and_never_twice_at_once() {
    let file = scratch("often");
    let text = format!("echo . >> '{}'; sleep 0.3; echo hi", file.display());
    let (mut commands, now) = (Commands::default(), Instant::now());
    let first = start(&mut commands, &text, now);
    let beside = start(&mut commands, &text, now + EVERY);
    first.recv_timeout(LIMIT).unwrap();
    assert!(beside.recv().is_err(), "ran while it ran");
    assert_eq!(commands.ended(), [(text.clone(), Some("hi".to_owned()))]);

    let early = start(&mut commands, &text, now + EVERY - TICK);
    assert!(early.recv().is_err(), "ran again too soon");
    let due = start(&mut commands, &text, now + EVERY);
    due.recv_timeout(LIMIT).unwrap();
    let runs = fs::read_to_string(&file).unwrap();
    fs::remove_file(&file).unwrap();
    assert_eq!(runs.lines().count(), 2);
}

/// Bug: a command runs on after its view is closed or the program ends.
#[cfg(unix)]
#[test]
fn dropping_the_commands_stops_one_that_runs() {
    let file = scratch("dropped");
    let text = format!("sleep 30 & echo $! > '{}'; wait", file.display());
    let mut commands = Commands::default();
    let woken = start(&mut commands, &text, Instant::now());
    let until = Instant::now() + LIMIT / 2;
    let pid = loop {
        let written = fs::read_to_string(&file).unwrap_or_default();
        if written.ends_with('\n') {
            break written;
        }
        assert!(Instant::now() < until, "not started");
        thread::sleep(TICK);
    };
    let started = Instant::now();
    drop(commands);
    assert!(started.elapsed() < LIMIT / 2, "waited for the command");
    fs::remove_file(&file).unwrap();
    assert!(gone(&pid));
    assert!(woken.recv().is_err());
}
