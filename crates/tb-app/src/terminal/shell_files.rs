//! `clear` and the shell's own files, as Settings says and in the words the window shows them
//! (BH-term-16, BH-shell-16, BR-shell-17). The words take the line of the bottom bar, so they are
//! never in the grid or over what is typed, and the next key takes them away.

use tb_core::color::ColorRole;
use tb_core::geom::CellPos;
use tb_core::grid::{CellColor, GridSnapshot};
use tb_core::settings::Settings;
use tb_term::View;

use super::{Session, Terminal};

pub(super) struct ShellFiles {
    keep_start_screen: bool,
    hide_output: bool,
    /// The last notice that only informs, which is drawn gray.
    quiet: Option<String>,
}

impl Default for ShellFiles {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            keep_start_screen: settings.clear_keeps_start_screen,
            hide_output: settings.hide_startup_output,
            quiet: None,
        }
    }
}

impl ShellFiles {
    pub(super) fn apply(&self, view: &mut View) {
        view.set_clear_keeps_opening(self.keep_start_screen);
        view.set_hide_startup_output(self.hide_output);
    }
}

impl Terminal {
    /// Takes on what Settings says about `clear` and the shell's files, in every view.
    pub fn follow_shell_settings(&mut self, settings: &Settings) {
        self.shell_files.keep_start_screen = settings.clear_keeps_start_screen;
        self.shell_files.hide_output = settings.hide_startup_output;
        let views = self.tabs.sessions.values_mut();
        for view in views.filter_map(Session::view_mut) {
            self.shell_files.apply(view);
        }
    }

    pub(super) fn banner_hidden(&mut self, rows: usize) {
        // A warning or an error that is up says more.
        if self.notice.is_some() {
            return;
        }
        let line = format!(
            "Hid {rows} lines that your shell files printed. Settings, Layout turns this off."
        );
        self.shell_files.quiet = Some(line.clone());
        self.set_notice(line);
    }

    pub(super) fn taken_over(&mut self, program: Option<String>) {
        let what = match program {
            Some(name) => format!("{name} was started by your shell files"),
            None => "A program started by your shell files".to_owned(),
        };
        self.set_notice(format!("{what} and has taken over this view."));
    }

    /// Greys the bottom bar `status` when what it shows only informs.
    pub(super) fn gray_if_quiet(&self, status: &mut GridSnapshot) {
        if self.notice.is_none() || self.notice != self.shell_files.quiet {
            return;
        }
        for col in 0..status.size().cols {
            if let Some(cell) = status.cell_mut(CellPos::new(col, 0)) {
                cell.fg = CellColor::Role(ColorRole::Dim);
            }
        }
    }
}

