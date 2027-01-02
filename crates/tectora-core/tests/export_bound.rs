//! An export calculates the roof once (`INP-004`): what it adds to the steps
//! of the calculation is the buildings' roofs standing alone, for the wall
//! area, and never the job's roof again. The price list took three times the
//! calculation and the Export dialog five, so a job from a third or a fifth of
//! the bound was calculated and stored but could not be exported (LIST-03,
//! ERR-01 of the hunt 2026-12-31). Counted, not timed.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};

use tectora_core::Project;
use tectora_core::calc::{core_runs, generate_project};
use tectora_core::commands::{calc as app_calc, export_preview};
use tectora_core::export::{ListOptions, SheetFormat, checked_list_with_summary, sheet_file_named};
use tectora_core::geom::Point2;
use tectora_core::jobcommands::export_plan_file;
use tectora_core::model::{Chimney, EdgeDef, RoofPart};
use tectora_core::work::{LIMIT, bounded_by};

fn edge(x: f64, y: f64, pitch_deg: f64) -> EdgeDef {
    let mut e = tectora_core::examples::find("hip").unwrap().project().parts[0].edges[0].clone();
    e.start = Point2::new(x, y);
    e.pitch_deg = pitch_deg;
    e
}

fn job(name: &str, plans: Vec<Vec<(f64, f64)>>, pitch: f64) -> Project {
    let mut p = Project::new(name);
    for (k, plan) in plans.into_iter().enumerate() {
        let edges = plan.into_iter().map(|(x, y)| edge(x, y, pitch)).collect();
        p.parts.push(RoofPart::new(format!("B{k}"), edges));
    }
    p
}

fn round(x: f64, y: f64, r: f64, n: usize) -> Vec<(f64, f64)> {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    (0..n)
        .map(|i| std::f64::consts::TAU * i as f64 / n as f64)
        .map(|a| (mm(x + r * a.cos()), mm(y + r * a.sin())))
        .collect()
}

fn moved(plan: &[(f64, f64)], x: f64, y: f64) -> Vec<(f64, f64)> {
    plan.iter().map(|&(a, b)| (a + x, b + y)).collect()
}

const T: [(f64, f64); 8] = [
    (0.0, 0.0),
    (14.0, 0.0),
    (14.0, 8.0),
    (10.0, 8.0),
    (10.0, 13.0),
    (4.0, 13.0),
    (4.0, 8.0),
    (0.0, 8.0),
];
const L: [(f64, f64); 6] = [
    (0.0, 0.0),
    (12.0, 0.0),
    (12.0, 7.0),
    (7.0, 7.0),
    (7.0, 13.0),
    (0.0, 13.0),
];

fn rounds() -> Project {
    let two = [0.0, 1.0].map(|i| round(3.0 * i, 1.5 * i, 6.0, 100));
    job("2 round buildings", two.into(), 35.0)
}

fn t_houses(n: usize) -> Project {
    let at = |i| moved(&T, 0.4 * i as f64, 0.3 * i as f64);
    job("T houses", (0..n).map(at).collect(), 38.0)
}

fn l_houses(n: usize) -> Project {
    job("L houses on one spot", vec![L.to_vec(); n], 38.0)
}

fn opts() -> ListOptions {
    ListOptions::new("x", "s")
}

