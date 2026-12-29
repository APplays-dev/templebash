//! The thread that runs the jobs, against a stand-in `claude`; the real one is never run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Claude, Limits, PluginAction, PluginAdapter, Tool};

use super::jobs::STOP_WAIT;
use super::{Change, Job, Runner, Tools, Update};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tb-app-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A runner whose `claude` is `script`, saved in `dir`.
fn runner(dir: &Path, script: &str) -> Runner {
    let program = dir.join("claude");
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let tools = Tools {
        plugins: Arc::new(move || {
            let (program, limits) = (program.clone(), Limits::default());
            vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
        }),
        mcp: Arc::new(|_| Vec::new()),
        agents: Arc::new(Vec::new),
        skills: Arc::new(Vec::new),
    };
    Runner::new(tools, None, || {}).unwrap()
}

fn add() -> Job {
    Job::Change {
        change: Change::Plugin(PluginAction::Add("notes@shop".into())),
        tools: vec![Tool::Claude],
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_secs(10), "no {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

// Bug: a plugin command still running when templebash quits carries on with no time limit and no
// way to stop it.
#[test]
fn a_running_command_is_stopped_on_quit() {
    let dir = folder("quit");
    let (started, survived) = (dir.join("started"), dir.join("survived"));
    let script = format!(
        "#!/bin/sh\n: > '{}'\nsleep 3\n: > '{}'\n",
        started.display(),
        survived.display()
    );
    let mut runner = runner(&dir, &script);
    runner.push(Job::ListPlugins(Tool::Claude));
    wait("command", || started.exists());

    let quit = Instant::now();
    drop(runner);
    assert!(quit.elapsed() < Duration::from_millis(1500));
    thread::sleep(Duration::from_secs(4));
    assert!(!survived.exists(), "the command carried on");
}

// Bug: the plugin is installed and the screen says that the change was cancelled.
#[test]
fn a_change_made_before_cancel_is_answered_as_made() {
    let dir = folder("late");
    let installed = dir.join("installed");
    // The install succeeds and leaves a child behind, which holds the pipes.
    let script = format!(
        r#"#!/bin/sh
if [ "$2" = install ]; then : > '{0}'; sleep 3 & exit 0; fi
if [ -e '{0}' ]; then echo '[{{"id":"notes@shop","enabled":true}}]'; else echo '[]'; fi
"#,
        installed.display()
    );
    let mut runner = runner(&dir, &script);
    runner.push(add());
    wait("install", || installed.exists());
    thread::sleep(Duration::from_millis(200));

    runner.push(Job::Cancel);
    let mut answers = Vec::new();
    wait("answer", || {
        answers.extend(runner.answers());
        !answers.is_empty()
    });
    let [Update::Done { results, .. }] = &answers[..] else {
        panic!("{answers:?}");
    };
    assert_eq!(results, &[(Tool::Claude, Ok(()))]);
}

// Bug: closing waits its whole second for nothing and leaves the confirming list running.
#[test]
fn closing_stops_the_list_that_confirms_a_change() {
    let dir = folder("confirm");
    let (installed, pid) = (dir.join("installed"), dir.join("pid"));
    // The list after the install does not answer.
    let script = format!(
        r#"#!/bin/sh
if [ "$2" = install ]; then : > '{0}'; exit 0; fi
if [ -e '{0}' ]; then echo $$ > '{1}.new'; mv '{1}.new' '{1}'; exec sleep 30; fi
echo '[]'
"#,
        installed.display(),
        pid.display()
    );
    let mut runner = runner(&dir, &script);
    runner.push(add());
    wait("list", || pid.exists());
    let listing = fs::read_to_string(&pid).unwrap().trim().to_owned();

    let closing = Instant::now();
    drop(runner);
    let waited = closing.elapsed();
    let kill = |signal: &str| {
        Command::new("/bin/sh")
            .args([
                "-c",
                "kill \"$1\" \"$2\" 2>/dev/null",
                "sh",
                signal,
                &listing,
            ])
            .status()
            .unwrap()
            .success()
    };
    let left = kill("-0");
    if left {
        kill("-TERM");
    }
    assert!(!left, "the list {listing} is still running");
    assert!(waited < STOP_WAIT, "{waited:?}");
}
