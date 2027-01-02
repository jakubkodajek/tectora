//! The library a command opens when it was given no folder (hunt
//! 2026-12-31 ERRJ-03, ERRJ-13). One test: it sets this process's
//! environment.

use std::path::Path;

use tectora_core::store::Store;

#[test]
fn the_default_library_is_refused_while_the_settings_cannot_be_read() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("library-of-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    // SAFETY: the only test of this binary; nothing else reads or sets the
    // environment meanwhile.
    unsafe {
        std::env::set_var("HOME", &root);
        std::env::set_var("USERPROFILE", &root);
        std::env::set_var("TECTORA_CONFIG_DIR", &config);
        std::env::remove_var("TECTORA_PROJECTS_DIR");
    }
    let settings = config.join("settings.json");
    std::fs::write(&settings, "{ not json").unwrap();
    for opened in [Store::open_default(), Store::open_default_existing()] {
        let e = opened.err().expect("refused");
        assert_eq!(e.code, "settings_unreadable");
        assert!(e.detail.contains(&settings.display().to_string()), "{e}");
    }
    // A folder named by the environment does not need the settings.
    let lib = root.join("lib");
    unsafe { std::env::set_var("TECTORA_PROJECTS_DIR", &lib) };
    let e = Store::open_default_existing().err().expect("missing");
    assert_eq!(e.code, "file_not_found");
    assert!(!lib.exists(), "a read makes no folder");
    assert_eq!(Store::open_default().unwrap().dir, lib);
    assert_eq!(Store::open_default_existing().unwrap().dir, lib);
    let _ = std::fs::remove_dir_all(&root);
}
