//! Plugins changed with an agent's own command (BR-agent-03, BR-plug-07). The agent's table says
//! which actions are offered. The commands and list fields follow `docs/session/agent-facts.md`.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::catalog::without_credentials;
use crate::skills::{SkillError, check_address};
use crate::{
    Cancel, Catalog, Limits, Listing, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, PluginSupport, Support, Tool, agent, change, process,
    safe_id, short_name,
};

/// The adapter of an agent served here; `None` for any other agent.
pub(crate) fn adapter(tool: Tool, program: PathBuf) -> Option<Box<dyn PluginAdapter>> {
    // What stands before the verb, what asks `list` for JSON, what follows `install <source>`,
    // and how the list shows what was added as `name@marketplace`.
    let (group, json, consent, by_name): (_, &[&str], &[&str], _) = match tool {
        Tool::Gemini => ("extensions", &["-o", "json"], &["--consent"], ByName::Never),
        Tool::Antigravity => ("plugin", &["--json"], &[], ByName::Bare),
        Tool::Copilot => ("plugin", &["--json"], &[], ByName::Full),
        Tool::Claude | Tool::Codex | Tool::Grok | Tool::Devin | Tool::Cursor => return None,
    };
    let support = *agent(tool).plugins.here()?;
    Some(Box::new(PluginCli {
        tool,
        group,
        json,
        consent,
        by_name,
        support,
        program,
        limits: Limits::default(),
    }))
}

/// How an agent knows marketplaces.
#[derive(Clone, Copy)]
enum ByName {
    /// It has none: a plugin is added by address only.
    Never,
    /// It takes `name@marketplace` and lists the name alone.
    Bare,
    /// It takes and lists `name@marketplace`.
    Full,
}

struct PluginCli {
    tool: Tool,
    group: &'static str,
    json: &'static [&'static str],
    consent: &'static [&'static str],
    by_name: ByName,
    support: PluginSupport,
    program: PathBuf,
    limits: Limits,
}

/// One entry of an agent's list. Anything else is [`Listing::Unknown`], which changes nothing.
#[derive(Deserialize)]
struct Entry {
    name: String,
    marketplace: Option<String>,
    version: Option<String>,
    #[serde(alias = "isActive")]
    enabled: bool,
}

impl PluginCli {
    fn command(&self, args: &[&str]) -> Result<String, PluginError> {
        let args = [&[self.group], args].concat();
        process::run(self.tool, &self.program, &args, &self.limits)
    }

    fn parse(&self, text: &str) -> Listing {
        let Ok(list) = serde_json::from_str::<Vec<Entry>>(text) else {
            return Listing::Unknown(without_credentials(text));
        };
        Listing::Plugins(
            list.into_iter()
                .map(|e| Plugin {
                    tool: self.tool,
                    id: match &e.marketplace {
                        Some(marketplace) => format!("{}@{marketplace}", e.name),
                        None => e.name.clone(),
                    },
                    name: e.name,
                    version: e.version,
                    enabled: e.enabled,
                    origin: Origin::Local,
                    description: None,
                })
                .collect(),
        )
    }

    fn plugins(&self) -> Result<Vec<Plugin>, PluginError> {
        match self.list()? {
            Listing::Plugins(all) => Ok(all),
            Listing::Unknown(raw) => Err(PluginError::Failed(format!(
                "the list of plugins is in an unknown format:\n{raw}"
            ))),
        }
    }

    /// The commands take a name without its marketplace: with two of that name, the agent could
    /// change the other one.
    fn only_one_named(&self, name: &str) -> Result<(), PluginError> {
        if self.plugins()?.iter().filter(|p| p.name == name).count() < 2 {
            return Ok(());
        }
        let agent = agent(self.tool).name;
        Err(PluginError::Failed(format!(
            "{agent} has more than one plugin named {name}. Change it in {agent} itself."
        )))
    }

