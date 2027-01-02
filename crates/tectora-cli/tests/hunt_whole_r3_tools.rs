//! Round 3 of hunt 2026-12-31-whole-mcp, package tools (J-4): an MCP server
//! whose jobs folder `TECTORA_PROJECTS_DIR` names works while the settings
//! file is damaged.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn scratch(tag: &str) -> PathBuf {
    let n = tectora_core::store::now_ms();
    let base = std::env::temp_dir().join(format!("tectora-r3-{tag}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(base.join("cfg")).unwrap();
    std::fs::create_dir_all(base.join("lib")).unwrap();
    std::fs::write(base.join("cfg/settings.json"), "{ damaged").unwrap();
    base
}

/// The answers of `calls` (tool, arguments) as text, with whether each is a refusal.
fn answers(base: &std::path::Path, env_dir: bool, calls: &[(&str, Value)]) -> Vec<(bool, String)> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tectora"));
    c.arg("mcp")
        .env("TECTORA_CONFIG_DIR", base.join("cfg"))
        .env("HOME", base)
        .env("USERPROFILE", base)
        .env_remove("TECTORA_PROJECTS_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if env_dir {
        c.env("TECTORA_PROJECTS_DIR", base.join("lib"));
    }
    let mut child = c.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for (i, (tool, args)) in calls.iter().enumerate() {
        let params = json!({ "name": tool, "arguments": args });
        let m = json!({ "jsonrpc": "2.0", "id": i, "method": "tools/call", "params": params });
        writeln!(stdin, "{m}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| {
            let r = serde_json::from_str::<Value>(l).unwrap()["result"].clone();
            let text = r["content"][0]["text"].as_str().unwrap_or_default();
            (r["isError"] == json!(true), text.to_string())
        })
        .collect()
}

#[test]
fn a_server_of_the_environments_folder_works_while_the_settings_are_damaged() {
    let base = scratch("env");
    let new = json!({ "name": "Novak", "parts": [], "summary": "x" });
    let calls = [
        ("create_project", new),
        ("list_projects", json!({})),
        ("get_settings", json!({})),
        ("update_settings", json!({ "locale": "de", "summary": "x" })),
    ];
    let got = answers(&base, true, &calls);
    assert!(!got[0].0 && !got[1].0, "{got:?}");
    assert!(base.join("lib/novak.tectora").is_file());
    assert!(got[1].1.contains("novak"), "{}", got[1].1);
    // The settings tools still say that the file cannot be read.
    assert!(got[2].1.contains("settings.json"), "{}", got[2].1);
    assert!(
        got[3].0 && got[3].1.contains("cannot be read"),
        "{}",
        got[3].1
    );
    let file = std::fs::read_to_string(base.join("cfg/settings.json")).unwrap();
    assert_eq!(file, "{ damaged");
}

#[test]
fn without_the_environment_damaged_settings_still_name_no_folder() {
    let base = scratch("none");
    let got = answers(&base, false, &[("list_projects", json!({}))]);
    assert!(got[0].0 && got[0].1.contains("cannot be read"), "{got:?}");
}
