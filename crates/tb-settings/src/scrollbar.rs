//! The UI toolkit's scrollbar, made to look like the one of the views (BH-term-20): the theme's
//! colours, on the dark of Settings and the menu, beside what scrolls and never over it.

use egui::containers::scroll_area::ScrollAreaOutput;
use egui::style::{ScrollStyle, StyleModifier};
use egui::{Context, CornerRadius, Id, ScrollArea, Ui, Visuals};
use tb_core::color::Rgb;
use tb_core::scrollbar;
use tb_core::theme::ThemeColors;

use crate::kit;

/// What Settings and the menu stand on.
const BEHIND: Rgb = Rgb::hex(0x0016_1616);

fn theme() -> Id {
    Id::unique("scrollbar theme")
}

/// The theme whose colours the scrollbars of `ctx` take from now on.
pub fn set_theme(ctx: &Context, colors: ThemeColors) {
    ctx.data_mut(|d| d.insert_temp(theme(), colors));
}

/// The shape: as wide as a view's, with room of its own.
pub fn shape() -> ScrollStyle {
    ScrollStyle {
        bar_width: 4.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 1.0,
        handle_min_length: 16.0,
        ..ScrollStyle::solid()
    }
}

/// Dresses `visuals` for a scrollbar. The widgets inside what scrolls must not keep them.
fn colour(visuals: &mut Visuals, theme: &ThemeColors) {
    let colors = scrollbar::colors(theme, BEHIND);
    visuals.extreme_bg_color = kit::color(colors.track);
    let widgets = &mut visuals.widgets;
    for (state, thumb) in [
        (&mut widgets.inactive, colors.thumb),
        (&mut widgets.hovered, colors.thumb),
        (&mut widgets.active, colors.held),
    ] {
        state.bg_fill = kit::color(thumb);
        state.corner_radius = CornerRadius::ZERO;
    }
}

fn current(ctx: &Context) -> ThemeColors {
    let set = ctx.data(|d| d.get_temp(theme()));
    set.unwrap_or_else(|| tb_core::builtin::default_theme().colors)
}

/// Shows `area` with the theme's scrollbar.
pub fn show<R>(
    ui: &mut Ui,
    area: ScrollArea,
    contents: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let usual = ui.visuals().clone();
    ui.spacing_mut().scroll = shape();
    let theme = current(ui.ctx());
    colour(ui.visuals_mut(), &theme);
    let shown = area.show(ui, |ui| {
        *ui.visuals_mut() = usual.clone();
        contents(ui)
    });
    *ui.visuals_mut() = usual;
    shown
}

/// For the list of a drop-down, which scrolls by itself: its contents must take the visuals of
/// the page back.
pub fn popup(ctx: &Context) -> StyleModifier {
    let theme = current(ctx);
    StyleModifier::new(move |style| colour(&mut style.visuals, &theme))
}
