//! Faults that a review found in what a shell and the window do together.

#![cfg(unix)]

use std::fs;
use std::sync::atomic::AtomicUsize;

use super::*;

/// A home folder that goes with the test.
struct Home(PathBuf);

impl Home {
    fn new(history: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tb-issues-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(".bashrc"), "PS1='$ '\n").unwrap();
        fs::write(path.join(".history"), history).unwrap();
        Self(path)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A window of 80 by 24 in `home`, with `program` at its first prompt.
fn window(program: &str, home: &Home) -> Window {
    let env = [
        ("HOME", home.0.clone()),
        ("ZDOTDIR", home.0.clone()),
        ("HISTFILE", home.0.join(".history")),
    ];
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: program.into(),
            args: Vec::new(),
            env: env.map(|(k, v)| (k.into(), v.into())).into(),
            cwd: Some(home.0.clone()),
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(move |id| {
            let _ = sender.send(id);
        }),
        home: None,
    };
    let mut window = Window {
        terminal: Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts()),
        woken,
        effects: Vec::new(),
    };
    at_prompt(&mut window);
    window
}

fn at_prompt(window: &mut Window) {
    window.wait("empty prompt", |w| {
        w.terminal.view().is_some_and(View::at_empty_prompt)
    });
}

fn type_text(window: &mut Window, text: &str) {
    for c in text.chars() {
        let typed = c.to_string();
        window.press(Key::Char(c), Modifiers::empty(), Some(&typed));
    }
}

/// Lets what is on its way arrive.
fn settle(window: &mut Window) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(300) {
        if let Ok(id) = window.woken.recv_timeout(Duration::from_millis(20)) {
            window.terminal.poll(id);
        }
    }
}

fn listed(window: &Window) -> Vec<String> {
    window.terminal.offered().unwrap_or_default().1
}

// Bug: after Tab the list lies over the completions that zsh or bash printed (#184).
#[test]
fn tab_puts_the_list_away_until_a_letter_is_typed() {
    let home = Home::new(": tango alpha\n: tango beta\n");
    let mut window = window("/bin/bash", &home);
    type_text(&mut window, ": tan");
    window.wait("the list", |w| !listed(w).is_empty());

    window.press(Key::Tab, Modifiers::empty(), Some("\t"));
    settle(&mut window);
    assert_eq!(listed(&window), Vec::<String>::new(), "{}", window.screen());

    type_text(&mut window, "g");
    window.wait("the list again", |w| !listed(w).is_empty());
}
