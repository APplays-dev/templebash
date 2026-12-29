//! A skill staged from a git repository. git does the download and nothing of the repository is
//! run (BH-skill-03, BR-skill-08).

use std::path::Path;

use super::source::stage;
use super::{SkillError, Staged};
use crate::mcp::password_runs_on;
use crate::process::{Call, run_with};
use crate::{Limits, PluginError, find, search_dirs};

/// The only protocols git may use, whatever its settings rewrite an address to.
const PROTOCOLS: &str = "https:ssh";

/// Stages the skills of the repository at `address`.
pub fn stage_git(address: &str, limits: &Limits) -> Result<Staged, SkillError> {
    check(address)?;
    let git = find::find("git", &search_dirs()).ok_or(SkillError::NoGit)?;
    clone(&git, address, PROTOCOLS, limits)
}

/// Refuses what is not an https or ssh address, and one with a password: arguments can be read by
/// other programs. No reason quotes the address.
pub(crate) fn check(address: &str) -> Result<(), SkillError> {
    let refused = |why: &str| Err(SkillError::Refused(why.to_owned()));
    if address.starts_with('-') || address.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return refused("this is not a git address");
    }
    let password = "an address with a password or key in it is not used";
    let Some((scheme, rest)) = address.split_once("://") else {
        // `git@host:owner/repo`, which is ssh. `name::` would start a helper program, and a
        // single letter is a Windows drive.
        return match address.split_once(':') {
            Some((host, path))
                if host.len() > 1 && !host.contains(['/', '\\']) && !path.starts_with(':') =>
            {
                if path.contains(['?', '#'])
                    || path.split('/').next().is_some_and(|p| p.contains('@'))
                {
                    return refused(password);
                }
                Ok(())
            }
            _ => refused("only https and ssh addresses can be used"),
        };
    };
    if scheme != "https" && scheme != "ssh" {
        return refused("only https and ssh addresses can be used");
    }
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let user = authority.rsplit_once('@').map(|(user, _)| user);
    // Over https a lone user name is a token too.
    if address.contains(['?', '#'])
        || password_runs_on(authority, tail)
        || user.is_some_and(|user| scheme == "https" || user.contains(':'))
    {
        return refused(password);
    }
    Ok(())
}

fn clone(
    git: &Path,
    address: &str,
    protocols: &str,
    limits: &Limits,
) -> Result<Staged, SkillError> {
    let work = tempfile::tempdir()?;
    let into = work.path().join("clone");
    let to = into
        .to_str()
        .ok_or_else(|| SkillError::Failed("the temporary folder's name is not text".to_owned()))?;
    let args = [
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
        // A helper may open a window that asks for a password.
        "-c",
        "credential.helper=",
        "clone",
        "--depth",
        "1",
        "--no-recurse-submodules",
        "--template=",
        "--",
        address,
        to,
    ];
    let env = [
        ("GIT_ALLOW_PROTOCOL", protocols),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", ""),
        ("SSH_ASKPASS", ""),
        ("GIT_SSH_COMMAND", "ssh -oBatchMode=yes"),
        ("GIT_LFS_SKIP_SMUDGE", "1"),
    ];
    let call = Call {
        folder: Some(work.path()),
        env: &env,
        ..Call::default()
    };
    run_with(None, git, &args, limits, call).map_err(|error| match error {
        PluginError::Cancelled => SkillError::Cancelled,
        PluginError::Io(error) => SkillError::Io(error),
        other => SkillError::Failed(other.to_string()),
    })?;
    stage(&into, address.to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;

    // Bugs: a cloned skill is not staged, or keeps `.git`; a password or another protocol is
    // handed to git.
    #[test]
    fn a_repository_is_staged_and_unsafe_addresses_are_refused() {
        for address in [
            "https://token@host/r",
            "https://u:p@host/r",
            "ssh://u:p@host/r",
            "git@host:u:p@other/r",
            "file:///tmp/r",
            "ext::sh",
            "--upload-pack=x",
        ] {
            let refused = stage_git(address, &Limits::default());
            assert!(
                matches!(refused, Err(SkillError::Refused(_))),
                "{address}: {refused:?}"
            );
        }
        for address in ["https://host/o/r", "ssh://git@host/r", "git@host:o/r"] {
            assert!(check(address).is_ok(), "{address}");
        }

        let git = find::find("git", &search_dirs()).unwrap();
        let repository = tempfile::tempdir().unwrap();
        let path = repository.path();
        fs::write(path.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
        for args in [
            &["init", "-q"][..],
            &["add", "."],
            &["commit", "-qm", "demo"],
        ] {
            let status = Command::new(&git)
                .args(["-c", "user.name=t", "-c", "user.email=t@t.test"])
                .args(args)
                .current_dir(path)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .status()
                .unwrap();
            assert!(status.success());
        }
        let address = format!("file://{}", path.display());

        let staged = clone(&git, &address, "file", &Limits::default()).unwrap();

        assert_eq!(staged.skills[0].name, "demo");
        assert_eq!(staged.skills[0].files.len(), 1, "{staged:?}");
    }
}
