//! Placing a template's pieces in a window of a given width.

use crate::geom::{CellPos, CellRect, GridSize};
use crate::id::PieceId;
use crate::template::{
    Arrangement, DESIGN_COLUMNS, Layout, LayoutMode, LineStyle, Piece, PieceKind, STACK_COLUMNS,
    SizeClass, StackAlign, Template,
};

/// Logical pixels of one cell at the default font size.
const CELL_WIDTH: f32 = 8.4;
/// A text box narrower than this goes under the art instead of beside it.
const BESIDE: u16 = 30;
const NARROWEST_BOX: u16 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub piece: PieceId,
    pub rect: CellRect,
}

/// The columns of the window that the start screen uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: u16,
    pub width: u16,
    /// The pieces are in one column.
    pub stacked: bool,
}

/// `cell_width` is in logical pixels, for [`LayoutMode::MaxWidth`].
pub fn area(layout: &Layout, columns: u16, cell_width: f32) -> Area {
    let width = match layout.mode {
        LayoutMode::Responsive | LayoutMode::Stacked => columns,
        LayoutMode::MaxWidth => {
            let most = (f32::from(layout.max_width_px) / cell_width.max(1.0)) as u16;
            columns.min(most.max(30))
        }
    };
    Area {
        left: (columns - width) / 2,
        width,
        stacked: layout.mode == LayoutMode::Stacked
            || layout.stack_when_small && width < STACK_COLUMNS,
    }
}

/// Where the visible pieces of `template` go in a window `columns` wide, taking each at the size the
/// template gives it. The pieces are those of the [`SizeClass`] of that width.
pub fn arrange(template: &Template, columns: u16) -> Vec<Placed> {
    place(template, columns, CELL_WIDTH, |piece, width| {
        let rows = match &piece.kind {
            PieceKind::Art { .. } => piece.height,
            PieceKind::Text(_) => design_rows(piece),
        };
        let cols = match piece.kind {
            PieceKind::Art { .. } => width.min(piece.width),
            PieceKind::Text(_) => width,
        };
        Some(GridSize::new(cols, rows))
    })
}

/// The rows the template expects a text box to take.
fn design_rows(piece: &Piece) -> u16 {
    match &piece.kind {
        PieceKind::Art { .. } => piece.height,
        PieceKind::Text(text) => {
            let border = if text.border == LineStyle::None { 0 } else { 2 };
            piece
                .height
                .max((text.lines.len() as u16).saturating_add(border))
        }
    }
}

fn overlaps(a: CellRect, b: CellRect) -> bool {
    a.origin.col < b.origin.col.saturating_add(b.size.cols)
        && b.origin.col < a.origin.col.saturating_add(a.size.cols)
        && a.origin.row < b.origin.row.saturating_add(b.size.rows)
        && b.origin.row < a.origin.row.saturating_add(a.size.rows)
}

/// `v` columns of `from`, as columns of `to`.
fn scaled(v: u16, to: u16, from: u16) -> u16 {
    (f32::from(v) * f32::from(to) / f32::from(from)).round() as u16
}

/// The `x` that `layout::place` draws at column `col` for art `cols` wide, in a size whose
/// `design` columns are drawn in `width`. Art is not scaled, and art that is centred in the design
/// stays centred, so there the scaled column is not always the answer.
fn art_x(col: u16, cols: u16, design: u16, width: u16) -> u16 {
    let drawn = |x: u16| {
        let at = scaled(x, width, design);
        if (x + cols / 2).abs_diff(design / 2) <= 2 {
            (at + scaled(cols, width, design) / 2).saturating_sub(cols / 2)
        } else {
            at
        }
    };
    let near = scaled(col, design, width);
    (0..=design)
        .filter(|&x| drawn(x) == col)
        .min_by_key(|x| x.abs_diff(near))
        .unwrap_or(near)
}

/// The arrangement an automatic size gets with its first edit: where its pieces are placed at the
/// size's design width, written as positions, so that the look there does not change.
pub fn settled(template: &Template, size: SizeClass) -> Arrangement {
    let columns = size.design_columns();
    let room = area(&template.layout, columns, CELL_WIDTH);
    let mut own = Arrangement {
        layout: template.layout,
        pieces: template.pieces.clone(),
    };
    own.layout.stack_when_small = false;
    if room.stacked {
        own.layout.mode = LayoutMode::Stacked;
    }
    // A stacked size starts at the left of the view and fills it.
    let (left, width) = if room.stacked {
        (0, columns)
    } else {
        (room.left, room.width)
    };
    let placed = arrange(template, columns);
    for piece in &mut own.pieces {
        match placed.iter().find(|p| p.piece == piece.id) {
            Some(at) => {
                let col = at.rect.origin.col.saturating_sub(left);
                let cols = at.rect.size.cols;
                piece.y = at.rect.origin.row;
                (piece.x, piece.width) = match piece.kind {
                    PieceKind::Art { .. } => (art_x(col, cols, columns, width), cols),
                    PieceKind::Text(_) => {
                        (scaled(col, columns, width), scaled(cols, columns, width))
                    }
                };
            }
            // A hidden piece keeps its share of the width, for when it is shown.
            None => {
                piece.x = scaled(piece.x, columns, DESIGN_COLUMNS);
                piece.width = match piece.kind {
                    PieceKind::Art { .. } => piece.width.min(columns),
                    PieceKind::Text(_) => scaled(piece.width, columns, DESIGN_COLUMNS),
                };
            }
        }
    }
    own
}

