//! Carries out the Text art section's imports: finds the files, and reads and converts them on a
//! thread of their own, so that a large picture does not stop the terminal. The system's file
//! dialog is waited for on a thread too.

use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use tb_core::settings::Settings;
use tb_image::{Options, Paint, Style};
use tb_settings::{ArtJob, ArtOptions, ArtPaint, ArtStyle, PREVIEW_ID, SettingsUi};
use winit::window::Window;

use super::art_source::Pictures;
use crate::platform;

/// Image files taken from one folder.
const FROM_A_FOLDER: usize = 32;
const KINDS: [&str; 7] = ["svg", "png", "jpg", "jpeg", "webp", "gif", "bmp"];
/// How often a running conversion is looked at.
const LOOK: Duration = Duration::from_millis(30);

type Results = Vec<(PathBuf, Result<Vec<tb_core::art::TextArt>, String>)>;
/// The kept form of each picture that converted: its main piece, the PNG and the note.
type Kept = Vec<(tb_core::art::TextArt, Vec<u8>, String)>;

pub struct Importer {
    running: Option<Receiver<(Results, Kept)>>,
    /// The revision of the last job that was started.
    started: u64,
    /// The file dialog that is open.
    choosing: Option<Receiver<Vec<PathBuf>>>,
    pictures: Pictures,
}

impl Default for Importer {
    fn default() -> Self {
        Self {
            running: None,
            started: 0,
            choosing: None,
            pictures: Pictures::new(platform::settings_path()),
        }
    }
}

impl Importer {
    /// Keeps the pictures of pieces that were added, and on the first look draws the sized ones
    /// before the start screen is shown.
    pub fn follow(&mut self, settings: &Settings, first: bool) -> Result<(), String> {
        self.pictures.keep(settings)?;
        if first {
            self.pictures.draw_now(settings);
        }
        Ok(())
    }

    /// Opens the system's file dialog over `window`, unless it is open already.
    pub fn choose(&mut self, window: &Window) {
        if self.choosing.is_some() {
            return;
        }
        // Made here: macOS opens a dialog from the main thread only.
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .add_filter("Pictures", &KINDS)
            .pick_files();
        let (send, receive) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("file dialog".into())
            .spawn(move || {
                let chosen = pollster::block_on(dialog).unwrap_or_default();
                send.send(chosen.iter().map(|file| file.path().to_owned()).collect())
            });
        if spawned.is_ok() {
            self.choosing = Some(receive);
        }
    }

    /// Hands finished pictures to Settings and starts the next job. `again` is when to look again.
    pub fn poll(&mut self, ui: &mut SettingsUi, settings: &Settings, again: &mut Option<Instant>) {
        let mut wake = |after: Duration| {
            let at = Instant::now() + after;
            *again = Some(again.map_or(at, |a| a.min(at)));
        };
        match self.pictures.poll(settings, ui.dragged_art()) {
            Ok(true) => wake(LOOK),
            Ok(false) => {}
            Err(message) => ui.say(message, true),
        }
        if let Some(choosing) = &self.choosing {
            match choosing.try_recv() {
                Ok(files) => {
                    self.choosing = None;
                    if !files.is_empty() {
                        ui.add_images(files);
                    }
                    wake(Duration::ZERO);
                }
                Err(TryRecvError::Empty) => wake(LOOK * 4),
                Err(TryRecvError::Disconnected) => self.choosing = None,
            }
        }
        if let Some(running) = &self.running {
            match running.try_recv() {
                Ok((results, kept)) => {
                    for (main, png, note) in kept {
                        self.pictures.converted(&main, png, note);
                    }
                    ui.images_converted(self.started, results);
                    self.running = None;
                    wake(Duration::ZERO);
                }
                Err(TryRecvError::Empty) => return wake(LOOK),
                Err(TryRecvError::Disconnected) => self.running = None,
            }
        }
        let Some(job) = ui.art_job().filter(|job| job.revision != self.started) else {
            return;
        };
        self.started = job.revision;
        let (send, receive) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("text art".into())
            .spawn(move || send.send(convert(job)));
        match spawned {
            Ok(_) => {
                self.running = Some(receive);
                wake(LOOK);
            }
            Err(e) => ui.say(format!("Cannot draw the pictures: {e}."), true),
        }
    }
}

