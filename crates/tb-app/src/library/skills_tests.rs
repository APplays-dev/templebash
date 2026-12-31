//! The skill screen, and a plugin added by its address. Each test is one way they could fail the
//! user.

use std::fs;
use std::path::{Path, PathBuf};

use tb_core::geom::GridSize;
use tb_core::grid::Attrs;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::Tool;
use tb_plugins::skills::{list, skill_places};

use super::skills::stage;
use super::{Change, Job, Library, Page, SkillChange, Update};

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
                Job::Stage(from) => {
                    let staged = stage(&from, &tb_plugins::Limits::default());
                    Update::Staged(staged.map_err(|e| e.to_string()))
                }
                Job::Skill(change) => Update::SkillDone(change.make(|| false)),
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

/// The page that asks which agents get the skill of `source`.
fn targets(library: &mut Library, home: &Home, source: &str) {
    choose(library, "+ Add a skill");
    library.paste(home.0.join(source).to_str().unwrap());
    press(library, Key::Enter);
    work(library, &home.0);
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

// Bugs: something is installed before its files and the warning were shown; "all agents" misses
// Claude, which does not read the shared folder; a place's result is not told.
#[test]
fn a_skill_is_looked_at_first_and_then_put_where_every_agent_reads_it() {
    let home = Home::new("skills-add");
    home.skill("source/demo", "Does a thing");
    fs::write(home.0.join("source/demo/run.sh"), "echo hi\n").unwrap();
    let mut library = screen(&home);
    targets(&mut library, &home, "source/demo");
    let preview = shown(&mut library);
    for part in ["source/demo", "Does a thing", "run.sh", "script", "may run"] {
        assert!(preview.contains(part), "{part}\n{preview}");
    }
    assert_eq!(home.text(".agents/skills/demo"), "");

    choose(&mut library, "Choose the agents");
    press(&mut library, Key::Enter);
    assert!(library.take_jobs().is_empty(), "installed for no agent");
    point_at(&mut library, "All agents");
    press(&mut library, Key::Char(' '));
    press(&mut library, Key::Enter);
    work(&mut library, &home.0);

    for place in [".agents/skills/demo", ".claude/skills/demo"] {
        assert!(home.text(place).contains("Does a thing"), "{place}");
    }
    let results = shown(&mut library);
    for part in [".agents/skills", ".claude/skills"] {
        assert!(results.contains(part), "{part}\n{results}");
    }
}

// Bug: a skill of the same name is overwritten without a question, or after "keep".
#[test]
fn a_skill_of_the_same_name_is_replaced_only_after_a_yes() {
    let home = Home::new("skills-replace");
    home.skill("source/demo", "New one");
    home.skill(".claude/skills/demo", "Old one");
    let mut library = screen(&home);
    targets(&mut library, &home, "source/demo");
    choose(&mut library, "Choose the agents");
    point_at(&mut library, "Claude");
    press(&mut library, Key::Char(' '));

    press(&mut library, Key::Enter);
    choose(&mut library, "Keep the old one");
    work(&mut library, &home.0);
    assert!(home.text(".claude/skills/demo").contains("Old one"));

    press(&mut library, Key::Enter);
    choose(&mut library, "Yes, replace");
    let jobs = library.take_jobs();
    let [Job::Skill(change @ SkillChange::Install { .. })] = jobs.as_slice() else {
        panic!("{jobs:?}");
    };
    let results = change.make(|| false);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    assert!(home.text(".claude/skills/demo").contains("New one"));
}

// Bug: Gemini, which is told not to ask, gets a plugin from an address the user never confirmed;
// or the question shows a password.
#[test]
fn a_plugin_by_address_is_added_only_after_a_yes() {
    let mut library = Library::new(Page::Plugins, Some(Tool::Gemini), vec![Tool::Gemini]);
    library.take_jobs();
    for update in [
        Update::Installed(Tool::Gemini, Ok(tb_plugins::Listing::Plugins(Vec::new()))),
        Update::Catalog(Tool::Gemini, Ok(tb_plugins::Catalog::Plugins(Vec::new()))),
    ] {
        library.update(update);
    }
    for _ in 0..3 {
        if shown(&mut library).contains("by its address") {
            break;
        }
        press(&mut library, Key::Tab);
    }
    choose(&mut library, "by its address");
    let address = "https://me:hunter2@host.test/o/r";
    library.paste(address);
    press(&mut library, Key::Enter);
    let question = shown(&mut library);
    assert!(
        question.contains("host.test/o/r") && !question.contains("hunter2"),
        "{question}"
    );
    assert!(library.take_jobs().is_empty(), "added without a question");
    choose(&mut library, "Yes, add it");
    let jobs = library.take_jobs();
    assert!(
        matches!(jobs.as_slice(), [Job::Change { change: Change::PluginFrom(from), tools }]
            if from == address && *tools == [Tool::Gemini]),
        "{jobs:?}"
    );
}

// Bug: with Claude's skills folder linked to the shared one, ticking Claude says to tick an agent
// and adds nothing (#88).
#[cfg(unix)]
#[test]
fn a_skill_is_added_for_an_agent_whose_folder_is_the_shared_one() {
    let home = Home::new("skills-linked");
    home.skill("source/demo", "Linked one");
    fs::create_dir_all(home.0.join(".agents/skills")).unwrap();
    fs::create_dir_all(home.0.join(".claude")).unwrap();
    std::os::unix::fs::symlink("../.agents/skills", home.0.join(".claude/skills")).unwrap();
    let mut library = screen(&home);
    targets(&mut library, &home, "source/demo");
    choose(&mut library, "Choose the agents");
    point_at(&mut library, "Claude");
    press(&mut library, Key::Char(' '));
    press(&mut library, Key::Enter);
    work(&mut library, &home.0);

    let seen = shown(&mut library);
    assert!(
        home.text(".agents/skills/demo").contains("Linked one"),
        "{seen}"
    );
}
