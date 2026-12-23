//! The port's figures, frozen in `tests/fixtures/port_frozen` before the
//! port leaves the repository (MODEL-016): its area and line totals on the
//! random plain roofs, and what it said about the jobs of the other
//! fixtures. The files are records of another program, never of the own
//! core: `TECTORA_WRITE_PORT_FROZEN=1 cargo test -p tectora-core --test
//! port_frozen` writes them only while the port runs, and that half of this
//! file goes with it.

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::{Value, json};
use support::plain_roofs::plain_roofs;
use support::{Roof, by_engine, calc};
use tectora_core::Project;
use tectora_core::calc::Engine;

const PLAIN_ROOFS: &str = "plain_roofs.json";
const FIXTURE_NOTICES: &str = "fixture_notices.json";

fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/port_frozen")
        .join(name)
}

fn frozen(name: &str) -> Value {
    let text = std::fs::read_to_string(path(name)).expect("the frozen file");
    serde_json::from_str(&text).expect("JSON")
}

// ------------------------------------------------- the own core against it

/// The figures in which the own core differs from the frozen `port` on `p`
/// by more than 2 cm (the port merges points that close, DEV-005).
fn against_the_frozen(p: &Project, port: &Value) -> Result<Vec<String>, String> {
    if !port["error"].is_null() {
        return Err(format!("the port stopped: {}", port["error"]));
    }
    let own = tectora_core::own::generate_project(p).map_err(|e| e.to_string())?;
    let mut ours: BTreeMap<&str, f64> = BTreeMap::new();
    for l in own.iter().flat_map(|g| &g.lines) {
        *ours.entry(l.dacad_code()).or_default() += l.length();
    }
    let theirs: BTreeMap<&str, f64> = port["lines"]
        .as_object()
        .expect("lines")
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_f64().expect("a length")))
        .collect();
    let codes: BTreeSet<&str> = ours.keys().chain(theirs.keys()).copied().collect();
    let mut out = Vec::new();
    for code in codes {
        let of = |m: &BTreeMap<&str, f64>| m.get(code).copied().unwrap_or(0.0);
        let (a, b) = (of(&ours), of(&theirs));
        if (a - b).abs() > 0.02 {
            out.push(format!("{code} {a:.3}/{b:.3}"));
        }
    }
    let area: f64 = own.iter().flat_map(|g| &g.faces).map(|f| f.area).sum();
    let want = port["area"].as_f64().expect("an area");
    if (area - want).abs() > 0.02 {
        out.push(format!("area {area:.3}/{want:.3}"));
    }
    Ok(out)
}

/// Roofs on which the two differ, by their number. Both are the port's: it
/// merges heights within 1 cm and points within 2 cm (DEV-005).
const PORT_DIFFERS: [(usize, &str); 2] = [
    (
        431,
        "a break 3 mm under the ridge: the port merges the two levels, loses the ridge and one break and books 93.55 m² for 67.31",
    ),
    (
        564,
        "a ridge 2 cm long: the port merges its ends into one point",
    ),
];

