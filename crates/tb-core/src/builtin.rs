//! The built-in themes and templates.
//! They can never be changed or deleted (BR-set-05).

use std::sync::LazyLock;

use crate::color::Rgb;
use crate::id::{ArtId, TemplateId, ThemeId};
use crate::template::Template;
use crate::theme::{CursorShape, CursorStyle, Theme, ThemeColors};

#[path = "builtin_templates.rs"]
mod builtin_templates;

/// The theme and the template of new settings, which also stand in for one that is gone.
pub const DEFAULT_THEME: &str = "midnight";
pub const DEFAULT_TEMPLATE: &str = "columns";

pub fn default_theme() -> &'static Theme {
    let found = themes().iter().find(|t| t.id.as_str() == DEFAULT_THEME);
    found.expect("the default theme is built in")
}

pub fn default_template() -> &'static Template {
    let found = templates()
        .iter()
        .find(|t| t.id.as_str() == DEFAULT_TEMPLATE);
    found.expect("the default template is built in")
}

/// Daylight, Midnight, Organic, Mars, Forest, Ocean, Dusk, Blossom.
pub fn themes() -> &'static [Theme] {
    static THEMES: LazyLock<Vec<Theme>> = LazyLock::new(build_themes);
    &THEMES
}

/// The six of 0.5.0 (Art left, Art right, Above centred, Rounded box, Wide banner, Symbols and
/// 3 boxes), then Three columns, Side note, Small card, Twin cards, Art below and Dashboard, then the
/// big ones: Big temple, Moon valley and Big wordmark.
pub fn templates() -> &'static [Template] {
    static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(builtin_templates::build);
    &TEMPLATES
}

