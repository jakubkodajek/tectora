//! A roof of Tectora's own core shows the same figures in every consumer
//! of the result (plan `own-core-switch`, gate G3; `MODEL-025`): the
//! calculation itself, the report the app's Results tab reads (`calc`,
//! the Tauri command and the browser preview's bridge), the stored result
//! of the job, the 3D geometry, the step-by-step breakdown ("Postup"),
//! the quantities and their split by material and pitch, the line details
//! and the roof check. Each job of `support/own_jobs.rs` is calculated by
//! `Engine::Own` once and every consumer is read from that result and,
//! through `calc::with_engine`, from its own calculation; nothing is
//! expected from outside, the consumers are compared with each other.
//!
//! Totals compared with each other agree to 1e-9 relative; where a
//! consumer rounds by its documented rule (line totals to centimetres,
//! `quantities::dacad_line_totals_of`; the stored result to centimetres,
//! `snapshot::take_of`; area per pitch to centimetres), the test applies
//! that rounding to the exact figure and compares to 1e-9.

#[path = "support/own_jobs.rs"]
mod own_jobs;

use std::collections::BTreeMap;

use serde_json::Value;
use tectora_core::Project;
use tectora_core::calc::{Engine, generate_project_with, with_engine};
use tectora_core::roof::RoofGeometry;

/// Relative tolerance of two figures that must be the same.
const REL: f64 = 1e-9;

