//! The commands that the user allowed a start screen to run (BR-start-40), in a file of their own
//! beside the settings file: nothing that is copied or imported into the settings, a template or a
//! theme brings a permission. A command is its exact text.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{file, lock};

const NAME: &str = "allowed-commands.json";
const VERSION: u64 = 1;

#[derive(Serialize, Deserialize)]
struct Allowed {
    version: u64,
    commands: BTreeSet<String>,
}

/// The file beside `settings`. `None` for an empty path, of a store with no file: the folder the
/// program happens to run in must not grant anything.
fn beside(settings: &Path) -> Option<PathBuf> {
    settings.file_name()?;
    Some(settings.with_file_name(NAME))
}

/// A missing or damaged file holds no command. A file that cannot be read, or that a newer
/// templebash wrote, is an error: it must not be overwritten.
fn read(path: &Path) -> io::Result<BTreeSet<String>> {
    let Some(bytes) = file::read(path)? else {
        return Ok(BTreeSet::new());
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(BTreeSet::new());
    };
    match value["version"].as_u64() {
        Some(VERSION) => {
            Ok(Allowed::deserialize(value).map_or_else(|_| BTreeSet::new(), |a| a.commands))
        }
        Some(newer) if newer > VERSION => Err(io::Error::other(
            "a newer templebash wrote the list of allowed commands, so it is not overwritten",
        )),
        _ => Ok(BTreeSet::new()),
    }
}

/// The commands the user allowed. Read from the file each time, so that what another running copy
/// allowed or took back counts at once. None where the file cannot be read.
pub fn allowed_commands(settings: &Path) -> BTreeSet<String> {
    let read = beside(settings).and_then(|path| read(&path).ok());
    read.unwrap_or_default()
}

/// Whether exactly `command` may run. `settings` is [`crate::Store::path`].
pub fn command_allowed(settings: &Path, command: &str) -> bool {
    allowed_commands(settings).contains(command)
}

/// Allows exactly `command`, on this computer.
pub fn allow_command(settings: &Path, command: &str) -> io::Result<()> {
    change(settings, |commands| commands.insert(command.to_owned()))
}

/// Takes back the permission for `command`.
pub fn take_back_command(settings: &Path, command: &str) -> io::Result<()> {
    change(settings, |commands| commands.remove(command))
}

/// Reads, changes and writes the file under its lock, so that the changes of two running copies are
/// both kept. `edit` says whether it changed anything.
fn change(settings: &Path, edit: impl FnOnce(&mut BTreeSet<String>) -> bool) -> io::Result<()> {
    let path = beside(settings)
        .ok_or_else(|| io::Error::other("there is no place on this computer to keep it"))?;
    let _lock = lock::hold(&path);
    let mut commands = read(&path)?;
    if !edit(&mut commands) {
        return Ok(());
    }
    let allowed = Allowed {
        version: VERSION,
        commands,
    };
    let mut bytes = serde_json::to_vec_pretty(&allowed)?;
    bytes.push(b'\n');
    file::replace(&path, &bytes)
}
