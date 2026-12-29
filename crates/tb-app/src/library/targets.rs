//! The pick list of agents, and the page that shows it before a plugin is added (BH-plug-19).

use tb_plugins::{PluginAction, Tool, agent};

use super::state::{Load, RowId, Screen, Side, tool_name};
use super::view::{Content, Tone};
use super::{Change, Job, Library};

#[derive(Debug, Default)]
pub(super) struct Targets {
    pub rows: Vec<TargetRow>,
}

#[derive(Debug)]
pub(super) struct TargetRow {
    pub tool: Tool,
    pub ticked: bool,
}

impl Targets {
    /// The agents that can be picked now; ticks stay. `own`, the agent the screen was opened
    /// for, starts ticked.
    pub fn offer(&mut self, tools: impl Iterator<Item = Tool>, own: Option<Tool>) {
        let rows = tools.map(|tool| {
            let before = self.rows.iter().find(|r| r.tool == tool);
            let ticked = before.map_or(own == Some(tool), |r| r.ticked);
            TargetRow { tool, ticked }
        });
        self.rows = rows.collect();
    }

    pub fn toggle(&mut self, tool: Tool) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.tool == tool) {
            row.ticked = !row.ticked;
        }
    }

    /// The agents as rows, each with its box.
    pub fn list(&self, page: &mut Content) {
        for row in &self.rows {
            let label = format!("{} {}", tick_box(row.ticked), tool_name(row.tool));
            page.row(RowId::Target(row.tool), label);
        }
    }

    pub fn ticked(&self) -> impl Iterator<Item = Tool> {
        self.rows.iter().filter(|r| r.ticked).map(|r| r.tool)
    }

    /// `None` while nothing is ticked.
    pub fn picked(&self) -> Option<Vec<Tool>> {
        let tools: Vec<Tool> = self.ticked().collect();
        (!tools.is_empty()).then_some(tools)
    }
}

pub(super) fn tick_box(ticked: bool) -> &'static str {
    if ticked { "[x]" } else { "[ ]" }
}

/// Plugins can be added to it from here.
fn takes_plugins(side: &Side) -> bool {
    let can = agent(side.tool).plugins.here();
    can.is_some_and(|c| c.add.here().is_some())
}

impl Library {
    pub(super) fn open_targets(&mut self, id: String) {
        // The agents this screen does not show have to be asked what they offer.
        let unasked: Vec<Tool> = self
            .sides
            .iter()
            .filter(|s| {
                takes_plugins(s) && !self.shows(s.tool) && matches!(s.offers, Load::Waiting)
            })
            .map(|s| s.tool)
            .collect();
        for tool in unasked {
            self.jobs
                .extend([Job::ListPlugins(tool), Job::ListCatalog(tool)]);
        }
        self.push(Screen::Targets(id, Targets::default()));
        self.fill_targets();
    }

    /// Brings the pick list up to what the catalogs say: only agents that offer the same
    /// `name@marketplace` and do not have it.
    pub(super) fn fill_targets(&mut self) {
        let (sides, own) = (&self.sides, self.start);
        for (screen, _) in &mut self.stack {
            let Screen::Targets(id, targets) = screen else {
                continue;
            };
            let can = sides.iter().filter(|s| {
                takes_plugins(s)
                    && s.offers.rows().iter().any(|o| o.id == *id)
                    && !matches!(s.installed, Load::Waiting)
                    && !s.installed.rows().iter().any(|p| p.id == *id)
            });
            targets.offer(can.map(|s| s.tool), own);
        }
    }

    pub(super) fn targets_page(&self, page: &mut Content, id: &str, targets: &Targets) {
        let offer = self.sides.iter().find_map(|s| self.offer(s.tool, id));
        let name = offer.map_or(id, |o| &o.name);
        page.text(Tone::Head, format!("Add {name}: to which agents?"));
        targets.list(page);
        let mut waiting = false;
        for side in &self.sides {
            if takes_plugins(side) && matches!(side.offers, Load::Waiting) {
                page.state(side.tool, "plugins", &side.offers);
                waiting = true;
            }
        }
        if targets.rows.is_empty() && !waiting {
            page.text(Tone::Dim, "No agent can add it now.");
        } else if targets.picked().is_none() {
            page.text(Tone::Dim, "Nothing is added until one is ticked.");
        }
    }

    pub(super) fn tick(&mut self, tool: Tool) {
        let on_form = self.on_form();
        match self.stack.last_mut() {
            Some((Screen::Targets(_, targets), _)) => targets.toggle(tool),
            Some((Screen::SkillTargets(to), _)) => to.toggle(tool),
            None if on_form => self.form.targets.toggle(tool),
            _ => {}
        }
    }

    /// Adds the plugin to the ticked agents.
    pub(super) fn add_to_targets(&mut self) {
        let Some((Screen::Targets(id, targets), _)) = self.stack.last() else {
            return;
        };
        let Some(tools) = targets.picked() else {
            self.note = Some("Tick an agent first, with space.".into());
            return;
        };
        let change = Change::Plugin(PluginAction::Add(id.clone()));
        if self.start(Job::Change { change, tools }) {
            self.pop();
        }
    }
}
