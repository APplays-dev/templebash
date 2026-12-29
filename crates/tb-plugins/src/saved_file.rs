//! The only code that writes an agent's file. Not supported until slice A3.
#![allow(dead_code)]

use std::path::Path;

use crate::PluginError;

/// Changes the text of the file at `path`.
pub(crate) fn edit(
    _path: &Path,
    _change: impl FnMut(&str) -> Result<String, PluginError>,
) -> Result<(), PluginError> {
    Err(PluginError::Failed(
        "changing this file is not supported yet".to_owned(),
    ))
}
