//! How a picture that is too wide for its room is cropped (BH-start-45). The start screen and the
//! preview of Settings both ask here.

use super::{find, fit};
use crate::art::TextArt;
use crate::builtin;
use crate::template::{ArtSize, Crop, Template};

/// Whether a picture may be cropped to fit: not where the user has cropped it. The crops of a
/// built-in template are part of the program, not of the user.
pub fn may_crop(template: &Template, crop: Crop) -> bool {
    crop.is_none() || builtin::templates().iter().any(|t| t.id == template.id)
}

/// The crop that leaves at most `columns` of what `crop` left of `art`, round its best point.
/// `None` in less room than the narrowest picture takes.
pub fn cropped(art: &TextArt, crop: Crop, columns: u16) -> Option<Crop> {
    (columns >= ArtSize::MIN_COLUMNS).then(|| art.focus.crop(art.cells(), crop, columns))
}

/// The narrowest drawing of the picture that `art` is a size of still reads: that of its smallest
/// version, or half of the chosen size of one that has no other.
fn readable(art: &TextArt, own: &[TextArt], chosen: u16) -> u16 {
    let smaller = |a: &&TextArt| a.fallback.as_ref().and_then(|id| find(own, id));
    // Bounded, for two pieces that name each other.
    let smallest = std::iter::successors(smaller(&art), smaller).take(8).last();
    let columns = smallest.map_or(chosen / 2, |a| a.columns);
    columns.min(chosen)
}

/// [`fit`] for a picture that is to stay readable: it is made smaller while it reads, and then
/// cropped round its best point. `whole` is the picture that was given `size`.
pub fn fit_readable(
    whole: &TextArt,
    own: &[TextArt],
    size: ArtSize,
    crop: Crop,
    width: u16,
    rows: u16,
) -> Option<(ArtSize, Crop)> {
    let size = ArtSize::new(size.columns, size.rows);
    let floor = readable(whole, own, size.columns);
    let plain = fit(size, crop, width, rows);
    if plain.is_some_and(|(drawn, _)| drawn.columns >= floor) {
        return plain;
    }
    let least = ArtSize::new(floor, size.rows);
    let kept = crop.scaled(size.cells(), least.cells()).of(least.cells());
    let (drawn, crop) = fit(size, crop, width.max(kept.cols), rows)?;
    (width >= ArtSize::MIN_COLUMNS).then(|| (drawn, whole.focus.crop(drawn.cells(), crop, width)))
}
