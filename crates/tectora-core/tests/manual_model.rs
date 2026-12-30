//! `PROD-011` and `PROD-012`: a roof entered as hand-drawn faces is no
//! modelled roof, and a hand-drawn line round a face of another covering
//! counts with its own (bug report of 2026-12-30: an AI client traced a roof
//! plan as five faces and twenty lines, so there was no 3D roof, and the
//! edges of the sheet metal counted as tiles).
//!
//! The warnings are read as `calc` serializes them.

use serde_json::{Value, json};
use tectora_core::calc::generate_project;
use tectora_core::check::{WarningKind, job_warnings};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{CoveringLines, covering_lines_of};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine, Project, RoofPart};
use tectora_core::quantities::{RoofCoverage, roof_totals};
use tectora_core::tower::Tower;

const TILES: u8 = 1;
const METAL: u8 = 2;

fn face(points: &[(f64, f64)], pitch_deg: f64, material: u8) -> ManualFace {
    ManualFace {
        points: points.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
        pitch_deg,
        label: String::new(),
        material,
    }
}

fn rect(x: f64, y: f64, w: f64, d: f64, pitch_deg: f64, material: u8) -> ManualFace {
    let corners = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)];
    face(&corners, pitch_deg, material)
}

fn line(code: &str, a: (f64, f64), b: (f64, f64), material: u8) -> ManualLine {
    ManualLine {
        a: [a.0, a.1, 0.0],
        b: [b.0, b.1, 0.0],
        code: code.into(),
        length: None,
        label: String::new(),
        material,
    }
}

fn house(x: f64) -> RoofPart {
    let mut part = standard_roof(StandardRoof::Gable, 12.0, 8.0, 35.0, 3.0, 0.0);
    for e in &mut part.edges {
        e.start.x += x;
    }
    part
}

fn json_of<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap()
}

/// The warnings of the job that belong to no building.
fn of_job(p: &Project) -> Vec<Value> {
    let warnings = job_warnings(p, &generate_project(p));
    warnings.iter().map(json_of).collect()
}

/// The warnings on every building: (building, warning).
fn on_parts(p: &Project) -> Vec<(usize, Value)> {
    (generate_project(p).iter().enumerate())
        .flat_map(|(i, g)| {
            let all: Vec<_> = g.warnings.iter().map(|w| (i, json_of(w))).collect();
            all
        })
        .collect()
}

/// Every warning of `kind`, of the job and of its buildings.
fn told(p: &Project, kind: &str) -> Vec<Value> {
    let parts = on_parts(p).into_iter().map(|(_, w)| w);
    (of_job(p).into_iter().chain(parts))
        .filter(|w| w["kind"] == kind)
        .collect()
}

/// `manual_line_material` as (face, lines, materials, value), in the order
/// of the faces and materials.
fn mixed(p: &Project) -> Vec<(u64, Value, Value, f64)> {
    let mut out: Vec<_> = (told(p, "manual_line_material").iter())
        .map(|w| {
            let face = w["face"].as_u64().unwrap_or_else(|| panic!("{w}"));
            let value = w["value"].as_f64().unwrap_or_else(|| panic!("{w}"));
            assert_eq!(w["line"], w["lines"][0], "the first line: {w}");
            (face, w["lines"].clone(), w["materials"].clone(), value)
        })
        .collect();
    out.sort_by_key(|(f, _, m, _)| (*f, m.to_string()));
    out
}

/// The kinds are notices: they mark no result as wrong.
fn is_notice(p: &Project, kind: &str) -> bool {
    let geos = generate_project(p);
    let mut all = job_warnings(p, &geos);
    all.extend(geos.iter().flat_map(|g| g.warnings.clone()));
    let kinds: Vec<WarningKind> = (all.iter())
        .filter(|w| json_of(&w.kind) == kind)
        .map(|w| w.kind)
        .collect();
    assert!(!kinds.is_empty(), "no {kind}");
    kinds.iter().all(|k| k.is_notice())
}

