//! Text art: the format of `docs/design-system/art`.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::geom::GridSize;
use crate::id::ArtId;
use crate::template::Crop;

/// The narrowest and the widest picture that is made from an image, in cells. The widest is that of
/// the library's full pieces.
pub const MIN_PICTURE_WIDTH: u16 = 8;
pub const MAX_PICTURE_WIDTH: u16 = 104;
/// The most characters in the name of a picture of the user's.
pub const MAX_PICTURE_NAME: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtTheme {
    Daylight,
    Midnight,
    Organic,
    Mars,
    Forest,
    /// Works in any theme.
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtSize {
    Small,
    Large,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Technique {
    AsciiShading,
    Braille,
    BlockShading,
    LineDrawing,
}

/// The background a piece was tuned for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtBackground {
    Dark,
    Light,
    Any,
}

/// One piece. `lines` and `roles` each hold `rows` strings of `columns` characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextArt {
    pub id: ArtId,
    pub name: String,
    pub theme: ArtTheme,
    pub size: ArtSize,
    pub technique: Technique,
    pub techniques: Vec<Technique>,
    pub bg: ArtBackground,
    pub columns: u16,
    pub rows: u16,
    /// A smaller piece for when this one does not fit.
    pub fallback: Option<ArtId>,
    pub note: String,
    pub lines: Vec<String>,
    /// One role code per cell, see [`crate::color::ColorRole::from_art_code`].
    pub roles: Vec<String>,
    /// How long each frame of a moving piece shows, in milliseconds. 0 for one that stands still.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub frame_ms: u16,
    /// The frames after the first, which `lines` and `roles` hold. They repeat without end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<ArtFrame>,
}

/// One more picture of a moving piece, of the piece's own size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtFrame {
    pub lines: Vec<String>,
    pub roles: Vec<String>,
}

fn is_zero(value: &u16) -> bool {
    *value == 0
}

impl TextArt {
    pub fn cells(&self) -> GridSize {
        GridSize::new(self.columns, self.rows)
    }

    /// `crop` of this piece, for `other`, which may be a smaller version. Another picture that
    /// stands in for this one is shown whole: the same part of it would mean nothing.
    pub fn crop_in(&self, crop: Crop, other: &Self) -> Crop {
        if self.name == other.name {
            crop.scaled(self.cells(), other.cells())
        } else {
            Crop::default()
        }
    }

    pub fn moves(&self) -> bool {
        self.frame_ms > 0 && !self.frames.is_empty()
    }

    /// The lines and roles that show `ms` milliseconds after the start.
    pub fn at(&self, ms: u64) -> (&[String], &[String]) {
        let count = self.frames.len() as u64 + 1;
        let index = if self.moves() {
            ms / u64::from(self.frame_ms) % count
        } else {
            0
        };
        match (index as usize).checked_sub(1).map(|i| &self.frames[i]) {
            Some(frame) => (&frame.lines, &frame.roles),
            None => (&self.lines, &self.roles),
        }
    }
}

/// The pieces built into the program.
pub fn library() -> &'static [TextArt] {
    static FILES: &[&str] = include!(concat!(env!("OUT_DIR"), "/art.rs"));
    static LIBRARY: LazyLock<Vec<TextArt>> = LazyLock::new(|| {
        let parse = |file: &&str| serde_json::from_str(file).expect("art that the tests load");
        FILES.iter().map(parse).collect()
    });
    &LIBRARY
}
