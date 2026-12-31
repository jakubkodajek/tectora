//! `export_list` answers for every job whose roof is calculated (`INP-004`):
//! it took three times the calculation's steps in one bound (LIST-03, ERR-01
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

fn listed(p: &Project) {
    let name = &p.name;
    let (roofs, steps) = bounded_by(LIMIT, || tectora_core::calc::generate_project(p).len());
    assert_eq!(roofs, Ok(p.parts.len()), "{name}");
    assert!(steps > LIMIT / 5, "{name}: heavy by its steps: {steps}");
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-bound-{}-{}",
        p.parts.len(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, p).unwrap();
    let out = Server::new(store)
        .call_tool("export_list", &json!({ "id": id }))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(out["list"].as_str().unwrap().contains("\nStena : 1 "));
    assert!(out["summary"]["wall_area"].as_f64().unwrap() > 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_overlapping_round_buildings_have_their_list() {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let round = |k: f64| {
        (0..100)
            .map(|i| std::f64::consts::TAU * f64::from(i) / 100.0)
            .map(|a| (mm(3.0 * k + 6.0 * a.cos()), mm(1.5 * k + 6.0 * a.sin())))
            .collect()
    };
    listed(&job("Rounds", vec![round(0.0), round(1.0)]));
}

#[test]
fn many_t_houses_on_each_other_have_their_list() {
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
    listed(&job("T houses", (0..28).map(house).collect()));
}

#[test]
fn sixty_l_houses_on_one_spot_have_their_list() {
    let house = [(0, 0), (12, 0), (12, 7), (7, 7), (7, 13), (0, 13)]
        .map(|(x, y)| (f64::from(x), f64::from(y)))
        .to_vec();
    listed(&job("L houses", vec![house; 60]));
}
