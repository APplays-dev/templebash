//! What a project's own files and entries cannot do to the list of servers.
#![cfg(unix)]

use std::fs;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tb_plugins::{ClaudeMcp, Limits, McpAdapter, McpListing};

fn names(adapter: ClaudeMcp) -> Vec<String> {
    match adapter.servers().unwrap() {
        McpListing::Servers(all) => all.into_iter().map(|s| s.name).collect(),
        McpListing::Unknown => vec!["unknown format".to_owned()],
    }
}

// Bugs: one damaged project entry hides every server; a pipe named as a config never ends.
#[test]
fn a_damaged_entry_or_a_pipe_does_not_stop_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("project");
    fs::create_dir(&folder).unwrap();
    let key = serde_json::Value::from(folder.to_str().unwrap()).to_string();
    let settings = dir.path().join("settings.json");
    fs::write(
        &settings,
        format!(
            r#"{{"mcpServers": {{"u": {{"command": "a"}}}}, "projects": {{
                "/elsewhere": {{"mcpServers": []}},
                {key}: {{"mcpServers": {{"bad": {{"args": 1}}, "empty": {{}},
                                        "l": {{"command": "b"}}}}}}}}}}"#
        ),
    )
    .unwrap();
    let adapter = || ClaudeMcp {
        program: "/bin/sh".into(),
        settings: settings.clone(),
        folder: Some(folder.clone()),
        limits: Limits::default(),
    };
    assert_eq!(names(adapter()), ["u", "l"]);

    let pipe = Command::new("mkfifo")
        .arg(folder.join(".mcp.json"))
        .status();
    assert!(pipe.unwrap().success());
    let (said, hear) = mpsc::channel();
    let adapter = adapter();
    thread::spawn(move || said.send(names(adapter)));
    let listed = hear.recv_timeout(Duration::from_secs(5));
    assert_eq!(listed.unwrap(), ["unknown format"]);
}
