//! The table of agents (rules/agents.md).

use std::fs;

use tb_plugins::{Tool, agent, agents, installed_agents};

#[test]
fn every_tool_finds_its_own_row() {
    let order = [
        Tool::Claude,
        Tool::Codex,
        Tool::Grok,
        Tool::Gemini,
        Tool::Antigravity,
        Tool::Copilot,
        Tool::Devin,
        Tool::Cursor,
    ];
    assert_eq!(order.map(|tool| agent(tool).tool), order);
    assert_eq!(agents().iter().map(|a| a.tool).collect::<Vec<_>>(), order);
}

#[test]
fn an_agent_is_there_only_when_its_program_is_and_claude_always() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(installed_agents(&[home.path().to_owned()]), [Tool::Claude]);

    // Antigravity's program is not its name.
    let ending = if cfg!(windows) { ".exe" } else { "" };
    let program = home.path().join(format!("agy{ending}"));
    fs::write(&program, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_eq!(
        installed_agents(&[home.path().to_owned()]),
        [Tool::Claude, Tool::Antigravity]
    );
}
