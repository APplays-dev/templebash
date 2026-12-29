//! A skill staged from a git repository. Not supported until slice K2.

use super::{SkillError, Staged};
use crate::Limits;

/// Stages the skills of the repository at `address`.
pub fn stage_git(_address: &str, _limits: &Limits) -> Result<Staged, SkillError> {
    Err(SkillError::Failed("git is not supported yet".to_owned()))
}
