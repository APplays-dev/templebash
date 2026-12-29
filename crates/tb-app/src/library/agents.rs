//! The list of agents `/mcp` opens on (BH-mcp-01). One agent's servers are never in a list with
//! another's.

use tb_plugins::{Support, Tool, agent};

use super::Library;
use super::state::{Cursor, Load, RowId, Side, Tab};
use super::view::{Content, Tone};

fn about(side: &Side) -> String {
    match agent(side.tool).mcp {
        Support::Elsewhere(place) => place.into(),
        Support::Here(_) => match &side.servers {
            Load::Waiting => "loading…".into(),
            Load::Listed(rows) if rows.len() == 1 => "1 server".into(),
            Load::Listed(rows) => format!("{} servers", rows.len()),
            Load::Missing => "not installed".into(),
            Load::Unknown(_) | Load::Failed(_) => "could not be read".into(),
        },
    }
}

impl Library {
    pub(super) fn agent_list(&self, page: &mut Content) {
        page.text(Tone::Head, "Whose MCP servers?");
        for side in &self.sides {
            let name = agent(side.tool).name;
            let id = RowId::Agent(side.tool);
            page.columns(id, name, String::new(), about(side));
        }
    }

    /// Shows one agent's servers and the form that adds one to it.
    pub(super) fn open_agent(&mut self, tool: Tool) {
        self.picked = Some(tool);
        // What was typed for another agent is not for this one.
        if self.form.tool != Some(tool) {
            self.form.restart(Some(tool));
        }
        for tab in [Tab::Servers, Tab::Add] {
            self.tabs[tab as usize] = Cursor::default();
        }
        self.switch_tab(Tab::Servers);
    }

    /// The agent's screen was opened from the list, so Esc goes back there.
    pub(super) fn opened_from_list(&self) -> bool {
        self.start.is_none() && self.picked.is_some()
    }

    pub(super) fn leave_agent(&mut self) {
        self.picked = None;
        self.switch_tab(Tab::Agents);
    }
}
