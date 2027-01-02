//! What the help promises a script (hunt 2026-12-31 CLI-03, CLI-06): the
//! exit status of a usage error, and which `eave_length` `info` gives.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn tectora(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tectora"))
        .args(args)
        .output()
        .unwrap()
}

/// The long help of `cmd` on one line, however it is wrapped.
fn help(cmd: &str) -> String {
    let out = tectora(&[cmd, "--help"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A 12 x 8 m gable roof with 0.5 m overhangs.
fn gable() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("help-texts");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("gable-{}.tectora", std::process::id()));
    let edge = |x: f64, y: f64, pitch: f64| {
        json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3,
                "overhang": 0.5 })
    };
    let job = json!({ "name": "Gable", "parts": [{ "name": "Main", "edges": [
        edge(0.0, 0.0, 40.0), edge(12.0, 0.0, 90.0), edge(12.0, 8.0, 40.0), edge(0.0, 8.0, 90.0),
    ]}]});
    std::fs::write(&path, job.to_string()).unwrap();
    path
}

#[test]
fn a_usage_error_exits_2_with_nothing_on_stdout_and_the_calc_help_says_so() {
    for args in [
        &["calc"][..],
        &["calc", "a.tectora", "b.tectora"],
        &["calc", "--sumary", "a.tectora"],
    ] {
        let out = tectora(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(!out.stderr.is_empty(), "{args:?}");
    }
    let help = help("calc");
    assert!(
        help.contains("A usage error") && help.contains("prints nothing on stdout"),
        "{help}"
    );
}

#[test]
fn info_gives_the_walls_and_calc_the_roof_edge_and_the_info_help_says_so() {
    let path = gable();
    let figure = |args: &[&str], at: &str| {
        let out = tectora(args);
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v.pointer(at).and_then(Value::as_f64).expect(at)
    };
    let file = path.to_str().unwrap();
    let info = figure(&["info", file], "/quantities/eave_length");
    let calc = figure(
        &["calc", "--summary", file],
        "/parts/0/quantities/eave_length",
    );
    assert!((info - 24.0).abs() < 1e-9, "{info}");
    assert!((calc - 26.0).abs() < 1e-9, "{calc}");
    let help = help("info");
    assert!(
        help.contains("eave_length") && help.contains("without overhangs"),
        "{help}"
    );
    let _ = std::fs::remove_file(path);
}