/// The steps of the calculation and those of each export: the list with its
/// tables (MCP `export_list`), the Export dialog and the plan as a file.
fn steps(p: &Project) -> (u64, [(&'static str, u64); 3]) {
    let names = BTreeMap::new();
    let big = 100 * LIMIT;
    let calc = bounded_by(big, || generate_project(p)).1;
    let list = bounded_by(big, || checked_list_with_summary(p, &opts()).unwrap()).1;
    let dialog = bounded_by(big, || {
        export_preview(p, "x".into(), "s".into(), &names).unwrap()
    });
    let plan = bounded_by(big, || {
        sheet_file_named(p, "s", SheetFormat::Pdf, &names).unwrap()
    });
    (
        calc,
        [("list", list), ("dialog", dialog.1), ("plan", plan.1)],
    )
}

/// What an export may add to small jobs, whose single buildings standing
/// alone are most of the work.
const SMALL: u64 = 50_000;

#[test]
fn an_export_takes_little_more_than_the_calculation() {
    let mut jobs: Vec<Project> = tectora_core::examples::EXAMPLES
        .iter()
        .map(|e| e.project())
        .collect();
    jobs.extend([t_houses(10), l_houses(12)]);
    // One building is measured under the roof it has.
    jobs.push(job("round", vec![round(0.0, 0.0, 20.0, 150)], 35.0));
    for p in &jobs {
        let (calc, exports) = steps(p);
        for (what, n) in exports {
            assert!(
                n <= calc + calc / 4 + SMALL,
                "{}: {what} {n} steps, the calculation {calc}",
                p.name
            );
        }
    }
}

/// The routes themselves, on the bound every calculation has.
fn exported_everywhere(p: &Project) {
    let name = &p.name;
    // Heavy by its steps: three calculations do not fit in the bound, or, for
    // the dialog, five.
    let calc = bounded_by(LIMIT, || generate_project(p));
    assert!(calc.0.is_ok() && calc.1 > LIMIT / 5, "{name}: {}", calc.1);
    assert!(app_calc(p).is_ok(), "{name}");
    let (list, _) = checked_list_with_summary(p, &opts()).unwrap();
    assert!(list.contains("\nStena : 1 "), "{name}");
    let v = export_preview(p, "x".into(), "s".into(), &BTreeMap::new()).unwrap();
    assert_eq!(v["list"].as_str(), Some(&*list), "{name}");
    // A file of its own for each call: two tests may have a job of one size.
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = format!("tectora-bound-{}-{n}.pdf", std::process::id());
    let path = std::env::temp_dir().join(file);
    export_plan_file(p, "s", &path, &BTreeMap::new()).unwrap();
    let pdf = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(pdf.starts_with(b"%PDF"), "{name}");
}

#[test]
fn two_overlapping_round_buildings_are_exported() {
    exported_everywhere(&rounds());
}

#[test]
fn many_t_houses_on_each_other_are_exported() {
    exported_everywhere(&t_houses(28));
}

#[test]
fn sixty_l_houses_on_one_spot_are_exported() {
    exported_everywhere(&l_houses(60));
}

/// The wall area of one building is that of the roof it has only where that
/// is its roof standing alone: not with an object on it, nor with walls in
/// line of two materials, whose plane is parted.
#[test]
fn the_wall_area_is_the_same_however_it_is_worked_out() {
    let area = |p: &Project| {
        let geos = generate_project(p);
        tectora_core::calc::wall_area_of(p, &geos).expect("a wall area")
    };
    // 2 x (12 + 8) m of walls, 3 m high at the overhang and higher by the
    // roof's fall over the overhang at the wall: closed form.
    let fall = |deg: f64| 0.5 * deg.to_radians().tan();
    let hip = tectora_core::examples::find("hip").unwrap().project();
    let e = &hip.parts[0].edges[0];
    assert_eq!((e.overhang, e.eave_height), (0.5, 3.0));
    let want = 40.0 * (3.0 + fall(e.pitch_deg));
    assert!((area(&hip) - want).abs() < 1e-6, "{} {want}", area(&hip));
    let mut turned = hip.clone();
    // The same walls named the other way round.
    let corners: Vec<Point2> = hip.parts[0].edges.iter().map(|e| e.start).collect();
    for (e, c) in turned.parts[0].edges.iter_mut().zip(corners.iter().rev()) {
        e.start = *c;
    }
    assert!((area(&turned) - want).abs() < 1e-6);
    let mut with_chimney = hip.clone();
    let at = [(5.0, 2.0), (5.5, 2.0), (5.5, 2.5), (5.0, 2.5)];
    with_chimney.chimneys.push(Chimney {
        corners: at.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    });
    assert!((area(&with_chimney) - want).abs() < 1e-6);
    // The long wall in two, the second of another material.
    let mut parted = hip.clone();
    let mut half = parted.parts[0].edges[0].clone();
    half.start = Point2::new(6.0, 0.0);
    half.material = 2;
    parted.parts[0].edges.insert(1, half);
    assert!((area(&parted) - want).abs() < 1e-6, "{}", area(&parted));
}

/// The roof of the job is calculated once for everything an export holds.
#[test]
fn an_export_calculates_the_job_once() {
    let p = t_houses(2);
    let runs = |f: &dyn Fn()| {
        let before = core_runs();
        f();
        core_runs() - before
    };
    let names = BTreeMap::new();
    assert_eq!(
        runs(&|| drop(export_preview(&p, "x".into(), "s".into(), &names).unwrap())),
        1
    );
    assert_eq!(
        runs(&|| drop(checked_list_with_summary(&p, &opts()).unwrap())),
        1
    );
    assert_eq!(
        runs(&|| drop(sheet_file_named(&p, "s", SheetFormat::Svg, &names).unwrap())),
        1
    );
}
