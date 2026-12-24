//! The MCP tools that read a result show the figures of a roof of
//! Tectora's own core (plan `own-core-switch`, gate G3): `calc`,
//! `get_project`, `calc_breakdown`, `line_details`, `check_roof` and the
//! stored result (`store_result`, then `calc`'s `stored_result`). Each job
//! of `tectora-core/tests/support/own_jobs.rs` (drawn and moved) is
//! calculated by `Engine::Own` in the core, and each tool, run with every
//! calculation of this thread by the own core (`calc::with_engine`), must
//! answer what the core's consumers give for that result. Figures the
//! tools round to centimetres (`present::round`, `quantities_of`) are
//! compared with the core's figure rounded the same way.

#[path = "../../../tectora-core/tests/support/own_jobs.rs"]
mod own_jobs;

#[path = "../../../tectora-core/tests/support/fixture_jobs.rs"]
mod fixture_jobs;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::calc::{Engine, generate_project_with, with_engine};
use tectora_core::roof::RoofGeometry;
use tectora_core::store::{Store, now_ms};

use crate::Server;

/// A server on a scratch store that is removed when it goes, also on an
/// early return or a failed assertion (review own-core-43 code.md).
struct Scratch(Server);

impl std::ops::Deref for Scratch {
    type Target = Server;
    fn deref(&self) -> &Server {
        &self.0
    }
}

impl std::ops::DerefMut for Scratch {
    fn deref_mut(&mut self) -> &mut Server {
        &mut self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.store.dir);
    }
}

fn server() -> Scratch {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-own-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    Scratch(Server::new(Store::new(dir).unwrap()))
}

