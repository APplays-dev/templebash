//! Faults that a review found in what a shell and the window do together.

#![cfg(unix)]

use std::fs;
use std::sync::atomic::AtomicUsize;

#[cfg(target_os = "linux")]
use tb_core::settings::Settings;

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
    let mut window = unread(program, home);
    at_prompt(&mut window);
    window
}

/// [`window`] before any of the shell's output is read.
fn unread(program: &str, home: &Home) -> Window {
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
    Window {
        terminal: Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts()),
        woken,
        effects: Vec::new(),
    }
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

/// Types `/clo` and Enter into what the shell reads: nothing of the menu may act. The next prompt
/// has its menu again.
fn search_keeps_the_slash_and_enter(window: &mut Window) {
    type_text(window, "/clo");
    window.shows("/clo");
    assert!(
        window.terminal.command_menu().is_none(),
        "{}",
        window.screen()
    );
    window.press(Key::Enter, Modifiers::empty(), Some("\r"));
    settle(window);
    assert!(window.effects.is_empty(), "{:?}", window.effects);

    window.press(Key::Char('c'), Modifiers::CTRL, Some("\u{3}"));
    settle(window);
    at_prompt(window);
    type_text(window, "/");
    assert!(
        window.terminal.command_menu().is_some(),
        "{}",
        window.screen()
    );
}

// Bug: `/` typed into zsh's history search opens the command menu, and Enter closes the view
// (#115).
#[test]
fn zsh_history_search_keeps_a_slash_and_enter() {
    let zsh = ["/bin/zsh", "/usr/bin/zsh"];
    let Some(zsh) = zsh.into_iter().find(|p| std::path::Path::new(p).is_file()) else {
        return;
    };
    let home = Home::new("");
    fs::write(home.0.join(".zshrc"), "PS1='$ '\nbindkey -e\n").unwrap();
    let mut window = window(zsh, &home);
    window.press(Key::Char('r'), Modifiers::CTRL, Some("\u{12}"));
    window.shows("bck-i-search");
    search_keeps_the_slash_and_enter(&mut window);
}

// Bug: the same when `/` in vi mode searches the history, with the mode shown in the prompt (#115).
// The bash 3.2 of macOS cannot show the mode.
#[cfg(target_os = "linux")]
#[test]
fn vi_mode_history_search_keeps_a_slash_and_enter() {
    let home = Home::new("");
    let rc = "PS1='$ '\nset -o vi\nbind 'set show-mode-in-prompt on'\n";
    fs::write(home.0.join(".bashrc"), rc).unwrap();
    let mut window = window("/bin/bash", &home);
    window.press(Key::Escape, Modifiers::empty(), Some("\u{1b}"));
    window.shows("(cmd)");
    search_keeps_the_slash_and_enter(&mut window);
}

// Bug: after another theme, a start screen with a command below it kept the old theme's picture,
// also when `clear` brought it back (#179). Rows move only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn another_theme_brings_its_picture_to_a_start_screen_after_a_command() {
    let chosen = |theme: &str| Settings {
        theme: ThemeId::new(theme),
        ..Settings::default()
    };
    let home = Home::new("");
    let open = |theme: &str| {
        let mut window = unread("/bin/bash", &home);
        window.terminal.resize(GridSize::new(112, 60));
        window.terminal.show_start_screen(&chosen(theme));
        at_prompt(&mut window);
        window
    };
    let picture = |window: &Window| {
        let text = window.view_text();
        text.lines().take(9).collect::<Vec<_>>().join("\n")
    };
    let mut window = open("midnight");
    window.run("echo ran-$((1+1))");
    window.shows("\nran-2");
    at_prompt(&mut window);
    let ocean = picture(&open("ocean"));
    assert_ne!(picture(&window), ocean);

    window.terminal.follow_start_screen(&chosen("ocean"));
    assert_eq!(picture(&window), ocean, "{}", window.screen());
    assert!(window.view_text().contains("ran-2"), "{}", window.screen());
}
