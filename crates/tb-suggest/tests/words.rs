mod common;

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::Session;
use tb_suggest::{Answer, Engine, HistoryKind, ItemKind, Question, Sources};

fn session(home: &Path) -> Session {
    Session::new(Sources {
        history_kind: HistoryKind::Bash,
        home: Some(home.to_path_buf()),
        ..Sources::default()
    })
}

/// A folder holding the named files, and folders where a name ends in `/`.
fn folder(names: &[&str]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for name in names {
        let path = folder.path().join(name);
        if name.ends_with('/') {
            fs::create_dir(path).unwrap();
        } else {
            fs::write(path, "").unwrap();
        }
    }
    folder
}

fn inserts(answer: &Answer) -> Vec<(&str, usize, ItemKind)> {
    answer
        .items
        .iter()
        .map(|item| (item.insert.as_str(), item.replace, item.kind))
        .collect()
}

#[test]
fn files_and_folders_of_the_working_folder_prefix_first() {
    let cwd = folder(&["Map.txt", "src/", "my map", "unrelated", ".maprc"]);
    let s = session(cwd.path());
    let answer = s.ask("cat ma", Some(cwd.path()));
    assert_eq!(
        inserts(&answer),
        [
            ("Map.txt", 2, ItemKind::File),
            ("'my map'", 2, ItemKind::File),
        ]
    );
    let hidden = s.ask("cat .ma", Some(cwd.path()));
    assert_eq!(inserts(&hidden), [(".maprc", 3, ItemKind::File)]);
}

#[test]
fn an_open_quote_and_a_folder_part_are_replaced_whole() {
    let cwd = folder(&["My Dir/"]);
    fs::write(cwd.path().join("My Dir/a$b"), "").unwrap();
    let s = session(cwd.path());
    let answer = s.ask("cat \"My Dir/a", Some(cwd.path()));
    assert_eq!(inserts(&answer), [("\"My Dir/a\\$b\"", 9, ItemKind::File)]);
}

#[test]
fn cd_offers_folders_only_and_the_tilde_stays_bare() {
    let home = folder(&["Photos 2/", "Plans"]);
    let s = session(home.path());
    let answer = s.ask("cd ~/P", None);
    assert_eq!(inserts(&answer), [("~/'Photos 2/'", 3, ItemKind::Folder)]);
    assert_eq!(answer.items[0].detail, "~/Photos 2");
}

#[test]
fn a_name_that_looks_like_an_option_is_guarded() {
    let cwd = folder(&["-rf"]);
    let s = session(cwd.path());
    let answer = s.ask("shred ", Some(cwd.path()));
    assert_eq!(inserts(&answer), [("./-rf", 0, ItemKind::File)]);
}

#[test]
fn after_a_redirection_and_an_option_value_come_files() {
    let cwd = folder(&["out.log"]);
    let s = session(cwd.path());
    let answer = s.ask("make > ou", Some(cwd.path()));
    assert_eq!(inserts(&answer), [("out.log", 2, ItemKind::File)]);
    let answer = s.ask("make --log=ou", Some(cwd.path()));
    assert_eq!(inserts(&answer), [("--log=out.log", 8, ItemKind::File)]);
}

#[test]
fn nothing_twice_and_at_most_fifty() {
    let cwd = folder(&[]);
    for n in 0..80 {
        fs::write(cwd.path().join(format!("f{n:02}")), "").unwrap();
    }
    let s = session(cwd.path());
    s.engine.ran("wc f00", None);
    s.engine.ran("wc f00 f01", None);
    let answer = s.ask("wc f", Some(cwd.path()));
    assert_eq!(answer.items.len(), 50);
    let history: Vec<_> = answer
        .items
        .iter()
        .filter(|item| item.kind == ItemKind::History)
        .map(|item| item.insert.as_str())
        .collect();
    // `wc f00` is already there as the file.
    assert_eq!(history, ["wc f00 f01"]);
}

#[cfg(unix)]
#[test]
fn names_with_control_characters_are_not_offered() {
    let cwd = folder(&["ok", "o\x1b[2J", "o\nrm -rf x"]);
    let s = session(cwd.path());
    let answer = s.ask("cat o", Some(cwd.path()));
    assert_eq!(inserts(&answer), [("ok", 1, ItemKind::File)]);
}

#[test]
fn a_file_made_after_a_folder_was_listed_is_offered() {
    let cwd = folder(&["first"]);
    let s = session(cwd.path());
    let before = s.ask("cat ", Some(cwd.path()));
    assert_eq!(inserts(&before), [("first", 0, ItemKind::File)]);
    std::thread::sleep(Duration::from_millis(50));
    fs::write(cwd.path().join("second"), "").unwrap();
    let after = s.ask("cat ", Some(cwd.path()));
    assert_eq!(
        inserts(&after),
        [("first", 0, ItemKind::File), ("second", 0, ItemKind::File)]
    );
}

