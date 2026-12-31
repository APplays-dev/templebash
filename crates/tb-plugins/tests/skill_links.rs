//! Skills folders that are linked to each other.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;

use tb_plugins::Tool;
use tb_plugins::skills::{self, skill_places};

// Bug: a folder linked to the shared one counts as a second place, so a skill is listed twice, and
// removing "Claude's copy" takes the only one, for every agent.
#[test]
fn a_linked_folder_is_one_place_with_all_its_readers() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let skill = home.join(".agents/skills/demo");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
    fs::create_dir(home.join(".claude")).unwrap();
    symlink("../.agents/skills", home.join(".claude/skills")).unwrap();

    let listed = skills::list(&skill_places(home, &[Tool::Claude, Tool::Gemini]));

    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].place.tools, [Tool::Gemini, Tool::Claude]);
}
