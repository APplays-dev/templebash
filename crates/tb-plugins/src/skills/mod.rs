//! The skills of the agents (rules/skills.md).

mod git;
mod install;
mod source;

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::{Tool, agent};

pub(crate) use git::check as check_address;
pub use git::stage_git;
pub use install::{install, remove};
pub use source::{SkillFile, SkillPreview, Staged, stage_folder};

/// The folder read by several agents, under home.
const SHARED: [&str; 2] = [".agents", "skills"];

/// The most links followed on the way to a folder, so that a loop ends.
const LINKS: u8 = 40;

/// Where `path` leads, also when what it leads to is not there yet.
fn real(path: &Path, links: u8) -> PathBuf {
    if let Ok(found) = fs::canonicalize(path) {
        return found;
    }
    let Some(parent) = path.parent() else {
        return path.to_owned();
    };
    if let Ok(target) = fs::read_link(path)
        && links > 0
    {
        return real(&parent.join(target), links - 1);
    }
    let mut found = real(parent, links);
    match path.components().next_back() {
        Some(Component::ParentDir) => {
            found.pop();
        }
        Some(last) => found.push(last),
        None => {}
    }
    found
}

/// A folder of skills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPlace {
    pub path: PathBuf,
    /// The agents known to read it.
    pub tools: Vec<Tool>,
    /// Read by several agents, also ones installed later.
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// The skill's folder, which is what [`remove`] takes.
    pub name: String,
    pub description: String,
    pub place: SkillPlace,
}

#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    #[error("there is already a skill of this name")]
    Exists,
    #[error("this is not a skill")]
    NotASkill,
    #[error("{0}")]
    Refused(String),
    #[error("git is not installed")]
    NoGit,
    #[error("{0}")]
    Failed(String),
    #[error("cancelled")]
    Cancelled,
    #[error("input or output failed: {0}")]
    Io(#[from] io::Error),
}

/// The skills in `places`. Reads folders and runs nothing.
pub fn list(places: &[SkillPlace]) -> Vec<Skill> {
    let mut skills = Vec::new();
    for place in places {
        let Ok(entries) = fs::read_dir(&place.path) else {
            continue;
        };
        let mut here: Vec<Skill> = entries
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().into_string().ok()?;
                if name.starts_with('.') {
                    return None;
                }
                let text = source::head(&entry.path().join("SKILL.md"))?;
                Some(Skill {
                    name,
                    description: source::front_matter(&text).1,
                    place: place.clone(),
                })
            })
            .collect();
        here.sort_by(|a, b| a.name.cmp(&b.name));
        skills.append(&mut here);
    }
    skills
}

/// The folders of skills under `home` for the `installed` agents. The shared folder is first and
/// is always there. A folder reached by two names, through a link, is one place with the readers
/// of both.
pub fn skill_places(home: &Path, installed: &[Tool]) -> Vec<SkillPlace> {
    let support = |tool: Tool| agent(tool).skills.here().copied();
    let mut places = vec![SkillPlace {
        path: home.join(SHARED[0]).join(SHARED[1]),
        tools: installed
            .iter()
            .copied()
            .filter(|tool| support(*tool).is_some_and(|s| s.reads_shared))
            .collect(),
        shared: true,
    }];
    for &tool in installed {
        let Some(folder) = support(tool).and_then(|s| s.folder) else {
            continue;
        };
        let path = home.join(folder);
        let same = |place: &&mut SkillPlace| real(&place.path, LINKS) == real(&path, LINKS);
        match places.iter_mut().find(same) {
            Some(place) if !place.tools.contains(&tool) => place.tools.push(tool),
            Some(_) => {}
            None => places.push(SkillPlace {
                path,
                tools: vec![tool],
                shared: false,
            }),
        }
    }
    places
}