fn rows(p: &Project) -> CoveringLines {
    covering_lines_of(p, &generate_project(p)).expect("the rows by covering")
}

fn near(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 0.006, "{what}: {got} for {want}");
}

/// PROD-011.
#[test]
fn a_job_of_hand_drawn_faces_without_a_building_is_told_once() {
    let mut p = Project::new("Faces only");
    // Two corners and a line of corners have no area; two faces count.
    p.manual_faces = vec![
        face(&[(20.0, 0.0), (25.0, 0.0)], 30.0, TILES),
        rect(0.0, 0.0, 6.0, 4.0, 60.0, TILES),
        rect(0.0, 10.0, 5.0, 2.0, 0.0, TILES),
    ];
    let only = told(&p, "manual_only");
    assert_eq!(only.len(), 1, "{:?}", of_job(&p));
    assert_eq!(
        (&only[0]["value"], &only[0]["face"]),
        (&json!(2.0), &json!(1)),
        "{}",
        only[0]
    );
    assert!(is_notice(&p, "manual_only"));

    // The figures stay: 24 / cos 60° + 10 m², and a flat take-off is whole.
    near(roof_totals(&p).roof_area, 58.0, "area");
    p.manual_faces.remove(0);
    assert_eq!(told(&p, "manual_only").len(), 1);
    assert_eq!(RoofCoverage::of(&p, 0), RoofCoverage::Complete);

    // With a building, near or far, it is not this notice.
    for x in [6.0, 200.0] {
        let mut q = p.clone();
        q.parts.push(house(x));
        assert_eq!(told(&q, "manual_only"), [] as [Value; 0], "{x}");
    }

    // Hand-drawn lines, a tower, or nothing alone.
    let mut lines = Project::new("Lines only");
    assert_eq!(of_job(&lines), [] as [Value; 0]);
    lines.manual_lines = vec![line("T", (0.0, 0.0), (6.0, 0.0), TILES)];
    assert_eq!(of_job(&lines), [] as [Value; 0]);
    let mut tower = Project::new("Tower only");
    let pyramid = Tower::pyramid(Point2::new(0.0, 0.0), 3.0, 7.5, 2.0);
    tower.towers.push(pyramid);
    assert_eq!(of_job(&tower), [] as [Value; 0]);

    // Faces that do not count: two corners, corners on a line, a pitch no
    // face has.
    for bad in [
        face(&[(0.0, 0.0), (5.0, 0.0)], 30.0, TILES),
        face(&[(0.0, 0.0), (5.0, 0.0), (9.0, 0.0)], 30.0, TILES),
        rect(0.0, 0.0, 6.0, 4.0, 120.0, TILES),
    ] {
        let mut q = Project::new("No area");
        q.manual_faces = vec![bad];
        assert_eq!(told(&q, "manual_only"), [] as [Value; 0]);
    }
}

/// Tiles over 0..6 x 0..4 and sheet metal over 0..6 x 4..7, beside `x`.
fn tiles_and_metal(x: f64) -> Project {
    let mut p = Project::new("Two coverings");
    p.manual_faces = vec![
        rect(x, 0.0, 6.0, 4.0, 35.0, TILES),
        rect(x, 4.0, 6.0, 3.0, 10.0, METAL),
    ];
    p
}

