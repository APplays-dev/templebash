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

const STYLES: [(Option<Style>, &str); 5] = [
    (None, "All styles"),
    (Some(Style::Minimal), "Minimal"),
    (Some(Style::Cards), "Cards"),
    (Some(Style::Filled), "Filled"),
    (Some(Style::BigArt), "Big art"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    BuiltIn,
    Yours,
}

const KINDS: [(Option<Kind>, &str); 3] = [
    (None, "All kinds"),
    (Some(Kind::BuiltIn), "Built in"),
    (Some(Kind::Yours), "Yours"),
];

/// Read from the template itself: the wide size for the style, every size for the motion.
#[derive(Debug)]
pub struct Facts {
    kind: Kind,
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
        said.extend(styles.iter().filter_map(|&style| label_of(&STYLES, style)));
        said.push(motion_label(moving));
        let kind = if screen::is_builtin(template) {
            Kind::BuiltIn
        } else {
            Kind::Yours
        };
        said.extend(label_of(&KINDS, kind));
        Self {
            kind,
            said: said.join("\n"),
            styles,
            moving,
        }
    }

    /// What the card says of the template, as in "Filled · Big art · Still".
    pub fn tags(&self) -> String {
        let styles = self.styles.iter();
        let styles = styles.filter_map(|&style| label_of(&STYLES, style));
        let all = styles.chain([motion_label(self.moving)]);
        all.collect::<Vec<_>>().join(" · ")
    }
}

fn motion_label(moving: bool) -> &'static str {
    if moving { "Moving" } else { "Still" }
}

fn label_of<T: Copy + PartialEq>(
    all: &[(Option<T>, &'static str)],
    value: T,
) -> Option<&'static str> {
    let found = all.iter().find(|(each, _)| *each == Some(value));
    found.map(|(_, label)| *label)
}

/// The search and the choices of the Templates page.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filter {
    find: String,
    kind: Option<Kind>,
    style: Option<Style>,
}

impl Filter {
    pub fn takes(&self, facts: &Facts) -> bool {
        self.kind.is_none_or(|kind| kind == facts.kind)
            && self.style.is_none_or(|style| facts.styles.contains(&style))
            && art_filter::has_words(&facts.said, &self.find)
    }

    /// Something is searched for or chosen.
    fn narrows(&self) -> bool {
        *self != Self::default()
    }

    pub fn show(&mut self, ui: &mut Ui, typing: &mut Typing) {
        kit::row(ui, "Find", |ui| {
            let width = (ui.available_width() - 96.0).clamp(80.0, 300.0);
            if let Some(find) = typing.field(ui, "Find a template", &self.find, width) {
                self.find = find;
            }
            if self.narrows() && kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
        kit::row(ui, "Kind", |ui| choices(ui, &mut self.kind, &KINDS));
        kit::row(ui, "Style", |ui| choices(ui, &mut self.style, &STYLES));
    }

    /// Said where the list is when nothing is left in it.
    pub fn empty(&mut self, ui: &mut Ui, none_are_yours: bool) {
        let find = self.find.trim();
        let text = if find.is_empty() {
            "No template matches these filters.".to_owned()
        } else {
            format!("No template matches \"{find}\".")
        };
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(text).size(14.0));
            if self.kind == Some(Kind::Yours) && none_are_yours {
                kit::hint(ui, "Duplicate a built-in template to make one of yours.");
            }
            if kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
    }
}

fn choices<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, all: &[(T, &str)]) {
    for &(each, label) in all {
        if kit::choice(ui, *value == each, label).clicked() {
            *value = each;
        }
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

    /// A picture `columns` wide, one plain text and `boxes` bordered boxes.
    fn pieces(columns: u16, boxes: usize) -> Vec<Piece> {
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
        kinds.enumerate().map(|(n, kind)| piece(n, kind)).collect()
    }

    fn tags(columns: u16, boxes: usize) -> String {
        of(pieces(columns, boxes))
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
        let takes = |find: &str| {
            let filter = Filter {
                find: find.into(),
                ..Filter::default()
            };
            filter.takes(&facts)
        };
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

    /// Bugs: a built-in template is listed as yours or the other way round, or a choice widens
    /// what the words found.
    #[test]
    fn the_kind_narrows_what_the_words_found() {
        let own = Template::new(TemplateId::new("t"), "T", Layout::default(), Vec::new());
        let settings = Settings::default();
        let built_in = Facts::of(screen::current(&settings), &settings);
        let yours = Facts::of(&own, &settings);
        let chosen = |kind, find: &str| Filter {
            kind: Some(kind),
            find: find.into(),
            ..Filter::default()
        };
        assert!(chosen(Kind::Yours, "").takes(&yours));
        assert!(!chosen(Kind::Yours, "").takes(&built_in));
        assert!(chosen(Kind::BuiltIn, "").takes(&built_in));
        assert!(!chosen(Kind::BuiltIn, "").takes(&yours));
        assert!(!chosen(Kind::Yours, "zeppelin").takes(&yours));
    }

    /// Bug: the Style filter drops a template that is of two styles, or keeps one that is not of
    /// the chosen style.
    #[test]
    fn a_style_keeps_every_template_that_is_of_it() {
        let filled_and_big = Facts::of(
            &Template::new(TemplateId::new("t"), "T", Layout::default(), pieces(41, 3)),
            &Settings::default(),
        );
        let takes = |style| {
            let filter = Filter {
                style: Some(style),
                ..Filter::default()
            };
            filter.takes(&filled_and_big)
        };
        assert!(takes(Style::Filled));
        assert!(takes(Style::BigArt));
        assert!(!takes(Style::Minimal));
        assert!(!takes(Style::Cards));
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
