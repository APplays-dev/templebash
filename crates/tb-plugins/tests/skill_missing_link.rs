//! Skills folders linked to a folder that is not there yet.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;

use tb_plugins::Tool;
use tb_plugins::skills::{self, skill_places};

// Bug: the link and the folder it leads to count as two places, and the first add to both reports
// that the skill is there already.
#[test]
fn a_link_to_a_folder_that_is_not_there_yet_is_one_place() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("demo");
    fs::create_dir(&from).unwrap();
    fs::write(from.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
    let staged = skills::stage_folder(&from).unwrap();

    // Claude's folder leads to the shared one, and the other way round.
    for (link, to) in [(".claude", ".agents"), (".agents", ".claude")] {
        let home = dir.path().join(format!("home{link}"));
        fs::create_dir_all(home.join(link)).unwrap();
        symlink(format!("../{to}/skills"), home.join(link).join("skills")).unwrap();

        let places = skill_places(&home, &[Tool::Claude]);
        assert_eq!(places.len(), 1, "{places:?}");

        let done = skills::install(&staged, "demo", &places, false);
        assert!(done.iter().all(|(_, r)| r.is_ok()), "{done:?}");
        assert!(home.join(".claude/skills/demo/SKILL.md").is_file());
    }
}
