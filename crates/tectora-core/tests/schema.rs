//! The committed JSON Schema matches the model. Regenerate it with
//! `TECTORA_WRITE_SCHEMA=1 cargo test -p tectora-core --test schema`.

mod support;

use std::path::PathBuf;

#[test]
fn committed_schema_matches_the_model() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/tectora.schema.json");
    let text = serde_json::to_string_pretty(&tectora_core::model::json_schema()).unwrap() + "\n";
    if std::env::var_os("TECTORA_WRITE_SCHEMA").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == text,
        "docs/tectora.schema.json is out of date; run TECTORA_WRITE_SCHEMA=1 cargo test -p tectora-core --test schema"
    );
}

#[test]
fn examples_validate_against_the_schema() {
    // The schema accepts what the model writes: every required key is there.
    let schema = tectora_core::model::json_schema();
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for ex in tectora_core::examples::EXAMPLES {
        let v = serde_json::to_value(ex.project()).unwrap();
        for key in &required {
            assert!(v.get(*key).is_some(), "{} lacks {key}", ex.id);
        }
    }
}

// ---- format versions (ARCH-003, TEST-011) -------------------------------

use serde_json::{Value, json};
use tectora_core::model::{MAX_EXTRA_BYTES, Project, SCHEMA_VERSION};
use tectora_core::store::Store;

/// Drops the `description` texts: only names and types make a format.
fn strip_docs(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("description");
            m.values_mut().for_each(strip_docs);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_docs),
        _ => {}
    }
}

/// FNV-1a, enough to notice a changed format.
fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

#[test]
fn every_model_change_has_a_format_version() {
    // A field added without raising SCHEMA_VERSION is dropped silently by the
    // release before it (ARCH-003). Each version's format is recorded in
    // `tests/fixtures/schema_versions.json`; change the model, raise the
    // version, add the new hash there (the failure prints it).
    let mut schema = tectora_core::model::json_schema();
    strip_docs(&mut schema);
    let hash = fnv(&schema.to_string());
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/schema_versions.json");
    let recorded: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let key = SCHEMA_VERSION.to_string();
    assert_eq!(
        recorded[&key].as_str(),
        Some(hash.as_str()),
        "the model changed without a new format version: raise SCHEMA_VERSION in model/mod.rs \
         (with a migration if needed) and record \"{key}\": \"{hash}\" in tests/fixtures/schema_versions.json"
    );
}

fn gable() -> Project {
    tectora_core::examples::find("gable").unwrap().project()
}

#[test]
fn unknown_top_level_keys_survive_load_and_save() {
    let mut v = serde_json::to_value(gable()).unwrap();
    v["future_field"] = json!({"a": [1, 2.5, "x"], "b": null});
    v["another"] = json!("kept");
    let p = Project::from_json(&v.to_string()).unwrap();
    assert_eq!(p.extra.len(), 2);
    let back: Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    assert_eq!(back["future_field"], v["future_field"]);
    assert_eq!(back["another"], v["another"]);
    // Through the store, which is how the app and the MCP server save.
    let dir = std::env::temp_dir().join(format!(
        "tectora-schema-test-{}-{}",
        std::process::id(),
        support::run_name()
    ));
    let store = Store::new(dir).unwrap();
    let id = store.save(None, &p).unwrap();
    assert_eq!(store.load(&id).unwrap().extra, p.extra);
}

#[test]
fn unknown_keys_are_bounded_and_never_reach_the_calculation() {
    let mut p = gable();
    assert!(p.check_limits().is_ok());
    p.extra
        .insert("big".into(), Value::String("x".repeat(MAX_EXTRA_BYTES + 1)));
    assert_eq!(p.check_input().unwrap_err().code, "too_many");
    p.extra.clear();
    // A big number in a key another tool added is metadata, not geometry:
    // it opens and calculates (Jakub's decision 2026-11-23, HUNT-901).
    p.extra.insert("huge".into(), json!(1e300));
    assert!(p.check_input().is_ok());
    // The roof does not depend on them.
    p.extra.clear();
    let area = tectora_core::quantities::roof_totals(&p).roof_area;
    p.extra.insert("note".into(), json!({"x": 1}));
    assert_eq!(tectora_core::quantities::roof_totals(&p).roof_area, area);
}