/// PROD-012.
#[test]
fn a_line_on_the_outline_of_a_face_of_another_covering_is_told() {
    let mut p = tiles_and_metal(0.0);
    p.manual_lines = vec![
        // 0: the tiles' own eave. 1: where the coverings meet, the tiles' too.
        line("T", (0.0, 0.0), (6.0, 0.0), TILES),
        line("P", (0.0, 4.0), (6.0, 4.0), TILES),
        // 2 and 3: the metal's eave and verge, given as tiles.
        line("T", (0.0, 7.0), (6.0, 7.0), TILES),
        line("OL", (0.0, 4.0), (0.0, 7.0), TILES),
        // 4 and 5: a dimension and a note count nowhere.
        line("M", (6.0, 4.0), (6.0, 7.0), TILES),
        line("X", (6.0, 4.0), (6.0, 7.0), TILES),
        // 6: 6 cm off the metal's other verge.
        line("OR", (6.06, 4.0), (6.06, 7.0), TILES),
        // 7: the metal's verge in metal.
        line("OR", (6.0, 4.0), (6.0, 7.0), METAL),
    ];
    let expected = (1, json!([2, 3]), json!([1, 2]), 2.0);
    assert_eq!(mixed(&p), [expected]);
    assert!(is_notice(&p, "manual_line_material"));

    // It counts with its own covering as before (`PROD-008`).
    let before = rows(&p);
    assert_eq!(before.tiles.codes.get("T"), Some(&12.0));
    assert_eq!(before.tiles.codes.get("OL"), Some(&3.0));

    // Told until the lines get the covering of the face.
    let mut done = p.clone();
    done.manual_lines[2].material = METAL;
    let one = (1, json!([3]), json!([1, 2]), 1.0);
    assert_eq!(mixed(&done), [one]);
    done.manual_lines[3].material = METAL;
    assert_eq!(mixed(&done), []);
    let after = rows(&done);
    assert_eq!(after.tiles.codes.get("T"), Some(&6.0));
    assert_eq!(after.tiles.codes.get("OL"), None);
    let metal = after.other.iter().find(|o| o.material == METAL).unwrap();
    assert_eq!(metal.lines.codes.get("T"), Some(&6.0));
    assert_eq!(metal.lines.codes.get("OL"), Some(&3.0));

    // With buildings it is told on the nearest one and not on the job.
    let mut built = tiles_and_metal(52.5);
    built.parts = vec![house(0.0), house(40.0)];
    built.manual_lines = vec![line("T", (52.5, 7.0), (58.5, 7.0), TILES)];
    assert_eq!(of_job(&built), [] as [Value; 0]);
    let on: Vec<(usize, Value)> = (on_parts(&built).into_iter())
        .filter(|(_, w)| w["kind"] == "manual_line_material")
        .map(|(i, w)| (i, w["lines"].clone()))
        .collect();
    assert_eq!(on, [(1, json!([0]))]);
}

/// PROD-012: which line lies on an outline.
#[test]
fn a_line_lies_on_an_outline_within_5_cm_of_one_edge_with_both_ends() {
    let on = |l: ManualLine| {
        let mut p = tiles_and_metal(0.0);
        p.manual_lines = vec![l];
        !mixed(&p).is_empty()
    };
    // 4 cm off, along a stretch of the edge, drawn the other way, at a height.
    assert!(on(line("T", (0.0, 7.04), (6.0, 7.04), TILES)));
    assert!(on(line("T", (1.0, 7.0), (2.0, 7.0), TILES)));
    assert!(on(line("T", (6.0, 7.0), (0.0, 7.0), TILES)));
    let mut high = line("T", (0.0, 7.0), (6.0, 7.0), TILES);
    (high.a[2], high.b[2]) = (5.0, 5.0);
    assert!(on(high));
    // A typed length does not move it, one of zero counts nothing.
    let mut typed = line("T", (0.0, 7.0), (6.0, 7.0), TILES);
    typed.length = Some(6.09);
    assert!(on(typed.clone()));
    typed.length = Some(0.0);
    assert!(!on(typed));
    // Past the end of the edge, across the face from corner to corner, round
    // a corner and square to the edge it only touches the outline.
    assert!(!on(line("T", (0.0, 7.0), (6.3, 7.0), TILES)));
    assert!(!on(line("G", (0.0, 4.0), (6.0, 7.0), TILES)));
    assert!(!on(line("G", (3.0, 7.0), (6.0, 5.0), TILES)));
    assert!(!on(line("OL", (3.0, 7.0), (3.0, 9.0), TILES)));
}

