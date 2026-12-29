//! Servers added from pasted JSON (BH-mcp-13, BR-mcp-14). The text is read at once and dropped: the
//! screen says how much came and what was read, never what it was.

use std::collections::VecDeque;

use tb_plugins::{PastedServer, parse_servers};

use super::Library;
use super::state::{Cursor, Input, Step, Tab};
use super::view::Content;

/// What the form holds of a paste.
#[derive(Debug, Default)]
pub(super) struct Pasted {
    /// The form asks for JSON and not for each part.
    pub wanted: bool,
    /// JSON typed by hand, until Enter.
    pub typed: Input,
    /// The server on show.
    pub server: Option<PastedServer>,
    pub rest: VecDeque<PastedServer>,
    /// Which one of the paste is on show, from 1.
    pub at: usize,
}

impl Pasted {
    pub fn more(&self) -> bool {
        !self.rest.is_empty()
    }

    /// Where in a paste of several the form is.
    pub fn place(&self) -> Option<String> {
        let all = self.at + self.rest.len();
        (all > 1).then(|| format!("Server {} of {all} from the JSON", self.at))
    }

    /// Drops the servers with their values.
    pub fn forget(&mut self) {
        *self = Self {
            wanted: true,
            ..Self::default()
        };
    }
}

impl Library {
    pub(super) fn on_json(&self) -> bool {
        self.stack.is_empty() && self.on_form() && self.form.step == Step::Json
    }

    /// Reads what was typed with `text` after it, and shows the first server in the form.
    pub(super) fn paste_json(&mut self, text: &str) {
        let mut json = std::mem::take(&mut self.form.pasted.typed.0);
        // Lines stay, so that a problem can name its own.
        json.extend(
            text.chars()
                .map(|c| if c.is_control() && c != '\n' { ' ' } else { c }),
        );
        if json.trim().is_empty() {
            self.refusal = Some("Paste the JSON first.".into());
            return;
        }
        let count = json.chars().count();
        let servers = match parse_servers(&json) {
            Ok(servers) => servers,
            Err(problem) => {
                let place = if problem.line == 0 {
                    String::new()
                } else {
                    format!(" Line {}, column {}:", problem.line, problem.column)
                };
                self.refusal = Some(format!(
                    "{count} characters came.{place} {}. Nothing is changed.",
                    problem.why
                ));
                return;
            }
        };
        let read = match servers.len() {
            1 => "1 server".to_owned(),
            several => format!("{several} servers"),
        };
        self.form.pasted.forget();
        self.form.pasted.rest = servers.into();
        self.form.next_pasted();
        self.tabs[Tab::Add as usize] = Cursor::default();
        self.fresh();
        self.note = Some(format!("{read} read from {count} characters."));
    }

    pub(super) fn json_page(&self, page: &mut Content) {
        let count = self.form.pasted.typed.0.chars().count();
        let came = if count == 0 {
            String::new()
        } else {
            format!("{count} characters, not shown")
        };
        page.field = Some(("JSON: ", came));
        page.help(
            self.refusal.as_deref(),
            "Paste a server as its page gives it: with mcpServers or servers around it, or alone. \
             It is not shown, and you see what was read before anything is saved.",
        );
    }
}