#[test]
fn an_older_format_migrates_and_a_newer_one_is_refused() {
    let mut v = serde_json::to_value(gable()).unwrap();
    for old in [1u32, 2] {
        v["schema_version"] = old.into();
        let p = Project::from_json(&v.to_string()).unwrap();
        assert_eq!(p.schema_version, SCHEMA_VERSION);
    }
    v["schema_version"] = (SCHEMA_VERSION + 1).into();
    let err = Project::from_json(&v.to_string()).unwrap_err().to_string();
    assert!(err.contains("newer"), "{err}");
    // And in a library the file is refused as `newer_format`, not dropped.
    let dir = std::env::temp_dir().join(format!(
        "tectora-schema-newer-{}-{}",
        std::process::id(),
        support::run_name()
    ));
    let store = Store::new(dir.clone()).unwrap();
    std::fs::write(dir.join("later.tectora"), v.to_string()).unwrap();
    assert_eq!(store.load("later").unwrap_err().code(), "newer_format");
    // TEST-306 R7: the newer version written as a float is refused by the
    // store as well, and a save leaves the file as it is.
    let text = v.to_string().replace(
        &format!("\"schema_version\":{}", SCHEMA_VERSION + 1),
        &format!("\"schema_version\":{}.0", SCHEMA_VERSION + 1),
    );
    assert!(text.contains(".0"), "{text}");
    std::fs::write(dir.join("float.tectora"), &text).unwrap();
    assert_eq!(store.load("float").unwrap_err().code(), "newer_format");
    let e = store.save(Some("float".into()), &gable()).unwrap_err();
    assert_eq!(e.code(), "newer_format");
    assert_eq!(
        std::fs::read_to_string(dir.join("float.tectora")).unwrap(),
        text
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_schema_version_that_is_not_a_whole_number_is_refused() {
    // Round-1 TEST-008: a damaged version must not open as format 1, or a
    // newer file whose version is no integer slips past `newer_format`.
    let mut v = serde_json::to_value(gable()).unwrap();
    let bad: [Value; 5] = [
        "99".into(),
        "1".into(),
        99.5.into(),
        (-1).into(),
        serde_json::from_str("18446744073709551617").unwrap(),
    ];
    for version in bad {
        v["schema_version"] = version.clone();
        assert!(
            Project::from_json(&v.to_string()).is_err(),
            "schema_version {version} opened"
        );
    }
    // A file without the field is a format-1 file and still opens.
    v.as_object_mut().unwrap().remove("schema_version");
    let p = Project::from_json(&v.to_string()).unwrap();
    assert_eq!(p.schema_version, SCHEMA_VERSION);
}

#[test]
fn files_saved_by_older_releases_open_resave_and_calculate() {
    // TEST-011: the committed files of format 1 and 2 as older releases
    // wrote them (no `height`, `roof_openings`, `manual_faces`) go through
    // the store's load, which migrates them.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/check");
    let dir = std::env::temp_dir().join(format!(
        "tectora-schema-old-{}-{}",
        std::process::id(),
        support::run_name()
    ));
    let store = Store::new(dir.clone()).unwrap();
    let mut seen = [0usize; 2];
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let raw: Value = serde_json::from_str(&text).unwrap();
        let version = raw["schema_version"].as_u64().unwrap();
        seen[usize::from(version == 2)] += 1;
        assert!(version < u64::from(SCHEMA_VERSION), "{path:?}");
        let id = path.file_stem().unwrap().to_string_lossy().to_string();
        std::fs::write(dir.join(format!("{id}.tectora")), &text).unwrap();
        let loaded = store.load(&id).unwrap();
        assert_eq!(loaded.schema_version, SCHEMA_VERSION, "{id}");
        // Same roof as when the file is read without migrating.
        let unmigrated: Project = serde_json::from_value(raw).unwrap();
        let area = |p: &Project| tectora_core::quantities::roof_totals(p).roof_area;
        assert_eq!(area(&loaded), area(&unmigrated), "{id}");
        // It saves in the current format and opens again.
        store.save(Some(id.clone()), &loaded).unwrap();
        assert_eq!(store.load(&id).unwrap(), loaded);
    }
    assert!(seen[0] > 0, "a version 1 fixture");
}

#[test]
fn a_project_made_at_an_older_version_is_written_in_the_current_one() {
    // The editor creates new projects stamped with an old version; the file
    // must still say the current one, or older releases would open it.
    let mut p = gable();
    p.schema_version = 1;
    let v: Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    assert_eq!(v["schema_version"], SCHEMA_VERSION);
}

// ---- format version 5: the job's evidence (plan roof-check, AC 7) -------

#[test]
fn the_roof_check_evidence_is_format_version_5() {
    assert_eq!(
        SCHEMA_VERSION, 7,
        "evidence is added with format version 5, the covering of hand-drawn items with 6, \
         `roof_continues` on a wall with 7"
    );
    let schema = tectora_core::model::json_schema();
    assert!(
        schema["properties"].get("evidence").is_some(),
        "the schema names `evidence`"
    );
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        !required.contains(&"evidence"),
        "a job without evidence stays valid"
    );
}

#[test]
fn a_version_4_file_opens_and_saves_as_the_current_version() {
    let mut v = serde_json::to_value(gable()).unwrap();
    v["schema_version"] = 4.into();
    let p = Project::from_json(&v.to_string()).unwrap();
    assert_eq!(p.schema_version, SCHEMA_VERSION);
    assert!(p.extra.is_empty(), "{:?}", p.extra.keys());
    let dir = std::env::temp_dir().join(format!(
        "tectora-schema-v4-{}-{}",
        std::process::id(),
        support::run_name()
    ));
    let store = Store::new(dir.clone()).unwrap();
    std::fs::write(dir.join("old.tectora"), v.to_string()).unwrap();
    let loaded = store.load("old").unwrap();
    store.save(Some("old".into()), &loaded).unwrap();
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("old.tectora")).unwrap()).unwrap();
    assert_eq!(saved["schema_version"], SCHEMA_VERSION);
    assert!(saved.get("evidence").is_none(), "no evidence invented");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `DATA-009`: the open map of further figures belongs to format 6.
