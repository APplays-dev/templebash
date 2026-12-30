mod common;

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use common::Session;
use tb_suggest::{HistoryKind, ItemKind, Sources};

/// A session whose history file holds `content`.
fn with(kind: HistoryKind, content: &[u8]) -> (tempfile::TempDir, Session) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("history");
    fs::write(&file, content).unwrap();
    let session = Session::new(Sources {
        history_file: Some(file),
        history_kind: kind,
        ..Sources::default()
    });
    (folder, session)
}

fn ghost(session: &Session, typed: &str) -> Option<String> {
    session.ask(typed, None).ghost
}

#[test]
fn bash_plain_lines() {
    let (_folder, s) = with(HistoryKind::Bash, b"git push\r\n#!note\nls -la\n");
    assert_eq!(ghost(&s, "git "), Some("push".into()));
    assert_eq!(ghost(&s, "#!"), Some("note".into()));
}

#[test]
fn bash_timestamps_are_not_commands_and_multi_line_entries_are_skipped() {
    let content = b"#1700000000\ncargo build\n#1700000001\nfor x in *\ndo echo $x\ndone\n";
    let (_folder, s) = with(HistoryKind::Bash, content);
    assert_eq!(ghost(&s, "cargo "), Some("build".into()));
    assert_eq!(ghost(&s, "#17"), None);
    assert_eq!(ghost(&s, "do"), None);
    assert_eq!(ghost(&s, "for"), None);
}

#[test]
fn zsh_plain_extended_metafied_and_continued_lines() {
    // zsh writes the second byte of "Ã" (0x83) as the pair 0x83 0xA3.
    let content = b"make test\n: 1700000000:0;echo \xc3\x83\xa3 done\n\
                    : 1700000001:2;for x in a\\\ndo true\\\ndone\n";
    let (_folder, s) = with(HistoryKind::Zsh, content);
    assert_eq!(ghost(&s, "make "), Some("test".into()));
    assert_eq!(ghost(&s, "echo "), Some("\u{c3} done".into()));
    assert_eq!(ghost(&s, "for"), None);
    assert_eq!(ghost(&s, "do"), None);
}

#[test]
fn fish_commands_with_their_escapes() {
    let content = b"- cmd: printf 'a\\\\tb'\n  when: 1700000000\n  paths:\n    - tb\n\
                    - cmd: begin\\n echo\\nend\n  when: 1700000001\n";
    let (_folder, s) = with(HistoryKind::Fish, content);
    assert_eq!(ghost(&s, "printf "), Some("'a\\tb'".into()));
    assert_eq!(ghost(&s, "begin"), None);
}

#[test]
fn powershell_skips_commands_continued_with_a_backtick() {
    let content = b"\xef\xbb\xbfGet-ChildItem -Force\r\nfoo `\r\n  -Bar `\r\n  -Baz\r\n";
    let (_folder, s) = with(HistoryKind::PowerShell, content);
    assert_eq!(ghost(&s, "Get-"), Some("ChildItem -Force".into()));
    assert_eq!(ghost(&s, "foo"), None);
    assert_eq!(ghost(&s, "  -B"), None);
}

#[test]
fn bytes_that_are_not_utf8_lose_only_their_own_line() {
    let (_folder, s) = with(HistoryKind::Bash, b"echo good\necho \xff\xfe\n");
    assert_eq!(ghost(&s, "echo "), Some("good".into()));
}

#[test]
fn a_line_with_control_characters_is_never_offered() {
    let (_folder, s) = with(HistoryKind::Bash, b"echo ok\necho \x1b]0;x\x07\n");
    assert_eq!(ghost(&s, "echo "), Some("ok".into()));
}

#[test]
fn the_newest_wins_and_often_used_beats_a_little_newer() {
    let (_folder, s) = with(HistoryKind::Bash, b"npm run a\nnpm run b\n");
    assert_eq!(ghost(&s, "npm run "), Some("b".into()));
    let (_folder, s) = with(HistoryKind::Bash, b"npm test\nnpm test\nnpm run b\n");
    assert_eq!(ghost(&s, "npm "), Some("test".into()));
}

#[test]
fn no_ghost_for_an_empty_line_or_with_the_cursor_inside_the_line() {
    let (_folder, s) = with(HistoryKind::Bash, b"git status\n");
    assert_eq!(ghost(&s, ""), None);
    assert_eq!(ghost(&s, "   "), None);
    assert_eq!(s.ask_at("git ", 2, None).ghost, None);
}

#[test]
fn the_shells_usual_file_under_home_is_read() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".zsh_history"), "uptime -p\n").unwrap();
    let s = Session::new(Sources {
        history_kind: HistoryKind::Zsh,
        home: Some(home.path().to_path_buf()),
        ..Sources::default()
    });
    assert_eq!(ghost(&s, "upt"), Some("ime -p".into()));
}

#[test]
fn what_ran_in_this_folder_comes_first() {
    let (folder, s) = with(HistoryKind::Bash, b"ninja all\nninja all\n");
    let (here, there) = (folder.path().join("a"), folder.path().join("b"));
    s.engine.ran("ninja here", Some(&here));
    s.engine.ran("ninja there", Some(&there));
    let ghost = |cwd| s.ask("ninja ", cwd).ghost.unwrap();
    assert_eq!(ghost(Some(here.as_path())), "here");
    assert_eq!(ghost(Some(there.as_path())), "there");
    assert_eq!(ghost(None), "all");
}

#[test]
fn a_line_that_starts_with_a_space_is_not_remembered_and_nothing_is_written() {
    let (folder, s) = with(HistoryKind::Bash, b"ls\n");
    s.engine.ran(" secret TOKEN=1", None);
    s.engine.ran("secret --show", None);
    assert_eq!(s.ask("secret ", None).ghost, Some("--show".into()));
    assert_eq!(s.ask(" secret T", None).ghost, None);
    assert_eq!(s.ask("secret T", None).ghost, None);
    let history = fs::read_to_string(folder.path().join("history")).unwrap();
    assert_eq!(history, "ls\n");
}

#[test]
fn whole_lines_holding_the_typed_words_are_listed_with_their_use() {
    let two_days_ago = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 2 * 86_400
        - 60;
    let content = format!(
        "#{two_days_ago}\nsudo git push\n#{two_days_ago}\nGit push --tags\n\
         #{two_days_ago}\nsudo git push\n#{two_days_ago}\ngit pull -r\n"
    );
    let (_folder, s) = with(HistoryKind::Bash, content.as_bytes());
    let items = s.ask("git pu", None).items;
    let lines: Vec<_> = items
        .iter()
        .filter(|item| item.kind == ItemKind::History)
        .map(|item| (item.insert.as_str(), item.replace, item.detail.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("git pull -r", 6, "used once, 2 days ago"),
            ("Git push --tags", 6, "used once, 2 days ago"),
            ("sudo git push", 6, "used 2 times, 2 days ago"),
        ]
    );
}

#[test]
fn a_command_run_in_one_view_is_offered_in_every_other_at_once() {
    let (_one, first) = with(HistoryKind::Bash, b"");
    let (_two, second) = with(HistoryKind::Fish, b"");
    assert_eq!(second.ask("terraform ", None).ghost, None);
    first.engine.ran("terraform plan", None);
    assert_eq!(second.ask("terraform ", None).ghost, Some("plan".into()));
}