/// PROD-012: one notice for each face and covering of its lines.
#[test]
fn lines_of_other_coverings_are_told_by_face_and_covering() {
    let mut p = tiles_and_metal(0.0);
    p.manual_lines = vec![
        line("OR", (6.0, 0.0), (6.0, 4.0), 4),
        line("T", (0.0, 0.0), (6.0, 0.0), METAL),
        line("OL", (0.0, 0.0), (0.0, 4.0), METAL),
        // On both faces, of the covering of neither: told with the first.
        line("P", (0.0, 4.0), (6.0, 4.0), 3),
    ];
    assert_eq!(
        mixed(&p),
        [
            (0, json!([1, 2]), json!([2, 1]), 2.0),
            (0, json!([3]), json!([3, 1]), 1.0),
            (0, json!([0]), json!([4, 1]), 1.0),
        ]
    );
    // Material 0 counts with the tiles, on a line and on a face.
    p.manual_faces[0].material = 0;
    p.manual_lines = vec![line("T", (0.0, 0.0), (6.0, 0.0), TILES)];
    assert_eq!(mixed(&p), []);
    p.manual_lines = vec![line("T", (0.0, 7.0), (6.0, 7.0), 0)];
    assert_eq!(mixed(&p), [(1, json!([0]), json!([1, 2]), 1.0)]);
    // A face without area bounds nothing; numbers that are none stop nothing.
    p.manual_faces[1].points.truncate(2);
    assert_eq!(mixed(&p), []);
    let mut odd = tiles_and_metal(0.0);
    odd.manual_lines = vec![
        line("T", (f64::NAN, 7.0), (6.0, 7.0), TILES),
        line("T", (0.0, 7.0), (f64::INFINITY, 7.0), TILES),
        line("T", (0.0, 7.0), (6.0, 7.0), TILES),
    ];
    odd.manual_faces
        .push(rect(f64::NAN, 0.0, 6.0, 4.0, 10.0, METAL));
    let warnings = job_warnings(&odd, &[]);
    let lines: Vec<Value> = (warnings.iter().map(json_of))
        .filter(|w| w["kind"] == "manual_line_material")
        .map(|w| w["lines"].clone())
        .collect();
    assert_eq!(lines, [json!([2])]);
}

/// The roof of the bug report of 2026-12-30, its coordinates to a
/// centimetre: two wings, and a low sheet metal roof (face 2) under the
/// eave of the second face. No line has a `material`.
fn reported() -> Project {
    type P = (f64, f64);
    let nw: P = (0.00, 13.85);
    let ne: P = (7.81, 13.90);
    let top: P = (8.41, 13.30);
    let meet: P = (11.82, 9.86);
    let ridge: P = (0.02, 9.79);
    let eave: P = (0.03, 8.42);
    let inner: P = (6.81, 8.46);
    let foot: P = (6.84, 4.85);
    let shed: [P; 4] = [(0.03, 8.42), (7.18, 8.46), (7.19, 5.21), (0.05, 5.17)];
    let (r0, r1): (P, P) = ((12.61, 13.38), (12.88, 0.12));
    let (e0, e1): (P, P) = ((17.04, 13.48), (17.31, 0.21));
    let sw: P = (6.94, 0.00);

    let mut p = Project::new("Faces only");
    p.manual_faces = vec![
        face(&[nw, ne, top, meet, ridge], 37.1, TILES),
        face(&[ridge, meet, foot, inner, eave], 38.7, TILES),
        face(&shed, 9.9, METAL),
        face(&[top, r0, r1, sw, foot, meet], 38.1, TILES),
        face(&[r0, e0, e1, r1], 37.8, TILES),
    ];
    p.manual_lines = [
        ("T", nw, ne, 7.82),
        ("OS", ne, top, 0.96),
        ("K", top, meet, 5.50),
        ("F", ridge, meet, 11.79),
        ("OR", nw, ridge, 5.10),
        ("OL", ridge, eave, 1.76),
        ("T", eave, inner, 6.78),
        ("OR", inner, foot, 4.62),
        ("K", foot, meet, 8.11),
        ("P", shed[0], shed[1], 7.15),
        ("OR", shed[1], shed[2], 3.30),
        ("T", shed[2], shed[3], 7.15),
        ("OL", shed[3], shed[0], 3.30),
        ("OL", top, r0, 5.34),
        ("OR", r0, e0, 5.60),
        ("F", r0, r1, 13.27),
        ("T", e0, e1, 13.27),
        ("OL", e1, r1, 5.60),
        ("OR", r1, sw, 7.57),
        ("T", sw, foot, 4.86),
    ]
    .into_iter()
    .map(|(code, a, b, length)| ManualLine {
        length: Some(length),
        ..line(code, a, b, TILES)
    })
    .collect();
    p
}