    /// Installs `source`, one argument, and confirms it with the list: by `name` when that is
    /// known, otherwise by a plugin that was not there before.
    fn install(&self, source: &str, name: Option<&str>) -> Result<(), PluginError> {
        // Also stops here, before any change, when the list cannot be read.
        let before = self.plugins()?;
        self.command(&[&["install", source], self.consent].concat())?;

        // The change is made: a Cancel from here on must not keep it from being confirmed.
        let _held = self.limits.cancel.hold();
        let confirmed = self.plugins()?.iter().any(|p| match name {
            Some(name) => p.name == name,
            None => before.iter().all(|old| old.id != p.id),
        });
        if confirmed {
            Ok(())
        } else {
            Err(PluginError::Failed(
                "no error was reported, but the list does not show the new plugin".to_owned(),
            ))
        }
    }
}

/// What `install` may be given as an address: a folder on this computer, or a git address
/// without a password or key. No reason quotes it.
fn check_source(tool: Tool, source: &str) -> Result<(), PluginError> {
    let refused = |why: &str| Err(PluginError::Failed(why.to_owned()));
    // Never an option, and nothing a Windows `.cmd` launcher could read as a command.
    if source.starts_with('-')
        || source
            .chars()
            .any(|c| c.is_control() || "\"%!^&|<>".contains(c))
    {
        return refused("this is not a git address or a folder");
    }
    let path = Path::new(source);
    if path.is_absolute() {
        return if path.is_dir() {
            Ok(())
        } else {
            refused("there is no such folder")
        };
    }
    check_address(source).map_err(|error| match error {
        SkillError::Refused(why) => PluginError::Failed(why),
        other => PluginError::Failed(other.to_string()),
    })?;
    if tool == Tool::Antigravity && !source.starts_with("https://github.com/") {
        return refused("Antigravity takes a GitHub address (https://github.com/…) or a folder");
    }
    Ok(())
}

impl PluginAdapter for PluginCli {
    fn tool(&self) -> Tool {
        self.tool
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&[&["list"], self.json].concat())
            .map(|text| self.parse(&text))
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        let (offered, verb) = match action {
            PluginAction::Add(_) => (self.support.add, "install"),
            PluginAction::Remove(_) => (self.support.remove, "uninstall"),
            PluginAction::Update(_) => (self.support.update, "update"),
            PluginAction::Enable(_) => (self.support.on_off, "enable"),
            PluginAction::Disable(_) => (self.support.on_off, "disable"),
        };
        if let Support::Elsewhere(_) = offered {
            return Err(PluginError::Unsupported(self.tool));
        }
        if let PluginAction::Add(id) = action {
            match self.by_name {
                ByName::Never => return Err(PluginError::Unsupported(self.tool)),
                ByName::Bare if safe_id(id) && id.contains('@') => {
                    return self.install(id, Some(&short_name(id)));
                }
                // `change` refuses what is not `name@marketplace`.
                ByName::Bare | ByName::Full => {}
            }
        }
        if let (
            ByName::Full,
            PluginAction::Remove(id)
            | PluginAction::Update(id)
            | PluginAction::Enable(id)
            | PluginAction::Disable(id),
        ) = (self.by_name, action)
        {
            self.only_one_named(&short_name(id))?;
        }
        change(self, action, |id| match action {
            PluginAction::Add(_) => self.command(&[verb, id]).map(drop),
            _ => self.command(&[verb, &short_name(id)]).map(drop),
        })
    }

    fn add_from(&self, source: &str) -> Result<(), PluginError> {
        check_source(self.tool, source)?;
        self.install(source, None)
    }

    /// No agent's offers can be read.
    fn available(&self) -> Result<Catalog, PluginError> {
        Ok(Catalog::Plugins(Vec::new()))
    }

    /// No agent's marketplace commands are known.
    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        Ok(Marketplaces::Listed(Vec::new()))
    }

    fn run_marketplace(&self, _: &MarketplaceAction) -> Result<(), PluginError> {
        Err(PluginError::Unsupported(self.tool))
    }
}
