//! The pictures the user added, kept beside the settings file so that a new size of one is drawn
//! from the picture itself (BR-start-27). A file is named after the characters of the piece that
//! was made from it, so it stays with that piece whatever it is called.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tb_core::art::TextArt;
use tb_core::settings::Settings;

fn folder(settings: &Path) -> PathBuf {
    settings.with_file_name("pictures")
}

fn files(settings: &Path, key: &str) -> [PathBuf; 2] {
    let folder = folder(settings);
    ["png", "txt"].map(|end| folder.join(format!("{key}.{end}")))
}

/// What the picture of `art` is filed under.
pub fn picture_key(art: &TextArt) -> String {
    // FNV-1a: the name of a file must not change with the Rust release.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for line in art.lines.iter().chain(&art.roles) {
        for byte in line.bytes().chain(*b"\n") {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::other("the path names no folder"))?;
    // Both are readable by their owner only.
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(bytes)?;
    new.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Keeps the picture `png` and the choices `note` it was drawn with, beside the settings file at
/// `settings`, unless it is there already.
pub fn keep_picture(settings: &Path, key: &str, png: &[u8], note: &str) -> io::Result<()> {
    let [picture, choices] = files(settings, key);
    if picture.is_file() && choices.is_file() {
        return Ok(());
    }
    let mut private = fs::DirBuilder::new();
    private.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut private, 0o700);
    private.create(folder(settings))?;
    write(&picture, png)?;
    write(&choices, note.as_bytes())
}

/// The picture filed under `key` and its note.
pub fn kept_picture(settings: &Path, key: &str) -> Option<(Vec<u8>, String)> {
    let [picture, choices] = files(settings, key);
    Some((fs::read(picture).ok()?, fs::read_to_string(choices).ok()?))
}

fn keys(settings: &Settings) -> HashSet<String> {
    settings.own_art.iter().map(picture_key).collect()
}

/// The pictures deleted while the store lives, so that undo brings them back.
#[derive(Default)]
pub(crate) struct Shelf(HashMap<String, (Vec<u8>, String)>);

impl Shelf {
    /// Deletes the pictures of pieces that went from `before` to `after`, and writes again those
    /// of pieces that came back.
    pub(crate) fn follow(&mut self, path: &Path, before: &Settings, after: &Settings) {
        if before.own_art == after.own_art {
            return;
        }
        let (before, after) = (keys(before), keys(after));
        for key in before.difference(&after) {
            if let Some(kept) = kept_picture(path, key) {
                self.0.insert(key.clone(), kept);
                for file in files(path, key) {
                    // What cannot be deleted now is only a file that nothing reads.
                    let _ = fs::remove_file(file);
                }
            }
        }
        for key in after.difference(&before) {
            if let Some((png, note)) = self.0.get(key) {
                // Without the file the picture is resized from its characters.
                let _ = keep_picture(path, key, png, note);
            }
        }
    }
}
