//! Stands in for `claude` and `codex` in the MCP tests. The files beside it script it.

use std::io::{Read, Write};
use std::{env, fs};

fn main() {
    let exe = env::current_exe().unwrap();
    let beside = |name: &str| exe.with_file_name(name);
    let args: Vec<String> = env::args().skip(1).collect();

    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside("calls"))
        .unwrap();
    writeln!(calls, "{}", args.join(" ")).unwrap();
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    fs::write(beside("input"), input).unwrap();
    fs::write(beside("folder"), env::current_dir().unwrap().to_str().unwrap()).unwrap();

    print!("{}", fs::read_to_string(beside("out")).unwrap_or_default());
    if let Ok(error) = fs::read_to_string(beside("fail")) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    // The change takes effect, if the test says it does.
    let _ = fs::rename(beside("next"), beside("settings.json"));
}
