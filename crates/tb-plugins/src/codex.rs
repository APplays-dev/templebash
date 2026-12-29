//! `codex plugin`, and the `config.toml` entry that turns a plugin on or off.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml_edit::{DocumentMut, Item, Table, TableLike, value};

use crate::catalog::{
    added, change_marketplace, credentials, parse_catalog, shown_source, without_credentials,
};
use crate::mcp::read;
use crate::process::{Call, run_with};
use crate::{
    Catalog, Limits, Listing, Marketplace, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, Tool, change, process,
};

pub struct Codex {
    pub program: PathBuf,
    /// `~/.codex/config.toml`, where plugins are turned on and off.
    pub config: PathBuf,
    pub limits: Limits,
}

/// What `codex plugin list --json` prints. Fields this version does not know are ignored.
#[derive(Deserialize)]
struct List {
    installed: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    plugin_id: String,
    name: Option<String>,
    version: Option<String>,
    enabled: bool,
    description: Option<String>,
}

fn parse(text: String) -> Listing {
    let Ok(list) = serde_json::from_str::<List>(&text) else {
        return Listing::Unknown(without_credentials(&text));
    };
    Listing::Plugins(
        list.installed
            .into_iter()
            .map(|e| Plugin {
                tool: Tool::Codex,
                name: e.name.unwrap_or_else(|| crate::short_name(&e.plugin_id)),
                version: e.version,
                enabled: e.enabled,
                origin: Origin::Local,
                description: e.description,
                id: e.plugin_id,
            })
            .collect(),
    )
}

/// What `codex plugin marketplace list --json` prints.
#[derive(Deserialize)]
struct Sources {
    marketplaces: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    name: String,
    marketplace_source: Option<From>,
}

#[derive(Deserialize)]
struct From {
    source: String,
}

fn parse_marketplaces(text: String) -> Marketplaces {
    let Ok(list) = serde_json::from_str::<Sources>(&text) else {
        return Marketplaces::Unknown(without_credentials(&text));
    };
    Marketplaces::Listed(
        list.marketplaces
            .into_iter()
            .map(|s| Marketplace {
                tool: Tool::Codex,
                name: s.name,
                source: s.marketplace_source.map(|from| shown_source(&from.source)),
            })
            .collect(),
    )
}

/// What `codex plugin marketplace add --json` prints.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Added {
    marketplace_name: String,
}

/// What `codex plugin marketplace upgrade --json` prints. It can end well and still hold errors.
#[derive(Deserialize)]
struct Upgraded {
    errors: Vec<serde_json::Value>,
}

fn upgraded(answer: &str) -> Result<(), PluginError> {
    let Ok(Upgraded { errors }) = serde_json::from_str(answer) else {
        return Err(PluginError::Failed(format!(
            "the answer is in an unknown format, so the change is not confirmed:\n{}",
            without_credentials(answer)
        )));
    };
    if errors.is_empty() {
        return Ok(());
    }
    let said: Vec<String> = errors
        .iter()
        .map(|e| {
            e["message"]
                .as_str()
                .map_or_else(|| e.to_string(), str::to_owned)
        })
        .collect();
    Err(PluginError::Failed(without_credentials(&said.join("\n"))))
}

impl Codex {
    fn command(&self, args: &[&str]) -> Result<String, PluginError> {
        process::run(Tool::Codex, &self.program, args, &self.limits)
    }
}

impl PluginAdapter for Codex {
    fn tool(&self) -> Tool {
        Tool::Codex
    }

    fn canceller(&self) -> crate::Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&["plugin", "list", "--json"]).map(parse)
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        let command = |verb: &str, id: &str| self.command(&["plugin", verb, id]).map(drop);
        match action {
            PluginAction::Add(_) => change(self, action, |id| command("add", id)),
            PluginAction::Remove(_) => change(self, action, |id| command("remove", id)),
            PluginAction::Enable(_) => {
                change(self, action, |id| set_enabled(&self.config, id, true))
            }
            PluginAction::Disable(_) => {
                change(self, action, |id| set_enabled(&self.config, id, false))
            }
            // Codex refreshes whole marketplaces, not single plugins.
            PluginAction::Update(_) => Err(PluginError::Unsupported(Tool::Codex)),
        }
    }

    fn available(&self) -> Result<Catalog, PluginError> {
        self.command(&["plugin", "list", "--available", "--json"])
            .map(|text| parse_catalog(Tool::Codex, text))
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
                let out = run_with(Tool::Codex, &self.program, &args, &self.limits, call)?;
                added(&out, |a: Added| a.marketplace_name)
            }
            MarketplaceAction::Remove(name) => {
                self.command(&["plugin", "marketplace", "remove", name])?;
                Ok(name.clone())
            }
            MarketplaceAction::Update(name) => {
                let args = ["plugin", "marketplace", "upgrade", name, "--json"];
                upgraded(&self.command(&args)?).map(|()| name.clone())
            }
        })
    }
}