fn same(a: f64, b: f64, scale: f64) -> bool {
    (a - b).abs() <= REL * scale.abs().max(1.0)
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// The exact figures of the result: roof area of the faces and clad
/// gables, and line lengths per code net of the line deductions.
struct Exact {
    area: f64,
    lines: BTreeMap<String, f64>,
}

fn exact(geos: &[RoofGeometry]) -> Exact {
    let mut lines: BTreeMap<String, f64> = BTreeMap::new();
    for g in geos {
        for l in &g.lines {
            *lines.entry(l.dacad_code().to_string()).or_default() += l.length();
        }
        for (code, len) in &g.minus_lines {
            *lines.entry(code.clone()).or_default() -= len;
        }
    }
    let area = geos
        .iter()
        .map(|g| g.faces.iter().map(|f| f.area).sum::<f64>() + g.clad_area)
        .sum();
    Exact { area, lines }
}

/// The figures a job adds beyond its buildings: its towers' roofs.
fn with_towers(p: &Project, e: &Exact) -> Exact {
    let t = tectora_core::tower::quantities(p);
    let mut lines = e.lines.clone();
    for (code, len) in tectora_core::tower::line_totals(p) {
        *lines.entry(code.to_string()).or_default() += len;
    }
    Exact {
        area: e.area + t.roof_area,
        lines,
    }
}

/// Newell's area of a 3D polygon and its unit normal.
fn newell(poly: &[[f64; 3]]) -> (f64, [f64; 3]) {
    let mut n = [0.0; 3];
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len == 0.0 {
        return (0.0, [0.0, 0.0, 1.0]);
    }
    (len / 2.0, [n[0] / len, n[1] / len, n[2] / len])
}

/// Distance from `p` to the segment `a b` in 3D.
fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let t = if dd > 0.0 {
        ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// Whether `p` lies on a side of one of the faces (to 1e-6 m).
fn on_a_face_side(geos: &[RoofGeometry], p: [f64; 3]) -> bool {
    geos.iter().flat_map(|g| &g.faces).any(|f| {
        let n = f.polygon.len();
        (0..n).any(|i| seg_dist(p, f.polygon[i], f.polygon[(i + 1) % n]) <= 1e-6)
    })
}

/// The abutment codes: lines along an object (chimney, tower shaft,
/// another building's wall), drawn on a face, not on its outline.
fn abutment(code: &str) -> bool {
    code.starts_with('W')
}

/// Whether the plan point of `p` lies on a side of an object cut out of
/// the roof (a chimney or a roof opening, to 1e-6 m): the lines round a
/// hole lie there, inside a face, as with the port.
fn on_an_object_side(project: &Project, p: [f64; 3]) -> bool {
    project
        .chimneys
        .iter()
        .chain(&project.roof_openings)
        .any(|c| {
            let n = c.corners.len();
            (0..n).any(|i| {
                let (a, b) = (c.corners[i], c.corners[(i + 1) % n]);
                seg_dist([p[0], p[1], 0.0], [a.x, a.y, 0.0], [b.x, b.y, 0.0]) <= 1e-6
            })
        })
}

/// What the consumers disagree on for one job, one line per mismatch,
/// each led by the consumer's name. Every consumer runs by the own core
/// (`calc::with_engine`), also where it calculates something more itself
/// (the report's placements calculate the roof without objects).
fn mismatches(p: &Project, geos: &[RoofGeometry]) -> Vec<String> {
    with_engine(Engine::Own, || mismatches_by_own(p, geos))
}

fn mismatches_by_own(p: &Project, geos: &[RoofGeometry]) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |consumer: &str, what: String| out.push(format!("{consumer}: {what}"));
    let raw = exact(geos);
    let all = with_towers(p, &raw);
    let scale = all.area.max(1.0);

    // -- the calculation by the engine a consumer resolves --------------
    let again = with_engine(Engine::Own, || tectora_core::calc::generate_project(p));
    if again != geos {
        say(
            "calculation",
            "calc::generate_project under Engine::Own differs from generate_project_with".into(),
        );
    }

    // -- the report the Results tab reads (report::calc_of) -------------
    let report = tectora_core::report::calc_of(p, geos);
    let total = report["totals"]["roof_area"].as_f64().unwrap_or(f64::NAN);
    if !same(total, all.area, scale) {
        say(
            "report",
            format!("roof area {total} vs result {}", all.area),
        );
    }
    for (i, g) in geos.iter().enumerate() {
        let part = report["parts"][i]["quantities"]["roof_area"]
            .as_f64()
            .unwrap_or(f64::NAN);
        let want = g.faces.iter().map(|f| f.area).sum::<f64>() + g.clad_area;
        if !same(part, want, scale) {
            say(
                "report",
                format!("part {i} roof area {part} vs faces {want}"),
            );
        }
        let warnings = report["parts"][i]["geometry"]["warnings"]
            .as_array()
            .map_or(0, Vec::len);
        if warnings != g.warnings.len() {
            say(
                "report",
                format!(
                    "part {i}: {warnings} warnings vs {} in the result",
                    g.warnings.len()
                ),
            );
        }
        let faces = report["parts"][i]["geometry"]["faces"]
            .as_array()
            .map_or(0, Vec::len);
        if faces != g.faces.len() {
            say(
                "report",
                format!("part {i}: {faces} faces vs {}", g.faces.len()),
            );
        }
        if report["parts"][i]["geometry"]["calculated_by"] != "own" {
            say(
                "report",
                format!("part {i} does not say the own core made it"),
            );
        }
    }
    let codes = report["codes"].as_object().cloned().unwrap_or_default();
    let want_codes: BTreeMap<String, f64> =
        all.lines.iter().map(|(k, v)| (k.clone(), r2(*v))).collect();
    for (code, want) in &want_codes {
        let got = codes.get(code).and_then(Value::as_f64).unwrap_or(0.0);
        if !same(got, *want, *want) {
            say(
                "report",
                format!("line {code} {got} vs result {want} (to the cm)"),
            );
        }
    }
    for code in codes.keys() {
        if !want_codes.contains_key(code) {
            say("report", format!("line {code} not in the result"));
        }
    }
    // The line details the editor's line card reads: counted lengths per
    // code add up to the result's lines.
    let mut counted: BTreeMap<String, f64> = BTreeMap::new();
    for d in tectora_core::lineinfo::line_details_of(p, geos) {
        *counted.entry(d.code.to_string()).or_default() += d.counted_length;
    }
    for (code, want) in &raw.lines {
        let got = counted.get(code).copied().unwrap_or(0.0);
        if !same(got, *want, want.max(1.0)) {
            say(
                "line details",
                format!("counted {code} {got} vs result {want}"),
            );
        }
    }
    // The same report through the engine the report resolves itself.
    let resolved = with_engine(Engine::Own, || tectora_core::report::calc(p));
    if resolved != report {
        say(
            "report",
            "report::calc under Engine::Own differs from calc_of on the result".into(),
        );
    }

    // -- the Tauri command / preview bridge (commands::calc) ------------
    match with_engine(Engine::Own, || tectora_core::commands::calc(p)) {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                o.remove("stored_result");
            }
            if v != report {
                say("command calc", "differs from report::calc_of".into());
            }
        }
        Err(e) => say("command calc", format!("refused: {e}")),
    }

    // -- the stored result (snapshot) -----------------------------------
    let snap = tectora_core::snapshot::take_of(geos, p);
    if !same(snap.roof_area, r2(all.area), scale) {
        say(
            "stored result",
            format!(
                "roof area {} vs result {} (to the cm)",
                snap.roof_area, all.area
            ),
        );
    }
    for (code, want) in &all.lines {
        let want = r2(*want);
        let got = snap.lines_by_code.get(code).copied().unwrap_or(0.0);
        if want.abs() >= 0.005 && !same(got, want, want) {
            say(
                "stored result",
                format!("line {code} {got} vs result {want} (to the cm)"),
            );
        }
    }
    let by_material: f64 = snap.area_by_material.iter().map(|m| m.area).sum();
    if (by_material - snap.roof_area).abs() > 0.005 * snap.area_by_material.len() as f64 {
        say(
            "stored result",
            format!(
                "area by material {by_material} vs roof area {}",
                snap.roof_area
            ),
        );
    }
    match with_engine(Engine::Own, || tectora_core::commands::take_snapshot(p)) {
        Ok(mut s) => {
            s.taken_ms = snap.taken_ms;
            if s != snap {
                say(
                    "stored result",
                    "the app's take_snapshot differs from take_of on the result".into(),
                );
            }
        }
        Err(e) => say("stored result", format!("take_snapshot refused: {e}")),
    }
    let mut stored = p.clone();
    stored.result_snapshot = Some(snap.clone());
    match with_engine(Engine::Own, || tectora_core::snapshot::status(&stored)) {
        Some(st) if st.differences.is_empty() => {}
        Some(st) => say(
            "stored result",
            format!("stored and current differ: {:?}", st.differences),
        ),
        None => say("stored result", "no status of a stored result".into()),
    }

    // -- the 3D geometry -------------------------------------------------
    for (i, g) in geos.iter().enumerate() {
        for (k, f) in g.faces.iter().enumerate() {
            let (a3, n) = newell(&f.polygon);
            if !same(a3 - f.deducted, f.area, scale) {
                say(
                    "3D",
                    format!(
                        "part {i} face {k}: mesh {a3} less deducted {} is not its area {}",
                        f.deducted, f.area
                    ),
                );
            }
            let pitch = n[2].abs().clamp(-1.0, 1.0).acos().to_degrees();
            if f.polygon.len() >= 3 && (pitch - f.pitch_deg).abs() > 1e-6 {
                say(
                    "3D",
                    format!(
                        "part {i} face {k}: mesh pitch {pitch} vs reported {}",
                        f.pitch_deg
                    ),
                );
            }
        }
        for (k, l) in g.lines.iter().enumerate() {
            let code = l.dacad_code();
            if abutment(code) {
                continue;
            }
            let mid = [
                (l.a[0] + l.b[0]) / 2.0,
                (l.a[1] + l.b[1]) / 2.0,
                (l.a[2] + l.b[2]) / 2.0,
            ];
            for (end, q) in [("start", l.a), ("middle", mid), ("end", l.b)] {
                if !on_a_face_side(geos, q) && !on_an_object_side(p, q) {
                    say(
                        "3D",
                        format!(
                            "part {i} line {k} ({code}, {:.3} m): its {end} {q:?} is on no face's side",
                            l.length()
                        ),
                    );
                }
            }
        }
        for (k, gable) in g.gables.iter().enumerate() {
            let (a, n) = newell(gable);
            if a > 1e-9 && n[2].abs() > 1e-6 {
                say("3D", format!("part {i} gable {k} is not upright: {n:?}"));
            }
        }
    }

    // -- lines as the line card and the counts read them ----------------
    for d in tectora_core::lineinfo::line_details_of(p, geos) {
        let want = match d.code {
            "F" | "G" | "K" | "c" => 2,
            _ => 1,
        };
        if d.faces.len() < want {
            say(
                "line details",
                format!(
                    "part {} line {} ({}, {:.3} m) bounds {} faces, want at least {want}",
                    d.part,
                    d.index,
                    d.code,
                    d.length,
                    d.faces.len()
                ),
            );
        }
    }
    // Ridge height: the highest corner of a face.
    let top = geos
        .iter()
        .flat_map(|g| &g.faces)
        .flat_map(|f| &f.polygon)
        .map(|v| v[2])
        .fold(f64::MIN, f64::max)
        .max(tectora_core::tower::quantities(p).ridge_height);
    let ridge = report["totals"]["ridge_height"]
        .as_f64()
        .unwrap_or(f64::NAN);
    if !same(ridge, top, top) {
        say(
            "report",
            format!("ridge height {ridge} vs highest face corner {top}"),
        );
    }
    // What the objects took: the openings' areas and the cuts that are no
    // object make up what the faces lost (MODEL-025, GEO-004).
    for (i, g) in geos.iter().enumerate() {
        let lost: f64 = g.faces.iter().map(|f| f.deducted).sum();
        let taken: f64 = g.openings.iter().map(|o| o.area).sum::<f64>() + g.other_cuts;
        if !same(lost, taken, scale) {
            say(
                "result",
                format!("part {i}: faces lost {lost}, openings and cuts {taken}"),
            );
        }
    }
    let dormers_taken: usize = geos
        .iter()
        .flat_map(|g| &g.openings)
        .filter(|o| o.kind == tectora_core::result::OpeningKind::Dormer)
        .count();
    let footprints: usize = geos.iter().map(|g| g.footprints.len()).sum();
    if dormers_taken > 0 && footprints == 0 {
        say(
            "result",
            format!("{dormers_taken} dormers deducted but no footprint"),
        );
    }

    // -- the breakdown ("Postup") ---------------------------------------
    let b = tectora_core::breakdown::from_geometry(p, geos);
    if !same(b.roof_area, all.area, scale) {
        say(
            "breakdown",
            format!("roof area {} vs result {}", b.roof_area, all.area),
        );
    }
    let mut by_formula = 0.0;
    for (i, part) in b.parts.iter().enumerate() {
        let openings: f64 = part.openings.iter().map(|o| o.area).sum::<f64>() + part.other_cuts;
        if !same(part.deducted, openings, scale) {
            say(
                "breakdown",
                format!(
                    "part {i}: deducted {} vs openings and cuts {openings}",
                    part.deducted
                ),
            );
        }
        for f in &part.faces {
            if f.vertical {
                by_formula += f.area;
                continue;
            }
            // plan / cos(pitch) is the face's gross area, the area of its
            // outline before the objects on it.
            let plan_over_cos = f.plan_area / f.pitch_deg.to_radians().cos();
            if !same(plan_over_cos, f.area + f.deducted, scale) {
                say(
                    "breakdown",
                    format!(
                        "part {i} face {}: plan/cos {plan_over_cos} vs area + deducted {}",
                        f.no,
                        f.area + f.deducted
                    ),
                );
            }
            if f.engine_gross.is_some() {
                say(
                    "breakdown",
                    format!("part {i} face {}: the formula's gross is not shown", f.no),
                );
            }
            by_formula += plan_over_cos - f.deducted;
        }
        by_formula += part.clad.iter().map(|c| c.1).sum::<f64>();
    }
    by_formula += b.towers.iter().map(|t| t.roof_area).sum::<f64>();
    if !same(by_formula, all.area, scale) {
        say(
            "breakdown",
            format!(
                "Σ plan/cos − deducted {by_formula} vs roof area {}",
                all.area
            ),
        );
    }
    let materials: f64 = b.materials.iter().map(|m| m.area).sum();
    if !same(materials, all.area, scale) {
        say(
            "breakdown",
            format!("Σ materials {materials} vs roof area {}", all.area),
        );
    }
    for g in &b.lines {
        let want = all.lines.get(&g.code).copied().unwrap_or(0.0);
        if !same(g.sum, want, want.max(1.0)) {
            say(
                "breakdown",
                format!("line {} sum {} vs result {want}", g.code, g.sum),
            );
        }
    }
    for code in all.lines.keys() {
        if !b.lines.iter().any(|g| &g.code == code) {
            say("breakdown", format!("line {code} has no group"));
        }
    }
    let resolved = with_engine(Engine::Own, || tectora_core::breakdown::breakdown(p));
    if resolved != b {
        say(
            "breakdown",
            "breakdown() under Engine::Own differs from from_geometry".into(),
        );
    }

    // -- quantities and their splits ------------------------------------
    let t = tectora_core::quantities::roof_totals_of(geos, p);
    if !same(t.roof_area, all.area, scale) {
        say(
            "quantities",
            format!("roof area {} vs result {}", t.roof_area, all.area),
        );
    }
    let mats: f64 = t.area_by_material.iter().map(|m| m.1).sum();
    if !same(mats, t.roof_area, scale) {
        say(
            "quantities",
            format!("Σ area by material {mats} vs roof area {}", t.roof_area),
        );
    }
    let pitches = tectora_core::quantities::area_by_pitch_in(geos, p);
    let by_pitch: f64 = pitches.iter().map(|x| x.1).sum();
    if (by_pitch - all.area).abs() > 0.005 * pitches.len() as f64 + REL * scale {
        say(
            "quantities",
            format!("Σ area by pitch {by_pitch} vs roof area {}", all.area),
        );
    }
    // Every job has its buildings in one material (a tower may have its
    // own): no line bounds faces of two materials, so the lines of the
    // materials add up to the totals, each rounded to the cm.
    let by_line = tectora_core::quantities::lines_by_material_in(geos, p);
    for (code, want) in &all.lines {
        let got: f64 = by_line
            .iter()
            .map(|(_, m)| m.get(code).copied().unwrap_or(0.0))
            .sum();
        if (got - r2(*want)).abs() > 0.005 * by_line.len() as f64 + REL * want.abs() {
            say(
                "quantities",
                format!("Σ lines by material {code} {got} vs result {want} (to the cm)"),
            );
        }
    }

    // -- the list export's rows (read only: export::list_summary_of) -----
    // Its rows are rounded as the list prints them; the tolerances are
    // those of `calc_consistency.rs::deductions_add_up`.
    let opts = tectora_core::export::ListOptions::new("t", "01.01.2026 00:00");
    let list = tectora_core::export::list_summary_of(p, geos, &opts);
    let unpitched: f64 = p
        .manual_faces
        .iter()
        .filter(|f| !f.pitch_counts())
        .map(|f| f.area())
        .sum();
    let net: f64 = list.faces.iter().map(|f| f.area - f.deducted).sum();
    if (net - (all.area - unpitched)).abs() > 2e-3 {
        say(
            "list export",
            format!("Σ faces net {net} vs roof area {}", all.area - unpitched),
        );
    }
    for m in &list.materials {
        let want = t
            .area_by_material
            .iter()
            .find(|x| x.0 == m.material)
            .map_or(0.0, |x| x.1);
        if (m.area - want).abs() > 2e-3 {
            say(
                "list export",
                format!("material {} {} vs quantities {want}", m.material, m.area),
            );
        }
    }
    for l in &list.lines {
        let want = all.lines.get(&l.code).copied().unwrap_or(0.0);
        if (l.length - want).abs() > 0.0055 {
            say(
                "list export",
                format!("line {} {} vs result {want}", l.code, l.length),
            );
        }
    }

    // -- the roof check --------------------------------------------------
    let check = with_engine(Engine::Own, || tectora_core::commands::roof_check(p, &[]));
    let items = check["items"].as_array().cloned().unwrap_or_default();
    let calc_items: Vec<&Value> = items.iter().filter(|i| i["group"] == "calc").collect();
    let warned = calc_items
        .iter()
        .filter(|i| i["code"] == "calc_warning" || i["code"] == "calc_notice")
        .count();
    let warnings: usize = geos.iter().map(|g| g.warnings.len()).sum::<usize>()
        + tectora_core::check::job_warnings(p, geos).len();
    let ok = calc_items.iter().any(|i| i["code"] == "calc_ok");
    let errors = geos.iter().any(|g| g.error.is_some());
    let real = geos
        .iter()
        .flat_map(|g| &g.warnings)
        .any(|w| !w.kind.is_notice());
    if warned != warnings {
        say(
            "roof check",
            format!("{warned} warning items vs {warnings} warnings in the result"),
        );
    }
    if ok == (errors || real) {
        say(
            "roof check",
            format!("calc_ok {ok} with errors {errors}, warnings {real}"),
        );
    }
    let direct = tectora_core::roofcheck::run(p, &Ok(geos.to_vec()), &[], &[]);
    let direct = serde_json::to_value(direct).unwrap();
    let pick = |v: &Value| -> Vec<Value> {
        v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["group"] == "calc")
            .cloned()
            .collect()
    };
    if pick(&direct) != pick(&check) {
        say(
            "roof check",
            "the app's roof check differs from the check of the result".into(),
        );
    }
    out
}

