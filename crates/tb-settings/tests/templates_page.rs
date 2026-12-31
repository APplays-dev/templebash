//! Narrowing the Templates page and using what is left (BH-set-11).

use tb_core::builtin;
use tb_core::change::Change;
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{Layout, Template};
use tb_settings::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Page {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
}

/// The labels on screen, each with the middle of what carries it.
type Seen = Vec<(String, Option<Pos2>)>;

impl Page {
    /// The Templates page where the user has one template of their own, not in use.
    fn new() -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Templates);
        let id = TemplateId::new("hangar");
        let own = Template::new(id, "Zeppelin hangar", Layout::default(), Vec::new());
        let settings = Settings {
            own_templates: vec![own],
            ..Settings::default()
        };
        let mut page = Self {
            context,
            ui,
            settings,
        };
        for _ in 0..3 {
            page.frame(Vec::new());
        }
        page
    }

    fn frame(&mut self, events: Vec<Event>) -> (Vec<Request>, Seen) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &self.settings, History::default()));
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let seen = tree.nodes.iter().filter_map(|(_, node)| {
            let label = node.label().or_else(|| node.value())?.to_owned();
            let middle = node
                .bounds()
                .map(|b| Pos2::new((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0));
            Some((label, middle))
        });
        (requests, seen.collect())
    }

    /// Clicks the control called `label`. Returns what was asked and what is on screen after.
    fn click(&mut self, label: &str) -> (Vec<Request>, Vec<String>) {
        let (_, seen) = self.frame(Vec::new());
        let at = seen
            .iter()
            .find(|(l, _)| l == label)
            .and_then(|(_, at)| *at);
        let at = at.unwrap_or_else(|| panic!("no {label} in {seen:?}"));
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        let mut asked = self.frame(vec![press(true)]).0;
        asked.extend(self.frame(vec![press(false)]).0);
        (asked, self.labels())
    }

    fn labels(&mut self) -> Vec<String> {
        let (_, seen) = self.frame(Vec::new());
        seen.into_iter().map(|(label, _)| label).collect()
    }
}

fn count() -> String {
    format!("{} templates", builtin::templates().len() + 1)
}

// Bug: the button of a card in a narrowed list asks for the template that stood at that place in
// the whole list, or a card that was filtered out is still there.
#[test]
fn a_template_of_a_narrowed_list_can_be_used() {
    let mut page = Page::new();
    let (_, labels) = page.click("Yours");
    let one = format!("1 of {}", count());
    assert!(labels.contains(&one), "{labels:?}");
    let uses: Vec<_> = labels.iter().filter(|l| l.starts_with("Use ")).collect();
    assert_eq!(uses, ["Use Zeppelin hangar"]);

    let (asked, _) = page.click("Use Zeppelin hangar");
    let used = Change::SelectTemplate(TemplateId::new("hangar"));
    assert_eq!(asked, [Request::Apply(used)]);
}

// Bug: words that match nothing leave the page blank, or the way back leaves the list narrowed.
#[test]
fn an_empty_result_offers_to_clear_the_filters() {
    let mut page = Page::new();
    page.click("Find a template");
    page.frame(vec![Event::Text("qqxzv".into())]);
    let labels = page.labels();
    let none = format!("0 of {}", count());
    assert!(labels.contains(&none), "{labels:?}");
    let said = "No template matches \"qqxzv\".";
    assert!(labels.iter().any(|l| l == said), "{labels:?}");

    let (_, labels) = page.click("Clear filters");
    assert!(labels.contains(&count()), "{labels:?}");
}

// Bug: the copy is hidden by the filter and nothing says that it was made.
#[test]
fn a_copy_that_the_filter_hides_is_still_told_of() {
    let mut page = Page::new();
    page.click("Built in");
    let name = &builtin::templates()[0].name;
    let (_, labels) = page.click(&format!("Duplicate {name}"));
    let said = format!("A copy of {name} added to yours and now in use.");
    assert!(labels.contains(&said), "{labels:?}");
}
