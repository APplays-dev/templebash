use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tb_core::art;
use tb_core::builtin;
use tb_core::color::Rgb;
use tb_core::id::ArtId;
use tb_core::settings::{Settings, ShellChoice};

/// A format drift between the art tools and the library would lose pieces. A master is not listed:
/// it is found through the pieces made from it.
#[test]
fn every_art_file_loads() {
    let ids: BTreeSet<&ArtId> = art::library().iter().map(|a| &a.id).collect();
    let masters = ids.iter().filter_map(|id| art::master_of(id));
    let loaded: BTreeSet<&str> = masters
        .map(|a| &a.id)
        .chain(ids.iter().copied())
        .map(ArtId::as_str)
        .collect();

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design-system/art/pieces");
    let paths = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let files: Vec<String> = paths
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    let files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    assert!(!files.is_empty());
    assert_eq!(files, loaded);
    for theme in builtin::themes() {
        assert!(ids.contains(&theme.art), "no piece {:?}", theme.art);
    }
}

/// A field that does not survive saving would be lost on restart (BH-set-08).
#[test]
fn settings_survive_a_round_trip() {
    let mut settings = Settings {
        font_size: 18,
        shell: ShellChoice::Program("/bin/zsh".into()),
        ..Settings::default()
    };
    settings.own_themes = builtin::themes().to_vec();
    settings.own_templates = builtin::templates().to_vec();

    let json = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
}

/// NF-start-12.
#[test]
fn built_in_text_colours_are_readable() {
    let mut bad = Vec::new();
    for theme in builtin::themes() {
        let c = theme.colors;
        let mut pairs: Vec<(String, Rgb, Rgb)> = vec![
            ("text".into(), c.text, c.background),
            ("dim".into(), c.dim, c.background),
            ("accent".into(), c.accent, c.background),
            ("accent_text".into(), c.accent_text, c.accent),
        ];
        // ANSI black and white are background tones, not text.
        for i in (1..=6).chain(8..=14) {
            pairs.push((format!("ansi {i}"), c.ansi[i], c.background));
        }
        for (what, fg, bg) in pairs {
            let ratio = fg.contrast_ratio(bg);
            if ratio < 4.5 {
                bad.push(format!("{} {what} {ratio:.2}", theme.name));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
