//! What setup starts installing, and what it never does.

use tb_core::input::{Key as Pressed, KeyEvent, Modifiers as Held};
use tb_core::settings::Settings;
use tb_settings::egui::{self, Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use tb_settings::{Claude, Environment, Found, History, Install, Request, SettingsUi};

struct Screen {
    context: egui::Context,
    ui: SettingsUi,
    time: f64,
    asked: Vec<Install>,
}

impl Screen {
    /// Setup on Windows without WSL and without Claude Code.
    fn new(git: Option<&'static str>) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.set_environment(Environment {
            offer_wsl: true,
            ..Environment::default()
        });
        ui.open_setup(Found {
            claude: Claude::Offer("run the installer"),
            git,
        });
        let mut screen = Self {
            context,
            ui,
            time: 0.0,
            asked: Vec::new(),
        };
        screen.settle();
        screen
    }

    /// A frame; the name of what has the keyboard.
    fn frame(&mut self, events: Vec<Event>) -> String {
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let history = History::default();
        let mut requests = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            requests.extend(self.ui.show(root, &Settings::default(), history));
        });
        output.textures_delta.clear();
        for request in requests {
            if let Request::Install(what) = request {
                self.asked.push(what);
            }
        }
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let focused = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
        focused
            .and_then(|(_, node)| node.label())
            .unwrap_or_default()
            .to_owned()
    }

    fn settle(&mut self) -> String {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
        self.frame(Vec::new())
    }

    /// Tabs to the control called `name` and presses it.
    fn press(&mut self, name: &str) {
        let key = |key, pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for _ in 0..60 {
            if self.settle() == name {
                self.frame(vec![key(Key::Space, true), key(Key::Space, false)]);
                self.settle();
                return;
            }
            self.frame(vec![key(Key::Tab, true), key(Key::Tab, false)]);
        }
        panic!("no control called {name}");
    }

    /// Setup at its programs step with both boxes ticked.
    fn ticked(git: Option<&'static str>) -> Self {
        let mut screen = Self::new(git);
        screen.press("Next");
        screen.press("Next");
        screen.press("Install Claude Code");
        screen.press("Install WSL");
        screen
    }
}

// Bug: an install starts without a tick, or a skipped step starts one.
#[test]
fn only_what_is_ticked_is_installed_and_git_when_it_is_missing() {
    let mut untouched = Screen::new(None);
    untouched.press("Next");
    untouched.press("Next");
    untouched.press("Finish");
    assert_eq!(untouched.asked, []);
    assert!(!untouched.ui.in_setup());

    let mut skipped = Screen::ticked(Some("Git is missing"));
    skipped.press("Skip this step");
    assert_eq!(skipped.asked, [Install::Git]);

    let mut ticked = Screen::ticked(None);
    ticked.press("Install");
    assert_eq!(ticked.asked, [Install::Claude, Install::Wsl]);
    assert!(ticked.ui.installing());
}

// Bug: leaving setup with Esc or "Skip setup" starts what was ticked, or Git.
#[test]
fn leaving_setup_starts_nothing() {
    let mut screen = Screen::ticked(Some("Git is missing"));
    let esc = KeyEvent {
        key: Pressed::Escape,
        mods: Held::empty(),
        text: None,
        repeat: false,
    };
    screen.ui.key(&esc, &Settings::default());
    screen.settle();
    assert!(!screen.ui.in_setup());
    assert_eq!(screen.asked, []);

    let mut screen = Screen::ticked(Some("Git is missing"));
    screen.press("Skip setup");
    assert!(!screen.ui.in_setup());
    assert_eq!(screen.asked, []);
}
