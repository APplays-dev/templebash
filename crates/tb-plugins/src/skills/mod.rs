//! The skills of the agents (rules/skills.md).

mod git;
mod install;
mod source;

use std::io;
use std::path::{Path, PathBuf};

use crate::Tool;

pub use git::stage_git;
pub use install::{install, remove};
pub use source::{SkillFile, SkillPreview, Staged, stage_folder};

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

/// The skills in `places`. Reads folders and runs nothing. Lists nothing until slice K1.
pub fn list(_places: &[SkillPlace]) -> Vec<Skill> {
    Vec::new()
}

/// The folders of skills under `home` for the `installed` agents. None until slice K1.
pub fn skill_places(_home: &Path, _installed: &[Tool]) -> Vec<SkillPlace> {
    Vec::new()
}

fn not_yet() -> SkillError {
    SkillError::Failed("skills are not supported yet".to_owned())
}
