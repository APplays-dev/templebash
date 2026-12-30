//! First-run setup (BH-shell-08): theme, start screen and the programs to install, then how those
//! installs go. Every step can be skipped, and Esc leaves setup. It looks like Settings and draws
//! its previews the same way.

use egui::{
    Align, Layout, Order, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use tb_core::change::Change;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::input::{Key, KeyEvent};
use tb_core::settings::Settings;
use tb_core::template::{DESIGN_COLUMNS, Template};
use tb_core::{builtin, theme::Theme};

use crate::kit::{self, color};
use crate::{Request, SettingsUi, layout_screen as screen, themes};

/// What setup found on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub claude: Claude,
    /// What to do about Git, when it is missing (BR-shell-05).
    pub git: Option<&'static str>,
}

/// What setup can install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    Git,
    Claude,
    Wsl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallState {
    Waiting,
    Running,
    Done,
    Failed,
    /// Installed, and there after the system is restarted.
    RestartNeeded,
}

/// How one install goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallRow {
    pub what: Install,
    pub state: InstallState,
    /// What the installer last said.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claude {
    Installed,
    /// Setup may run Anthropic's installer, with this command.
    Offer(&'static str),
    /// Setup points to Anthropic's install page at this address.
    Page(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Theme,
    Start,
    Programs,
    Installs,
}

/// What was picked and not yet applied.
#[derive(Debug)]
pub(crate) struct State {
    found: Found,
    step: Step,
    theme: Option<ThemeId>,
    /// `Some(None)` is no start screen.
    start: Option<Option<TemplateId>>,
    install: bool,
    wsl: bool,
    rows: Vec<InstallRow>,
    /// The step is new: its main button takes the keyboard.
    fresh: bool,
}

impl State {
    fn go(&mut self, step: Step) {
        self.step = step;
        self.fresh = true;
    }

    /// What leaving the programs step starts. Git is required, so it is not asked about
    /// (BR-shell-13); the others only when ticked (BR-shell-09, BR-shell-12).
    fn installs(&self, offer_wsl: bool) -> impl Iterator<Item = Install> {
        let claude = self.install && matches!(self.found.claude, Claude::Offer(_));
        [
            (self.found.git.is_some(), Install::Git),
            (claude, Install::Claude),
            (self.wsl && offer_wsl, Install::Wsl),
        ]
        .into_iter()
        .filter_map(|(wanted, what)| wanted.then_some(what))
    }

    /// Leaves the step, keeping its choice (`apply`) or not. False after the last one.
    fn leave(
        &mut self,
        settings: &Settings,
        offer_wsl: bool,
        apply: bool,
        out: &mut Vec<Request>,
    ) -> bool {
        match self.step {
            Step::Theme => {
                if apply && let Some(id) = self.theme.take().filter(|id| *id != settings.theme) {
                    out.push(Request::Apply(Change::SelectTheme(id)));
                }
                self.go(Step::Start);
            }
            Step::Start => {
                match self.start.take().filter(|_| apply) {
                    Some(None) if settings.start_screen => {
                        out.push(Request::Apply(Change::SetStartScreen(false)));
                    }
                    Some(Some(id)) => {
                        if !settings.start_screen {
                            out.push(Request::Apply(Change::SetStartScreen(true)));
                        }
                        if id != settings.template {
                            out.push(Request::Apply(Change::SelectTemplate(id)));
                        }
                    }
                    _ => {}
                }
                self.go(Step::Programs);
            }
            Step::Programs => {
                // Skipping the step leaves the boxes out of it.
                if !apply {
                    (self.install, self.wsl) = (false, false);
                }
                let before = out.len();
                out.extend(self.installs(offer_wsl).map(Request::Install));
                if out.len() == before {
                    return false;
                }
                self.go(Step::Installs);
            }
            Step::Installs => return false,
        }
        true
    }
}

impl SettingsUi {
    /// Shows setup in place of Settings.
    pub fn open_setup(&mut self, found: Found) {
        self.close();
        self.message = None;
        self.in_popup = false;
        self.setup = Some(State {
            found,
            step: Step::Theme,
            theme: None,
            start: None,
            install: false,
            wsl: false,
            rows: Vec::new(),
            fresh: true,
        });
    }

    /// Setup shows how its installs go.
    pub fn installing(&self) -> bool {
        self.setup
            .as_ref()
            .is_some_and(|s| s.step == Step::Installs)
    }

    pub fn set_installs(&mut self, rows: Vec<InstallRow>) {
        if let Some(state) = &mut self.setup {
            state.rows = rows;
        }
    }

    /// Esc leaves setup; every other key is for the control that has the focus.
    pub(crate) fn setup_key(&mut self, event: &KeyEvent) -> Option<Vec<Request>> {
        (event.key == Key::Escape && event.mods.is_empty()).then(|| {
            self.close();
            Vec::new()
        })
    }

    pub(crate) fn show_setup(&mut self, ui: &mut Ui, settings: &Settings) -> Vec<Request> {
        let mut out = Vec::new();
        let ctx = ui.ctx().clone();
        kit::apply_style(&ctx);
        let warning = self.message.as_ref().filter(|(_, warning)| *warning);
        let warning = warning.map(|(text, _)| text.clone());
        let offer_wsl = self.environment.offer_wsl;
        let Some(state) = &mut self.setup else {
            return out;
        };
        let screen = ctx.content_rect();
        let size = vec2(
            (screen.width() - 16.0).min(660.0),
            (screen.height() - 16.0).min(560.0),
        );
        let rect = Rect::from_center_size(screen.center(), size);
        let mut stays = true;
        egui::Area::new(egui::Id::unique("setup"))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .constrain(false)
            .show(&ctx, |ui| {
                ui.painter().add(
                    egui::Shadow {
                        offset: [0, 10],
                        blur: 34,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(140),
                    }
                    .as_shape(rect, 0.0),
                );
                let edge = Stroke::new(1.0, kit::EDGE);
                ui.painter()
                    .rect(rect, 0.0, kit::BG, edge, StrokeKind::Inside);
                ui.allocate_rect(rect, Sense::CLICK);
                let split = |top: f32, bottom: f32| {
                    Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), bottom))
                };
                let head = split(rect.top(), rect.top() + 40.0);
                let foot = split(rect.bottom() - 44.0, rect.bottom());
                let body = split(head.bottom(), foot.top());
                for y in [head.bottom(), foot.top()] {
                    ui.painter()
                        .hline(rect.x_range(), y, Stroke::new(1.0, kit::LINE));
                }
                let last = state.step == Step::Installs;
                let more = last || state.installs(offer_wsl).next().is_some();
                stays &= !header(&mut bar(ui, head), state.step, more);
                let mut content = ui.new_child(UiBuilder::new().max_rect(body.shrink(1.0)));
                content.set_clip_rect(body.shrink(1.0));
                egui::ScrollArea::vertical()
                    .id_salt(("setup step", state.step as u8))
                    .auto_shrink(false)
                    .show(&mut content, |ui| {
                        egui::Frame::new().inner_margin(14).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            step(ui, state, settings, offer_wsl, &mut out);
                            let programs = state.step == Step::Programs;
                            if let Some(how) = state.found.git.filter(|_| programs) {
                                kit::warning(ui, how);
                            }
                            if let Some(text) = &warning {
                                kit::warning(ui, text);
                            }
                        });
                    });
                let foot = &mut bar(ui, foot);
                stays &= footer(foot, state, settings, offer_wsl, &mut out);
            });
        if !stays {
            self.close();
        }
        out
    }
}

