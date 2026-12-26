//! The jobs of `tests/fixtures`: the cases of `dacad_cases` and its
//! sibling folders (DACAD's own results for walls drawn in DACAD) read as
//! the V1 importer would turn them into a project, shared by the DACAD
//! parity suite, and every job the repository knows ([`known_jobs`]) for
//! the suites that run them through the consumers (`own_consumers.rs`,
//! the MCP's `own_consumers.rs`).

#![allow(dead_code)]

use std::path::PathBuf;

use serde_json::Value;
use tectora_core::geom::Point2;
use tectora_core::model::GABLE_PITCH_DEG;
use tectora_core::walls::{PlanWall, WallList};
use tectora_core::{Chimney, HalfHip, PitchBreak, Project, RoofWindow};

/// The cases of `tests/fixtures/<sub>`, by name.
pub fn fixtures_in(sub: &str) -> Vec<(String, Value)> {
    read_fixtures(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(sub),
    )
}

pub fn read_fixtures(dir: &std::path::Path) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = std::fs::read_dir(dir)
        .expect("fixture dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            (name, v)
        })
        // A capture folder may hold other files, such as a run's status.
        .filter(|(_, v)| v["input"]["walls"].is_array())
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn pt(v: &Value) -> Point2 {
    Point2::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap())
}

/// One wall with its stacked DACAD definitions, as the V1 importer reads
/// it: a gable followed by a sloped definition is a Krüppelwalm, further
/// definitions are pitch breaks.
fn wall(id: usize, w: &Value) -> PlanWall {
    let defs = w["definitions"].as_array().unwrap();
    let d0 = &defs[0];
    let pitch_deg = d0["pitch_deg"].as_f64().unwrap();
    let stacked = |d: &Value| PitchBreak {
        height: d["eave_height_m"].as_f64().unwrap(),
        pitch_deg: d["pitch_deg"].as_f64().unwrap(),
    };
    let mut rest = defs[1..].iter();
    let half_hip = if (pitch_deg - 90.0).abs() <= 90.0 - GABLE_PITCH_DEG {
        rest.next().map(|d| {
            let b = stacked(d);
            HalfHip {
                height: b.height,
                pitch_deg: b.pitch_deg,
            }
        })
    } else {
        None
    };
    let (start, end) = (pt(&w["start"]), pt(&w["end"]));
    let length = start.distance(end);
    // The direction as DACAD stored it (e.g. 270 rather than -90), which
    // it writes into the RD2.
    let stored = w["direction_deg"].as_f64();
    let angle_rad = if length > 1e-6 {
        let a = (end.y - start.y).atan2(end.x - start.x);
        stored
            .map(f64::to_radians)
            .filter(|s| {
                ((s - a).rem_euclid(std::f64::consts::TAU) + 1e-4) % std::f64::consts::TAU < 2e-4
            })
            .unwrap_or(a)
    } else {
        stored.unwrap_or(0.0).to_radians()
    };
    PlanWall {
        id: id as u16 + 1,
        group: d0["roof_no"].as_u64().unwrap_or(1) as u16,
        start,
        length,
        stored_length: length as f32 as f64,
        angle_rad,
        eave_height: d0["eave_height_m"].as_f64().unwrap(),
        overhang: d0["overhang_m"].as_f64().unwrap(),
        pitch_deg,
        priority: u8::from(d0["priority"].as_f64().unwrap_or(0.0) > 0.5),
        half_hip,
        breaks: rest.map(stacked).collect(),
        clad: pitch_deg >= GABLE_PITCH_DEG && d0["material"].as_u64().unwrap_or(0) != 0,
        material: tectora_core::model::DEFAULT_MATERIAL,
    }
}

/// The case as the V1 importer would turn it into a project: closed wall
/// loops become roof parts, open chains dormers.
pub fn project(name: &str, case: &Value) -> Project {
    let input = &case["input"];
    let mut file = WallList::default();
    for (i, w) in input["walls"].as_array().unwrap().iter().enumerate() {
        file.walls.push(wall(i, w));
    }
    for w in input["windows"].as_array().into_iter().flatten() {
        file.windows.push(RoofWindow {
            x: w["x"].as_f64().unwrap(),
            y: w["y"].as_f64().unwrap(),
            width: w["width"].as_f64().unwrap(),
            height: w["height"].as_f64().unwrap(),
        });
    }
    for c in input["chimneys"].as_array().into_iter().flatten() {
        file.chimneys.push(Chimney {
            corners: c["corners"].as_array().unwrap().iter().map(pt).collect(),
            height: c["height_m"].as_f64().unwrap_or(0.0),
        });
    }
    // In V1 files the roof record names a dormer's host wall; the V2
    // export's record means something else.
    if case["input_format"]
        .as_str()
        .is_some_and(|f| f.contains("V1"))
    {
        for (r, roof) in input["roofs"].as_object().into_iter().flatten() {
            let host = roof["kind"].as_u64().unwrap_or(0) as u16;
            file.roofs.push((r.parse().unwrap_or(0), host));
        }
    }
    file.to_project(name)
}

/// Every job the repository knows besides `own_jobs`, by name: the DACAD
/// cases of `tests/fixtures/dacad_cases` and `multiroof` (read as the
/// importer reads them), the plausibility check's jobs of
/// `tests/fixtures/check` and the job files of `tests/fixtures/edit`.
pub fn known_jobs() -> Vec<(String, Project)> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut out = Vec::new();
    for sub in ["dacad_cases", "multiroof"] {
        for (name, case) in fixtures_in(sub) {
            let p = project(&name, &case);
            out.push((format!("{sub}/{name}"), p));
        }
    }
    for sub in ["check", "edit"] {
        let mut files: Vec<_> = std::fs::read_dir(root.join(sub))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json" || x == "tectora"))
            .collect();
        files.sort();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if let Ok(p) = Project::from_json(&text) {
                out.push((format!("{sub}/{name}"), p));
            }
        }
    }
    // The outlines the editor's parity cases start from.
    let parity: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("edit/parity.json")).unwrap())
            .unwrap();
    for (name, edges) in parity["outlines"].as_object().unwrap() {
        let mut p = Project::new(name);
        p.parts.push(tectora_core::RoofPart::new(
            name.clone(),
            serde_json::from_value(edges.clone()).unwrap(),
        ));
        out.push((format!("edit/parity.json/{name}"), p));
    }
    out
}
