//! The picture behind a piece of the user's, kept so that any size is drawn from the picture itself
//! and stays sharp (BR-start-27).

use std::io::Cursor;

use image::{ImageFormat, RgbaImage};
use tb_core::art::TextArt;

use crate::raster::WORK_SIDE;
use crate::{ImageError, Options, Paint, Style, draw, guarded, load};

/// The picture of an image file as it is kept: a PNG with no side over 1024 pixels.
pub fn keep(bytes: &[u8]) -> Result<Vec<u8>, ImageError> {
    guarded(|| {
        let mut picture = image::DynamicImage::from(load(bytes)?);
        if picture.width().max(picture.height()) > WORK_SIDE {
            picture = picture.thumbnail(WORK_SIDE, WORK_SIDE);
        }
        let mut png = Cursor::new(Vec::new());
        picture
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|e| ImageError::Damaged(e.to_string()))?;
        Ok(png.into_inner())
    })
}

/// A kept picture, decoded once and then drawn at any size.
pub struct Source(RgbaImage);

impl Source {
    pub fn open(png: &[u8]) -> Result<Self, ImageError> {
        guarded(|| draw::prepare(load(png)?).map(Self).ok_or(ImageError::Blank))
    }

    /// The picture over `columns` by `rows` cells. Only the characters, roles and size of the
    /// piece are its own.
    pub fn draw(&self, options: &Options, columns: u16, rows: u16) -> TextArt {
        draw::sized(&self.0, options, columns, rows)
    }
}

impl Options {
    /// The choices that a new size needs, to be kept with the picture.
    pub fn note(&self) -> String {
        let style = match self.style {
            Style::Symbols => "symbols",
            Style::Blocks => "blocks",
            Style::Braille => "braille",
        };
        let paint = match self.paint {
            Paint::Theme => "theme",
            Paint::Accent => "accent",
            Paint::Text => "text",
        };
        format!(
            "{style} {paint} {} {} {} {}",
            u8::from(self.light_background),
            u8::from(self.invert),
            self.contrast,
            self.threshold
        )
    }

    pub fn from_note(note: &str) -> Option<Self> {
        let mut words = note.split_whitespace();
        let style = match words.next()? {
            "symbols" => Style::Symbols,
            "blocks" => Style::Blocks,
            "braille" => Style::Braille,
            _ => return None,
        };
        let paint = match words.next()? {
            "theme" => Paint::Theme,
            "accent" => Paint::Accent,
            "text" => Paint::Text,
            _ => return None,
        };
        let mut number = || words.next()?.parse::<u16>().ok();
        Some(Self {
            style,
            paint,
            light_background: number()? != 0,
            invert: number()? != 0,
            contrast: number()?,
            threshold: u8::try_from(number()?).ok()?,
            ..Self::default()
        })
    }
}
