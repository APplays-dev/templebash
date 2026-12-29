//! What can be added: the marketplaces, and the plugins they offer.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::mcp::password_runs_on;
use crate::{PluginAdapter, PluginError, Tool};

/// A plugin a marketplace offers and that is not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailablePlugin {
    pub tool: Tool,
    /// What [`PluginAction::Add`](crate::PluginAction::Add) takes.
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub version: Option<String>,
    pub marketplace: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Catalog {
    Plugins(Vec<AvailablePlugin>),
    /// A format this version does not know. Show it and change nothing.
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marketplace {
    pub tool: Tool,
    pub name: String,
    /// The repository, address or folder it comes from, when the tool says.
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marketplaces {
    Listed(Vec<Marketplace>),
    /// A format this version does not know. Show it and change nothing.
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketplaceAction {
    /// Holds a source: `owner/repo`, a git or `https` address, or a folder.
    Add(String),
    /// Holds a marketplace's name. Its plugins leave with it, so ask first.
    Remove(String),
    /// Holds a marketplace's name. Gets its newest list of plugins.
    Update(String),
}

/// One entry of the `available` list, in either tool's `plugin list --available --json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    plugin_id: String,
    name: String,
    marketplace_name: String,
    description: Option<String>,
    version: Option<String>,
    /// Codex only.
    install_policy: Option<String>,
}

pub(crate) fn parse_catalog(tool: Tool, text: String) -> Catalog {
    #[derive(Deserialize)]
    struct List {
        available: Vec<Offer>,
    }
    let Ok(list) = serde_json::from_str::<List>(&text) else {
        return Catalog::Unknown(without_credentials(&text));
    };
    Catalog::Plugins(
        list.available
            .into_iter()
            .filter(|o| o.install_policy.as_deref() != Some("NOT_AVAILABLE"))
            .map(|o| AvailablePlugin {
                tool,
                id: o.plugin_id,
                name: o.name,
                description: o.description,
                version: o.version,
                marketplace: o.marketplace_name,
            })
            .collect(),
    )
}

/// A marketplace source without its user, password and query (BR-mcp-06). `owner/repo`,
/// `git@host:org/repo` and a folder are themselves.
pub fn shown_source(source: &str) -> String {
    let Some((scheme, rest)) = source.split_once("://") else {
        return source.to_owned();
    };
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if password_runs_on(authority, tail) {
        return format!("{scheme}://[hidden]");
    }
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    // What follows `#` names a branch or a tag.
    let named = query.find('#').map_or("", |at| &query[at..]);
    format!("{scheme}://{host}{path}{named}")
}

/// A tool's text with every address in it as [`shown_source`] has it.
pub(crate) fn without_credentials(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let end = rest[at..]
            .find(|c: char| c.is_whitespace() || "\"'<>`".contains(c))
            .map_or(rest.len(), |length| at + length);
        shown.push_str(&shown_source(&rest[..end]));
        rest = &rest[end..];
    }
    shown + rest
}

/// The keys in a source, for a tool that quotes one by itself.
pub(crate) fn credentials(source: &str) -> Vec<String> {
    let Some((_, rest)) = source.split_once("://") else {
        return Vec::new();
    };
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let before_host = if password_runs_on(authority, tail) {
        rest
    } else {
        authority
    };
    let mut keys = Vec::new();
    if let Some((user, _)) = before_host.rsplit_once('@') {
        keys.push(user.to_owned());
        keys.extend(
            user.split_once(':')
                .map(|(_, password)| password.to_owned()),
        );
    }
    if let Some((_, query)) = rest.split_once('?') {
        let query = query.split('#').next().unwrap_or_default();
        keys.push(query.to_owned());
        keys.extend(
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(_, value)| value.to_owned()),
        );
    }
    keys
}

/// Never an option, and nothing a Windows `.cmd` launcher could read as a command.
fn safe_source(source: &str) -> bool {
    !source.is_empty()
        && !source.starts_with('-')
        && !source
            .chars()
            .any(|c| c.is_control() || "\"%!^&|<>".contains(c))
}

/// Checks the action against the list, performs it, and lists again to confirm it.
/// `perform` returns the name of the marketplace it changed.
pub(crate) fn change_marketplace(
    adapter: &impl PluginAdapter,
    action: &MarketplaceAction,
    perform: impl FnOnce() -> Result<String, PluginError>,
) -> Result<(), PluginError> {
    let listed = match action {
        MarketplaceAction::Add(source) if !safe_source(source) => {
            return Err(PluginError::Failed(format!(
                "{:?} is not a marketplace source",
                shown_source(source)
            )));
        }
        MarketplaceAction::Remove(name) | MarketplaceAction::Update(name)
            if !crate::safe_name(name) =>
        {
            return Err(PluginError::Failed(format!(
                "{name:?} is not a marketplace name"
            )));
        }
        // What the list must show afterwards.
        MarketplaceAction::Add(_) | MarketplaceAction::Update(_) => true,
        MarketplaceAction::Remove(_) => false,
    };
    let names = || match adapter.marketplaces()? {
        Marketplaces::Listed(all) => Ok(all.into_iter().map(|m| m.name).collect::<Vec<_>>()),
        Marketplaces::Unknown(raw) => Err(PluginError::Failed(format!(
            "the list of marketplaces is in an unknown format:\n{raw}"
        ))),
    };

    // Also stops here, before any change, when the list cannot be read.
    let before = names()?;
    if let MarketplaceAction::Remove(name) | MarketplaceAction::Update(name) = action
        && !before.contains(name)
    {
        return Err(PluginError::Failed(format!(
            "{name} is not a marketplace here"
        )));
    }

    let name = perform()?;
    // The change is made: a Cancel from here on must not keep it from being confirmed.
    let _held = adapter.canceller().hold();

    if names()?.contains(&name) == listed {
        Ok(())
    } else {
        Err(PluginError::Failed(format!(
            "no error was reported, but the list does not show the change to {name}"
        )))
    }
}

/// The answer of a `marketplace add --json`, when it names what was added.
pub(crate) fn added<T: DeserializeOwned>(
    answer: &str,
    name: impl FnOnce(T) -> String,
) -> Result<String, PluginError> {
    serde_json::from_str(answer).map(name).map_err(|_| {
        PluginError::Failed(format!(
            "the answer is in an unknown format, so the change is not confirmed:\n{}",
            without_credentials(answer)
        ))
    })
}
