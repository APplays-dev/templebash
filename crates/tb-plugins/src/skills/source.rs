//! A skill copied to a temporary folder, to be shown and then installed. What is checked here
//! holds for every copy (BR-skill-08).

use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use super::SkillError;

const MAX_FILES: usize = 1000;
const MAX_BYTES: u64 = 50 * 1024 * 1024;
const MAX_LEVELS: usize = 16;
/// How far into a source skills are looked for, and how much of it is looked through.
const SEARCH_LEVELS: usize = 5;
const SEARCH_ENTRIES: usize = 10_000;
/// The part of a `SKILL.md` that is read for its name and description.
const HEAD_BYTES: u64 = 64 * 1024;

/// Skills waiting to be installed. Its temporary folder is gone on drop.
#[derive(Debug)]
pub struct Staged {
    pub source: String,
    pub skills: Vec<SkillPreview>,
    pub(super) folder: tempfile::TempDir,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPreview {
    pub name: String,
    pub description: String,
    pub files: Vec<SkillFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    pub path: PathBuf,
    pub size: u64,
    pub script: bool,
}

/// Stages the skills of a folder.
pub fn stage_folder(folder: &Path) -> Result<Staged, SkillError> {
    stage(folder, folder.display().to_string())
}

pub(super) fn stage(folder: &Path, source: String) -> Result<Staged, SkillError> {
    let root = fs::canonicalize(folder)?;
    let found = find_skills(&root)?;
    let staging = tempfile::tempdir()?;
    let mut skills = Vec::new();
    for (number, from) in found.iter().enumerate() {
        // Its name is in the copy, which is read only after the checks.
        let copy = staging.path().join(format!(".{number}"));
        let files = copy_skill(from, &copy)?;
        let (name, description) = head(&copy.join("SKILL.md"))
            .map(|text| front_matter(&text))
            .ok_or(SkillError::NotASkill)?;
        let name = name.ok_or(SkillError::NotASkill)?;
        if !is_skill_name(&name) {
            return Err(SkillError::Refused(format!(
                "{name:?} is not a skill's name: use letters, numbers, - and _"
            )));
        }
        let named = staging.path().join(&name);
        if named.symlink_metadata().is_ok() {
            return Err(SkillError::Refused(format!("two skills are named {name}")));
        }
        fs::rename(&copy, named)?;
        skills.push(SkillPreview {
            name,
            description,
            files,
        });
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Staged {
        source,
        skills,
        folder: staging,
    })
}

fn is_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The folders holding a `SKILL.md`: `root`, or those below it. Links are not followed.
fn find_skills(root: &Path) -> Result<Vec<PathBuf>, SkillError> {
    let mut found = Vec::new();
    let mut looked = 0;
    let mut folders = vec![(root.to_owned(), 0)];
    while let Some((folder, level)) = folders.pop() {
        if folder.join("SKILL.md").is_file() {
            found.push(folder);
        } else if level < SEARCH_LEVELS {
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                looked += 1;
                if looked > SEARCH_ENTRIES {
                    return Err(SkillError::Refused(
                        "there is too much to look through; choose the skill's folder".to_owned(),
                    ));
                }
                if entry.file_type()?.is_dir() && entry.file_name() != ".git" {
                    folders.push((entry.path(), level + 1));
                }
            }
        }
    }
    if found.is_empty() {
        return Err(SkillError::NotASkill);
    }
    found.sort();
    Ok(found)
}

#[derive(Default)]
struct Copied {
    files: Vec<SkillFile>,
    folders: usize,
    bytes: u64,
}

/// Copies one skill to `to`, which must not exist, without `.git`. A link that leads outside the
/// skill, anything that is not a file, folder or link, and too much are refused.
pub(super) fn copy_skill(from: &Path, to: &Path) -> Result<Vec<SkillFile>, SkillError> {
    let mut copied = Copied::default();
    copy_folder(from, to, Path::new(""), &mut copied)?;
    // Links can lead through other links, so where each ends is asked of the finished copy.
    let root = fs::canonicalize(to)?;
    for file in &copied.files {
        let path = to.join(&file.path);
        if path.symlink_metadata()?.is_symlink()
            && !fs::canonicalize(&path).is_ok_and(|end| end.starts_with(&root))
        {
            return Err(outside(&file.path));
        }
    }
    copied.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(copied.files)
}

fn outside(link: &Path) -> SkillError {
    SkillError::Refused(format!(
        "the link {link:?} leads outside the skill, or nowhere"
    ))
}

