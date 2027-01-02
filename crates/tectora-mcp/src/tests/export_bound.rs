//! `export_list` answers for every job whose roof is calculated (`INP-004`):
//! it took four times the calculation's steps in one bound (LIST-03, ERR-01
//! of the hunt 2026-12-31).

use serde_json::json;
use tectora_core::Project;
use tectora_core::geom::Point2;
use tectora_core::model::RoofPart;
use tectora_core::store::Store;
use tectora_core::work::{LIMIT, bounded_by};

use crate::Server;

fn job(name: &str, plans: Vec<Vec<(f64, f64)>>) -> Project {
    let hip = tectora_core::examples::find("hip").unwrap().project();
    let mut p = Project::new(name);
    for (k, plan) in plans.into_iter().enumerate() {
        let wall = |(x, y)| {
            let mut e = hip.parts[0].edges[0].clone();
            e.start = Point2::new(x, y);
            e
        };
        let edges = plan.into_iter().map(wall).collect();
        p.parts.push(RoofPart::new(format!("B{k}"), edges));
    }
    p
}

/// A folder no other test of this run has, also where two tests share a job.
fn folder() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = format!("tectora-mcp-export-bound-{}-{n}", std::process::id());
    let dir = std::env::temp_dir().join(dir);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn listed(p: &Project) {
    let name = &p.name;
    let (roofs, steps) = bounded_by(LIMIT, || tectora_core::calc::generate_project(p).len());
    assert_eq!(roofs, Ok(p.parts.len()), "{name}");
    assert!(steps > LIMIT / 5, "{name}: heavy by its steps: {steps}");
    let dir = folder();
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, p).unwrap();
    let mut server = Server::new(store);
    let calc = server.call_tool("calc", &json!({ "id": id }));
    assert!(calc.is_ok(), "{name}: {calc:?}");
    let out = server
        .call_tool("export_list", &json!({ "id": id }))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(out["list"].as_str().unwrap().contains("\nStena : 1 "));
    assert!(out["summary"]["wall_area"].as_f64().unwrap() > 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two round buildings of `walls` walls each, one over the other.
fn rounds(walls: i32) -> Project {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let round = |k: f64| {
        (0..walls)
            .map(|i| std::f64::consts::TAU * f64::from(i) / f64::from(walls))
            .map(|a| (mm(3.0 * k + 6.0 * a.cos()), mm(1.5 * k + 6.0 * a.sin())))
            .collect()
    };
    job("Rounds", vec![round(0.0), round(1.0)])
}

#[test]
fn two_overlapping_round_buildings_have_their_list() {
    listed(&rounds(100));
}

/// The readiness check had a calculation of its own, and the whole call one
/// bound: a job from half the bound was refused over MCP alone.
#[test]
fn a_job_from_over_half_the_bound_has_its_list() {
    let p = rounds(120);
    let steps = bounded_by(LIMIT, || tectora_core::calc::generate_project(&p)).1;
    assert!(steps > LIMIT / 2, "{steps}");
    listed(&p);
}

#[test]
fn the_list_takes_one_calculation_of_the_job() {
    let p = t_houses(10);
    let big = 100 * LIMIT;
    let calc = bounded_by(big, || tectora_core::calc::generate_project(&p)).1;
    let dir = folder();
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, &p).unwrap();
    let mut server = Server::new(store);
    let runs = tectora_core::calc::core_runs();
    let (out, steps) = bounded_by(big, || {
        server.call_tool("export_list", &json!({ "id": id }))
    });
    assert!(out.unwrap().is_ok());
    assert_eq!(tectora_core::calc::core_runs() - runs, 1);
    assert!(
        steps <= calc + calc / 4 + 50_000,
        "{steps} steps, the calculation {calc}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn t_houses(n: i32) -> Project {
    let house = |i: i32| {
        [
            (0, 0),
            (14, 0),
            (14, 8),
            (10, 8),
            (10, 13),
            (4, 13),
            (4, 8),
            (0, 8),
        ]
        .map(|(x, y)| {
            (
                f64::from(x) + 0.4 * f64::from(i),
                f64::from(y) + 0.3 * f64::from(i),
            )
        })
        .to_vec()
    };
    job("T houses", (0..n).map(house).collect())
}

#[test]
fn many_t_houses_on_each_other_have_their_list() {
    listed(&t_houses(28));
}

#[test]
fn sixty_l_houses_on_one_spot_have_their_list() {
    let house = [(0, 0), (12, 0), (12, 7), (7, 7), (7, 13), (0, 13)]
        .map(|(x, y)| (f64::from(x), f64::from(y)))
        .to_vec();
    listed(&job("L houses", vec![house; 60]));
}
