//! Start screen templates: text boxes and art placed on the character grid.

use serde::{Deserialize, Serialize};

use crate::color::ColorRole;
use crate::id::{ArtId, PieceId, TemplateId};

/// Columns of the wide window that the wide size's piece positions are designed for.
pub const DESIGN_COLUMNS: u16 = 112;
/// Below this width a template that stacks puts its pieces in one column.
pub const STACK_COLUMNS: u16 = 58;
pub const MAX_PIECES: usize = 14;
pub const MAX_BOX_LINES: usize = 16;
/// The largest [`Piece::x`], `y`, `width` and `height`.
pub const MAX_PIECE_X: u16 = 170;
pub const MAX_PIECE_Y: u16 = 200;
pub const MAX_PIECE_WIDTH: u16 = 170;
pub const MAX_PIECE_HEIGHT: u16 = 60;
/// The smallest and the largest [`Layout::max_width_px`].
pub const MIN_LAYOUT_WIDTH_PX: u16 = 360;
pub const MAX_LAYOUT_WIDTH_PX: u16 = 960;

/// Line styles of borders and dividers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle {
    #[default]
    None,
    Thin,
    Rounded,
    Heavy,
    Dashed,
    Double,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    /// Fills the window.
    #[default]
    Responsive,
    /// Stops at `max_width_px` and centres.
    MaxWidth,
    /// Always one column.
    Stacked,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// How pieces sit when they are stacked in one column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StackAlign {
    #[default]
    Center,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub mode: LayoutMode,
    pub max_width_px: u16,
    pub stack_when_small: bool,
    pub stack_align: StackAlign,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Responsive,
            max_width_px: 720,
            stack_when_small: true,
            stack_align: StackAlign::Center,
        }
    }
}

/// The characters an art piece is drawn with when it is made from an image.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Charset {
    #[default]
    Ascii,
    Blocks,
    Dots,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtSource {
    /// The active theme's art.
    #[default]
    Theme,
    Piece(ArtId),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtColor {
    /// The colours stored in the piece.
    #[default]
    Theme,
    Role(ColorRole),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    #[default]
    None,
    Soft,
    Solid,
}

/// A live value on the start screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    /// App name and version.
    App,
    Greeting,
    User,
    Host,
    Os,
    Kernel,
    Shell,
    Cpu,
    Gpu,
    Memory,
    Disk,
    Uptime,
    Load,
    Processes,
    TerminalSize,
    ThemeName,
    Date,
    Tip,
    ColorDots,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineValue {
    Field(Field),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoxLine {
    /// Empty for no label.
    pub label: String,
    pub value: LineValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBox {
    /// Shown in the border. Empty for none.
    pub title: String,
    pub border: LineStyle,
    pub fill: Fill,
    pub border_color: ColorRole,
    pub title_color: ColorRole,
    pub label_color: ColorRole,
    pub value_color: ColorRole,
    pub align: TextAlign,
    pub lines: Vec<BoxLine>,
}

impl Default for TextBox {
    fn default() -> Self {
        Self {
            title: String::new(),
            border: LineStyle::None,
            fill: Fill::None,
            border_color: ColorRole::Faint,
            title_color: ColorRole::Text,
            label_color: ColorRole::Dim,
            value_color: ColorRole::Text,
            align: TextAlign::Left,
            lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    Art {
        source: ArtSource,
        charset: Charset,
        color: ArtColor,
    },
    Text(TextBox),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub id: PieceId,
    pub visible: bool,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    /// 0 fits a text box to its content.
    pub height: u16,
    pub kind: PieceKind,
}

/// Which of a template's three sizes a view takes, by its own width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeClass {
    Wide,
    Medium,
    Small,
}

impl SizeClass {
    pub fn of(columns: u16) -> Self {
        match columns {
            100.. => Self::Wide,
            60.. => Self::Medium,
            _ => Self::Small,
        }
    }

    /// The columns that `x` and `width` of this size's own pieces count in.
    pub fn design_columns(self) -> u16 {
        match self {
            Self::Wide => DESIGN_COLUMNS,
            Self::Medium => 76,
            Self::Small => 44,
        }
    }
}

/// A medium or small size with its own layout and pieces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    pub layout: Layout,
    pub pieces: Vec<Piece>,
}

/// What one size of a template is drawn from.
#[derive(Debug, Clone, Copy)]
pub struct Arranged<'a> {
    pub layout: &'a Layout,
    pub pieces: &'a [Piece],
    pub design_columns: u16,
    /// The size has no arrangement of its own and follows the wide one.
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "TemplateFile", into = "TemplateFile")]
pub struct Template {
    pub id: TemplateId,
    pub name: String,
    /// The wide size's, as `pieces` is.
    pub layout: Layout,
    /// The order is the stacking order on small windows.
    pub pieces: Vec<Piece>,
    /// `None`: automatic.
    pub medium: Option<Arrangement>,
    /// `None`: automatic.
    pub small: Option<Arrangement>,
}

impl Template {
    /// A template whose medium and small sizes are automatic.
    pub fn new(
        id: TemplateId,
        name: impl Into<String>,
        layout: Layout,
        pieces: Vec<Piece>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            layout,
            pieces,
            medium: None,
            small: None,
        }
    }

    pub fn at(&self, size: SizeClass) -> Arranged<'_> {
        let own = match size {
            SizeClass::Wide => None,
            SizeClass::Medium => self.medium.as_ref(),
            SizeClass::Small => self.small.as_ref(),
        };
        match own {
            Some(own) => Arranged {
                layout: &own.layout,
                pieces: &own.pieces,
                design_columns: size.design_columns(),
                automatic: false,
            },
            None => Arranged {
                layout: &self.layout,
                pieces: &self.pieces,
                design_columns: DESIGN_COLUMNS,
                automatic: size != SizeClass::Wide,
            },
        }
    }
}