/// Whether a file dialog can open. Linux needs the desktop portal with a backend for files, or
/// zenity, which the dialog falls back to.
pub fn picker_available() -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        return true;
    }
    let on_path = |name: &str| {
        let path = env::var_os("PATH").unwrap_or_default();
        env::split_paths(&path).any(|dir| dir.join(name).is_file())
    };
    if on_path("zenity") {
        return true;
    }
    let bus = env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        || env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists());
    let shared = env::var_os("XDG_DATA_DIRS").filter(|d| !d.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let backend = env::split_paths(&shared).any(|dir| {
        let portals = fs::read_dir(dir.join("xdg-desktop-portal/portals"));
        portals.into_iter().flatten().flatten().any(|entry| {
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            text.contains("impl.portal.FileChooser")
        })
    });
    bus && backend
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    // A pipe or a device would never end.
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("it is not a file"));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(tb_image::MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn options(wanted: ArtOptions) -> Options {
    Options {
        width: wanted.width,
        style: match wanted.style {
            ArtStyle::Symbols => Style::Symbols,
            ArtStyle::Blocks => Style::Blocks,
            ArtStyle::Braille => Style::Braille,
        },
        paint: match wanted.paint {
            ArtPaint::Theme => Paint::Theme,
            ArtPaint::Accent => Paint::Accent,
            ArtPaint::Text => Paint::Text,
        },
        light_background: wanted.light_background,
        invert: wanted.invert,
        contrast: wanted.contrast,
        threshold: wanted.threshold,
    }
}

fn convert(job: ArtJob) -> (Results, Kept) {
    let options = options(job.options);
    let mut kept = Kept::new();
    let mut one = |path: &PathBuf| {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = read(path).map_err(|e| format!("Cannot read {file}: {e}."))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let pieces = tb_image::convert(&bytes, PREVIEW_ID, &name, &options)
            .map_err(|e| format!("{file}: {e}."))?;
        if let (Some(main), Ok(png)) = (pieces.first(), tb_image::keep(&bytes)) {
            kept.push((main.clone(), png, options.note()));
        }
        Ok(pieces)
    };
    let results = job
        .files
        .iter()
        .map(|path| (path.clone(), one(path)))
        .collect();
    (results, kept)
}

/// The image file at `path`, or the image files of that folder, by name.
fn files_at(path: &Path) -> io::Result<Vec<PathBuf>> {
    if !fs::metadata(path)?.is_dir() {
        return Ok(vec![path.to_owned()]);
    }
    let image = |path: &PathBuf| {
        let kind = path.extension().and_then(|e| e.to_str());
        kind.is_some_and(|k| KINDS.iter().any(|known| k.eq_ignore_ascii_case(known)))
    };
    let mut files: Vec<PathBuf> = fs::read_dir(path)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| image(path) && path.is_file())
        .collect();
    files.sort();
    files.truncate(FROM_A_FOLDER);
    Ok(files)
}

/// Takes on the file or folder typed in the Text art section.
pub fn add(ui: &mut SettingsUi, home: Option<&Path>) -> Result<(), String> {
    let typed = ui.art_path().trim();
    if typed.is_empty() {
        return Err("Type the path of a picture or a folder first.".into());
    }
    let path = super::expand(typed, home);
    let files = files_at(&path).map_err(|e| format!("Cannot read {}: {e}.", path.display()))?;
    if files.is_empty() {
        return Err(format!("No pictures in {}.", path.display()));
    }
    ui.add_images(files);
    Ok(())
}