/// PROD-011, PROD-012. The eave of face 1 (line 6) runs along the top of the
/// metal face and stays the tiles'.
#[test]
fn the_reported_roof_of_faces_only_is_told_with_its_metal_lines() {
    let mut p = reported();
    let only = told(&p, "manual_only");
    assert_eq!(only.len(), 1, "{:?}", of_job(&p));
    assert_eq!(
        (&only[0]["value"], &only[0]["face"]),
        (&json!(5.0), &json!(0))
    );
    assert_eq!(mixed(&p), [(2, json!([9, 10, 11, 12]), json!([1, 2]), 4.0)]);
    // What it was told before stays: the metal lies partly on face 1, and its
    // top edge on that face's eave.
    let mut kinds: Vec<String> = (of_job(&p).iter())
        .map(|w| w["kind"].as_str().unwrap().to_string())
        .collect();
    kinds.sort();
    let all = [
        "doubled_line",
        "manual_faces_overlap",
        "manual_line_material",
        "manual_only",
    ];
    assert_eq!(kinds, all);

    // The report's figures, all of them tiles: sums of the typed lengths.
    let codes = |p: &Project| rows(p).tiles.codes;
    for (code, sum) in [("T", 39.88), ("OL", 16.00), ("OR", 26.19)] {
        near(codes(&p)[code], sum, code);
    }
    // With the covering the notice asks for the metal's come off.
    for i in 9..=12 {
        p.manual_lines[i].material = METAL;
    }
    assert_eq!(mixed(&p), []);
    for (code, sum) in [("T", 32.73), ("OL", 12.70), ("OR", 22.89)] {
        near(codes(&p)[code], sum, code);
    }
    let other = rows(&p).other;
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].material, METAL);
    for (code, sum) in [("P", 7.15), ("OR", 3.30), ("T", 7.15), ("OL", 3.30)] {
        near(other[0].lines.codes[code], sum, code);
    }
}

/// PROD-012, review GAP-1: edges of several faces of one covering together
/// carry a line, and so do the pieces of a side with a corner in it.
#[test]
fn a_line_along_several_edges_of_one_covering_runs_along_it() {
    let job = |faces: Vec<ManualFace>, l: ManualLine| {
        let mut p = Project::new("Edges in line");
        p.manual_faces = faces;
        p.manual_lines = vec![l];
        mixed(&p)
    };
    let join = || line("P", (0.0, 4.0), (6.0, 4.0), TILES);
    let metal = || rect(0.0, 4.0, 6.0, 3.0, 10.0, METAL);
    let tiles = |x: f64| rect(x, 0.0, 3.0, 4.0, 35.0, TILES);
    // Told by the first face of the covering.
    let told = |face: u64| [(face, json!([0]), json!([1, 2]), 1.0)];

    // Two tile faces meet the metal one: the join is the tiles' own.
    assert_eq!(job(vec![tiles(0.0), tiles(3.0), metal()], join()), []);
    // One of them alone carries half of it.
    assert_eq!(job(vec![tiles(0.0), metal()], join()), told(1));

    // One eave along two metal faces, and not across a gap between them.
    let eave = || line("T", (0.0, 7.0), (6.0, 7.0), TILES);
    let half = |x: f64, w: f64| rect(x, 4.0, w, 3.0, 10.0, METAL);
    assert_eq!(job(vec![half(0.0, 3.0), half(3.0, 3.0)], eave()), told(0));
    assert_eq!(job(vec![half(0.0, 2.0), half(3.0, 3.0)], eave()), []);

    // A side with a corner in it, of the metal and of the tiles.
    let cornered = |y: f64, d: f64, material: u8| {
        let side = [(0.0, y), (6.0, y), (6.0, d), (2.5, d), (0.0, d)];
        face(&side, 10.0, material)
    };
    assert_eq!(job(vec![cornered(4.0, 7.0, METAL)], eave()), told(0));
    assert_eq!(job(vec![cornered(0.0, 4.0, TILES), metal()], join()), []);
}