fn bar(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(12.0, 8.0)))
            .layout(Layout::left_to_right(Align::Center)),
    )
}

/// The title and the way out. True when setup was skipped. `installs` is whether the step that
/// shows them will come.
fn header(ui: &mut Ui, step: Step, installs: bool) -> bool {
    ui.label(egui::RichText::new("Welcome to templebash").size(14.0));
    let at = format!("Step {} of {}", step as u8 + 1, 3 + u8::from(installs));
    ui.label(egui::RichText::new(at).small().color(kit::DIM));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let out = if step == Step::Installs {
            "Close"
        } else {
            "Skip setup"
        };
        kit::button(ui, out).on_hover_text("Esc").clicked()
    })
    .inner
}

/// Back, skip and go on. False when setup is finished.
fn footer(
    ui: &mut Ui,
    state: &mut State,
    settings: &Settings,
    offer_wsl: bool,
    out: &mut Vec<Request>,
) -> bool {
    let back = match state.step {
        // What was started cannot be taken back.
        Step::Theme | Step::Installs => None,
        Step::Start => Some(Step::Theme),
        Step::Programs => Some(Step::Start),
    };
    if let Some(back) = back
        && kit::button(ui, "Back").clicked()
    {
        state.go(back);
    }
    let done = match state.step {
        Step::Installs => true,
        Step::Programs => state.installs(offer_wsl).next().is_none(),
        Step::Theme | Step::Start => false,
    };
    let next = match state.step {
        _ if done => "Finish",
        Step::Programs => "Install",
        _ => "Next",
    };
    let skips = state.step != Step::Installs;
    let labels: &[&str] = if skips {
        &["Skip this step", next]
    } else {
        &[next]
    };
    kit::push_right(ui, labels);
    let skip = skips.then(|| kit::button(ui, "Skip this step"));
    let response = kit::button(ui, next);
    if std::mem::take(&mut state.fresh) {
        response.request_focus();
    }
    if response.clicked() {
        state.leave(settings, offer_wsl, true, out)
    } else if skip.is_some_and(|skip| skip.clicked()) {
        state.leave(settings, offer_wsl, false, out)
    } else {
        true
    }
}