/// Writes `enabled` under `[plugins."<id>"]` and leaves everything else as it was.
fn set_enabled(config: &Path, id: &str, enabled: bool) -> Result<(), PluginError> {
    edit(config, |document| {
        let plugins = document.entry("plugins").or_insert_with(implicit_table);
        let entry = plugins
            .as_table_like_mut()
            .ok_or("`plugins` is not a table")?
            .entry(id)
            .or_insert_with(toml_edit::table)
            .as_table_like_mut()
            .ok_or("the plugin's entry is not a table")?;
        put_enabled(entry, enabled);
        Ok(())
    })
}

/// A table that is not printed by itself, only as part of its sub-tables' names.
pub(crate) fn implicit_table() -> Item {
    let mut table = Table::new();
    table.set_implicit(true);
    Item::Table(table)
}

pub(crate) fn put_enabled(entry: &mut dyn TableLike, enabled: bool) {
    match entry.get_mut("enabled").and_then(Item::as_value_mut) {
        Some(old) => {
            // Keeps a comment on the same line.
            let decor = old.decor().clone();
            *old = enabled.into();
            *old.decor_mut() = decor;
        }
        None => {
            entry.insert("enabled", value(enabled));
        }
    }
}

/// The document in `text`, or why it cannot be read.
pub(crate) fn parse_config(text: &str) -> Result<DocumentMut, String> {
    text.parse()
        // Only the line number: the line itself can hold a token.
        .map_err(|e: toml_edit::TomlError| {
            let start = e.span().map_or(0, |span| span.start);
            let line = text.bytes().take(start).filter(|b| *b == b'\n').count() + 1;
            format!("line {line}: {}", e.message())
        })
}

/// Changes a `config.toml` and keeps everything the change does not name. When another program
/// writes the file meanwhile, the change is made again on what it wrote, once.
pub(crate) fn edit(
    config: &Path,
    mut change: impl FnMut(&mut DocumentMut) -> Result<(), &'static str>,
) -> Result<(), PluginError> {
    // A link, as dotfile managers make, stays a link.
    let config = fs::canonicalize(config).unwrap_or_else(|_| config.to_owned());
    for _ in 0..2 {
        let text = read(&config)?.unwrap_or_default();
        let mut document = parse_config(&text).map_err(|why| refused(&config, &why))?;
        change(&mut document).map_err(|why| refused(&config, why))?;
        if replace(&config, &text, document.to_string().as_bytes())? {
            return Ok(());
        }
    }
    let why = "another program keeps writing it; try again";
    Err(refused(&config, why))
}

fn refused(config: &Path, why: &str) -> PluginError {
    PluginError::Failed(format!("{} was not changed: {why}", config.display()))
}

/// Writes the whole new file beside the old one, then swaps them. False, with nothing changed,
/// when the old one no longer holds `before`.
fn replace(path: &Path, before: &str, bytes: &[u8]) -> io::Result<bool> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(bytes)?;
    if let Ok(old) = fs::metadata(path) {
        new.as_file().set_permissions(old.permissions())?;
    }
    new.as_file().sync_all()?;
    if read(path)?.unwrap_or_default() != before {
        return Ok(false);
    }
    new.persist(path)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: what another program writes between the read and the swap is lost.
    #[test]
    fn an_edit_does_not_lose_a_write_made_meanwhile() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.toml");
        fs::write(&config, "a = 1\n").unwrap();
        let mut others = 0;
        edit(&config, |document| {
            if others == 0 {
                fs::write(&config, "a = 1\ntheirs = 2\n").unwrap();
                others += 1;
            }
            document["ours"] = value(3);
            Ok(())
        })
        .unwrap();
        let text = fs::read_to_string(&config).unwrap();
        assert_eq!(text, "a = 1\ntheirs = 2\nours = 3\n");

        let failed = edit(&config, |document| {
            others += 1;
            fs::write(&config, format!("theirs = {others}\n")).unwrap();
            document["ours"] = value(4);
            Ok(())
        });
        assert!(matches!(failed, Err(PluginError::Failed(_))), "{failed:?}");
        assert_eq!(fs::read_to_string(&config).unwrap(), "theirs = 3\n");
    }
}