/// Tool `name` with every calculation of this thread by the own core.
fn call(s: &mut Server, name: &str, args: Value) -> Result<Value, String> {
    with_engine(Engine::Own, || s.call_tool(name, &args))
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// `a` and `b` agree to 1e-9 relative.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// What the tools answer for the job `p` stored in `s` against the core's
/// consumers of `geos` (the own core's result for it), one line per
/// mismatch, each led by the tool's name.
fn mismatches(s: &mut Server, p: &Project, geos: &[RoofGeometry]) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |tool: &str, what: String| out.push(format!("{tool}: {what}"));
    let id = s.store.save(None, p).unwrap();
    let (totals, codes, breakdown, check) = with_engine(Engine::Own, || {
        (
            tectora_core::quantities::roof_totals_of(geos, p),
            tectora_core::quantities::dacad_line_totals_of(geos, p),
            tectora_core::breakdown::from_geometry(p, geos),
            tectora_core::roofcheck::run(p, &Ok(geos.to_vec()), &[], &[]),
        )
    });

    // -- calc -------------------------------------------------------------
    let calc = match call(s, "calc", json!({ "id": id })) {
        Ok(v) => v,
        Err(e) => {
            say("calc", format!("refused: {e}"));
            return out;
        }
    };
    let q = &calc["total"];
    let area = q["roof_area_m2"].as_f64().unwrap_or(f64::NAN);
    if !same(area, r2(totals.roof_area)) {
        say(
            "calc",
            format!("roof area {area} vs core {} (to the cm)", totals.roof_area),
        );
    }
    if q["lines_by_dacad_code_m"] != json!(codes) {
        say(
            "calc",
            format!(
                "lines {} vs core {}",
                q["lines_by_dacad_code_m"],
                json!(codes)
            ),
        );
    }
    for (key, want) in [
        ("hip_count", totals.hip_count),
        ("valley_count", totals.valley_count),
    ] {
        if q[key].as_u64() != Some(want as u64) {
            say("calc", format!("{key} {} vs core {want}", q[key]));
        }
    }
    let ridge = q["ridge_height_m"].as_f64().unwrap_or(f64::NAN);
    if !same(ridge, r2(totals.ridge_height)) {
        say(
            "calc",
            format!("ridge height {ridge} vs core {}", totals.ridge_height),
        );
    }
    let materials: Vec<(u64, f64)> = q["area_by_material_m2"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            (
                m["material"].as_u64().unwrap_or(0),
                m["area"].as_f64().unwrap_or(0.0),
            )
        })
        .collect();
    let want: Vec<(u64, f64)> = totals
        .area_by_material
        .iter()
        .map(|&(m, a)| (u64::from(m), r2(a)))
        .collect();
    if materials != want {
        say(
            "calc",
            format!("area by material {materials:?} vs core {want:?}"),
        );
    }
    for (i, g) in geos.iter().enumerate() {
        let part = &calc["parts"][i];
        let want = serde_json::to_value(tectora_core::quantities::part_quantities(g)).unwrap();
        if part["quantities"] != want {
            say(
                "calc",
                format!("part {i} quantities differ from the core's"),
            );
        }
        let got: Vec<Value> = part["warnings"].as_array().cloned().unwrap_or_default();
        let want: Vec<Value> = g.warnings.iter().map(crate::warning).collect();
        if got != want {
            say(
                "calc",
                format!("part {i} warnings {got:?} vs the result's {want:?}"),
            );
        }
        if part.get("error").is_some() {
            say("calc", format!("part {i} has an error"));
        }
    }
    if calc["roof_state"] != "complete" {
        say("calc", format!("roof state {}", calc["roof_state"]));
    }

    // -- get_project ------------------------------------------------------
    match call(s, "get_project", json!({ "id": id })) {
        Ok(v) if v["quantities"] == calc["total"] => {}
        Ok(v) => say(
            "get_project",
            format!("quantities {} vs calc {}", v["quantities"], calc["total"]),
        ),
        Err(e) => say("get_project", format!("refused: {e}")),
    }

    // -- calc_breakdown ---------------------------------------------------
    match call(s, "calc_breakdown", json!({ "id": id })) {
        Ok(mut v) => {
            if let Some(o) = v.as_object_mut() {
                o.remove("id");
            }
            if v != serde_json::to_value(&breakdown).unwrap() {
                say("calc_breakdown", "differs from the core's breakdown".into());
            }
            let total = v["roof_area"].as_f64().unwrap_or(f64::NAN);
            if !same(total, totals.roof_area) {
                say(
                    "calc_breakdown",
                    format!("roof area {total} vs calc {}", totals.roof_area),
                );
            }
            for g in v["lines"].as_array().into_iter().flatten() {
                let code = g["code"].as_str().unwrap_or("");
                let got = g["total"].as_f64().unwrap_or(f64::NAN);
                let want = codes.get(code).copied().unwrap_or(0.0);
                if !same(got, want) {
                    say(
                        "calc_breakdown",
                        format!("line {code} total {got} vs calc {want}"),
                    );
                }
            }
        }
        Err(e) => say("calc_breakdown", format!("refused: {e}")),
    }

    // -- line_details -----------------------------------------------------
    match call(s, "line_details", json!({ "id": id })) {
        Ok(v) => {
            let lines: Vec<Value> = v["lines"].as_array().cloned().unwrap_or_default();
            // The buildings' lines and the towers'.
            let n: usize = geos.iter().map(|g| g.lines.len()).sum::<usize>()
                + tectora_core::lineinfo::tower_line_details(p).len();
            if lines.len() != n {
                say(
                    "line_details",
                    format!("{} lines vs {n} in the result", lines.len()),
                );
            }
            let mut counted: std::collections::BTreeMap<String, f64> = Default::default();
            for l in &lines {
                let code = l["code"].as_str().unwrap_or("").to_string();
                let len = l["counted_length"]
                    .as_f64()
                    .or_else(|| l["length"].as_f64())
                    .unwrap_or(f64::NAN);
                *counted.entry(code).or_default() += len;
            }
            for (code, want) in &codes {
                let got = counted.get(code).copied().unwrap_or(0.0);
                // The tool gives each line to the mm or finer; the core's
                // total is to the cm.
                if (got - want).abs() > 0.005 + 0.0005 * lines.len() as f64 {
                    say(
                        "line_details",
                        format!("Σ counted {code} {got} vs calc {want}"),
                    );
                }
            }
        }
        Err(e) => say("line_details", format!("refused: {e}")),
    }

    // -- check_roof -------------------------------------------------------
    let calc_items = |v: &Value| -> Vec<Value> {
        v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["group"] == "calc")
            .cloned()
            .collect()
    };
    match call(s, "check_roof", json!({ "id": id })) {
        Ok(v) => {
            let want = serde_json::to_value(&check).unwrap();
            if calc_items(&v) != calc_items(&want) {
                say(
                    "check_roof",
                    format!(
                        "calc items {:?} vs the core's {:?}",
                        calc_items(&v),
                        calc_items(&want)
                    ),
                );
            }
        }
        Err(e) => say("check_roof", format!("refused: {e}")),
    }

    // -- the stored result ------------------------------------------------
    match call(s, "store_result", json!({ "id": id, "summary": "store" })) {
        Ok(_) => {
            let stored = s.store.load(&id).unwrap().result_snapshot;
            let want = tectora_core::snapshot::take_of(geos, p);
            match stored {
                Some(mut got) => {
                    got.taken_ms = want.taken_ms;
                    if got != want {
                        say(
                            "store_result",
                            format!("stored {got:?} vs the core's {want:?}"),
                        );
                    }
                }
                None => say("store_result", "nothing stored".into()),
            }
            match call(s, "calc", json!({ "id": id })) {
                Ok(v) => {
                    let d = &v["stored_result"]["differences"];
                    if d.as_array().is_none_or(|d| !d.is_empty()) {
                        say("calc", format!("stored result differs: {d}"));
                    }
                }
                Err(e) => say("calc", format!("refused after store_result: {e}")),
            }
        }
        Err(e) => say("store_result", format!("refused: {e}")),
    }
    out
}

