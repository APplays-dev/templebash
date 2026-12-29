//! Skills (rules/skills.md), in temporary folders only.

use std::fs;
use std::path::Path;

use tb_plugins::skills::{self, SkillError, SkillPlace, stage_folder};

fn skill(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    let text = "---\nname: demo\ndescription: >\n  Does a\n  thing.\n---\n";
    fs::write(folder.join("SKILL.md"), text).unwrap();
}

// Bugs: a same name is overwritten unasked; a removed or listed skill is another one.
#[test]
fn a_skill_is_installed_listed_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    skill(&dir.path().join("source/skills/demo"));
    let staged = stage_folder(&dir.path().join("source")).unwrap();
    let places = [SkillPlace {
        path: dir.path().join("home/skills"),
        tools: Vec::new(),
        shared: true,
    }];

    assert!(
        skills::install(&staged, "demo", &places, false)[0]
            .1
            .is_ok()
    );
    let again = skills::install(&staged, "demo", &places, false);
    assert!(matches!(again[0].1, Err(SkillError::Exists)), "{again:?}");
    assert!(skills::install(&staged, "demo", &places, true)[0].1.is_ok());
    let listed = skills::list(&places);
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].description, "Does a thing.");

    assert!(skills::remove("..", &places)[0].1.is_err());
    assert!(skills::remove("demo", &places)[0].1.is_ok());
    assert_eq!(fs::read_dir(&places[0].path).unwrap().count(), 0);
}

// Bug: a link gets a file from outside the skill into the copy, also by way of another link.
#[cfg(unix)]
#[test]
fn links_that_lead_outside_are_refused() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("key"), "key").unwrap();
    for (number, links) in [
        &[("x", "../key")][..],
        &[("sub/x", ".."), ("y", "sub/x/..")][..],
    ]
    .iter()
    .enumerate()
    {
        let folder = dir.path().join(number.to_string());
        skill(&folder);
        fs::create_dir(folder.join("sub")).unwrap();
        for (at, to) in *links {
            symlink(to, folder.join(at)).unwrap();
        }
        let staged = stage_folder(&folder);
        assert!(matches!(staged, Err(SkillError::Refused(_))), "{staged:?}");
    }
}