#[test]
fn the_stored_results_figures_are_in_format_6() {
    let schema = tectora_core::model::json_schema();
    let result = &schema["$defs"]["ResultSnapshot"];
    assert!(result["properties"]["figures"].is_object(), "{result}");
    let required = result["required"].as_array().unwrap();
    assert!(!required.contains(&json!("figures")));
}

/// A job the released 0.15.1 wrote (format 5: a metal slope, a hand-drawn
/// face and line, an offer's figures) opens with the roof and the offer it
/// had, and nothing is told as changed since.
#[test]
fn a_job_saved_by_0_15_1_opens_and_is_saved_in_the_current_format() {
    let text = include_str!("../../../tests/fixtures/formats/5_from_0.15.1.tectora");
    let file: Value = serde_json::from_str(text).unwrap();
    assert_eq!(file["schema_version"], 5);
    let p = Project::from_json(text).unwrap();
    let status = tectora_core::snapshot::status(&p).unwrap();
    assert_eq!(status.differences, []);
    let area = tectora_core::quantities::roof_totals(&p).roof_area;
    assert!((area - file["result_snapshot"]["roof_area"].as_f64().unwrap()).abs() < 0.005);
    // The fingerprint 0.15.1 recorded for it still names it.
    assert_eq!(tectora_core::snapshot::input_digest(&p), "cdcd54276a221943");
    let mut want = file.clone();
    want["schema_version"] = 7.into();
    let saved: Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    assert_eq!(saved, want);
}

// ---- format version 7: a wall where the roof continues (PROD-013) --------

/// The gable example with the flag `value` on its east gable, as a file.
fn continuing(value: Value) -> Value {
    let mut v = serde_json::to_value(gable()).unwrap();
    assert!(gable().parts[0].edges[1].is_gable());
    v["parts"][0]["edges"][1]["roof_continues"] = value;
    v
}

/// A job 1.0.0 wrote (format 6: a clad gable, two coverings, hand-drawn
/// items of a covering, an offer with its figures) opens with the roof and
/// the offer it had, and is saved as format 7 with nothing else changed.
#[test]
fn a_job_saved_by_1_0_0_opens_and_is_saved_as_format_7() {
    let text = include_str!("../../../tests/fixtures/formats/6_from_1.0.0.tectora");
    let file: Value = serde_json::from_str(text).unwrap();
    assert_eq!(file["schema_version"], 6);
    let p = Project::from_json(text).unwrap();
    assert_eq!(tectora_core::snapshot::status(&p).unwrap().differences, []);
    assert_eq!(tectora_core::snapshot::input_digest(&p), "ed1cf4f368795ee2");
    let mut want = file;
    want["schema_version"] = 7.into();
    let saved: Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    assert_eq!(saved, want);
}

#[test]
fn a_wall_where_the_roof_continues_is_in_format_7() {
    assert_eq!(SCHEMA_VERSION, 7);
    let schema = tectora_core::model::json_schema();
    let wall = &schema["$defs"]["EdgeDef"];
    assert_eq!(
        wall["properties"]["roof_continues"]["type"], "boolean",
        "the schema names `roof_continues`"
    );
    let required = wall["required"].as_array().unwrap();
    assert!(!required.contains(&json!("roof_continues")));
    let versions: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/schema_versions.json")).unwrap();
    assert!(versions["7"].is_string(), "{versions}");
    assert_eq!(versions["6"], "21870948f15952c4", "an older entry stays");

    // It comes back from a file as it was, false is not written, and
    // anything but true or false refuses the file.
    let p = Project::from_json(&continuing(true.into()).to_string()).unwrap();
    let saved: Value = serde_json::from_str(&p.to_json().unwrap()).unwrap();
    assert_eq!(saved, {
        let mut v = continuing(true.into());
        v["schema_version"] = 7.into();
        v
    });
    assert_eq!(Project::from_json(&saved.to_string()).unwrap(), p);
    assert_ne!(p, gable());
    let none = Project::from_json(&continuing(false.into()).to_string()).unwrap();
    assert_eq!(none.to_json().unwrap(), gable().to_json().unwrap());
    for bad in [json!("yes"), json!(1), Value::Null] {
        let text = continuing(bad.clone()).to_string();
        assert!(Project::from_json(&text).is_err(), "{bad} was read");
    }

    // The next format is refused.
    let mut next = continuing(true.into());
    next["schema_version"] = 8.into();
    let e = Project::from_json(&next.to_string()).unwrap_err();
    assert!(e.to_string().contains("newer"), "{e}");

    // It is roof input: the fingerprint of the design tells it, and stays
    // what older releases recorded for a job without it.
    use tectora_core::snapshot::input_digest;
    assert_eq!(input_digest(&gable()), "465ee8156fd10a12");
    assert_eq!(input_digest(&none), "465ee8156fd10a12");
    assert_ne!(input_digest(&p), "465ee8156fd10a12");
}
