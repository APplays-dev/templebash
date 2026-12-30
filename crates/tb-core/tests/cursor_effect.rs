use tb_core::settings::{CursorEffect, Settings};

#[test]
fn a_settings_file_from_before_effects_keeps_its_cursor_and_gets_the_sweep() {
    let old = r#"{"cursor":{"speed":1.5,"respect_reduced_motion":false}}"#;
    let settings: Settings = serde_json::from_str(old).expect("an old file loads");
    assert_eq!(settings.cursor.effect, CursorEffect::Sweep);
    assert_eq!(settings.cursor.speed, 1.5);
    assert!(!settings.cursor.respect_reduced_motion);
}
