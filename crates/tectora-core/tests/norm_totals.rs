//! `GEO-013`: a norm total (DIN, ÖNORM, SIA) is the plain total with the small
//! deductions left in, so a tower's roof and hand-drawn faces and lines count
//! in it. Expected figures are closed forms on a hip roof of 10 x 8 m.

mod support;

use std::collections::{BTreeMap, BTreeSet};

use support::{cos, generated_roofs::generated, tan};
use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::examples::{EXAMPLES, StandardRoof, standard_roof};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine, RoofWindow};
use tectora_core::quantities::{
    Norm, NormTotals, dacad_line_totals, dacad_line_totals_of, norm_totals, roof_totals,
    roof_totals_of,
};
use tectora_core::tower::Tower;

const NORMS: [Norm; 3] = [Norm::Din, Norm::Onorm, Norm::Sia];
const PITCH: f64 = 35.0;

/// A hip roof of 10 x 8 m, 35 degrees, eave 3 m, no overhang.
fn base() -> Project {
    let mut p = Project::new("norm");
    p.parts
        .push(standard_roof(StandardRoof::Hip, 10.0, 8.0, PITCH, 3.0, 0.0));
    p
}

fn base_area() -> f64 {
    80.0 / cos(PITCH)
}

/// The four hips of the base roof: 4 m each way in plan, 4 tan 35 up.
fn base_hips() -> f64 {
    4.0 * (32.0 + (4.0 * tan(PITCH)).powi(2)).sqrt()
}

/// A square tower round `(x, 2)` with a pyramid roof 2 m high.
fn tower(x: f64, width: f64) -> Tower {
    Tower::pyramid(Point2::new(x, 2.0), width, 7.0, 2.0)
}

/// The area and the hips of the 1 m wide tower's roof.
fn tower_roof() -> (f64, f64) {
    let area = 4.0 * 0.5 * 2.0_f64.hypot(0.5);
    let hips = 4.0 * (4.0_f64 + 0.25 + 0.25).sqrt();
    (area, hips)
}