/// Like [`arrange`], for pieces whose size depends on the room they get. `size` is asked how large
/// a piece is when `width` columns are offered to it; a piece it gives no size is left out. Nothing
/// overlaps and nothing is wider than the window.
pub fn place(
    template: &Template,
    columns: u16,
    cell_width: f32,
    mut size: impl FnMut(&Piece, u16) -> Option<GridSize>,
) -> Vec<Placed> {
    let arranged = template.at(SizeClass::of(columns));
    let design = arranged.design_columns;
    let area = area(arranged.layout, columns, cell_width);
    let wide = area.width;
    let mut pieces: Vec<&Piece> = arranged.pieces.iter().filter(|p| p.visible).collect();
    let mut placed: Vec<(&Piece, CellRect)> = Vec::new();
    let is_art = |p: &Piece| matches!(p.kind, PieceKind::Art { .. });

    if area.stacked {
        let mut row = 0u16;
        for piece in pieces {
            let Some(size) = size(piece, wide) else {
                continue;
            };
            let col = if arranged.layout.stack_align == StackAlign::Center {
                wide.saturating_sub(size.cols) / 2
            } else {
                0
            };
            placed.push((
                piece,
                CellRect {
                    origin: CellPos::new(col, row),
                    size,
                },
            ));
            row = row.saturating_add(size.rows).saturating_add(1);
        }
    } else {
        let scale = |v: u16| (f32::from(v) * f32::from(wide) / f32::from(design)).round() as u16;
        // Art first, so that the boxes give way to it.
        pieces.sort_by_key(|p| (!is_art(p), p.y));
        let has_art = pieces.iter().any(|p| is_art(p));
        for piece in pieces {
            let mut col = scale(piece.x);
            let mut row = piece.y;
            let size = if is_art(piece) {
                let Some(size) = size(piece, wide) else {
                    continue;
                };
                // Art that the template centres stays centred at its own width.
                if piece.x.saturating_add(piece.width / 2).abs_diff(design / 2) <= 2 {
                    col = col
                        .saturating_add(scale(piece.width) / 2)
                        .saturating_sub(size.cols / 2);
                }
                col = col.min(wide.saturating_sub(size.cols));
                size
            } else {
                col = col.min(wide.saturating_sub(NARROWEST_BOX));
                let mut width = scale(piece.width).max(NARROWEST_BOX).min(wide - col);
                // With all the art left out, the boxes take its side too.
                if has_art && !placed.iter().any(|(p, _)| is_art(p)) {
                    (col, width) = (0, wide);
                }
                let rows = design_rows(piece);
                for &(art, rect) in placed.iter().filter(|(p, _)| is_art(p)) {
                    let beside = CellRect {
                        origin: CellPos::new(col, row),
                        size: GridSize::new(width, rows),
                    };
                    if !overlaps(beside, rect) {
                        continue;
                    }
                    if piece.x >= art.x {
                        let end = rect.origin.col.saturating_add(rect.size.cols);
                        let after = col.max(end.saturating_add(2));
                        let room = width.min(wide.saturating_sub(after));
                        if room >= BESIDE {
                            (col, width) = (after, room);
                        }
                    } else {
                        let room = rect.origin.col.saturating_sub(col.saturating_add(2));
                        if room >= BESIDE {
                            width = width.min(room);
                        }
                    }
                }
                let Some(size) = size(piece, width) else {
                    continue;
                };
                // Boxes that touch in the template stay touching, however tall they turn out.
                let above = placed.iter().find(|(p, _)| {
                    !is_art(p) && p.x == piece.x && p.y.saturating_add(design_rows(p)) == piece.y
                });
                if let Some((_, rect)) = above {
                    row = rect.origin.row.saturating_add(rect.size.rows);
                }
                size
            };
            let mut rect = CellRect {
                origin: CellPos::new(col, row),
                size,
            };
            while let Some(&(other, hit)) = placed.iter().find(|(_, r)| overlaps(rect, *r)) {
                let below = hit.origin.row.saturating_add(hit.size.rows);
                rect.origin.row = below.saturating_add(u16::from(is_art(other)));
            }
            placed.push((piece, rect));
        }
    }

    placed
        .into_iter()
        .map(|(piece, mut rect)| {
            rect.origin.col = rect.origin.col.saturating_add(area.left);
            Placed {
                piece: piece.id.clone(),
                rect,
            }
        })
        .collect()
}