fn all_themes(settings: &Settings) -> impl Iterator<Item = &Theme> {
    builtin::themes().iter().chain(&settings.own_themes)
}

fn all_templates(settings: &Settings) -> impl Iterator<Item = &Template> {
    builtin::templates().iter().chain(&settings.own_templates)
}

fn step(
    ui: &mut Ui,
    state: &mut State,
    settings: &Settings,
    offer_wsl: bool,
    out: &mut Vec<Request>,
) {
    match state.step {
        Step::Theme => theme_step(ui, state, settings),
        Step::Start => start_step(ui, state, settings),
        Step::Programs => {
            claude_box(ui, state, out);
            if offer_wsl {
                wsl_box(ui, state);
            }
        }
        Step::Installs => installs_step(ui, state),
    }
}

fn theme_step(ui: &mut Ui, state: &mut State, settings: &Settings) {
    let picked = state.theme.clone().unwrap_or(settings.theme.clone());
    kit::group(ui, "Theme", |ui| {
        ui.horizontal_wrapped(|ui| {
            for theme in all_themes(settings) {
                if kit::choice(ui, theme.id == picked, &theme.name).clicked() {
                    state.theme = Some(theme.id.clone());
                }
            }
        });
    });
    // As it will be: a theme brings its own start screen.
    let mut shown = settings.clone();
    if picked != settings.theme
        && let Some(theme) = settings.find_theme(&picked)
    {
        shown.theme = picked;
        shown.template = theme.template.clone();
    }
    let template = screen::current(&shown).clone();
    kit::group(ui, "Preview", |ui| preview(ui, &shown, &template));
}

fn start_step(ui: &mut Ui, state: &mut State, settings: &Settings) {
    let current = settings.start_screen.then(|| settings.template.clone());
    let picked = state.start.clone().unwrap_or(current);
    kit::group(ui, "Start screen", |ui| {
        ui.horizontal_wrapped(|ui| {
            for template in all_templates(settings) {
                let is = picked.as_ref() == Some(&template.id);
                if kit::choice(ui, is, &template.name).clicked() {
                    state.start = Some(Some(template.id.clone()));
                }
            }
            if kit::choice(ui, picked.is_none(), "No start screen").clicked() {
                state.start = Some(None);
            }
        });
        kit::hint(ui, "New windows open with it. It scrolls away as you work.");
    });
    let template = picked.and_then(|id| settings.find_template(&id));
    kit::group(ui, "Preview", |ui| match template {
        Some(template) => preview(ui, settings, template),
        None => kit::hint(ui, "A new window shows only the prompt."),
    });
}

