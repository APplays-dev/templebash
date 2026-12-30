//! Where the tools are installed.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The folders searched for the agents' programs: `PATH`, then the usual install places.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = env::home_dir() {
        for place in [".local/bin", ".claude/local", ".npm-global/bin"] {
            dirs.push(home.join(place));
        }
    }
    if cfg!(windows) {
        dirs.extend(env::var_os("APPDATA").map(|d| PathBuf::from(d).join("npm")));
    } else {
        // An app started from the desktop may not have these on its PATH.
        dirs.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    dirs
}

/// The `PATH` to start `program` with: its own folder is put in front when it is not on it. An
/// npm launcher looks there for `node`, which lies beside it. The folder is the one `program` was
/// found in, also when it is a link. `None` when there is none to give, as for a folder with a `:`.
pub fn path_for(program: &Path) -> Option<OsString> {
    let path = env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .collect();
    if let Some(own) = program.parent().filter(|own| own.is_absolute())
        && !dirs.iter().any(|dir| dir == own)
    {
        dirs.insert(0, own.to_owned());
    }
    env::join_paths(dirs).ok()
}

/// Claude Code's program, for running its own sign-in.
pub fn claude_program() -> Option<PathBuf> {
    find("claude", &search_dirs())
}

/// Claude Code's `.claude.json`, where it keeps its MCP servers.
pub fn claude_settings() -> PathBuf {
    env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::home_dir().unwrap_or_default())
        .join(".claude.json")
}

/// Codex's `config.toml`.
pub fn codex_config() -> PathBuf {
    env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::home_dir().unwrap_or_default().join(".codex"))
        .join("config.toml")
}

pub(crate) fn find(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    // On Windows the file without an extension that npm installs is a Unix script.
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    dirs.iter()
        // A relative entry would run whatever sits in the current folder.
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| {
            endings
                .iter()
                .map(move |end| dir.join(format!("{name}{end}")))
        })
        .find(|path| runnable(path))
}

fn runnable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}
