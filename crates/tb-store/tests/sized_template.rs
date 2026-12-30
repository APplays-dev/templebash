//! A template with an own size, in the settings file.

use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::TemplateId;
use tb_store::Store;

/// Bug: the store read an own size as one that only a newer templebash knows, or saved without it.
#[test]
fn an_own_size_is_loaded_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let open = || Store::open(path.clone(), Arc::new(ManualClock::default())).0;
    let read = || -> Value { serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap() };
    let duplicate = || Change::DuplicateTemplate(TemplateId::new("center-top"));

    open().apply(duplicate()).unwrap();
    let mut file = read();
    let own = &mut file["own_templates"][0];
    own["layout"]["mode"] = json!("responsive");
    own["layout"].as_object_mut().unwrap().remove("wide_mode");
    own["medium"] = json!({ "layout": own["layout"], "pieces": own["pieces"] });
    own["layout"]["mode"] = json!("anchored");
    own["layout"]["wide_mode"] = json!("responsive");
    let sized = own.clone();
    fs::write(&path, file.to_string()).unwrap();

    let mut store = open();
    assert!(store.snapshot().own_templates[0].medium.is_some());
    store.apply(duplicate()).unwrap();
    assert_eq!(read()["own_templates"][0], sized);
}