fn build_themes() -> Vec<Theme> {
    vec![
        Theme {
            id: ThemeId::new("daylight"),
            name: "Daylight".into(),
            description: "warm paper, blue accent".into(),
            colors: ThemeColors {
                background: Rgb::hex(0xf7f5ef),
                surface: Rgb::hex(0xebe8df),
                surface_high: Rgb::hex(0xdfdbcf),
                text: Rgb::hex(0x23211d),
                dim: Rgb::hex(0x5a564c),
                faint: Rgb::hex(0xb3aea0),
                accent: Rgb::hex(0x0b5f9e),
                accent_text: Rgb::hex(0xffffff),
                cursor: Rgb::hex(0x0b5f9e),
                selection: Rgb::hex(0xc3d4dd),
                settings_accent: Rgb::hex(0x6cb8f0),
                ansi: [
                    Rgb::hex(0x23211d),
                    Rgb::hex(0xa8281f),
                    Rgb::hex(0x1d6a30),
                    Rgb::hex(0x77500a),
                    Rgb::hex(0x0b57a3),
                    Rgb::hex(0x82297e),
                    Rgb::hex(0x0b6270),
                    Rgb::hex(0xdfdbcf),
                    Rgb::hex(0x5a564c),
                    Rgb::hex(0x831f18),
                    Rgb::hex(0x175325),
                    Rgb::hex(0x5d3e08),
                    Rgb::hex(0x09447f),
                    Rgb::hex(0x652062),
                    Rgb::hex(0x094c57),
                    Rgb::hex(0x000000),
                ],
            },
            template: TemplateId::new("note"),
            art: ArtId::new("daylight-sun"),
            cursor: CursorStyle {
                shape: CursorShape::Bar,
                blink: true,
                glide: true,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("midnight"),
            name: "Midnight".into(),
            description: "neutral black, soft grey, green accents".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x0b0b0b),
                surface: Rgb::hex(0x151515),
                surface_high: Rgb::hex(0x212121),
                text: Rgb::hex(0xd4d4d4),
                dim: Rgb::hex(0x8e8e8e),
                faint: Rgb::hex(0x454545),
                accent: Rgb::hex(0x9bd48b),
                accent_text: Rgb::hex(0x0b0b0b),
                cursor: Rgb::hex(0xd4d4d4),
                selection: Rgb::hex(0x364731),
                settings_accent: Rgb::hex(0x9bd48b),
                ansi: [
                    Rgb::hex(0x212121),
                    Rgb::hex(0xe87c7c),
                    Rgb::hex(0x8fcf7e),
                    Rgb::hex(0xe0c060),
                    Rgb::hex(0x82a4cc),
                    Rgb::hex(0xc49ac4),
                    Rgb::hex(0x7fc4c0),
                    Rgb::hex(0xd4d4d4),
                    Rgb::hex(0x8e8e8e),
                    Rgb::hex(0xed9999),
                    Rgb::hex(0xa8da9a),
                    Rgb::hex(0xe7ce83),
                    Rgb::hex(0x9eb8d7),
                    Rgb::hex(0xd1b0d1),
                    Rgb::hex(0x9bd1ce),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("columns"),
            art: ArtId::new("midnight-moon"),
            cursor: CursorStyle {
                shape: CursorShape::Block,
                blink: true,
                glide: true,
                trail: true,
            },
        },
        Theme {
            id: ThemeId::new("organic"),
            name: "Organic".into(),
            description: "cream, olive, clay".into(),
            colors: ThemeColors {
                background: Rgb::hex(0xf2ebd8),
                surface: Rgb::hex(0xe7dec5),
                surface_high: Rgb::hex(0xdacfae),
                text: Rgb::hex(0x2b2819),
                dim: Rgb::hex(0x575032),
                faint: Rgb::hex(0xbaac84),
                accent: Rgb::hex(0x4a5a14),
                accent_text: Rgb::hex(0xfffaf0),
                cursor: Rgb::hex(0xa8412a),
                selection: Rgb::hex(0xcdcbad),
                settings_accent: Rgb::hex(0xb9cc5e),
                ansi: [
                    Rgb::hex(0x2b2819),
                    Rgb::hex(0x90321f),
                    Rgb::hex(0x38661a),
                    Rgb::hex(0x735204),
                    Rgb::hex(0x2b5675),
                    Rgb::hex(0x7e3d5b),
                    Rgb::hex(0x1b655d),
                    Rgb::hex(0xdacfae),
                    Rgb::hex(0x575032),
                    Rgb::hex(0x702718),
                    Rgb::hex(0x2c5014),
                    Rgb::hex(0x5a4003),
                    Rgb::hex(0x22435b),
                    Rgb::hex(0x623047),
                    Rgb::hex(0x154f49),
                    Rgb::hex(0x000000),
                ],
            },
            template: TemplateId::new("card"),
            art: ArtId::new("organic-leaf"),
            cursor: CursorStyle {
                shape: CursorShape::Underline,
                blink: true,
                glide: true,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("mars"),
            name: "Mars".into(),
            description: "dark rust, sand, orange".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x150a06),
                surface: Rgb::hex(0x1f100a),
                surface_high: Rgb::hex(0x2c1810),
                text: Rgb::hex(0xe8d6bb),
                dim: Rgb::hex(0xb8997a),
                faint: Rgb::hex(0x553322),
                accent: Rgb::hex(0xff8f45),
                accent_text: Rgb::hex(0x150a06),
                cursor: Rgb::hex(0xff8f45),
                selection: Rgb::hex(0x5b3219),
                settings_accent: Rgb::hex(0xff8f45),
                ansi: [
                    Rgb::hex(0x2c1810),
                    Rgb::hex(0xff8c7a),
                    Rgb::hex(0xb9d77a),
                    Rgb::hex(0xf5c76b),
                    Rgb::hex(0x8fc2e8),
                    Rgb::hex(0xe7a0c0),
                    Rgb::hex(0x7fd6c8),
                    Rgb::hex(0xe8d6bb),
                    Rgb::hex(0xb8997a),
                    Rgb::hex(0xffa597),
                    Rgb::hex(0xc8e097),
                    Rgb::hex(0xf7d38c),
                    Rgb::hex(0xa8cfed),
                    Rgb::hex(0xecb5ce),
                    Rgb::hex(0x9bdfd4),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("twin-cards"),
            art: ArtId::new("mars-planet"),
            cursor: CursorStyle {
                shape: CursorShape::Block,
                blink: false,
                glide: false,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("forest"),
            name: "Forest".into(),
            description: "deep green, moss, amber".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x09130c),
                surface: Rgb::hex(0x0f1e14),
                surface_high: Rgb::hex(0x172c1d),
                text: Rgb::hex(0xd9e4cf),
                dim: Rgb::hex(0x9ab18e),
                faint: Rgb::hex(0x32503b),
                accent: Rgb::hex(0xf2b73f),
                accent_text: Rgb::hex(0x09130c),
                cursor: Rgb::hex(0xf2b73f),
                selection: Rgb::hex(0x4f441b),
                settings_accent: Rgb::hex(0xf2b73f),
                ansi: [
                    Rgb::hex(0x172c1d),
                    Rgb::hex(0xff9a86),
                    Rgb::hex(0x9bd77a),
                    Rgb::hex(0xf2d27a),
                    Rgb::hex(0x8fc4e6),
                    Rgb::hex(0xd9a6d9),
                    Rgb::hex(0x7fd8c0),
                    Rgb::hex(0xd9e4cf),
                    Rgb::hex(0x9ab18e),
                    Rgb::hex(0xffb0a1),
                    Rgb::hex(0xb1e097),
                    Rgb::hex(0xf5dc97),
                    Rgb::hex(0xa8d1ec),
                    Rgb::hex(0xe1bae1),
                    Rgb::hex(0x9be1ce),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("side-left"),
            art: ArtId::new("forest-pine"),
            cursor: CursorStyle {
                shape: CursorShape::Slanted,
                blink: true,
                glide: true,
                trail: true,
            },
        },
        Theme {
            id: ThemeId::new("ocean"),
            name: "Ocean".into(),
            description: "deep blue-teal, foam, aqua".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x06212d),
                surface: Rgb::hex(0x0b2d3b),
                surface_high: Rgb::hex(0x123b4b),
                text: Rgb::hex(0xd8f0f0),
                dim: Rgb::hex(0x8db7c2),
                faint: Rgb::hex(0x2a5968),
                accent: Rgb::hex(0x3ee6d2),
                accent_text: Rgb::hex(0x06212d),
                cursor: Rgb::hex(0x3ee6d2),
                selection: Rgb::hex(0x13525c),
                settings_accent: Rgb::hex(0x3ee6d2),
                ansi: [
                    Rgb::hex(0x123b4b),
                    Rgb::hex(0xff8f8a),
                    Rgb::hex(0x8fdc9a),
                    Rgb::hex(0xf0d67c),
                    Rgb::hex(0x80b4f6),
                    Rgb::hex(0xd0a8ea),
                    Rgb::hex(0x5cd3e6),
                    Rgb::hex(0xd8f0f0),
                    Rgb::hex(0x8db7c2),
                    Rgb::hex(0xffaca8),
                    Rgb::hex(0xade6b5),
                    Rgb::hex(0xf5e29f),
                    Rgb::hex(0xa3c9f9),
                    Rgb::hex(0xdebff0),
                    Rgb::hex(0x8fe1ee),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("columns"),
            art: ArtId::new("minimal-boat"),
            cursor: CursorStyle {
                shape: CursorShape::Underline,
                blink: true,
                glide: true,
                trail: true,
            },
        },
        Theme {
            id: ThemeId::new("dusk"),
            name: "Dusk".into(),
            description: "violet plum, warm cream, coral".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x1e102b),
                surface: Rgb::hex(0x291839),
                surface_high: Rgb::hex(0x37234a),
                text: Rgb::hex(0xf4e3da),
                dim: Rgb::hex(0xbda2c4),
                faint: Rgb::hex(0x563e6e),
                accent: Rgb::hex(0xff9a8c),
                accent_text: Rgb::hex(0x1e102b),
                cursor: Rgb::hex(0xff9a8c),
                selection: Rgb::hex(0x52306b),
                settings_accent: Rgb::hex(0xff9a8c),
                ansi: [
                    Rgb::hex(0x37234a),
                    Rgb::hex(0xff7593),
                    Rgb::hex(0xa6da8e),
                    Rgb::hex(0xf3cc78),
                    Rgb::hex(0x93aeff),
                    Rgb::hex(0xda9cf2),
                    Rgb::hex(0x7fd5d6),
                    Rgb::hex(0xf4e3da),
                    Rgb::hex(0xbda2c4),
                    Rgb::hex(0xff9aaf),
                    Rgb::hex(0xbfe4ad),
                    Rgb::hex(0xf7da9d),
                    Rgb::hex(0xb3c5ff),
                    Rgb::hex(0xe6bbf6),
                    Rgb::hex(0xa5e1e2),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("twin-cards"),
            art: ArtId::new("minimal-peaks"),
            cursor: CursorStyle {
                shape: CursorShape::Bar,
                blink: true,
                glide: true,
                trail: true,
            },
        },
        Theme {
            id: ThemeId::new("blossom"),
            name: "Blossom".into(),
            description: "rose white, dark plum, raspberry".into(),
            colors: ThemeColors {
                background: Rgb::hex(0xfdf0f4),
                surface: Rgb::hex(0xf6e1e8),
                surface_high: Rgb::hex(0xefd1dc),
                text: Rgb::hex(0x3b1b36),
                dim: Rgb::hex(0x6f4a67),
                faint: Rgb::hex(0xd2a9b9),
                accent: Rgb::hex(0xb3155a),
                accent_text: Rgb::hex(0xffffff),
                cursor: Rgb::hex(0xb3155a),
                selection: Rgb::hex(0xf2c2d5),
                settings_accent: Rgb::hex(0xff85b3),
                ansi: [
                    Rgb::hex(0x3b1b36),
                    Rgb::hex(0xa92a12),
                    Rgb::hex(0x2a6a2c),
                    Rgb::hex(0x7c5300),
                    Rgb::hex(0x2752a8),
                    Rgb::hex(0x82278f),
                    Rgb::hex(0x0b6670),
                    Rgb::hex(0xefd1dc),
                    Rgb::hex(0x6f4a67),
                    Rgb::hex(0x85210e),
                    Rgb::hex(0x215423),
                    Rgb::hex(0x624100),
                    Rgb::hex(0x1f4185),
                    Rgb::hex(0x671f71),
                    Rgb::hex(0x095158),
                    Rgb::hex(0x000000),
                ],
            },
            template: TemplateId::new("card"),
            art: ArtId::new("minimal-cup"),
            cursor: CursorStyle {
                shape: CursorShape::Slanted,
                blink: true,
                glide: true,
                trail: false,
            },
        },
    ]
}
