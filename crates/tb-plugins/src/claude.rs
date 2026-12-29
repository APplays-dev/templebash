//! `claude plugin`.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::catalog::{
    added, change_marketplace, credentials, parse_catalog, shown_source, without_credentials,
};
use crate::process::{Call, run_with};
use crate::{
    Catalog, Limits, Listing, Marketplace, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, Tool, change, process,
};

pub struct Claude {
    /// An empty path, or one with no file, lists as [`PluginError::NotInstalled`].
    pub program: PathBuf,
    pub limits: Limits,
}

/// One entry of `claude plugin list --json`. Fields this version does not know are ignored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    enabled: bool,
    version: Option<String>,
    scope: Option<String>,
    display_name: Option<String>,
    install_path: Option<PathBuf>,
}

/// The largest manifest that is read.
const MANIFEST_AT_MOST: u64 = 64 * 1024;

/// What the plugin in `folder` says about itself. `None` when that cannot be read.
fn description(folder: &Path) -> Option<String> {
    #[derive(Deserialize)]
    struct Manifest {
        description: Option<String>,
    }
    let path = folder.join(".claude-plugin").join("plugin.json");
    // A pipe or a device would never end.
    if !folder.is_absolute() || !fs::metadata(&path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    let file = File::open(path).ok()?;
    // One byte more than allowed tells a file that is too large from one that just fits.
    file.take(MANIFEST_AT_MOST + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MANIFEST_AT_MOST {
        return None;
    }
    serde_json::from_str::<Manifest>(&text).ok()?.description
}

fn parse(text: String) -> Listing {
    let Ok(entries) = serde_json::from_str::<Vec<Entry>>(&text) else {
        return Listing::Unknown(without_credentials(&text));
    };
    Listing::Plugins(
        entries
            .into_iter()
            .map(|e| Plugin {
                tool: Tool::Claude,
                name: e.display_name.unwrap_or_else(|| crate::short_name(&e.id)),
                version: e.version.filter(|v| v != "unknown"),
                enabled: e.enabled,
                origin: match e.scope.as_deref() {
                    Some("synced") => Origin::Account,
                    _ => Origin::Local,
                },
                description: e.install_path.as_deref().and_then(description),
                id: e.id,
            })
            .collect(),
    )
}

/// One entry of `claude plugin marketplace list --json`.
#[derive(Deserialize)]
struct Source {
    name: String,
    repo: Option<String>,
    url: Option<String>,
    path: Option<String>,
}

fn parse_marketplaces(text: String) -> Marketplaces {
    let Ok(all) = serde_json::from_str::<Vec<Source>>(&text) else {
        return Marketplaces::Unknown(without_credentials(&text));
    };
    Marketplaces::Listed(
        all.into_iter()
            .map(|s| Marketplace {
                tool: Tool::Claude,
                name: s.name,
                source: s.repo.or(s.url).or(s.path).map(|from| shown_source(&from)),
            })
            .collect(),
    )
}

/// The result line of `claude plugin marketplace add --json`.
#[derive(Deserialize)]
struct Added {
    marketplace: String,
}

impl Claude {
    fn command(&self, args: &[&str]) -> Result<String, PluginError> {
        process::run(Tool::Claude, &self.program, args, &self.limits)
    }
}

impl PluginAdapter for Claude {
    fn tool(&self) -> Tool {
        Tool::Claude
    }

    fn canceller(&self) -> crate::Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&["plugin", "list", "--json"]).map(parse)
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        let verb = match action {
            PluginAction::Add(_) => "install",
            PluginAction::Remove(_) => "uninstall",
            PluginAction::Enable(_) => "enable",
            PluginAction::Disable(_) => "disable",
            PluginAction::Update(_) => "update",
        };
        // No `--yes`: a tool that asks to be confirmed fails with what it asks.
        change(self, action, |id| {
            self.command(&["plugin", verb, id]).map(drop)
        })
    }

    fn available(&self) -> Result<Catalog, PluginError> {
        self.command(&["plugin", "list", "--available", "--json"])
            .map(|text| parse_catalog(Tool::Claude, text))
    }

    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        self.command(&["plugin", "marketplace", "list", "--json"])
            .map(parse_marketplaces)
    }

    fn run_marketplace(&self, action: &MarketplaceAction) -> Result<(), PluginError> {
        change_marketplace(self, action, || match action {
            MarketplaceAction::Add(source) => {
                let args = ["plugin", "marketplace", "add", "--json", source];
                let call = Call {
                    hide: &credentials(source),
                    ..Call::default()
                };
                let out = run_with(Tool::Claude, &self.program, &args, &self.limits, call)?;
                let last = out.trim().lines().next_back().unwrap_or_default();
                added(last, |a: Added| a.marketplace)
            }
            MarketplaceAction::Remove(name) => {
                self.command(&["plugin", "marketplace", "remove", name])?;
                Ok(name.clone())
            }
            MarketplaceAction::Update(name) => {
                let args = ["plugin", "marketplace", "update", name, "--json"];
                let out = self.command(&args)?;
                // The exit code says how it went; the last line says the answer is one.
                let last = out.trim().lines().next_back().unwrap_or_default();
                added(last, |_: serde_json::Map<String, serde_json::Value>| {
                    name.clone()
                })
            }
        })
    }
}