/// Every job of `own_jobs`, drawn and moved, by the own core: whether the
/// own core gave its roof, and what the consumers disagree on.
/// One job's survey: its name, its pose, and what the consumers disagree
/// on, or why the own core gave no roof.
type Surveyed = (String, &'static str, Result<Vec<String>, String>);

fn survey() -> Vec<Surveyed> {
    own_jobs::jobs()
        .into_iter()
        .map(|(name, pose, p)| {
            let geos = generate_project_with(&p, Engine::Own);
            let by_own = geos.iter().all(|g| g.calculated_by == Engine::Own);
            let r = if !by_own {
                Err("calculated by the port".to_string())
            } else if let Some(e) = geos.iter().find_map(|g| g.error.as_ref()) {
                Err(format!("error {e}"))
            } else {
                Ok(mismatches(&p, &geos))
            };
            (name, pose, r)
        })
        .collect()
}

#[test]
fn every_consumer_shows_the_figures_of_an_own_roof() {
    let mut bad = Vec::new();
    for (name, pose, r) in survey() {
        match r {
            Err(why) => bad.push(format!("{name} ({pose}): not by the own core: {why}")),
            Ok(m) => bad.extend(m.into_iter().map(|m| format!("{name} ({pose}): {m}"))),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The seam the consumers are read through: `calc::with_engine` makes
/// every calculation of its thread, also the ones a consumer starts
/// itself, the engine's, and puts the shipping engine back after it. The
/// courtyard of `own_jobs` is a roof the two cores give differently
/// (`MODEL-002`; the port's area is the larger), so the report's area
/// tells which core calculated it.
#[test]
fn the_consumers_follow_the_engine_of_their_thread() {
    let (_, p) = own_jobs::drawn()
        .into_iter()
        .find(|j| j.0 == "courtyard")
        .unwrap();
    let area = |geos: &[RoofGeometry]| exact(geos).area;
    let own = area(&generate_project_with(&p, Engine::Own));
    let port = area(&generate_project_with(&p, Engine::Port));
    assert!((own - port).abs() > 1.0, "own {own}, port {port}");
    let reported = || {
        tectora_core::report::calc(&p)["totals"]["roof_area"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(tectora_core::calc::current_engine(), Engine::Port);
    assert!(same(reported(), port, port));
    assert!(same(with_engine(Engine::Own, reported), own, own));
    assert_eq!(tectora_core::calc::current_engine(), Engine::Port);
    assert!(same(reported(), port, port));
    // Put back after a panic too.
    let r = std::panic::catch_unwind(|| with_engine(Engine::Own, || panic!("inside")));
    assert!(r.is_err());
    assert_eq!(tectora_core::calc::current_engine(), Engine::Port);
}

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;
use fixture_jobs::known_jobs;

/// Every job the repository knows (`known_jobs`) by the own core: each is
/// the own core's roof, and its consumers agree with each other on it as
/// on the jobs of `own_jobs`.
#[test]
fn every_consumer_agrees_on_every_known_job_by_the_own_core() {
    let mut bad = Vec::new();
    let jobs = known_jobs();
    assert!(jobs.len() > 100, "{} jobs", jobs.len());
    for (name, p) in jobs {
        let geos = generate_project_with(&p, Engine::Own);
        if !geos.iter().all(|g| g.calculated_by == Engine::Own) {
            bad.push(format!("{name}: not by the own core"));
            continue;
        }
        bad.extend(
            mismatches(&p, &geos)
                .into_iter()
                .map(|m| format!("{name}: {m}")),
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