fn copy_folder(
    from: &Path,
    to: &Path,
    below: &Path,
    copied: &mut Copied,
) -> Result<(), SkillError> {
    let too_much = |what: &str| SkillError::Refused(format!("a skill can hold at most {what}"));
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let path = below.join(&name);
        let new = to.join(&name);
        // Of the entry itself: a link is not followed.
        let metadata = entry.metadata()?;
        if metadata.is_dir() {
            copied.folders += 1;
            if copied.folders > MAX_FILES {
                return Err(too_much("1000 folders"));
            }
            if path.components().count() > MAX_LEVELS {
                return Err(too_much("16 levels of folders"));
            }
            copy_folder(&entry.path(), &new, &path, copied)?;
            continue;
        }
        if copied.files.len() >= MAX_FILES {
            return Err(too_much("1000 files"));
        }
        let (size, script) = if metadata.is_symlink() {
            let target = fs::read_link(entry.path())?;
            if !stays_inside(below, &target) {
                return Err(outside(&path));
            }
            link(&target, &new, entry.path().is_dir())?;
            (0, false)
        } else if metadata.is_file() {
            let mut source = File::open(entry.path())?.take(MAX_BYTES - copied.bytes + 1);
            // Never through something already there.
            let mut file = OpenOptions::new().write(true).create_new(true).open(&new)?;
            let size = io::copy(&mut source, &mut file)?;
            copied.bytes += size;
            if copied.bytes > MAX_BYTES {
                return Err(too_much("50 MiB"));
            }
            file.set_permissions(metadata.permissions())?;
            (size, is_script(&new, &metadata))
        } else {
            return Err(SkillError::Refused(format!(
                "{path:?} is not a file or a folder"
            )));
        };
        copied.files.push(SkillFile { path, size, script });
    }
    Ok(())
}

/// Whether a link in the folder `below` the skill's own never steps above the skill.
fn stays_inside(below: &Path, target: &Path) -> bool {
    let mut depth = below.components().count();
    target.components().all(|part| match part {
        Component::CurDir => true,
        Component::Normal(_) => {
            depth += 1;
            true
        }
        Component::ParentDir => depth.checked_sub(1).map(|less| depth = less).is_some(),
        Component::RootDir | Component::Prefix(_) => false,
    })
}

#[cfg(unix)]
fn link(target: &Path, at: &Path, _folder: bool) -> io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

#[cfg(windows)]
fn link(target: &Path, at: &Path, folder: bool) -> io::Result<()> {
    if folder {
        std::os::windows::fs::symlink_dir(target, at)
    } else {
        std::os::windows::fs::symlink_file(target, at)
    }
}

/// Whether a file looks like something that can be run.
fn is_script(path: &Path, metadata: &Metadata) -> bool {
    const ENDINGS: [&str; 14] = [
        "sh", "bash", "zsh", "fish", "py", "js", "mjs", "cjs", "ts", "rb", "pl", "ps1", "bat",
        "cmd",
    ];
    #[cfg(unix)]
    let executable = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let executable = {
        let _ = metadata;
        false
    };
    let ending = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ENDINGS.iter().any(|known| e.eq_ignore_ascii_case(known)));
    let mut start = [0; 2];
    executable
        || ending
        || File::open(path).is_ok_and(|mut f| f.read_exact(&mut start).is_ok() && start == *b"#!")
}

/// The start of a `SKILL.md`; `None` when it is not a file that can be read.
pub(super) fn head(skill_md: &Path) -> Option<String> {
    // Anything else, such as a pipe, could keep the read waiting.
    if !skill_md.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let file = File::open(skill_md).ok()?;
    file.take(HEAD_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The `name` and `description` of the front matter: `key: value`, quotes, `>` and `|`.
pub(super) fn front_matter(text: &str) -> (Option<String>, String) {
    let (mut name, mut description) = (None, String::new());
    let mut lines = text.trim_start_matches('\u{feff}').lines().peekable();
    if lines.next().map(str::trim_end) != Some("---") {
        return (name, description);
    }
    while let Some(line) = lines.next() {
        if line.trim_end() == "---" {
            break;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let mut more = Vec::new();
        while let Some(next) = lines.next_if(|l| l.trim().is_empty() || l.starts_with([' ', '\t']))
        {
            more.push(next.trim());
        }
        let value = if value.starts_with('|') {
            more.join("\n")
        } else {
            let first = (!value.starts_with('>')).then_some(value);
            let parts: Vec<&str> = first
                .into_iter()
                .chain(more)
                .filter(|part| !part.is_empty())
                .collect();
            unquoted(&parts.join(" "))
        };
        // It is drawn in a terminal.
        let value: String = value
            .trim()
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect();
        match key {
            "name" => name = Some(value),
            "description" => description = value,
            _ => {}
        }
    }
    (name, description)
}

fn unquoted(value: &str) -> String {
    let inside = |quote| value.strip_prefix(quote)?.strip_suffix(quote);
    if let Some(text) = inside('"') {
        text.replace("\\\"", "\"").replace("\\\\", "\\")
    } else if let Some(text) = inside('\'') {
        text.replace("''", "'")
    } else {
        value.to_owned()
    }
}
