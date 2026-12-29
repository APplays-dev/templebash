//! Plugins changed with an agent's own command (BR-agent-03, BR-plug-07). The agent's table says
//! which actions are offered.

use std::path::PathBuf;

use serde::Deserialize;

use crate::catalog::{change_marketplace, without_credentials};
use crate::{
    Cancel, Catalog, Limits, Listing, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, PluginSupport, Support, Tool, agent, change, process,
};

/// The adapter of an agent served here; `None` for any other agent.
pub(crate) fn adapter(tool: Tool, program: PathBuf) -> Option<Box<dyn PluginAdapter>> {
    // What stands before `install` and `list`.
    let group = match tool {
        Tool::Gemini => "extensions",
        Tool::Antigravity | Tool::Copilot => "plugin",
        Tool::Devin => "plugins",
        Tool::Claude | Tool::Codex | Tool::Grok | Tool::Cursor => return None,
    };
    let support = *agent(tool).plugins.here()?;
    Some(Box::new(PluginCli {
        tool,
        group,
        support,
        program,
        limits: Limits::default(),
    }))
}

struct PluginCli {
    tool: Tool,
    group: &'static str,
    support: PluginSupport,
    program: PathBuf,
    limits: Limits,
}

/// The only list that is read. No agent's own format has been checked yet (slice A8), and
/// anything else is [`Listing::Unknown`], which changes nothing.
#[derive(Deserialize)]
struct Entry {
    name: String,
    marketplace: Option<String>,
    version: Option<String>,
    description: Option<String>,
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
                    description: e.description,
                })
                .collect(),
        )
    }
}

impl PluginAdapter for PluginCli {
    fn tool(&self) -> Tool {
        self.tool
    }

    fn canceller(&self) -> Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&["list"]).map(|text| self.parse(&text))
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
        change(self, action, |id| self.command(&[verb, id]).map(drop))
    }

    /// No agent's offers can be read yet.
    fn available(&self) -> Result<Catalog, PluginError> {
        Ok(Catalog::Plugins(Vec::new()))
    }

    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        if let Support::Elsewhere(_) = self.support.marketplaces {
            return Ok(Marketplaces::Listed(Vec::new()));
        }
        self.command(&["marketplace", "list"])
            .map(|text| Marketplaces::Unknown(without_credentials(&text)))
    }

    fn run_marketplace(&self, action: &MarketplaceAction) -> Result<(), PluginError> {
        if let Support::Elsewhere(_) = self.support.marketplaces {
            return Err(PluginError::Unsupported(self.tool));
        }
        // The list cannot be read yet, so this stops before the change and says why.
        change_marketplace(self, action, || Err(PluginError::Unsupported(self.tool)))
    }
}
