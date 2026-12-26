//! The figures of the port of DACAD's core, frozen in
//! `tests/fixtures/port_frozen` before it left the repository (MODEL-016,
//! ADR-0015): its area and line totals on the random plain roofs, and what it
//! said about the jobs of the other fixtures. The files are records of
//! another program: nothing in the repository can write them, and they are
//! never regenerated from the core under test.

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::{Value, json};
use support::generate_project;
use support::plain_roofs::plain_roofs;
use tectora_core::Project;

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

/// Buildings of the fixtures the port gave a roof and the core refuses.
const REFUSED: [(&str, usize); 0] = [];

/// MODEL-016: every building of the fixtures the port gave a roof has one,
/// except those listed above.
#[test]
fn every_fixture_building_the_port_roofed_has_a_roof() {
    let file = frozen(FIXTURE_NOTICES);
    let stored = file["jobs"].as_array().expect("jobs");
    let jobs: Vec<(String, Project)> = fixture_jobs::known_jobs()
        .into_iter()
        .filter(|(name, _)| !name.starts_with("edit/"))
        .collect();
    assert_eq!(stored.len(), jobs.len());
    let mut errors = Vec::new();
    for ((name, p), port) in jobs.iter().zip(stored) {
        assert_eq!(port["job"], json!(name));
        let own = generate_project(p);
        let theirs = port["buildings"].as_array().expect("buildings");
        assert_eq!(own.len(), theirs.len(), "{name}");
        for (k, (g, t)) in own.iter().zip(theirs).enumerate() {
            let listed = REFUSED.contains(&(name.as_str(), k));
            if t["error"].is_null() && g.error.is_some() != listed {
                errors.push(format!("{name} building {k}: {:?}", g.error));
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
