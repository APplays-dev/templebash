//! Skills put into and taken out of places. Not supported until slice K1.

use super::{SkillError, SkillPlace, Staged, not_yet};

/// Installs the staged skill `name`, with a result for each place.
pub fn install(
    _staged: &Staged,
    _name: &str,
    to: &[SkillPlace],
    _replace: bool,
) -> Vec<(SkillPlace, Result<(), SkillError>)> {
    refused(to)
}

/// Removes the skill `name`, with a result for each place.
pub fn remove(_name: &str, from: &[SkillPlace]) -> Vec<(SkillPlace, Result<(), SkillError>)> {
    refused(from)
}

fn refused(places: &[SkillPlace]) -> Vec<(SkillPlace, Result<(), SkillError>)> {
    places
        .iter()
        .map(|place| (place.clone(), Err(not_yet())))
        .collect()
}
