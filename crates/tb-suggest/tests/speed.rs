//! `cargo test --release -p tb-suggest --test speed -- --ignored --nocapture`

use std::fmt::Write;
use std::fs;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tb_suggest::{Engine, HistoryKind, Question, Sources};

#[test]
#[ignore = "a measurement, meaningful in a release build only"]
fn answers_with_a_long_history_big_path_and_big_folder() {
    let root = tempfile::tempdir().unwrap();
    let (bin, cwd) = (root.path().join("bin"), root.path().join("cwd"));
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&cwd).unwrap();
    for n in 0..5000 {
        fs::write(cwd.join(format!("file-{n:05}.txt")), "").unwrap();
        let program = bin.join(format!("program-{n:05}.exe"));
        fs::write(&program, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let mut history = String::new();
    for n in 0..50_000 {
        writeln!(history, "#17000{n:05}\ngit commit -m 'change number {n}'").unwrap();
    }
    let file = root.path().join("history");
    fs::write(&file, history).unwrap();

    let (wake, woken) = mpsc::channel();
    let started = Instant::now();
    let engine = Engine::new(
        Sources {
            history_file: Some(file),
            history_kind: HistoryKind::Bash,
            path: Some(bin.into()),
            ..Sources::default()
        },
        Box::new(move || {
            let _ = wake.send(());
        }),
    );
    let ask = |id, line: &str| {
        let asked = Instant::now();
        engine.ask(Question {
            id,
            line: line.to_owned(),
            cursor: line.len(),
            cwd: Some(cwd.clone()),
        });
        loop {
            woken.recv_timeout(Duration::from_secs(30)).unwrap();
            if let Some(answer) = engine.poll().filter(|a| a.id == id) {
                return (asked.elapsed(), answer);
            }
        }
    };
    ask(0, "g");
    println!("loading and first answer: {:?}", started.elapsed());
    std::thread::sleep(Duration::from_millis(500));
    let lines = [
        "g",
        "pro",
        "git ",
        "git commit -m 'change number 4999",
        "cat ",
        "cat file-04",
    ];
    let mut slowest = Duration::ZERO;
    for round in 0..5 {
        for (at, line) in lines.iter().enumerate() {
            let (took, answer) = ask(1 + round * 10 + at as u64, line);
            assert!(!answer.items.is_empty(), "{line}");
            if round == 0 {
                println!("{line:?}: {took:?}, {} items", answer.items.len());
            }
            slowest = slowest.max(took);
        }
    }
    println!("slowest of {} answers: {slowest:?}", 5 * lines.len());
    assert!(slowest < Duration::from_millis(20));
}
