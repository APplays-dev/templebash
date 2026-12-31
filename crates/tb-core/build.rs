//! Builds the text art of `docs/design-system/art` into the crate.

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let var = |name| PathBuf::from(env::var_os(name).expect("set by cargo"));
    let pieces = var("CARGO_MANIFEST_DIR").join("../../docs/design-system/art/pieces");
    println!("cargo:rerun-if-changed={}", pieces.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&pieces)
        .expect("the art folder")
        .map(|entry| entry.expect("a readable art folder").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let list: String = files
        .iter()
        .map(|path| {
            let id = path.file_stem().and_then(|s| s.to_str()).expect("an id");
            let path = path.display().to_string();
            format!("BuiltIn::new({id:?}, include_str!({path:?})),\n")
        })
        .collect();
    let all = format!("static BUILT_IN: [BuiltIn; {}] = [\n{list}];", files.len());
    fs::write(var("OUT_DIR").join("art.rs"), all).expect("a writable out dir");
}
