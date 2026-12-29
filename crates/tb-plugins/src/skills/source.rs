//! A skill copied to a temporary folder, to be shown and then installed. Not supported until
//! slice K1.

use std::path::{Path, PathBuf};

use super::{SkillError, not_yet};

/// Skills waiting to be installed. Its temporary folder is gone on drop.
#[derive(Debug)]
pub struct Staged {
    pub source: String,
    pub skills: Vec<SkillPreview>,
    #[allow(dead_code)]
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
pub fn stage_folder(_folder: &Path) -> Result<Staged, SkillError> {
    Err(not_yet())
}
