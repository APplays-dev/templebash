//! Skills put into and taken out of places (BR-skill-07, BR-skill-09).

use std::fs;
use std::path::{Component, Path};

use super::source::copy_skill;
use super::{LINKS, SkillError, SkillPlace, Staged, real};

/// Installs the staged skill `name`, with a result for each place. A skill of this name is
/// replaced only when `replace` is true.
pub fn install(
    staged: &Staged,
    name: &str,
    to: &[SkillPlace],
    replace: bool,
) -> Vec<(SkillPlace, Result<(), SkillError>)> {
    to.iter()
        .map(|place| (place.clone(), put(staged, name, &place.path, replace)))
        .collect()
}

/// Removes the skill `name`, with a result for each place.
pub fn remove(name: &str, from: &[SkillPlace]) -> Vec<(SkillPlace, Result<(), SkillError>)> {
    from.iter()
        .map(|place| (place.clone(), take(name, &place.path)))
        .collect()
}

/// Copies beside the target and renames, so a copy that fails leaves nothing behind.
fn put(staged: &Staged, name: &str, place: &Path, replace: bool) -> Result<(), SkillError> {
    // Only a staged name, which is never a path.
    if !staged.skills.iter().any(|skill| skill.name == name) {
        return Err(SkillError::NotASkill);
    }
    // A link to a folder that is not there yet: the folder is made where it leads.
    if !place.is_dir() {
        fs::create_dir_all(real(place, LINKS))?;
    }
    let target = place.join(name);
    let taken = target.symlink_metadata().is_ok();
    if taken && !replace {
        return Err(SkillError::Exists);
    }
    // Hidden, so it is not listed; gone on drop with whatever is in it.
    let work = tempfile::Builder::new()
        .prefix(".templebash-")
        .tempdir_in(place)?;
    let new = work.path().join("new");
    copy_skill(&staged.folder.path().join(name), &new)?;
    if !taken {
        return Ok(fs::rename(new, target)?);
    }
    let old = work.path().join("old");
    fs::rename(&target, &old)?;
    if let Err(error) = fs::rename(new, &target) {
        if fs::rename(&old, &target).is_err() {
            let kept = work.keep().join("old");
            return Err(SkillError::Failed(format!(
                "{error}; the skill that was there is now in {}",
                kept.display()
            )));
        }
        return Err(error.into());
    }
    Ok(())
}

fn take(name: &str, place: &Path) -> Result<(), SkillError> {
    let mut parts = Path::new(name).components();
    let plain = matches!(parts.next(), Some(Component::Normal(part)) if part == name)
        && parts.next().is_none()
        && !name.starts_with('.');
    if !plain {
        return Err(SkillError::Refused(format!(
            "{name:?} is not a skill's folder"
        )));
    }
    let target = place.join(name);
    if target.symlink_metadata()?.is_symlink() {
        // Only the link goes. Windows removes a link to a folder as a folder.
        fs::remove_file(&target).or_else(|error| {
            if cfg!(windows) {
                fs::remove_dir(&target)
            } else {
                Err(error)
            }
        })?;
    } else if target.join("SKILL.md").is_file() {
        fs::remove_dir_all(target)?;
    } else {
        return Err(SkillError::NotASkill);
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::skills::stage_folder;

    // Bug: a copy that fails half way leaves part of a skill, or takes the old one with it.
    #[test]
    fn a_failed_copy_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from");
        fs::create_dir(&from).unwrap();
        fs::write(from.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
        fs::write(from.join("z"), "z").unwrap();
        let staged = stage_folder(&from).unwrap();
        let place = dir.path().join("place");
        fs::create_dir_all(place.join("demo")).unwrap();
        fs::write(place.join("demo/SKILL.md"), "old").unwrap();
        let unreadable = staged.folder.path().join("demo/z");
        fs::set_permissions(unreadable, fs::Permissions::from_mode(0o0)).unwrap();

        let failed = put(&staged, "demo", &place, true);

        assert!(failed.is_err(), "{failed:?}");
        let names: Vec<_> = fs::read_dir(&place)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["demo"]);
        let old = fs::read_to_string(place.join("demo/SKILL.md")).unwrap();
        assert_eq!(old, "old");
    }
}
