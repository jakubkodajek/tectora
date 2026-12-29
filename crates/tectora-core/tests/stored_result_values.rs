//! `INP-003` for the stored result and its time: only its counts are
//! limited. A figure, a line code, an engine version or a time that cannot
//! be a real one never stops a job from opening or calculating; such a
//! result is left out with the warning `result_dropped` (issue #108).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::commands;
use tectora_core::snapshot::{self, MAX_STORED_CODES, MAX_STORED_FIGURES, MAX_TAKEN_MS};
use tectora_core::store::Store;

fn temp_store(name: &str) -> Store {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-stored-result-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    Store::new(dir).unwrap()
}

/// The gable example with a sound stored result, as its file holds it.
fn job() -> Value {
    let mut p = tectora_core::examples::find("gable").unwrap().project();
    let mut s = snapshot::take(&p);
    s.taken_ms = 1_700_000_000_000;
    p.result_snapshot = Some(s);
    serde_json::to_value(&p).unwrap()
}

/// The job with `value` at `key` of its stored result.
fn with(key: &str, value: Value) -> Value {
    let mut v = job();
    v["result_snapshot"][key] = value;
    v
}

/// Opens the job from the library, says it left the result out, and gives
/// the roof of the job without it.
fn opens_without_its_result(what: &str, file: &Value) {
    let store = temp_store("values");
    std::fs::write(store.dir.join("j.tectora"), file.to_string()).unwrap();
    let p = store.load("j").unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(p.result_snapshot, None, "{what}");
    let codes: Vec<_> = store
        .load_warnings("j")
        .unwrap()
        .iter()
        .map(|w| w.code)
        .collect();
    assert_eq!(codes, ["result_dropped"], "{what}");
    // Read without the library (the CLI): the roof is the same one.
    let raw = Project::from_json(&file.to_string()).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(raw.check_input(), Ok(()), "{what}");
    let mut sound = Project::from_json(&job().to_string()).unwrap();
    sound.result_snapshot = None;
    let totals = |p: &Project| commands::calc(p).unwrap()["totals"].clone();
    assert!(
        totals(&sound)["roof_area"].as_f64().unwrap() > 0.0,
        "{what}"
    );
    assert_eq!(totals(&raw), totals(&sound), "{what}");
    assert_eq!(totals(&p), totals(&sound), "{what}");
    // The next save writes the job without it: nothing more to say.
    store.save(Some("j".into()), &p).unwrap();
    assert!(store.load_warnings("j").unwrap().is_empty(), "{what}");
    let _ = std::fs::remove_dir_all(&store.dir);
}

#[test]
fn a_stored_result_with_an_impossible_value_is_left_out_and_the_job_opens() {
    for (key, value) in [
        ("roof_area", json!(1e10)),
        ("roof_area", json!(-1e308)),
        // What a writer in Rust or JavaScript makes of NaN and infinity.
        ("roof_area", Value::Null),
        ("ridge_height", json!(1e300)),
        ("ridge_height", Value::Null),
        ("lines_by_code", json!({ "T": 1e12 })),
        ("lines_by_code", json!({ "T": null })),
        ("lines_by_code", json!({ "no code": 1.0 })),
        ("lines_by_code", json!({ "": 1.0 })),
        ("area_by_material", json!([{ "material": 1, "area": 1e10 }])),
        ("area_by_material", json!([{ "material": 1, "area": null }])),
        (
            "area_by_material",
            json!([{ "material": 300, "area": 1.0 }]),
        ),
        ("area_by_material", json!([{ "material": -1, "area": 1.0 }])),
        ("figures", json!({ "covering:1:line:T": null })),
        ("figures", json!({ "covering:1:line:T": 1e10 })),
        ("figures", json!({ "no key": 1.0 })),
        ("figures", json!({ "1:line:T": 1.0 })),
        ("engine_version", json!("0.9\n0")),
        ("engine_version", json!("9".repeat(20_000))),
    ] {
        let shown: String = value.to_string().chars().take(40).collect();
        opens_without_its_result(&format!("{key} = {shown}"), &with(key, value));
    }
}

#[test]
fn a_stored_result_with_an_impossible_time_never_stops_the_job() {
    for time in [
        json!(MAX_TAKEN_MS + 1),
        json!(u64::MAX),
        json!(1e300),
        json!(-1),
        json!(0.5),
        Value::Null,
    ] {
        opens_without_its_result(&format!("taken_ms = {time}"), &with("taken_ms", time));
    }
}

