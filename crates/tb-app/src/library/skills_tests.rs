//! The skill screen. Each test is one way it could fail the user.

use std::fs;
use std::path::{Path, PathBuf};

use tb_core::geom::GridSize;
use tb_core::grid::Attrs;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::Tool;
use tb_plugins::skills::{list, skill_places};

use super::{Job, Library, Page, Update};

const AGENTS: [Tool; 3] = [Tool::Claude, Tool::Codex, Tool::Gemini];

/// A folder of this test's own, removed at its end.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tb-app-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn skill(&self, folder: &str, about: &str) {
        let dir = self.0.join(folder);
        fs::create_dir_all(&dir).unwrap();
        let name = dir.file_name().unwrap().to_str().unwrap();
        let text = format!("---\nname: {name}\ndescription: {about}\n---\n");
        fs::write(dir.join("SKILL.md"), text).unwrap();
    }

    fn text(&self, folder: &str) -> String {
        fs::read_to_string(self.0.join(folder).join("SKILL.md")).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Answers the screen's jobs, with `home` as the user's folder.
fn work(library: &mut Library, home: &Path) {
    loop {
        let jobs = library.take_jobs();
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            let update = match job {
                Job::ListSkills => {
                    let places = skill_places(home, &AGENTS);
                    let skills = list(&places);
                    Update::Skills(places, skills)
                }
                Job::Skill(change) => Update::SkillDone(change.make()),
                other => panic!("{other:?}"),
            };
            library.update(update);
        }
    }
}

fn press(library: &mut Library, key: Key) {
    library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    shown(library);
}

fn shown(library: &mut Library) -> String {
    let grid = library.draw(GridSize::new(160, 50));
    let cells: Vec<char> = grid.cells().iter().map(|c| c.ch).collect();
    let rows = cells.chunks(160).map(|row| row.iter().collect::<String>());
    // Windows writes paths with its own separator.
    rows.collect::<Vec<_>>().join("\n").replace('\\', "/")
}

/// Highlights the row that holds `label` and presses Enter on it.
fn choose(library: &mut Library, label: &str) {
    point_at(library, label);
    press(library, Key::Enter);
}

fn point_at(library: &mut Library, label: &str) {
    for _ in 0..40 {
        if marked(library).contains(label) {
            return;
        }
        press(library, Key::Down);
    }
    panic!("no {label}:\n{}", shown(library));
}

/// The text of the highlighted row.
fn marked(library: &mut Library) -> String {
    let grid = library.draw(GridSize::new(160, 50));
    // Below the top border, where the chosen tab is inverted too.
    let mut rows = grid.cells().chunks(160).skip(1);
    let row = rows.find(|row| row[1].attrs.contains(Attrs::INVERSE));
    row.unwrap_or_default().iter().map(|c| c.ch).collect()
}

fn screen(home: &Home) -> Library {
    let mut library = Library::new(Page::Skills, None, AGENTS.to_vec());
    work(&mut library, &home.0);
    library
}

// Bugs: a skill is not listed with its place and readers; removing asks nothing, or takes the
// copy in another place too.
#[test]
fn a_skill_is_removed_only_from_the_place_it_was_opened_in() {
    let home = Home::new("skills-remove");
    home.skill(".agents/skills/demo", "Shared one");
    home.skill(".claude/skills/demo", "Own one");
    let mut library = screen(&home);
    let all = shown(&mut library);
    for part in ["Shared one", "Own one", "Known to read it: Claude"] {
        assert!(all.contains(part), "{part}\n{all}");
    }

    choose(&mut library, "Own one");
    choose(&mut library, "Remove");
    assert!(library.take_jobs().is_empty(), "removed without a question");
    choose(&mut library, "Yes, remove");
    work(&mut library, &home.0);

    assert_eq!(home.text(".claude/skills/demo"), "");
    assert!(home.text(".agents/skills/demo").contains("Shared one"));
    let left = shown(&mut library);
    assert!(
        left.contains("Shared one") && !left.contains("Own one"),
        "{left}"
    );
}