fn claude_box(ui: &mut Ui, state: &mut State, out: &mut Vec<Request>) {
    kit::group(ui, "Claude Code", |ui| match state.found.claude {
        Claude::Installed => {
            ui.label("Claude Code is already installed on this computer.");
        }
        Claude::Offer(command) => {
            ui.horizontal_wrapped(|ui| {
                tick_box(ui, &mut state.install, "Install Claude Code");
                if kit::button(ui, "Anthropic's policies").clicked() {
                    out.push(Request::OpenPolicies);
                }
            });
            kit::hint(
                ui,
                "When ticked, Install runs Anthropic's own installer. It needs the internet. The \
                 command:",
            );
            ui.label(egui::RichText::new(command).monospace());
        }
        Claude::Page(address) => {
            ui.label("To use Claude Code, install it as Anthropic's own page describes.");
            if kit::button(ui, "Open Anthropic's install page").clicked() {
                out.push(Request::OpenInstallPage);
            }
            ui.add(egui::Label::new(egui::RichText::new(address).monospace()).selectable(true));
        }
    });
}

fn tick_box(ui: &mut Ui, on: &mut bool, label: &str) {
    ui.scope(|ui| {
        // The kit fills a slider's rail grey, which in a box reads as ticked.
        let widgets = &mut ui.visuals_mut().widgets;
        for each in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            each.bg_fill = egui::Color32::from_gray(0x0e);
        }
        let response = ui.checkbox(on, label);
        kit::ring(ui, &response);
    });
}

fn wsl_box(ui: &mut Ui, state: &mut State) {
    kit::group(ui, "Windows Subsystem for Linux", |ui| {
        tick_box(ui, &mut state.wsl, "Install WSL");
        kit::hint(
            ui,
            "Runs Linux programs inside Windows. Windows asks for administrator rights and may \
             need a restart. The command: wsl --install",
        );
    });
}

fn installs_step(ui: &mut Ui, state: &State) {
    kit::group(ui, "Installing", |ui| {
        if state.rows.is_empty() {
            kit::hint(ui, "Starting.");
        }
        for row in &state.rows {
            let name = match row.what {
                Install::Git => "Git",
                Install::Claude => "Claude Code",
                Install::Wsl => "WSL",
            };
            let how = match row.state {
                InstallState::Waiting => "waiting",
                InstallState::Running => "running",
                InstallState::Done => "done",
                InstallState::Failed => "failed",
                InstallState::RestartNeeded => "restart needed",
            };
            ui.label(format!("{name}: {how}"));
            if row.state == InstallState::Failed {
                kit::warning(ui, &row.text);
            } else if !row.text.is_empty() {
                kit::hint(ui, &row.text);
            }
        }
        kit::hint(
            ui,
            "You can finish now; installs go on. What failed is offered again with /setup.",
        );
    });
}

/// The start screen in the colours of the theme of `settings`, drawn as Settings draws it.
fn preview(ui: &mut Ui, settings: &Settings, template: &Template) {
    let theme = themes::current(settings);
    let width = (ui.available_width() - 16.0) / f32::from(DESIGN_COLUMNS);
    let (_, height) = screen::font(ui.painter(), width);
    let canvas = screen::compose_now(ui, template, settings, DESIGN_COLUMNS);
    let rows = canvas.rows().len().max(4) as f32;
    let size = Vec2::new(ui.available_width(), rows * height + 16.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        0.0,
        color(theme.colors.background),
        Stroke::new(1.0, kit::LINE),
        StrokeKind::Inside,
    );
    let at = rect.min + vec2(8.0, 8.0);
    screen::paint(&painter, at, &canvas, vec2(width, height), theme);
}
