//! What each template is like, and narrowing the Templates page by it (BH-set-11).

use egui::Ui;
use tb_core::settings::Settings;
use tb_core::start;
use tb_core::template::{ArtSize, ArtSource, LineStyle, PieceKind, Template};

use crate::kit::{self, Typing};
use crate::{art_filter, layout_screen as screen, themes};

/// A picture wider than this many columns is big art.
const BIG_ART: u16 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Minimal,
    Cards,
    Filled,
    BigArt,
}

impl Style {
    fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Cards => "Cards",
            Self::Filled => "Filled",
            Self::BigArt => "Big art",
        }
    }
}

/// Read from the template itself: the wide size for the style, every size for the motion.
#[derive(Debug)]
pub struct Facts {
    styles: Vec<Style>,
    moving: bool,
    /// Everything the search finds the template by.
    said: String,
}

impl Facts {
    pub fn of(template: &Template, settings: &Settings) -> Self {
        let theme_art = &themes::current(settings).art;
        let mut widest = 0;
        let mut boxes = 0;
        let mut said = vec![template.name.as_str(), template.note.as_str()];
        for piece in template.pieces.iter().filter(|piece| piece.visible) {
            match &piece.kind {
                PieceKind::Art {
                    source, crop, size, ..
                } => {
                    let id = match source {
                        ArtSource::Theme => theme_art,
                        ArtSource::Piece(id) => id,
                    };
                    let Some(art) = screen::all_art(settings).find(|art| &art.id == id) else {
                        continue;
                    };
                    let cells = size.map_or(art.cells(), |size| {
                        ArtSize::new(size.columns, size.rows).cells()
                    });
                    widest = widest.max(crop.of(cells).cols);
                    said.push(&art.name);
                }
                PieceKind::Text(text) => boxes += usize::from(text.border != LineStyle::None),
            }
        }
        let styles = styles(widest, boxes);
        let moving = start::pace(template, theme_art, &settings.own_art).is_some();
        said.extend(styles.iter().map(|style| style.label()));
        said.push(motion_label(moving));
        Self {
            said: said.join("\n"),
            styles,
            moving,
        }
    }

    /// What the card says of the template, as in "Filled · Big art · Still".
    pub fn tags(&self) -> String {
        let styles = self.styles.iter().map(|style| style.label());
        let all = styles.chain([motion_label(self.moving)]);
        all.collect::<Vec<_>>().join(" · ")
    }
}

fn motion_label(moving: bool) -> &'static str {
    if moving { "Moving" } else { "Still" }
}

/// The search of the Templates page.
#[derive(Debug, Default)]
pub struct Filter {
    find: String,
}

impl Filter {
    pub fn takes(&self, facts: &Facts) -> bool {
        art_filter::has_words(&facts.said, &self.find)
    }

    pub fn show(&mut self, ui: &mut Ui, typing: &mut Typing) {
        kit::row(ui, "Find", |ui| {
            let width = (ui.available_width() - 96.0).clamp(80.0, 300.0);
            if let Some(find) = typing.field(ui, "Find a template", &self.find, width) {
                self.find = find;
            }
            if !self.find.is_empty() && kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
    }

    /// Said where the list is when nothing is left in it.
    pub fn empty(&mut self, ui: &mut Ui) {
        let text = format!("No template matches \"{}\".", self.find.trim());
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(text).size(14.0));
            if kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
    }
}

/// The line under the filters.
pub fn count(found: usize, all: usize) -> String {
    if found == all {
        format!("{all} templates")
    } else {
        format!("{found} of {all} templates")
    }
}

/// Big art is neither minimal nor cards, but can be filled.
fn styles(widest: u16, boxes: usize) -> Vec<Style> {
    let big = widest > BIG_ART;
    let by_boxes = match boxes {
        0 => (!big).then_some(Style::Minimal),
        1 | 2 => (!big).then_some(Style::Cards),
        _ => Some(Style::Filled),
    };
    by_boxes
        .into_iter()
        .chain(big.then_some(Style::BigArt))
        .collect()
}

#[cfg(test)]
mod tests {
    use tb_core::art::library;
    use tb_core::id::{ArtId, PieceId, TemplateId};
    use tb_core::template::{Layout, Piece, TextBox};

    use super::*;

    fn piece(n: usize, kind: PieceKind) -> Piece {
        Piece {
            id: PieceId::new(format!("piece-{n}")),
            visible: true,
            x: 0,
            y: 0,
            width: 40,
            height: 0,
            kind,
        }
    }

    fn picture(source: ArtSource, columns: Option<u16>) -> PieceKind {
        PieceKind::Art {
            source,
            charset: Default::default(),
            color: Default::default(),
            crop: Default::default(),
            size: columns.map(|columns| ArtSize::new(columns, 12)),
            frame: None,
        }
    }

    /// The tags of a picture `columns` wide beside `boxes` bordered boxes and one plain text.
    fn tags(columns: u16, boxes: usize) -> String {
        let text = |border| {
            PieceKind::Text(TextBox {
                border,
                ..TextBox::default()
            })
        };
        let kinds = [
            picture(ArtSource::Theme, Some(columns)),
            text(LineStyle::None),
        ];
        let kinds = kinds
            .into_iter()
            .chain((0..boxes).map(|_| text(LineStyle::Thin)));
        of(kinds.enumerate().map(|(n, kind)| piece(n, kind)).collect())
    }

    fn of(pieces: Vec<Piece>) -> String {
        let template = Template::new(TemplateId::new("t"), "T", Layout::default(), pieces);
        Facts::of(&template, &Settings::default()).tags()
    }

    /// Bugs: a word of the name, note, picture or style is not searched, the order or capitals of
    /// the words matter, or one word that is there is enough.
    #[test]
    fn every_word_is_looked_for_in_the_name_note_pictures_and_style() {
        let art = library().first().expect("a picture");
        let kind = picture(ArtSource::Piece(art.id.clone()), Some(41));
        let mut template = Template::new(
            TemplateId::new("t"),
            "Harbour",
            Layout::default(),
            vec![piece(0, kind)],
        );
        template.note = "Gulls over the quay.".into();
        let facts = Facts::of(&template, &Settings::default());
        let takes = |find: &str| Filter { find: find.into() }.takes(&facts);
        assert!(takes(""));
        assert!(takes(" QUAY harbour "));
        assert!(takes("big art gulls"));
        assert!(takes(&art.name));
        assert!(!takes("harbour zeppelin"));
    }

    /// Bugs: a border count or the width that makes art big is off by one, plain text counts as a
    /// box, or big art is still called minimal or cards.
    #[test]
    fn the_style_follows_the_boxes_and_the_widest_picture() {
        assert_eq!(tags(40, 0), "Minimal · Still");
        assert_eq!(tags(40, 1), "Cards · Still");
        assert_eq!(tags(40, 2), "Cards · Still");
        assert_eq!(tags(40, 3), "Filled · Still");
        assert_eq!(tags(41, 0), "Big art · Still");
        assert_eq!(tags(41, 2), "Big art · Still");
        assert_eq!(tags(41, 3), "Filled · Big art · Still");
    }

    /// Bug: a template whose picture moves is listed as still.
    #[test]
    fn a_template_with_moving_art_is_moving() {
        let moving = library().iter().find(|art| art.moves());
        let id: ArtId = moving.expect("a moving picture").id.clone();
        let tags = of(vec![piece(0, picture(ArtSource::Piece(id), None))]);
        assert!(tags.ends_with("Moving"), "{tags}");
    }
}
