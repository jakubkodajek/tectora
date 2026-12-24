//! The work bound of a whole-job calculation (audit HUNTIO-004): buildings
//! saved on top of each other, inside every count limit, kept a core busy
//! for minutes (25 copies 50 s, 200 never ended) in the app, the CLI and
//! the browser preview. Counted, not timed: these tests measure steps.

use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, EdgeDef, Project, RoofPart};
use tectora_core::work::{LIMIT, TooComplex, bounded_by};

mod support;

fn edge(x: f64, y: f64) -> EdgeDef {
    EdgeDef {
        start: Point2::new(x, y),
        pitch_deg: 35.0,
        eave_height: 3.0,
        overhang: 0.5,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        source: None,
        material: DEFAULT_MATERIAL,
    }
}

/// `n` copies of a 10-wall round building, each turned 0.01 rad: a job
/// saved onto itself, or one MCP rotate with many copies.
fn stacked(n: usize) -> Project {
    let mut p = Project::new("stacked");
    for k in 0..n {
        let edges = (0..10)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 10.0 + k as f64 * 0.01;
                edge(5.0 * a.cos(), 5.0 * a.sin())
            })
            .collect();
        p.parts.push(RoofPart::new(format!("P{k}"), edges));
    }
    p
}

/// `n` separate 10 x 8 m buildings in rows of 20 (a terraced estate).
fn separate(n: usize) -> Project {
    let mut p = Project::new("estate");
    for i in 0..n {
        let (x, y) = ((i % 20) as f64 * 15.0, (i / 20) as f64 * 12.0);
        let edges = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)]
            .iter()
            .map(|&(dx, dy)| edge(x + dx, y + dy))
            .collect();
        p.parts.push(RoofPart::new(format!("P{i}"), edges));
    }
    p
}

#[test]
fn buildings_stacked_on_each_other_stop_at_the_bound_instead_of_running_for_minutes() {
    let p = stacked(50);
    p.check_limits().expect("inside every count limit");
    // With a small bound the calculation stops there: the joins count
    // their work, wherever it goes.
    let (r, used) = bounded_by(5_000_000, || {
        tectora_core::openings::generate_project(&p).len()
    });
    assert_eq!(r, Err(TooComplex));
    assert_eq!(used, 5_000_000);
}

/// A house 482 m long with `n` bays of 2 m before its front, 1 m deep, at
/// the house's eave height and flatter than it: the front of every bay meets
/// the house in a level valley (MODEL-013).
fn bays(n: usize) -> Project {
    let long = 4.0 * n as f64 + 2.0;
    let mut edges = Vec::new();
    for k in 0..n {
        let x = 4.0 * k as f64 + 2.0;
        edges.push(edge(x - 2.0, 1.0));
        for (x, y) in [(x, 1.0), (x, 0.0), (x + 2.0, 0.0)] {
            edges.push(EdgeDef {
                pitch_deg: 15.0,
                ..edge(x, y)
            });
        }
    }
    edges.push(edge(long - 2.0, 1.0));
    edges.extend([(long, 1.0), (long, 9.0), (0.0, 9.0)].map(|(x, y)| edge(x, y)));
    let mut p = Project::new("bays");
    p.parts.push(RoofPart::new("house", edges));
    p
}

/// INP-004: the planes under an overhang are looked for among the level
/// valleys of its eave height, and a house with nearly as many of them as
/// a part may have walls stops at the bound of Tectora's own core.
#[test]
fn a_house_of_level_valleys_stops_at_the_bound() {
    let p = bays(120);
    p.check_limits().expect("inside every count limit");
    let (r, used) = bounded_by(2_000_000, || {
        tectora_core::calc::generate_project_with(&p, tectora_core::calc::Engine::Own).len()
    });
    assert_eq!(r, Err(TooComplex));
    assert_eq!(used, 2_000_000);
}

#[test]
fn ordinary_jobs_stay_far_below_the_bound() {
    // A few stacked copies and a large estate calculate with a small part
    // of the bound, so no real job meets it.
    for p in [stacked(3), separate(200)] {
        p.check_limits().unwrap();
        let (r, used) = bounded_by(LIMIT, || tectora_core::openings::generate_project(&p).len());
        assert_eq!(r, Ok(p.parts.len()), "{}", p.name);
        assert!(used < LIMIT / 50, "{}: {used} steps", p.name);
    }
    for name in [
        "gable", "hip", "half-hip", "pyramid", "shed", "l-shape", "t-shape", "u-shape",
    ] {
        let p = tectora_core::examples::find(name).expect(name).project();
        let (r, used) = bounded_by(LIMIT, || tectora_core::openings::generate_project(&p).len());
        assert!(r.is_ok() && used < LIMIT / 250, "{name}: {used}");
    }
}

#[test]
fn the_app_commands_answer_too_complex_with_its_code() {
    // The bound of `commands`, lowered for this debug build; the other tests
    // here give their bound explicitly.
    // SAFETY: no other test of this binary reads or writes the environment.
    unsafe { std::env::set_var(tectora_core::work::LIMIT_ENV, "5000000") };
    let e = tectora_core::commands::calc(&stacked(50)).unwrap_err();
    assert_eq!(e.code, "too_complex", "{e}");
    assert!(e.detail.contains("too complex to calculate"), "{e}");
    // A nested guard does not swallow the stop into an empty roof.
    let e = tectora_core::commands::export_preview(
        &stacked(50),
        "x".into(),
        "01.01.2026 00:00".into(),
        &Default::default(),
    )
    .unwrap_err();
    assert_eq!(e.code, "too_complex", "{e}");
    // A small job still calculates under the same bound.
    assert!(tectora_core::commands::calc(&stacked(2)).is_ok());
}

/// Tests not run by the own core, each with its reason.
const NOT_BY_THE_OWN_CORE: &[(&str, &str)] = &[
    (
        "a_house_of_level_valleys_stops_at_the_bound",
        "asks the own core itself: the port has no such valleys to look for",
    ),
    (
        "every_test_runs_by_both_cores_or_says_why",
        "the check of this list",
    ),
];

// The tests of this file once more by Tectora's own core
// (`support::by_engine`); see `by_the_own_core!`.
by_the_own_core!(
    ordinary_jobs_stay_far_below_the_bound,
    the_app_commands_answer_too_complex_with_its_code,
    ;
    calculates_no_own_roof:
    buildings_stacked_on_each_other_stop_at_the_bound_instead_of_running_for_minutes,
);

#[test]
fn every_test_runs_by_both_cores_or_says_why() {
    support::every_test_runs_by_both_cores_or_says_why(
        include_str!("work_bound.rs"),
        by_the_own_core::RUN,
        NOT_BY_THE_OWN_CORE,
    );
}
