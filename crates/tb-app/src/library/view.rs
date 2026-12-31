//! What each screen says and lists. Drawing and input both work from this.

use tb_plugins::{
    McpScope, McpState, McpTarget, NewMcpTarget, Origin, Plugin, Support, Tool, agent,
};

use super::command::shown_command;
use super::state::{
    Act, Load, RowId, Screen, Side, Step, Tab, new_target_line, scope_in, target_line, tool_name,
};
use super::{Library, Page};

const SIGN_IN_NOTICE: &str = "This is Claude Code's own sign-in, so it also signs in Claude Code \
    on this computer. templebash never sees, stores or sends your password or token.";
const CHECK_NOTICE: &str = "A check connects to each server through the tool itself, which starts \
    the servers.";
/// The most of an unknown answer that is shown.
const RAW_SHOWN: usize = 2000;
/// What stands for a value: always as wide, so that its length is not told.
pub(super) const MASK: &str = "••••••••";

const PLUGIN_TABS: [Tab; 3] = [Tab::Installed, Tab::Discover, Tab::Marketplaces];
const MCP_TABS: [Tab; 2] = [Tab::Servers, Tab::Add];
const SKILL_TABS: [Tab; 2] = [Tab::Installed, Tab::Add];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    Dim,
    Head,
    Bad,
}

#[derive(Debug)]
pub(super) enum Item {
    /// Wrapped to the width.
    Text(Tone, String),
    Row {
        id: RowId,
        label: String,
        about: String,
        note: String,
        /// What the last check said, or nothing. It is shown whole, after the note.
        checked: &'static str,
    },
}

/// One screen's content.
#[derive(Debug, Default)]
pub(super) struct Content {
    /// A field that is typed into: its name and what it shows. It does not scroll.
    pub field: Option<(&'static str, String)>,
    pub items: Vec<Item>,
}

impl Content {
    pub fn ids(&self) -> Vec<&RowId> {
        let ids = self.items.iter().filter_map(|item| match item {
            Item::Row { id, .. } => Some(id),
            Item::Text(..) => None,
        });
        ids.collect()
    }

    pub fn text(&mut self, tone: Tone, text: impl Into<String>) {
        self.items.push(Item::Text(tone, text.into()));
    }

    pub fn row(&mut self, id: RowId, label: impl Into<String>) {
        self.columns(id, label, String::new(), String::new());
    }

    pub fn columns(&mut self, id: RowId, label: impl Into<String>, about: String, note: String) {
        self.items.push(Item::Row {
            id,
            label: label.into(),
            about,
            note,
            checked: "",
        });
    }

    /// The help of a form's step, or why what was typed will not do.
    pub fn help(&mut self, refusal: Option<&str>, help: impl Into<String>) {
        match refusal {
            Some(why) => self.text(Tone::Bad, why),
            None => self.text(Tone::Dim, help),
        }
    }

    pub fn act(&mut self, act: Act, label: &str) {
        self.row(RowId::Do(act), label);
    }

    /// The line for a list that has no rows to show: not there yet, or not readable.
    pub fn state<T>(&mut self, tool: Tool, what: &str, load: &Load<T>) {
        let name = tool_name(tool);
        match load {
            Load::Listed(_) => {}
            Load::Waiting => self.text(Tone::Dim, format!("Loading {name} {what}…")),
            Load::Missing => self.missing(tool),
            Load::Failed(error) => self.text(Tone::Bad, error.clone()),
            Load::Unknown(raw) => {
                let text = format!(
                    "{name} listed its {what} in a format this version does not know. Nothing \
                     is changed."
                );
                self.text(Tone::Bad, text);
                if !raw.is_empty() {
                    self.text(Tone::Dim, raw.chars().take(RAW_SHOWN).collect::<String>());
                }
            }
        }
    }

    fn missing(&mut self, tool: Tool) {
        self.text(Tone::Dim, agent(tool).missing);
    }
}

/// Part of the tool itself: it was never installed, so it cannot be turned off or removed.
fn built_in(plugin: &Plugin) -> bool {
    plugin.id.ends_with("@builtin")
}

fn plugin_note(plugin: &Plugin) -> &'static str {
    match plugin {
        _ if plugin.origin == Origin::Account => "account",
        _ if built_in(plugin) => "built in",
        _ if plugin.enabled => "on",
        _ => "off",
    }
}