#[test]
fn a_stored_result_that_is_only_old_or_differs_stays() {
    for (key, value) in [
        ("engine_version", json!("0.0.1")),
        ("taken_ms", json!(0)),
        ("taken_ms", json!(MAX_TAKEN_MS)),
        ("roof_area", json!(99.5)),
        // Below zero is odd, not impossible: such a job stays as it is.
        ("roof_area", json!(-3.0)),
        ("roof_area", json!(1e9)),
        ("lines_by_code", json!({})),
    ] {
        let store = temp_store("stays");
        let file = with(key, value);
        std::fs::write(store.dir.join("j.tectora"), file.to_string()).unwrap();
        let p = store.load("j").unwrap();
        assert_eq!(
            serde_json::to_value(&p.result_snapshot).unwrap(),
            file["result_snapshot"],
            "{key}"
        );
        assert!(store.load_warnings("j").unwrap().is_empty(), "{key}");
        let _ = std::fs::remove_dir_all(&store.dir);
    }
}

/// Values that only a program can hold, not a file: nothing panics and the
/// roof is calculated.
#[test]
fn figures_that_are_not_finite_numbers_do_not_stop_the_calculation() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut p = Project::from_json(&job().to_string()).unwrap();
        let s = p.result_snapshot.as_mut().unwrap();
        s.roof_area = bad;
        s.lines_by_code.insert("T".into(), bad);
        assert_eq!(p.check_input(), Ok(()), "{bad}");
        assert!(commands::calc(&p).is_ok(), "{bad}");
        assert!(snapshot::drop_impossible(&mut p).is_some(), "{bad}");
        assert_eq!(p.result_snapshot, None, "{bad}");
    }
}

/// The counts stay limited (ARCH-303), whatever the values are.
#[test]
fn a_stored_result_over_its_counts_still_refuses_the_job() {
    let codes: serde_json::Map<String, Value> = (0..=MAX_STORED_CODES)
        .map(|i| (format!("C{i}"), json!(1e10)))
        .collect();
    let materials = vec![json!({ "material": 0, "area": 1e10 }); 257];
    let figures: serde_json::Map<String, Value> = (0..=MAX_STORED_FIGURES)
        .map(|i| (format!("covering:1:line:{i}"), Value::Null))
        .collect();
    for (key, value) in [
        ("lines_by_code", Value::Object(codes)),
        // One code that alone is longer than all the codes may be together.
        ("lines_by_code", json!({ "T".repeat(5000): 1.0 })),
        ("area_by_material", Value::Array(materials)),
        ("figures", Value::Object(figures)),
    ] {
        let store = temp_store("counts");
        let file = with(key, value).to_string();
        std::fs::write(store.dir.join("j.tectora"), &file).unwrap();
        assert_eq!(store.load("j").unwrap_err().code(), "unreadable", "{key}");
        let e = Project::from_json(&file)
            .unwrap()
            .check_input()
            .unwrap_err();
        assert_eq!(e.code, "too_many", "{key}");
        let _ = std::fs::remove_dir_all(&store.dir);
    }
}

/// `INP-003`: a value of another JSON type than the field's is no figure but
/// a damaged file, as anywhere else in the job, and so is a number beyond
/// what a 64-bit float holds: the file does not open.
#[test]
fn a_stored_result_with_a_value_of_another_type_is_a_damaged_file() {
    let good = job().to_string();
    assert!(Project::from_json(&good).is_ok());
    for (key, value) in [
        ("roof_area", r#""12""#),
        ("roof_area", "{}"),
        ("roof_area", "1e400"),
        ("taken_ms", r#""12""#),
        ("lines_by_code", r#"{"T":"12"}"#),
        ("figures", r#"{"covering:1:line:T":"12"}"#),
        ("figures", r#"{"covering:1:line:T":{}}"#),
        ("figures", r#"{"covering:1:line:T":1e400}"#),
    ] {
        let store = temp_store("types");
        let file = with(key, json!("PLACE")).to_string();
        let file = file.replacen(r#""PLACE""#, value, 1);
        std::fs::write(store.dir.join("j.tectora"), &file).unwrap();
        let e = store.load("j").unwrap_err();
        assert_eq!(e.code(), "unreadable", "{key} = {value}: {e}");
        let _ = std::fs::remove_dir_all(&store.dir);
    }
}