/// A face of 4 x 3 m in plan at 60 degrees: 24 m².
fn drawn_face(x: f64) -> ManualFace {
    ManualFace {
        points: [(x, 0.0), (x + 4.0, 0.0), (x + 4.0, 3.0), (x, 3.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        pitch_deg: 60.0,
        label: String::new(),
        material: 1,
    }
}

fn drawn_line(code: &str) -> ManualLine {
    ManualLine {
        a: [20.0, 0.0, 0.0],
        b: [24.0, 0.0, 0.0],
        code: code.into(),
        length: None,
        label: String::new(),
        material: 1,
    }
}

/// 0.9204 m², below the limit of every norm, on the front face.
fn small_window() -> RoofWindow {
    RoofWindow {
        x: 7.0,
        y: 0.8,
        width: 0.78,
        height: 1.18,
    }
}

fn cm(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[track_caller]
fn assert_area(got: &NormTotals, want: f64, tolerance: f64) {
    assert!(
        (got.roof_area - want).abs() <= tolerance,
        "{:?}: area {} and not {want}",
        got.norm,
        got.roof_area
    );
}

/// What keeps the norm totals of `p` from being its plain ones.
fn differences(name: &str, p: &Project) -> Vec<String> {
    let geos = generate_project(p);
    assert!(
        geos.iter().all(|g| g.openings.is_empty()),
        "{name}: the job has a deduction"
    );
    let area = roof_totals_of(&geos, p).roof_area;
    let lines = dacad_line_totals_of(&geos, p);
    let mut bad = Vec::new();
    for norm in NORMS {
        let t = norm_totals(p, norm);
        if (t.roof_area - area).abs() > 1e-9 {
            bad.push(format!(
                "{name} {norm:?}: area {} and not {area}",
                t.roof_area
            ));
        }
        if t.lines_by_type != lines {
            bad.push(format!(
                "{name} {norm:?}: lines {:?} and not {lines:?}",
                t.lines_by_type
            ));
        }
    }
    bad
}

#[test]
fn a_job_without_small_deductions_has_the_plain_totals_under_every_norm() {
    let examples = EXAMPLES.iter().map(|e| (e.id.to_string(), e.project()));
    let made = (1..=400).map(|seed| (format!("seed {seed}"), generated(seed)));
    let (mut cases, mut bad) = (0, Vec::new());
    for (name, mut p) in examples.chain(made) {
        let bare = p.windows.is_empty()
            && p.chimneys.is_empty()
            && p.dormers.is_empty()
            && p.roof_openings.is_empty()
            && p.towers.is_empty();
        if !bare || !p.problems().is_empty() {
            continue;
        }
        cases += 1;
        bad.extend(differences(&name, &p));
        // The same beside items of its own: a tower, a face and a line that
        // stand clear of the house.
        let right = (p.parts.iter())
            .flat_map(|part| part.outline())
            .map(|c| c.x)
            .fold(0.0, f64::max);
        p.towers.push(tower(right + 10.0, 1.0));
        p.manual_faces.push(drawn_face(right + 20.0));
        p.manual_lines.push(drawn_line("K"));
        bad.extend(differences(&format!("{name} with items"), &p));
    }
    assert!(cases >= 100, "only {cases} jobs without an object");
    assert!(
        bad.is_empty(),
        "{} differences, the first:\n{}",
        bad.len(),
        bad[..bad.len().min(6)].join("\n")
    );
}

#[test]
fn a_towers_roof_counts_under_every_norm() {
    let mut p = base();
    p.towers.push(tower(3.0, 1.0));
    let (area, hips) = tower_roof();
    let shaft = 1.0 / cos(PITCH);
    for (norm, roof) in [
        (Norm::Din, base_area()),
        (Norm::Onorm, base_area()),
        (Norm::Sia, base_area() - shaft),
    ] {
        let t = norm_totals(&p, norm);
        assert_area(&t, roof + area, 1e-3);
        assert_eq!(t.lines_by_type["G"], cm(base_hips() + hips), "{norm:?}");
        assert_eq!(t.lines_by_type["T"], 36.0 + 4.0, "{norm:?}");
    }
}

#[test]
fn a_small_shaft_is_not_deducted_where_the_norm_says_so() {
    // 1.2208 m² of roof under the shaft: within DIN's 2.5 and ÖNORM's 4.0,
    // over SIA's 1.0.
    let mut small = base();
    small.towers.push(tower(3.0, 1.0));
    let plain = roof_totals(&small).roof_area;
    let shaft = 1.0 / cos(PITCH);
    assert_area(&norm_totals(&small, Norm::Din), plain + shaft, 1e-9);
    assert_area(&norm_totals(&small, Norm::Onorm), plain + shaft, 1e-9);
    assert_area(&norm_totals(&small, Norm::Sia), plain, 1e-9);
    // 4.8831 m², over every limit, on one face and across the hip.
    for x in [5.0, 3.0] {
        let mut large = base();
        large.towers.push(tower(x, 2.0));
        for norm in NORMS {
            assert_area(
                &norm_totals(&large, norm),
                roof_totals(&large).roof_area,
                1e-9,
            );
        }
    }
}

#[test]
fn hand_drawn_faces_and_lines_count_under_every_norm() {
    let mut face = base();
    face.manual_faces.push(drawn_face(20.0));
    let mut line = base();
    line.manual_lines.push(drawn_line("G"));
    let mut dimension = base();
    dimension.manual_lines.push(drawn_line("M"));
    for norm in NORMS {
        assert_area(&norm_totals(&face, norm), base_area() + 24.0, 1e-3);
        let t = norm_totals(&line, norm);
        assert_eq!(t.lines_by_type["G"], cm(base_hips() + 4.0), "{norm:?}");
        assert_area(&t, base_area(), 1e-3);
        // A dimension line counts nowhere.
        assert_eq!(norm_totals(&dimension, norm), norm_totals(&base(), norm));
    }
}

/// Every code of the two totals with how much it grew from `a` to `b`.
fn growth(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let of = |m: &BTreeMap<String, f64>, code: &str| m.get(code).copied().unwrap_or(0.0);
    let codes: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    (codes.into_iter())
        .map(|c| (c.clone(), of(b, c) - of(a, c)))
        .collect()
}

#[test]
fn a_norm_total_differs_from_the_plain_one_by_the_small_deductions_only() {
    let mut before = base();
    before.windows.push(small_window());
    let window = 0.78 * 1.18;
    let mut with_tower = before.clone();
    with_tower.towers.push(tower(5.0, 2.0));
    let mut with_face = before.clone();
    with_face.manual_faces.push(drawn_face(20.0));
    let mut with_line = before.clone();
    with_line.manual_lines.push(drawn_line("F"));
    let mut with_all = with_tower.clone();
    with_all.manual_faces.push(drawn_face(20.0));
    with_all.manual_lines.push(drawn_line("F"));
    for norm in NORMS {
        let norm_before = norm_totals(&before, norm);
        for (name, after) in [
            ("tower", &with_tower),
            ("face", &with_face),
            ("line", &with_line),
            ("all", &with_all),
        ] {
            let geos = generate_project(after);
            let norm_after = norm_totals(after, norm);
            let plain = roof_totals_of(&geos, after).roof_area;
            assert_area(&norm_after, plain + window, 1e-9);
            assert_eq!(
                norm_after.lines_by_type,
                dacad_line_totals_of(&geos, after),
                "{norm:?} {name}"
            );
            let grown = plain - roof_totals(&before).roof_area;
            assert_area(&norm_after, norm_before.roof_area + grown, 1e-9);
            let want = growth(&dacad_line_totals(&before), &dacad_line_totals(after));
            let got = growth(&norm_before.lines_by_type, &norm_after.lines_by_type);
            assert!(
                want.keys().eq(got.keys())
                    && want.iter().all(|(c, v)| (got[c] - v).abs() <= 0.01 + 1e-9),
                "{norm:?} {name}: lines grew by {got:?} and not {want:?}"
            );
        }
    }
}