fn marketplace_of(id: &str) -> Option<&str> {
    id.split_once('@').map(|(_, marketplace)| marketplace)
}

fn scope_about(scope: McpScope) -> &'static str {
    match scope {
        McpScope::Local => "this folder, only for you",
        McpScope::User => "every folder",
        McpScope::Project => "this folder, shared with the project",
    }
}

/// What the last check said about a server.
fn check_word(side: &Side, name: &str) -> Option<&'static str> {
    Some(match side.checks.as_ref()? {
        Load::Waiting => "checking…",
        Load::Listed(all) => match all.iter().find(|c| c.name == name)?.state {
            McpState::Connected => "connected",
            McpState::NeedsSignIn => "needs sign-in",
            McpState::Failed => "failed",
            McpState::Other => "no state told",
        },
        _ => "check failed",
    })
}

impl Library {
    pub(super) fn tab_list(&self) -> &'static [Tab] {
        if self.tab == Tab::Agents || self.elsewhere().is_some() {
            return &[];
        }
        match self.page {
            Page::Plugins => &PLUGIN_TABS,
            Page::Mcp => &MCP_TABS,
            Page::Skills => &SKILL_TABS,
        }
    }

    /// The content of the screen on top.
    pub(super) fn content(&self) -> Content {
        let mut page = Content::default();
        if self.sides.is_empty() {
            page.text(Tone::Dim, "The tool is not installed.");
            return page;
        }
        if let Some(line) = self.elsewhere() {
            page.text(Tone::Plain, line);
            return page;
        }
        match self.stack.last() {
            Some((screen, _)) => self.screen(screen, &mut page),
            None if self.page == Page::Skills => self.skill_page(&mut page),
            None => match self.tab {
                Tab::Agents => self.agent_list(&mut page),
                Tab::Installed => self.installed_list(&mut page),
                Tab::Discover => self.discover(&mut page),
                Tab::Marketplaces => self.source_list(&mut page),
                Tab::Servers => self.server_list(&mut page),
                Tab::Add => self.form_page(&mut page),
            },
        }
        page
    }

    fn head(&self, page: &mut Content, tool: Tool) {
        if self.shown_sides().count() > 1 {
            page.text(Tone::Head, tool_name(tool));
        }
    }

    fn discover(&self, page: &mut Content) {
        page.field = Some(("Search: ", self.query.0.clone()));
        let query = self.query.0.trim().to_lowercase();
        let matches = |texts: &[&str]| {
            query.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(&query))
        };
        for side in self.shown_sides() {
            self.head(page, side.tool);
            if side.missing() {
                page.missing(side.tool);
                continue;
            }
            let can = agent(side.tool).plugins.here();
            let marketplaces = can.is_some_and(|c| c.marketplaces.here().is_some());
            page.state(side.tool, "plugins", &side.offers);
            let installed = side.installed.rows();
            // Sorted by name together, so that a plugin keeps its place once it is added.
            let mut found: Vec<(String, RowId, String, String, String)> = installed
                .iter()
                .filter(|p| {
                    let about = p.description.as_deref().unwrap_or_default();
                    p.origin == Origin::Local && matches(&[&p.name, about])
                })
                .filter_map(|p| {
                    let note = format!("installed · {}", marketplace_of(&p.id)?);
                    let id = RowId::Plugin(side.tool, p.id.clone());
                    let order = p.name.to_lowercase();
                    let label = format!("✓ {}", p.name);
                    let about = p.description.clone().unwrap_or_default();
                    Some((order, id, label, about, note))
                })
                .collect();
            let offers = side.offers.rows().iter().filter(|o| {
                matches(&[&o.name, o.description.as_deref().unwrap_or_default()])
                    && !installed.iter().any(|p| p.id == o.id)
            });
            found.extend(offers.map(|o| {
                let about = o.description.clone().unwrap_or_default();
                let id = RowId::Offer(side.tool, o.id.clone());
                let order = o.name.to_lowercase();
                (order, id, o.name.clone(), about, o.marketplace.clone())
            }));
            found.sort_by(|a, b| a.0.cmp(&b.0));
            if found.is_empty() && matches!(side.offers, Load::Listed(_)) {
                page.text(
                    Tone::Dim,
                    if !query.is_empty() {
                        "Nothing matches."
                    } else if marketplaces {
                        "Nothing to add. Add a marketplace on the Marketplaces tab."
                    } else {
                        "What it offers cannot be listed from here."
                    },
                );
            }
            for (_, id, name, about, note) in found {
                page.columns(id, name, about, note);
            }
            if can.is_some_and(|c| c.address.here().is_some()) {
                let add = format!("+ Add a {} plugin by its address", tool_name(side.tool));
                page.row(RowId::AddFrom(side.tool), add);
            }
        }
    }

    fn installed_list(&self, page: &mut Content) {
        for side in self.shown_sides() {
            self.head(page, side.tool);
            page.state(side.tool, "plugins", &side.installed);
            if matches!(&side.installed, Load::Listed(rows) if rows.is_empty()) {
                page.text(Tone::Dim, "No plugin is installed.");
            }
            for plugin in side.installed.rows() {
                page.columns(
                    RowId::Plugin(side.tool, plugin.id.clone()),
                    &*plugin.name,
                    plugin.version.clone().unwrap_or_default(),
                    plugin_note(plugin).into(),
                );
            }
            // Last, so that the first plugin is highlighted once the list is here.
            let account = agent(side.tool).plugins.here().is_some_and(|p| p.account);
            if account && !side.missing() {
                page.row(RowId::ClaudeAccount, "Claude account: sign in…");
            }
        }
    }

    fn source_list(&self, page: &mut Content) {
        for side in self.shown_sides() {
            self.head(page, side.tool);
            if side.missing() {
                page.missing(side.tool);
                continue;
            }
            let plugins = agent(side.tool).plugins.here();
            if let Some(place) = plugins.and_then(|p| p.marketplaces.elsewhere()) {
                let name = tool_name(side.tool);
                page.text(
                    Tone::Dim,
                    format!("{name}: marketplaces are managed {place}."),
                );
                continue;
            }
            page.state(side.tool, "marketplaces", &side.sources);
            if matches!(&side.sources, Load::Listed(rows) if rows.is_empty()) {
                page.text(Tone::Dim, "No marketplace is added.");
            }
            for source in side.sources.rows() {
                page.columns(
                    RowId::Source(side.tool, source.name.clone()),
                    &*source.name,
                    source.source.clone().unwrap_or_default(),
                    String::new(),
                );
            }
            let add = format!("+ Add a {} marketplace", tool_name(side.tool));
            page.row(RowId::AddSource(side.tool), add);
        }
    }

    fn server_list(&self, page: &mut Content) {
        page.row(RowId::AddServer, "+ Add a server");
        page.row(RowId::PasteJson, "+ Add from pasted JSON");
        let mcp = self.picked.and_then(|tool| agent(tool).mcp.here());
        if mcp.is_some_and(|m| m.check.here().is_some()) {
            page.row(RowId::Check, "Check the servers…");
        }
        page.row(RowId::Find, "Find servers (opens the browser)");
        for side in self.shown_sides() {
            self.head(page, side.tool);
            page.state(side.tool, "servers", &side.servers);
            match &side.checks {
                Some(Load::Failed(error)) => page.text(Tone::Bad, error.clone()),
                Some(load @ Load::Unknown(_)) => page.state(side.tool, "check results", load),
                _ => {}
            }
            if matches!(&side.servers, Load::Listed(rows) if rows.is_empty()) {
                page.text(Tone::Dim, "No server is saved.");
            }
            for server in side.servers.rows() {
                let mut about = target_line(&server.target);
                if !server.secret_names.is_empty() {
                    about = format!("{about} · keys: {}", server.secret_names.join(", "));
                }
                let mut note = server.scope.as_str().to_owned();
                if let Some(on) = server.enabled {
                    note.push_str(if on { " · on" } else { " · off" });
                }
                page.items.push(Item::Row {
                    id: RowId::Server(side.tool, server.name.clone(), server.scope),
                    label: server.name.clone(),
                    about,
                    note,
                    checked: check_word(side, &server.name).unwrap_or_default(),
                });
            }
        }
    }

    fn screen(&self, screen: &Screen, page: &mut Content) {
        match screen {
            Screen::Plugin(tool, id) => self.plugin_page(page, *tool, id),
            Screen::Source(tool, name) => {
                page.text(Tone::Head, name.clone());
                page.act(Act::Update, "Update");
                page.act(Act::Remove, "Remove…");
                let sources = self.side(*tool).map(|side| side.sources.rows());
                let from = sources
                    .into_iter()
                    .flatten()
                    .find(|s| s.name == *name)
                    .and_then(|s| s.source.as_deref());
                if let Some(from) = from {
                    page.text(Tone::Dim, format!("From: {from}"));
                }
                page.text(Tone::Dim, format!("Tool: {}", tool_name(*tool)));
            }
            Screen::AddSource(tool, typed) => {
                page.field = Some(("Source: ", typed.0.clone()));
                let tool = tool_name(*tool);
                page.text(
                    Tone::Dim,
                    format!(
                        "A {tool} marketplace to add: owner/repo, a git or https address, or a \
                         folder."
                    ),
                );
            }
            Screen::Server(tool, name, scope) => self.server_page(page, *tool, name, *scope),
            Screen::Targets(id, targets) => self.targets_page(page, id, targets),
            Screen::Confirm {
                question, answers, ..
            } => {
                page.text(Tone::Plain, question.clone());
                page.act(Act::No, answers[0]);
                page.act(Act::Yes, answers[1]);
            }
            Screen::AddFrom(tool, typed) => {
                page.field = Some(("From: ", typed.0.clone()));
                page.text(
                    Tone::Dim,
                    format!(
                        "A plugin for {}: its git address, or a folder's full path.",
                        tool_name(*tool)
                    ),
                );
            }
            Screen::Skill(place, name) => self.skill_details(page, place, name),
            Screen::SkillPick(staged) => staged.list(page),
            Screen::SkillPreview(staged, name) => staged.preview(page, name),
            Screen::SkillTargets(to) => self.skill_targets_page(page, to),
            Screen::SignIn => {
                page.text(Tone::Plain, SIGN_IN_NOTICE);
                page.act(Act::No, "Not now");
                page.act(Act::Yes, "Start sign-in");
                page.text(Tone::Dim, "It runs claude auth login in a new tab.");
                page.text(
                    Tone::Dim,
                    "Plugins of your Claude account are marked account. They are changed only \
                     in the browser.",
                );
            }
            Screen::StartCheck => {
                page.text(Tone::Plain, CHECK_NOTICE);
                page.act(Act::No, "Not now");
                page.act(Act::Yes, "Start the check");
            }
            Screen::Error(error) => {
                page.text(Tone::Head, "That did not work.");
                page.text(Tone::Bad, error.clone());
            }
            Screen::Results { what, results } => {
                page.text(Tone::Plain, what.clone());
                for (name, result) in results {
                    page.text(Tone::Head, name.clone());
                    match result {
                        Ok(()) => page.text(Tone::Plain, "Done."),
                        Err(why) => page.text(Tone::Bad, why.clone()),
                    }
                }
            }
        }
    }

    fn plugin_page(&self, page: &mut Content, tool: Tool, id: &str) {
        let installed = self.plugin(tool, id);
        let offer = self.offer(tool, id);
        let Some(name) = installed
            .map(|p| &p.name)
            .or_else(|| offer.map(|o| &o.name))
        else {
            page.text(Tone::Dim, "Listing it again…");
            return;
        };
        page.text(Tone::Head, name.clone());
        let can = agent(tool).plugins.here();
        // Actions come before the text, so that they are in sight in a small view.
        let state = match installed {
            None => {
                if can.is_some_and(|c| c.add.here().is_some()) {
                    page.act(Act::Add, "Add");
                }
                "not installed"
            }
            Some(p) if p.origin == Origin::Account => {
                page.act(Act::Manage, "Manage (opens the browser)");
                page.text(
                    Tone::Dim,
                    "It belongs to your Claude account and is changed only there.",
                );
                "account"
            }
            Some(p) if built_in(p) => {
                page.text(Tone::Dim, "Built in: it cannot be turned off or removed.");
                "built in"
            }
            Some(p) => {
                if can.is_some_and(|c| c.on_off.here().is_some()) {
                    if p.enabled {
                        page.act(Act::TurnOff, "Turn off");
                    } else {
                        page.act(Act::TurnOn, "Turn on");
                    }
                }
                if can.is_some_and(|c| c.update.here().is_some()) {
                    page.act(Act::Update, "Update");
                }
                if can.is_some_and(|c| c.remove.here().is_some()) {
                    page.act(Act::Remove, "Remove…");
                }
                if p.enabled {
                    "installed, on"
                } else {
                    "installed, off"
                }
            }
        };
        let marketplace = offer
            .map(|o| o.marketplace.as_str())
            .or_else(|| marketplace_of(id));
        if let Some(marketplace) = marketplace {
            page.text(Tone::Dim, format!("Marketplace: {marketplace}"));
        }
        let version = installed
            .and_then(|p| p.version.as_ref())
            .or_else(|| offer.and_then(|o| o.version.as_ref()));
        if let Some(version) = version {
            page.text(Tone::Dim, format!("Version: {version}"));
        }
        page.text(Tone::Dim, format!("Tool: {}", tool_name(tool)));
        page.text(Tone::Dim, format!("State: {state}"));
        let about = installed
            .and_then(|p| p.description.as_ref())
            .or_else(|| offer.and_then(|o| o.description.as_ref()));
        if let Some(about) = about {
            page.text(Tone::Plain, about.clone());
        }
    }

    fn server_page(&self, page: &mut Content, tool: Tool, name: &str, scope: McpScope) {
        let (Some(side), Some(server)) = (self.side(tool), self.server(tool, name, scope)) else {
            page.text(Tone::Dim, "Listing it again…");
            return;
        };
        page.text(Tone::Head, name);
        match server.enabled {
            Some(true) => page.act(Act::TurnOff, "Turn off"),
            Some(false) => page.act(Act::TurnOn, "Turn on"),
            None => {}
        }
        let mcp = agent(tool).mcp.here();
        let web = matches!(server.target, McpTarget::Web { .. });
        if web && mcp.is_some_and(|m| m.sign_in.here().is_some()) {
            page.act(Act::SignIn, "Sign in (opens a tab)");
        }
        page.act(Act::Remove, "Remove…");
        if let Some(Support::Elsewhere(how)) = mcp.map(|m| m.on_off) {
            page.text(Tone::Plain, format!("To turn a server on or off, {how}."));
        }
        page.text(Tone::Dim, format!("Tool: {}", tool_name(tool)));
        page.text(Tone::Dim, format!("Applies to: {}", scope_about(scope)));
        page.text(
            Tone::Dim,
            format!("Target: {}", target_line(&server.target)),
        );
        let keys = if server.secret_names.is_empty() {
            "none".to_owned()
        } else {
            server.secret_names.join(", ")
        };
        page.text(Tone::Dim, format!("Keys (values hidden): {keys}"));
        if let Some(on) = server.enabled {
            page.text(Tone::Dim, if on { "State: on" } else { "State: off" });
        }
        if let Some(word) = check_word(side, name) {
            page.text(Tone::Dim, format!("Last check: {word}"));
        }
    }

    /// The server as it will be added, and to which agents.
    fn review(&self, page: &mut Content, pair: &str) {
        let form = &self.form;
        if form.takers().is_empty() {
            page.text(Tone::Bad, "None of the ticked agents can get it.");
        } else {
            page.row(RowId::Choice(REVIEW_ADD), "Add the server");
        }
        if form.web {
            let (now, other) = if form.sse {
                ("SSE", "HTTP")
            } else {
                ("HTTP", "SSE")
            };
            let label = format!("Reached by {now}: change to {other}");
            page.row(RowId::Choice(REVIEW_SSE), label);
        }
        if form.pasted.more() {
            page.row(RowId::Choice(REVIEW_SKIP), "Skip this server");
        }
        let server = form.server();
        for tool in form.targets.ticked() {
            let name = tool_name(tool);
            if form.added.contains(&tool) {
                page.text(Tone::Dim, format!("{name}: it has the server now."));
            } else if let Some(why) = form.cannot(tool) {
                page.text(Tone::Bad, format!("{why}. It is left out."));
            } else {
                let place = scope_about(scope_in(tool, server.scope));
                page.text(Tone::Dim, format!("{name}: applies to {place}"));
            }
        }
        let target = new_target_line(&server.target);
        page.text(Tone::Dim, format!("Target: {target}"));
        let (NewMcpTarget::Command { env: pairs, .. } | NewMcpTarget::Web { headers: pairs, .. }) =
            &server.target;
        for (name, value) in pairs {
            let dots = if value.is_empty() { "" } else { MASK };
            page.text(Tone::Dim, format!("{pair} {name}: {dots}"));
        }
        let ignored = form.pasted.server.as_ref().map(|s| s.ignored.join(", "));
        if let Some(ignored) = ignored.filter(|names| !names.is_empty()) {
            page.text(Tone::Dim, format!("Left out of the JSON: {ignored}"));
        }
    }

    fn form_page(&self, page: &mut Content) {
        let form = &self.form;
        let (pair, pairs) = if form.web {
            ("Header", "headers")
        } else {
            ("Variable", "variables")
        };
        let dots = |value: &str| if value.is_empty() { "" } else { MASK };
        let entered: Vec<&str> = form.pairs.iter().map(|(n, _)| n.as_str()).collect();
        if let Some(tool) = form.own
            && self.side(tool).is_some_and(Side::missing)
        {
            page.missing(tool);
        }
        let refusal = self.refusal.as_deref();
        if let Some(at) = form.pasted.place()
            && form.pasted.server.is_some()
        {
            page.text(Tone::Dim, at);
        }
        match form.step {
            Step::Agents => {
                page.text(Tone::Head, "Add a server: to which agents?");
                form.targets.list(page);
                if form.targets.rows.is_empty() {
                    page.text(Tone::Dim, "No agent that can hold a server is installed.");
                }
            }
            Step::Json => self.json_page(page),
            Step::Name => {
                page.field = Some(("Name: ", form.name.0.clone()));
                page.help(refusal, "The new server's name: letters, numbers, - and _.");
            }
            Step::Kind => {
                page.text(Tone::Head, "Add a server: how is it reached?");
                page.row(RowId::Choice(0), "By a command on this computer");
                page.row(RowId::Choice(1), "By a web address");
                page.row(RowId::Choice(2), "As its JSON says: paste it");
            }
            Step::Target => {
                let (field, help) = if form.web {
                    ("Address: ", "It starts with https:// or http://.")
                } else {
                    (
                        "Command: ",
                        "The program and its arguments. Quotes keep spaces.",
                    )
                };
                page.field = Some((field, shown_command(&form.target.0)));
                page.help(refusal, help);
            }
            Step::Key => {
                page.field = Some((
                    if form.web { "Header: " } else { "Variable: " },
                    form.key.0.clone(),
                ));
                page.help(
                    refusal,
                    format!("Names of {pairs}. Leave it empty when there are no more."),
                );
                if !entered.is_empty() {
                    page.text(Tone::Dim, format!("Entered: {}", entered.join(", ")));
                }
            }
            Step::Value => {
                page.field = Some(("Value: ", dots(&form.value.0).to_owned()));
                let name = &form.key.0;
                page.text(Tone::Dim, format!("The value of {name}. It is not shown."));
            }
            Step::Scope => {
                page.text(Tone::Head, "Add a server: where does it apply?");
                for (i, scope) in SCOPES.into_iter().enumerate() {
                    let about = format!("{}: {}", scope.as_str(), scope_about(scope));
                    page.row(RowId::Choice(i), about);
                }
            }
            Step::Review => {
                page.text(Tone::Head, format!("Add {}?", form.name.0.trim()));
                self.review(page, pair);
            }
        }
    }
}

/// What the choices of the review do.
pub(super) const REVIEW_ADD: usize = 0;
pub(super) const REVIEW_SSE: usize = 1;
pub(super) const REVIEW_SKIP: usize = 2;

/// The order of the form's scope choices.
pub(super) const SCOPES: [McpScope; 3] = [McpScope::Local, McpScope::User, McpScope::Project];
