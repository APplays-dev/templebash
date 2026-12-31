//! Finding text art: words to search for, and what to narrow the list to. The Text art page and the
//! list of art in Layout use the same one.

use egui::Ui;
use tb_core::art::{ArtSize, ArtTheme, Technique, TextArt};

use crate::kit::{self, Typing};

/// Art no larger than this is called minimal.
const MINIMAL: (u16, u16) = (20, 8);

pub const THEMES: [(ArtTheme, &str); 6] = [
    (ArtTheme::Daylight, "Daylight"),
    (ArtTheme::Midnight, "Midnight"),
    (ArtTheme::Organic, "Organic"),
    (ArtTheme::Mars, "Mars"),
    (ArtTheme::Forest, "Forest"),
    (ArtTheme::Neutral, "Any theme"),
];

const SIZES: [(Option<ArtSize>, &str); 4] = [
    (None, "All sizes"),
    (Some(ArtSize::Small), "Small"),
    (Some(ArtSize::Large), "Large"),
    (Some(ArtSize::Full), "Full"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Moving,
    Minimal,
    DrawnWith(Technique),
}

const KINDS: [(Option<Kind>, &str); 7] = [
    (None, "All kinds"),
    (Some(Kind::Moving), "Moving"),
    (Some(Kind::Minimal), "Minimal"),
    (Some(Kind::DrawnWith(Technique::AsciiShading)), "Symbols"),
    (Some(Kind::DrawnWith(Technique::LineDrawing)), "Lines"),
    (Some(Kind::DrawnWith(Technique::BlockShading)), "Blocks"),
    (Some(Kind::DrawnWith(Technique::Braille)), "Braille"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    find: String,
    size: Option<ArtSize>,
    theme: Option<ArtTheme>,
    kind: Option<Kind>,
}

/// Every word of `find`, in any order and case, is somewhere in `said`. No words match all.
pub(crate) fn has_words(said: &str, find: &str) -> bool {
    let said = said.to_lowercase();
    find.to_lowercase()
        .split_whitespace()
        .all(|word| said.contains(word))
}

fn is_kind(art: &TextArt, kind: Kind) -> bool {
    match kind {
        Kind::Moving => art.moves(),
        Kind::Minimal => art.columns <= MINIMAL.0 && art.rows <= MINIMAL.1,
        Kind::DrawnWith(technique) => art.techniques.contains(&technique),
    }
}

fn theme_choices() -> Vec<(Option<ArtTheme>, &'static str)> {
    let themes = THEMES.iter().map(|&(theme, label)| (Some(theme), label));
    [(None, "All themes")].into_iter().chain(themes).collect()
}

impl Filter {
    /// Every word of the search is in what is said about the piece, and it is of the kinds chosen.
    pub fn takes(&self, art: &TextArt) -> bool {
        // A master is what other sizes are drawn from, not a picture to pick.
        if art.id.as_str().ends_with("-master") {
            return false;
        }
        let chosen = self.size.is_none_or(|size| art.size == size)
            && self.theme.is_none_or(|theme| art.theme == theme)
            && self.kind.is_none_or(|kind| is_kind(art, kind));
        if !chosen {
            return false;
        }
        let of_size = SIZES.iter().filter(|(size, _)| *size == Some(art.size));
        let of_theme = THEMES.iter().filter(|(theme, _)| *theme == art.theme);
        let of_kind = KINDS
            .iter()
            .filter(|(kind, _)| kind.is_some_and(|kind| is_kind(art, kind)));
        let said = of_size
            .map(|(_, label)| *label)
            .chain(of_theme.map(|(_, label)| *label))
            .chain(of_kind.map(|(_, label)| *label))
            .chain([art.name.as_str(), art.note.as_str()])
            .collect::<Vec<_>>()
            .join("\n");
        has_words(&said, &self.find)
    }

    /// Something is searched for or chosen.
    pub fn narrows(&self) -> bool {
        *self != Self::default()
    }

    fn search(&mut self, ui: &mut Ui, typing: &mut Typing) {
        let clear = 80.0;
        let width = (ui.available_width() - clear).clamp(80.0, 260.0);
        if let Some(find) = typing.field(ui, "Find a picture", &self.find, width) {
            self.find = find;
        }
        if self.narrows() && kit::button(ui, "Show all").clicked() {
            *self = Self::default();
        }
    }

    /// The search and every choice in sight, for a page of its own.
    pub fn show(&mut self, ui: &mut Ui, typing: &mut Typing) {
        kit::row(ui, "Find", |ui| self.search(ui, typing));
        kit::row(ui, "Kind", |ui| choices(ui, &mut self.kind, &KINDS));
        kit::row(ui, "Size", |ui| choices(ui, &mut self.size, &SIZES));
        kit::row(ui, "Theme", |ui| {
            choices(ui, &mut self.theme, &theme_choices());
        });
    }

    /// The search and three drop-down lists, for a narrow column.
    pub fn show_small(&mut self, ui: &mut Ui, typing: &mut Typing) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Find");
            self.search(ui, typing);
        });
        ui.horizontal_wrapped(|ui| {
            kit::select(ui, "Kind of art", &mut self.kind, &KINDS);
            kit::select(ui, "Size of art", &mut self.size, &SIZES);
            kit::select(ui, "Theme of art", &mut self.theme, &theme_choices());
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

#[cfg(test)]
mod tests {
    use tb_core::art::library;

    use super::*;

    fn found(filter: &Filter) -> Vec<&'static str> {
        let found = library().iter().filter(|art| filter.takes(art));
        found.map(|art| art.id.as_str()).collect()
    }

    fn find(words: &str) -> Vec<&'static str> {
        found(&Filter {
            find: words.into(),
            ..Filter::default()
        })
    }

    /// BH-start-22. Bugs: the search minds capitals or the order of the words, or takes a piece that
    /// has only one of them; a choice widens what the search found.
    #[test]
    fn every_word_and_every_choice_narrows_the_list() {
        assert_eq!(find("").len(), library().len());
        assert_eq!(find(" BOAT paper "), ["minimal-boat"]);
        assert!(find("paper aquarium").is_empty());
        // The words of the choices can be typed too.
        assert_eq!(find("moving large").len(), 25);

        let mut filter = Filter {
            kind: Some(Kind::Minimal),
            ..Filter::default()
        };
        assert_eq!(found(&filter).len(), 3);
        filter.find = "tea".into();
        assert_eq!(found(&filter), ["minimal-cup"]);
        filter.size = Some(ArtSize::Full);
        assert!(found(&filter).is_empty());
    }
}
