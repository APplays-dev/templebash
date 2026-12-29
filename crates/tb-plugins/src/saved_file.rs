//! The only code that writes an agent's file.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::PluginError;
use crate::mcp::read;

/// Changes the text of the file at `path`; a missing file counts as empty and is created for its
/// owner only. When another program writes the file meanwhile, the change is made again on what
/// it wrote, once. On any error the file stays as it was.
pub(crate) fn edit(
    path: &Path,
    mut change: impl FnMut(&str) -> Result<String, PluginError>,
) -> Result<(), PluginError> {
    // A link, as dotfile managers make, stays a link.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let failed = |why: io::Error| refused(&path, &why.to_string());
    for _ in 0..2 {
        let text = read(&path).map_err(failed)?.unwrap_or_default();
        let new = change(&text)?;
        if replace(&path, &text, new.as_bytes()).map_err(failed)? {
            return Ok(());
        }
    }
    let why = "another program keeps writing it; try again";
    Err(refused(&path, why))
}

/// Says that the file at `path` stayed as it was. `why` must not quote the file.
pub(crate) fn refused(path: &Path, why: &str) -> PluginError {
    PluginError::Failed(format!("{} was not changed: {why}", path.display()))
}

/// Writes the whole new file beside the old one, then swaps them. False, with nothing changed,
/// when the old one no longer holds `before`.
fn replace(path: &Path, before: &str, bytes: &[u8]) -> io::Result<bool> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(bytes)?;
    if let Ok(old) = fs::metadata(path) {
        new.as_file().set_permissions(old.permissions())?;
    }
    new.as_file().sync_all()?;
    if read(path)?.unwrap_or_default() != before {
        return Ok(false);
    }
    new.persist(path)?;
    Ok(true)
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    // Bugs: a linked settings file is replaced by a plain one; a new file with tokens can be
    // read by other users.
    #[test]
    fn a_link_stays_and_a_new_file_is_the_owners_only() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.json");
        let link = dir.path().join("link.json");
        fs::write(&real, "old").unwrap();
        symlink(&real, &link).unwrap();
        edit(&link, |_| Ok("new".to_owned())).unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");

        let made = dir.path().join("made.json");
        edit(&made, |_| Ok("new".to_owned())).unwrap();
        let mode = fs::metadata(&made).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