// The banner and the colours need rows that move and a shell that marks its prompts.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    use tb_core::action::{Action, default_shortcuts};
    use tb_core::geom::GridSize;
    use tb_core::id::ViewId;
    use tb_core::input::{Key, KeyEvent, Modifiers};
    use tb_term::ShellCommand;

    use super::*;
    use crate::terminal::Spawner;

    /// A home folder of its own for one test.
    struct Home(PathBuf);

    impl Home {
        fn new(test: &str) -> Self {
            let name = format!("tb-app-{}-{test}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Window {
        terminal: Terminal,
        woken: Receiver<ViewId>,
    }

    /// A window of bash whose own file ends with `files`.
    fn open(home: &Path, files: &str) -> Window {
        fs::write(home.join(".bashrc"), format!("PS1='$ '\n{files}")).unwrap();
        let (sender, woken) = mpsc::channel();
        let spawner = Spawner {
            command: ShellCommand {
                program: "/bin/bash".into(),
                args: Vec::new(),
                env: vec![("HOME".into(), home.into())],
                cwd: Some(home.into()),
            },
            ids: Arc::new(AtomicU64::new(1)),
            wake: Arc::new(move |id| {
                let _ = sender.send(id);
            }),
            home: None,
        };
        let size = GridSize::new(100, 30);
        let terminal = Terminal::new(spawner, size, default_shortcuts());
        Window { terminal, woken }
    }

    impl Window {
        fn screen(&self) -> String {
            let grid = &self.terminal.panes(true)[0].grid;
            let rows = grid.cells().chunks(usize::from(grid.size().cols));
            let rows = rows.map(|row| row.iter().map(|c| c.ch).collect::<String>());
            let rows: Vec<String> = rows.map(|row| row.trim_end().to_owned()).collect();
            rows.join("\n").trim_end().to_owned()
        }

        /// The bottom bar and the colour of its text.
        fn status(&self) -> (String, CellColor) {
            let panes = self.terminal.panes(true);
            let bar = panes
                .iter()
                .find(|p| p.view.is_none() && p.origin.row == 29);
            let cells = bar.unwrap().grid.cells();
            let text: String = cells.iter().map(|c| c.ch).collect();
            (text.trim().to_owned(), cells[1].fg)
        }

        #[track_caller]
        fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while !done(self) {
                let seen = self.screen();
                let status = self.status().0;
                assert!(Instant::now() < end, "no {what}:\n{seen}\n{status}");
                if let Ok(id) = self.woken.recv_timeout(Duration::from_millis(10)) {
                    self.terminal.poll(id);
                }
            }
        }

        fn key(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
            self.terminal.key(&KeyEvent {
                key,
                mods,
                text: text.map(Into::into),
                repeat: false,
            });
        }

        fn run(&mut self, line: &str) {
            for c in line.chars() {
                self.key(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
            }
            self.key(Key::Enter, Modifiers::empty(), None);
        }

        fn new_tab(&mut self) {
            let shortcuts = default_shortcuts();
            let tab = shortcuts.iter().find(|s| s.action == Action::NewTab);
            let chord = tab.unwrap().chord;
            self.key(chord.key, chord.mods, None);
        }
    }

    const BANNER: &str = "echo one\necho two\necho three\necho four\n";

    // Bugs: a new tab shows another program's start screen; nothing says where it went, or the
    // words stay; the setting that keeps it is ignored.
    #[test]
    fn a_banner_is_hidden_with_one_gray_line_until_the_setting_says_no() {
        let home = Home::new("banner");
        let mut window = open(home.path(), BANNER);
        let said = "▌ Hid 4 lines that your shell files printed. Settings, Layout turns this off.";
        window.wait("the line", |w| w.status().0 == said);
        assert_eq!(window.status().1, CellColor::Role(ColorRole::Dim));
        assert_eq!(window.screen(), "$");
        window.key(Key::Char('x'), Modifiers::empty(), Some("x"));
        assert!(!window.status().0.contains("Hid"));

        window.terminal.follow_shell_settings(&Settings {
            hide_startup_output: false,
            ..Settings::default()
        });
        window.new_tab();
        window.wait("the banner", |w| w.screen() == "one\ntwo\nthree\nfour\n$");
        assert!(!window.status().0.contains("Hid"));
    }

    // Bug: a multiplexer of the shell's files takes the view over and the window says nothing.
    #[test]
    fn a_program_that_takes_the_view_over_is_named_in_a_warning() {
        let home = Home::new("takeover");
        let full = "printf '\\033[?1049hfull'; read -r line\n";
        fs::write(home.path().join("full"), full).unwrap();
        let mut window = open(home.path(), "sh ~/full\n");
        let said = "▌ sh was started by your shell files and has taken over this view.";
        window.wait("the warning", |w| w.status().0 == said);
        assert_eq!(window.status().1, CellColor::Role(ColorRole::Accent));
    }

    // Bugs: the setting that asks for a blank screen is ignored; the start screen that comes back
    // after a theme change has the old colours.
    #[test]
    fn clear_follows_the_setting_and_the_theme() {
        let home = Home::new("clear");
        let mut window = open(home.path(), "");
        let mut settings = Settings::default();
        window.terminal.follow_shell_settings(&settings);
        window.terminal.show_start_screen(&settings);
        // The size is on the start screen only.
        let shown = |w: &Window| w.screen().contains('×') && w.screen().ends_with("\n$");
        window.wait("the start screen", shown);
        window.run("echo ran");
        window.wait("the output", |w| w.screen().contains("\nran\n"));

        // The default template draws in the faint colour.
        let old = settings.find_theme(&settings.theme).unwrap().colors.faint;
        let themes = tb_core::builtin::themes();
        let other = themes.iter().find(|t| t.colors.faint != old).unwrap();
        settings.theme = other.id.clone();
        window.terminal.retheme_start_screen(&settings);
        window.run("clear");
        window.wait("it again", |w| shown(w) && !w.screen().contains("ran"));
        let colors: Vec<CellColor> = {
            let panes = window.terminal.panes(true);
            panes[0].grid.cells().iter().map(|c| c.fg).collect()
        };
        assert!(colors.contains(&CellColor::Rgb(other.colors.faint)));
        assert!(!colors.contains(&CellColor::Rgb(old)));

        settings.clear_keeps_start_screen = false;
        window.terminal.follow_shell_settings(&settings);
        window.run("clear");
        window.wait("a blank screen", |w| w.screen() == "$");
    }
}