/// A file that the system takes for a program.
fn program(folder: &Path, name: &str) {
    let file = if cfg!(windows) {
        folder.join(format!("{name}.exe"))
    } else {
        folder.join(name)
    };
    fs::write(&file, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn the_first_word_offers_aliases_builtins_and_programs_the_used_ones_first() {
    let (one, two) = (folder(&["exnotes.txt"]), folder(&[]));
    program(one.path(), "exa");
    program(one.path(), "echo");
    program(two.path(), "exa");
    program(two.path(), "hexdump");
    let s = Session::new(Sources {
        history_kind: HistoryKind::Bash,
        path: Some(std::env::join_paths([one.path(), two.path()]).unwrap()),
        aliases: vec![("exl".into(), "exa -l".into())],
        ..Sources::default()
    });
    s.engine.ran("hexdump -C zz", None);
    let answer = s.ask("sudo ex", None);
    assert_eq!(
        inserts(&answer),
        [
            ("exl", 2, ItemKind::Alias),
            ("exa", 2, ItemKind::Command),
            ("exec", 2, ItemKind::Command),
            ("exit", 2, ItemKind::Command),
            ("export", 2, ItemKind::Command),
            ("hexdump", 2, ItemKind::Command),
        ]
    );
    assert_eq!(answer.items[0].detail, "exa -l");
    let exa = Path::new(&answer.items[1].detail);
    assert_eq!(exa.parent(), Some(one.path()));
    let echo = s.ask("ech", None);
    assert_eq!(inserts(&echo), [("echo", 3, ItemKind::Command)]);
    assert_eq!(echo.items[0].detail, "shell builtin");
}

fn words(answer: &Answer) -> Vec<(&str, ItemKind)> {
    answer
        .items
        .iter()
        .filter(|item| item.kind != ItemKind::History)
        .map(|item| (item.insert.as_str(), item.kind))
        .collect()
}

#[test]
fn subcommands_and_options_follow_the_command_they_belong_to() {
    let cwd = folder(&["stale"]);
    let s = session(cwd.path());
    let answer = s.ask("sudo git -C repo sta", Some(cwd.path()));
    assert_eq!(
        words(&answer),
        [
            ("stash", ItemKind::Subcommand),
            ("status", ItemKind::Subcommand),
            ("stale", ItemKind::File),
        ]
    );
    assert_eq!(answer.items[1].detail, "show what changed");
    let answer = s.ask("echo x | docker compose up --bu", None);
    assert_eq!(words(&answer), [("--build", ItemKind::Option)]);
    // After an argument no subcommand follows.
    let answer = s.ask("git add x sta", Some(cwd.path()));
    assert_eq!(words(&answer), [("stale", ItemKind::File)]);
}

#[test]
fn every_listed_command_has_something_to_say() {
    let s = session(folder(&[]).path());
    for command in [
        "git",
        "cargo",
        "npm",
        "pnpm",
        "yarn",
        "docker",
        "docker compose",
        "kubectl",
        "gh",
        "systemctl",
        "journalctl",
        "apt",
        "pacman",
        "dnf",
        "brew",
        "pip",
        "python3",
        "ssh",
        "tar",
        "curl",
        "grep",
        "find",
        "ls",
        "cp",
        "mv",
        "rm",
        "chmod",
        "make",
        "claude",
    ] {
        let answer = s.ask(&format!("{command} "), None);
        assert!(!words(&answer).is_empty(), "{command}");
    }
}

#[test]
fn a_folder_that_keeps_changing_does_not_keep_the_answer_coming() {
    let cwd = folder(&[]);
    // Big enough that reading it takes longer than a change to it.
    for n in 0..4000 {
        fs::write(cwd.path().join(format!("old{n}")), "").unwrap();
    }
    let (wake, woken) = std::sync::mpsc::channel();
    let engine = Engine::new(
        Sources::default(),
        Box::new(move || {
            let _ = wake.send(());
        }),
    );
    let stop = AtomicBool::new(false);
    let answers = std::thread::scope(|scope| {
        scope.spawn(|| {
            for n in 0.. {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                // Each new name sorts before the last one, so the list changes.
                let name = format!("a{:06}", 900_000 - n);
                fs::write(cwd.path().join(name), "").unwrap();
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        engine.ask(Question {
            id: 1,
            line: "cat ".into(),
            cursor: 4,
            cwd: Some(cwd.path().to_path_buf()),
        });
        let asked = Instant::now();
        let mut answers = 0;
        while let Some(left) = Duration::from_millis(500).checked_sub(asked.elapsed()) {
            answers += usize::from(woken.recv_timeout(left).is_ok());
        }
        stop.store(true, Ordering::Relaxed);
        answers
    });
    assert!(answers <= 3, "{answers} answers to one question");
}

#[test]
fn a_program_installed_while_templebash_runs_is_offered() {
    let bin = folder(&[]);
    let s = Session::new(Sources {
        path: Some(bin.path().into()),
        ..Sources::default()
    });
    assert_eq!(inserts(&s.ask("zzfre", None)), []);
    program(bin.path(), "zzfresh");
    // PATH is looked at again after two seconds, well within the five allowed.
    std::thread::sleep(Duration::from_millis(2100));
    let answer = s.ask("zzfre", None);
    assert_eq!(inserts(&answer), [("zzfresh", 5, ItemKind::Command)]);
}
