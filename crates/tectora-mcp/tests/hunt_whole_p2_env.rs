//! Hunt 2026-12-31-whole-mcp, package P2, SES-13: a program of its own,
//! because `TECTORA_PROJECTS_DIR` holds for the whole process.

use serde_json::json;
use tectora_mcp::Server;

/// A jobs folder set by the environment is not asked for: the answer says why.
#[test]
fn a_jobs_folder_set_by_the_environment_is_told_and_not_asked_for() {
    let base = std::env::temp_dir().join(format!("tectora-mcp-p2-env-{}", std::process::id()));
    unsafe {
        std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg"));
        std::env::set_var("TECTORA_PROJECTS_DIR", base.join("lib"));
    }
    let mut s = Server::from_settings();
    let mut note = |args| {
        let r = s.call_tool("update_settings", &args).unwrap();
        (r["note"].as_str().unwrap_or_default().to_string(), r)
    };
    let other = base.join("other").to_string_lossy().to_string();
    let inbox = base.join("inbox").to_string_lossy().to_string();
    let (n, r) = note(json!({ "projects_dir": other, "summary": "x" }));
    assert!(n.starts_with("Nothing changed."), "{n}");
    assert!(
        n.contains("TECTORA_PROJECTS_DIR") && n.contains("the user was not asked"),
        "{n}"
    );
    assert!(r["settings"]["folder_request"].is_null(), "{r}");
    // Beside a folder that is asked for.
    let (n, r) = note(json!({ "projects_dir": other, "drawings_dir": inbox, "summary": "x" }));
    assert!(n.contains("waits for the user"), "{n}");
    assert!(n.contains("TECTORA_PROJECTS_DIR"), "{n}");
    assert!(r["settings"]["folder_request"].is_object(), "{r}");
    let _ = std::fs::remove_dir_all(base);
}