/// Every job of `own_jobs` by the own core: every tool that reads a result
/// answers the core's figures of it.
#[test]
fn every_tool_that_reads_a_result_shows_the_figures_of_an_own_roof() {
    let mut bad = Vec::new();
    for (name, pose, p) in own_jobs::jobs() {
        let geos = generate_project_with(&p, Engine::Own);
        if !geos.iter().all(|g| g.calculated_by == Engine::Own) {
            bad.push(format!("{name} ({pose}): not by the own core"));
            continue;
        }
        let mut s = server();
        bad.extend(
            mismatches(&mut s, &p, &geos)
                .into_iter()
                .map(|m| format!("{name} ({pose}): {m}")),
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Every job the repository knows (`fixture_jobs::known_jobs`: the DACAD
/// cases, the joined cases, the check and editor fixtures) by the own
/// core: every tool that reads a result answers the core's figures of it.
#[test]
fn every_tool_that_reads_a_result_shows_the_figures_of_every_known_job_by_the_own_core() {
    let mut bad = Vec::new();
    for (name, p) in fixture_jobs::known_jobs() {
        let geos = generate_project_with(&p, Engine::Own);
        if !geos.iter().all(|g| g.calculated_by == Engine::Own) {
            bad.push(format!("{name}: not by the own core"));
            continue;
        }
        let mut s = server();
        bad.extend(
            mismatches(&mut s, &p, &geos)
                .into_iter()
                .map(|m| format!("{name}: {m}")),
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The tools follow the engine of their thread (`calc::with_engine`):
/// `calc` on the courtyard of `own_jobs`, which the two cores give
/// differently, answers the own core's area without it and the port's
/// with it.
#[test]
fn the_tools_follow_the_engine_of_their_thread() {
    let (_, p) = own_jobs::drawn()
        .into_iter()
        .find(|j| j.0 == "courtyard")
        .unwrap();
    let area = |engine| {
        let geos = generate_project_with(&p, engine);
        r2(tectora_core::quantities::roof_totals_of(&geos, &p).roof_area)
    };
    let (own, port) = (area(Engine::Own), area(Engine::Port));
    assert!((own - port).abs() > 1.0, "own {own}, port {port}");
    let mut s = server();
    let id = s.store.save(None, &p).unwrap();
    let by_default = s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert_eq!(by_default["total"]["roof_area_m2"].as_f64(), Some(own));
    let by_port = with_engine(Engine::Port, || s.call_tool("calc", &json!({ "id": id }))).unwrap();
    assert_eq!(by_port["total"]["roof_area_m2"].as_f64(), Some(port));
}

/// A job of [`Server::HEAVY_PARTS`] buildings is calculated on a thread of
/// its own (`Server::within`), and a library card's figures are too
/// (`Store::summarize`): both calculate by the engine of the calling
/// thread, so a write's quantities and the card's area are the port's
/// under `calc::with_engine` and the own core's without it, and the own
/// core's roofs count to the calling thread (`calc::own_runs`).
#[test]
fn a_heavy_job_and_its_library_card_follow_the_engine_of_the_calling_thread() {
    let (_, one) = own_jobs::drawn()
        .into_iter()
        .find(|j| j.0 == "courtyard")
        .unwrap();
    let mut p = one.clone();
    p.parts.clear();
    for i in 0..Server::HEAVY_PARTS {
        let mut part = one.parts[0].clone();
        for e in &mut part.edges {
            e.start.x += 60.0 * i as f64;
        }
        p.parts.push(part);
    }
    let area = |engine| {
        let geos = generate_project_with(&p, engine);
        r2(tectora_core::quantities::roof_totals_of(&geos, &p).roof_area)
    };
    let (own, port) = (area(Engine::Own), area(Engine::Port));
    assert!((own - port).abs() > 1.0, "own {own}, port {port}");

    let mut s = server();
    s.commit_timeout = std::time::Duration::from_secs(600);
    let id = s.store.save(None, &p).unwrap();
    let height = p.parts[0].building_height().unwrap_or(0.0);
    let write = |s: &mut Server, height: f64| {
        s.call_tool(
            "set_part_height",
            &json!({ "id": id, "part": 0, "height": height, "summary": "same height" }),
        )
        .unwrap()["quantities"]["roof_area_m2"]
            .as_f64()
    };
    assert_eq!(
        with_engine(Engine::Port, || write(&mut s, height + 0.5)),
        Some(port)
    );
    let before = tectora_core::calc::own_runs();
    assert_eq!(
        with_engine(Engine::Own, || write(&mut s, height + 1.0)),
        Some(own)
    );
    assert!(tectora_core::calc::own_runs() > before);

    let card = |store: &Store| r2(store.summarize(&id).unwrap().roof_area);
    let fresh = |s: &Server| {
        Store::new(s.store.dir.clone())
            .unwrap()
            .with_summary_budget(std::time::Duration::from_secs(600))
    };
    assert_eq!(with_engine(Engine::Port, || card(&fresh(&s))), port);
    let before = tectora_core::calc::own_runs();
    assert_eq!(with_engine(Engine::Own, || card(&fresh(&s))), own);
    assert!(tectora_core::calc::own_runs() > before);
}