/// PROD-012, review GAP-2: the edges of a calculated roof are edges of its
/// covering too.
#[test]
fn a_line_on_the_edge_of_a_calculated_roof_of_its_covering_is_not_told() {
    // The verge of the house (12 x 8 m), its half, and the eave, each with
    // sheet metal drawn beside it; then the same past an overhang of 0.5 m.
    let beside = |over: f64, material: u8| {
        let mut p = Project::new("House and metal");
        let mut part = house(0.0);
        for e in &mut part.edges {
            e.overhang = over;
            e.material = material;
        }
        p.parts.push(part);
        let (x, y) = (12.0 + over, -over);
        p.manual_faces = vec![
            rect(x, y, 4.0, 8.0 + 2.0 * over, 10.0, METAL),
            rect(-over, y - 3.0, 12.0 + 2.0 * over, 3.0, 10.0, METAL),
        ];
        p.manual_lines = vec![
            line("WS", (x, y), (x, 8.0 + over), TILES),
            line("OR", (x, y), (x, 4.0), TILES),
            line("T", (-over, y), (x, y), TILES),
        ];
        p
    };
    for over in [0.0, 0.5] {
        assert_eq!(mixed(&beside(over, TILES)), [], "overhang {over}");
        // A house of sheet metal has no tile edge there.
        let on_metal: Vec<_> = (mixed(&beside(over, METAL)).into_iter())
            .map(|(face, lines, _, _)| (face, lines))
            .collect();
        let all = [(0, json!([0, 1])), (1, json!([2]))];
        assert_eq!(on_metal, all, "overhang {over}");
    }
}

/// PROD-012, review BUG-4: a job too large for the check gets no list cut
/// short: all of its lines are named, or none.
#[test]
fn a_job_too_large_for_the_check_gets_no_part_of_the_lines() {
    let job = |faces: usize, lines: usize| {
        let mut p = Project::new("Large");
        p.manual_faces = vec![rect(0.0, -10.0, 6000.0, 5.0, 10.0, METAL)];
        // Tile faces of ten corners away from the metal and from each other.
        p.manual_faces.extend((0..faces).map(|i| {
            let x = i as f64 * 3.0;
            let low = (0..5).map(|k| (x + 0.5 * f64::from(k), 0.0));
            let high = (0..5).rev().map(|k| (x + 0.5 * f64::from(k), 1.0));
            face(&low.chain(high).collect::<Vec<_>>(), 30.0, TILES)
        }));
        p.manual_lines = (0..lines)
            .map(|i| line("T", (i as f64, -10.0), (i as f64 + 1.0, -10.0), TILES))
            .collect();
        let warnings = job_warnings(&p, &[]);
        let told = (warnings.iter()).find(|w| w.kind == WarningKind::ManualLineMaterial);
        told.map_or(0, |w| w.lines.len())
    };
    assert_eq!(job(2, 500), 500);
    // 20,004 edges and 4,000 lines: 80 million pairs.
    let named = job(2000, 4000);
    assert!(named == 0 || named == 4000, "{named} of 4000 lines named");
}