/// MODEL-016: on 600 random plain roofs the own core gives the line totals
/// and the area the port gave to 2 cm, except on the roofs listed above.
#[test]
fn own_core_agrees_with_the_frozen_figures_on_random_plain_roofs() {
    let file = frozen(PLAIN_ROOFS);
    let stored = file["roofs"].as_array().expect("roofs");
    let roofs = plain_roofs();
    assert_eq!(stored.len(), roofs.len());
    let mut errors = Vec::new();
    for (i, ((class, p), port)) in roofs.iter().zip(stored).enumerate() {
        assert_eq!((&port["n"], &port["class"]), (&json!(i), &json!(class)));
        let listed = PORT_DIFFERS.iter().any(|d| d.0 == i);
        match against_the_frozen(p, port) {
            Ok(d) if d.is_empty() && listed => {
                errors.push(format!("{class} {i}: listed and no longer differs"));
            }
            Ok(d) if !d.is_empty() && !listed => {
                errors.push(format!("{class} {i}: {}", d.join("; ")));
            }
            Ok(_) => {}
            Err(e) => errors.push(format!("{class} {i}: {e}")),
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

// ------------------------------- the port against it, until the port goes

/// The jobs of the fixtures whose notices are frozen, by name.
fn fixture_jobs() -> Vec<(String, Project)> {
    fixture_jobs::known_jobs()
        .into_iter()
        .filter(|(name, _)| !name.starts_with("edit/"))
        .collect()
}

fn by_the_port(p: &Project) -> Roof {
    let mut out = None;
    by_engine(Engine::Port, || out = Some(calc(p)));
    out.expect("calculated")
}

/// The kind of the first error of a roof, as the MCP names it.
fn error_kind(roof: &Roof) -> Option<Value> {
    let error = roof.geos.iter().find_map(|g| g.error.as_ref())?;
    Some(json!(error.kind))
}

/// One roof's record: its figures, or why the port stops.
fn figures(n: usize, class: &str, p: &Project) -> Value {
    let roof = by_the_port(p);
    match error_kind(&roof) {
        Some(kind) => json!({ "n": n, "class": class, "error": kind }),
        None => json!({ "n": n, "class": class, "area": roof.area, "lines": roof.lines }),
    }
}

/// One job's record: per building the kinds of its warnings in their order
/// and of its error.
fn notices(name: &str, p: &Project) -> Value {
    let roof = by_the_port(p);
    let buildings: Vec<Value> = roof
        .geos
        .iter()
        .map(|g| {
            json!({
                "warnings": g.warnings.iter().map(|w| w.kind).collect::<Vec<_>>(),
                "error": g.error.as_ref().map(|e| e.kind),
            })
        })
        .collect();
    json!({ "job": name, "buildings": buildings })
}

/// The file with one record per line.
fn text(comment: &str, key: &str, records: &[Value]) -> String {
    let lines: Vec<String> = records.iter().map(|r| format!("    {r}")).collect();
    format!(
        "{{\n  \"_comment\": {},\n  \"{key}\": [\n{}\n  ]\n}}\n",
        json!(comment),
        lines.join(",\n")
    )
}

/// Whether two records are the same but for the last digits of a figure,
/// which another platform's `sin` and `cos` may give otherwise.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-4
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, x)| y.get(k).is_some_and(|y| same(x, y)))
        }
        _ => a == b,
    }
}

/// Holds the records of `name` to the port's, or writes them.
fn hold(name: &str, comment: &str, key: &str, records: &[Value]) {
    if std::env::var_os("TECTORA_WRITE_PORT_FROZEN").is_some() {
        std::fs::create_dir_all(path("")).expect("the folder");
        std::fs::write(path(name), text(comment, key, records)).expect("written");
    }
    let file = frozen(name);
    let stored = file[key].as_array().expect("records");
    assert_eq!(stored.len(), records.len(), "{name}");
    for (s, r) in stored.iter().zip(records) {
        assert!(same(s, r), "{name}: frozen {s}\n the port gives {r}");
    }
}

#[test]
fn the_frozen_plain_roofs_are_the_ports() {
    let records: Vec<Value> = plain_roofs()
        .iter()
        .enumerate()
        .map(|(n, (class, p))| figures(n, class, p))
        .collect();
    hold(
        PLAIN_ROOFS,
        "The roof area and the line totals by code the port path gave, frozen before its removal, for the random plain roofs of crates/tectora-core/tests/support/plain_roofs.rs, or the kind of the error it stopped with (MODEL-016). Never regenerate it from the own core.",
        "roofs",
        &records,
    );
}

#[test]
fn the_frozen_notices_of_the_fixtures_are_the_ports() {
    let records: Vec<Value> = fixture_jobs().iter().map(|(n, p)| notices(n, p)).collect();
    hold(
        FIXTURE_NOTICES,
        "The kinds of the warnings and of the error the port path gave, frozen before its removal, per building for the jobs of tests/fixtures/dacad_cases, multiroof and check (MODEL-016). A record of what it said, not what is right. Never regenerate it from the own core.",
        "jobs",
        &records,
    );
}
