//! A settings file that cannot be replaced leaves no temporary file with
//! the settings in it behind (hunt 2026-12-31 ERRJ-11).

use std::fs;
use std::path::Path;

use tectora_core::settings::{Settings, SettingsError};

#[test]
fn a_settings_change_that_cannot_replace_the_file_leaves_nothing_behind() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settings-replace-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    // A folder with something in it: no system renames a file over it.
    let path = dir.join("settings.json");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("x"), "x").unwrap();
    // Any change, and the one of the app's Settings page.
    let german = serde_json::json!({ "locale": "de" });
    for r in [
        Settings::update_at(&path, |s| Ok(s.clone())),
        Settings::update_patched_at(&path, Some(&dir.join("lib")), &german),
    ] {
        assert!(matches!(r, Err(SettingsError::Io(_))), "{r:?}");
    }
    let left: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != "settings.json" && n != "settings.json.lock")
        .collect();
    assert_eq!(left, Vec::<String>::new());
    let _ = fs::remove_dir_all(&dir);
}