/// A template as the settings file holds it. With every size automatic this is the 0.5.0 form. With
/// an own size the mode is one that 0.4.0 to 0.5.0 do not know, so that they leave the whole
/// template alone and write it back as it was.
#[derive(Serialize, Deserialize)]
struct TemplateFile {
    id: TemplateId,
    name: String,
    layout: FileLayout,
    pieces: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    medium: Option<Arrangement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    small: Option<Arrangement>,
}

#[derive(Serialize, Deserialize)]
struct FileLayout {
    mode: FileMode,
    /// The real mode when `mode` is [`FileMode::BySize`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wide_mode: Option<LayoutMode>,
    max_width_px: u16,
    stack_when_small: bool,
    stack_align: StackAlign,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FileMode {
    Responsive,
    MaxWidth,
    Stacked,
    BySize,
}

impl From<TemplateFile> for Template {
    fn from(file: TemplateFile) -> Self {
        let mode = match file.layout.mode {
            FileMode::Responsive => LayoutMode::Responsive,
            FileMode::MaxWidth => LayoutMode::MaxWidth,
            FileMode::Stacked => LayoutMode::Stacked,
            FileMode::BySize => file.layout.wide_mode.unwrap_or_default(),
        };
        Self {
            id: file.id,
            name: file.name,
            layout: Layout {
                mode,
                max_width_px: file.layout.max_width_px,
                stack_when_small: file.layout.stack_when_small,
                stack_align: file.layout.stack_align,
            },
            pieces: file.pieces,
            medium: file.medium,
            small: file.small,
        }
    }
}

impl From<Template> for TemplateFile {
    fn from(template: Template) -> Self {
        let real = template.layout.mode;
        let (mode, wide_mode) = if template.medium.is_some() || template.small.is_some() {
            (FileMode::BySize, Some(real))
        } else {
            let mode = match real {
                LayoutMode::Responsive => FileMode::Responsive,
                LayoutMode::MaxWidth => FileMode::MaxWidth,
                LayoutMode::Stacked => FileMode::Stacked,
            };
            (mode, None)
        };
        Self {
            id: template.id,
            name: template.name,
            layout: FileLayout {
                mode,
                wide_mode,
                max_width_px: template.layout.max_width_px,
                stack_when_small: template.layout.stack_when_small,
                stack_align: template.layout.stack_align,
            },
            pieces: template.pieces,
            medium: template.medium,
            small: template.small,
        }
    }
}
