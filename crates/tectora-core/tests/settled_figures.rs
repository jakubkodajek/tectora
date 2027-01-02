//! `GEO-009`: a figure on half of its last shown digit is rounded away from
//! zero on every surface, whichever way it was calculated: the tiles' line
//! rows like every other row, and areas as lengths are. `PROD-007`: a
//! tower's pitch break counts for the coverings it really lies between.
//! `MODEL-025`: counts of hips and valleys count straight lines.
//!
//! The expected figures are closed forms in whole millimetres, never read
//! back from the core.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::commands;
use tectora_core::export::{ListOptions, covering_lines_of, list_summary};
use tectora_core::quantities::{
    area_by_pitch, dacad_line_totals, lines_by_material, part_quantities, roof_totals,
};
use tectora_core::snapshot;

fn project(v: Value) -> Project {
    Project::from_json(&v.to_string()).expect("a job")
}

/// `(x, y, pitch, material)` per wall, eaves at 3 m.
fn walls(name: &str, overhang: f64, w: &[(f64, f64, f64, u8)]) -> Value {
    let edges: Vec<Value> = (w.iter())
        .map(|&(x, y, pitch, material)| {
            json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3.0,
                    "overhang": overhang, "material": material })
        })
        .collect();
    json!({ "name": name, "edges": edges })
}

/// A gable house `mm` millimetres wide along its ridge and 8 m deep, tiles
/// in front and `back` behind.
fn gable(mm: u32, y: f64, back: u8) -> Value {
    let w = f64::from(mm) / 1000.0;
    walls(
        "house",
        0.0,
        &[
            (0.0, y, 40.0, 1),
            (w, y, 90.0, 1),
            (w, y + 8.0, 40.0, back),
            (0.0, y + 8.0, 90.0, 1),
        ],
    )
}

/// `mm` millimetres in metres to the centimetre, half away from zero.
fn cm(mm: u32) -> f64 {
    f64::from((mm + 5) / 10) / 100.0
}

/// The figure of `code` in every place the app shows a covering's line row:
/// the Results, the Calculation tab and (but for the tiles' price list) the
/// stored result.
fn rows(p: &Project, material: u8, code: &str) -> [Option<f64>; 3] {
    let calc = commands::calc(p).expect("calc");
    let c = &calc["covering_lines"];
    let results = if material == 1 {
        c["tiles"]["codes"][code].as_f64()
    } else {
        (c["other"].as_array().unwrap().iter())
            .find(|o| o["material"] == material)
            .and_then(|o| o["codes"][code].as_f64())
    };
    let b = commands::calc_breakdown(p).expect("breakdown");
    let group = (b["lines"].as_array().unwrap().iter()).find(|g| g["code"] == code);
    let breakdown = group.and_then(|g| {
        (g["coverings"].as_array()?.iter()).find(|s| s["material"] == material)?["total"].as_f64()
    });
    let key = format!("covering:{material}:line:{code}");
    let stored = snapshot::take(p).figures.unwrap().get(&key).copied();
    [results, breakdown, stored]
}

/// MATH-01: a ridge of 3.495 m between tiles and sheet metal is 3.50 m for
/// both, and ridges of 3.86 m and 5.395 m are 9.26 m (the rule's example).
/// The tiles' row was the sum of the price list's lengths, printed to five
/// decimals in single precision: 3.49 and 9.25 m.
#[test]
fn the_tiles_line_rows_are_rounded_as_every_other_row() {
    let one = project(json!({ "name": "one", "parts": [gable(3495, 0.0, 2)] }));
    let two = project(json!({ "name": "two",
        "parts": [gable(3860, 0.0, 2), gable(5395, 20.0, 2)] }));
    for (p, want) in [(one, 3.5), (two, 9.26)] {
        for material in [1, 2] {
            for code in ["F", "T"] {
                let got = rows(&p, material, code);
                assert_eq!(got, [Some(want); 3], "{}: {code} of {material}", p.name);
            }
        }
        // The plan sheet's foot is written from the same rows.
        let c = covering_lines_of(&p, &generate_project(&p)).unwrap();
        assert_eq!(c.tiles.codes["F"], want);
        assert_eq!(dacad_line_totals(&p)["F"], want);
    }
}

/// The tiles' rows of houses on a 5 mm grid are the closed form's figures,
/// the other covering has the same of what both share, and a covering has
/// alone only what `PROD-007` gives it: the ridge counts for both and is in
/// the total once, the eaves are one each.
#[test]
fn the_tiles_rows_of_houses_on_a_5_mm_grid_are_the_closed_forms() {
    // A fixed sequence, two houses a job.
    let mut seed = 20_261_231_u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..60 {
        let mm = [(); 2].map(|()| 2000 + 5 * next(2400) as u32);
        let job = |back: u8| {
            project(json!({ "name": "j",
                "parts": [gable(mm[0], 0.0, back), gable(mm[1], 20.0, back)] }))
        };
        let (mixed, tiles) = (job(2), job(1));
        let want = cm(mm[0] + mm[1]);
        let c = covering_lines_of(&mixed, &generate_project(&mixed)).unwrap();
        let metal = &c.other[0].lines.codes;
        for code in ["F", "T"] {
            assert_eq!(c.tiles.codes[code], want, "{mm:?} {code} of the tiles");
            assert_eq!(metal[code], want, "{mm:?} {code} of the sheet metal");
        }
        let all = dacad_line_totals(&mixed);
        assert_eq!(all, dacad_line_totals(&tiles), "{mm:?}");
        assert_eq!(all["F"], want, "{mm:?}: the ridge counts once");
        assert_eq!(all["T"], cm(2 * (mm[0] + mm[1])), "{mm:?}");
    }
}

/// A flat roof and a hand-drawn face of `a` x `b` m at `(x, y)`.
fn flat_and_face(a: f64, b: f64, x: f64, y: f64) -> [Project; 2] {
    let w = walls(
        "flat",
        0.0,
        &[
            (x, y, 40.0, 1),
            (x + a, y, 90.0, 1),
            (x + a, y + b, 40.0, 1),
            (x, y + b, 90.0, 1),
        ],
    );
    let corners: Vec<Value> = [(x, y), (x + a, y), (x + a, y + b), (x, y + b)]
        .iter()
        .map(|(x, y)| json!({ "x": x, "y": y }))
        .collect();
    [
        project(json!({ "name": "flat", "flat_roof": true, "parts": [w] })),
        project(json!({ "name": "face", "parts": [],
            "manual_faces": [{ "points": corners, "pitch_deg": 0 }] })),
    ]
}

/// Whether `v` is shown as `want` by who rounds it to hundredths.
fn shows(v: &Value, want: f64) -> bool {
    v.as_f64()
        .is_some_and(|v| (v * 100.0).round() / 100.0 == want)
}

/// The step of a figure on half a hundredth needs no more than its three
/// decimals (two where the third would round it down again).
fn few_digits(face: &Value) -> bool {
    face["digits"] == 3 || face["digits"] == 2
}

/// MATH-03: 3.5 x 4.33 m are 15.155 m², shown as 15.16 wherever the
/// building stands; 22 of these 48 poses were a hundredth under it.
#[test]
fn an_area_on_half_a_hundredth_is_rounded_up_in_every_position() {
    let sizes = [
        (3500, 4330),
        (2500, 2010),
        (4500, 6110),
        (7500, 8230),
        (2500, 850),
        (12500, 4010),
        (1100, 1050),
        (700, 1450),
        // 19.205: the binary number lies under the half.
        (5000, 3841),
    ];
    let places = [
        (0.0, 0.0),
        (1.0, 1.0),
        (3.3, 7.1),
        (10.0, 20.0),
        (-5.5, 2.25),
        (100.1, 33.3),
    ];
    for (a, b) in sizes {
        // In mm²: a hundredth of a square metre is 10,000 of them.
        let mm2: u64 = a * b;
        assert_eq!(mm2 % 10_000, 5_000, "on a half");
        let want = (mm2 / 10_000 + 1) as f64 / 100.0;
        for (x, y) in places {
            for p in flat_and_face(a as f64 / 1000.0, b as f64 / 1000.0, x, y) {
                let what = format!("{} {a} x {b} at ({x}, {y})", p.name);
                let calc = commands::calc(&p).expect("calc");
                let t = &calc["totals"];
                assert!(shows(&t["roof_area"], want), "{what}: {t}");
                assert!(shows(&t["area_by_material"][0][1], want), "{what}: {t}");
                if let Some(q) = calc["parts"].get(0) {
                    assert!(shows(&q["quantities"]["roof_area"], want), "{what}");
                } else {
                    assert!(shows(&calc["manual_faces"][0]["area"], want), "{what}");
                }
                assert_eq!(area_by_pitch(&p), [(0.0, want)], "{what}");
                let s = snapshot::take(&p);
                assert_eq!(s.roof_area, want, "{what}");
                assert_eq!(s.area_by_material[0].area, want, "{what}");
                let b = commands::calc_breakdown(&p).expect("breakdown");
                let face = match b["parts"].get(0) {
                    Some(part) => &part["faces"][0],
                    None => &b["manual_faces"][0],
                };
                for v in [
                    &b["roof_area"],
                    &b["materials"][0]["area"],
                    &b["materials"][0]["items"][0]["area"],
                    &face["area"],
                ] {
                    assert!(shows(v, want), "{what}: {v}");
                }
                assert!(few_digits(face), "{what}: 15.155 is all there is");
                assert!(face.get("engine_gross").is_none_or(Value::is_null));
            }
        }
    }
}

/// What an opening of 0.5 x 0.33 m takes of a flat roof, 0.165 m², is shown
/// as 0.17 in the results' row of the openings wherever the building stands.
#[test]
fn an_opening_on_half_a_hundredth_is_rounded_up_in_every_position() {
    for (x, y) in [
        (0.0, 0.0),
        (3.3, 7.1),
        (10.0, 20.0),
        (-5.5, 2.25),
        (100.1, 33.3),
    ] {
        let [mut p, _] = flat_and_face(3.0, 4.0, x, y);
        let corners = [(1.0, 1.0), (1.5, 1.0), (1.5, 1.33), (1.0, 1.33)]
            .map(|(a, b)| tectora_core::geom::Point2::new(x + a, y + b));
        p.roof_openings.push(tectora_core::Chimney {
            corners: corners.to_vec(),
            height: 0.0,
        });
        let b = commands::calc_breakdown(&p).unwrap();
        let o = &b["parts"][0]["openings"][0]["area"];
        assert!(shows(o, 0.17), "({x}, {y}): {o}");
    }
}

/// MATH-03: the plan's face labels, the hand-drawn face's own line in its bar
/// and the tower dialog round the area they get as the Results do.
#[test]
fn the_plan_and_the_dialogs_show_the_area_of_the_results() {
    for (x, y) in [(0.0, 0.0), (3.3, 7.1), (-5.5, 2.25), (100.1, 33.3)] {
        for (a, b, want) in [(3.5, 4.33, 15.16), (5.0, 3.841, 19.21), (7.5, 8.23, 61.73)] {
            let [flat, face] = flat_and_face(a, b, x, y);
            let calc = commands::calc(&flat).unwrap();
            let label = &calc["parts"][0]["geometry"]["faces"][0]["area"];
            assert!(shows(label, want), "{a} x {b} at ({x}, {y}): {label}");
            let bar = commands::item_geometry(
                &serde_json::from_value(json!({ "op": "face_area", "face": face.manual_faces[0] }))
                    .unwrap(),
            )
            .unwrap();
            assert!(shows(&bar["area"], want), "{a} x {b} at ({x}, {y}): {bar}");
        }
    }
    for f in commands::calc(&pyramid(0.0, 0.0)).unwrap()["parts"][0]["geometry"]["faces"]
        .as_array()
        .unwrap()
    {
        assert!(shows(&f["area"], 78.13), "{f}");
    }
    // A flat top of 3.5 x 4.33 m is all the roof of this tower.
    let p = project(json!({ "name": "t", "parts": [], "towers": [{
        "center": { "x": 3.3, "y": 7.1 }, "shape": "rectangle", "width": 3.5, "depth": 4.33,
        "base_height": 5, "tiers": [{ "rise": 0, "top_width": 3.5, "material": 1 }] }] }));
    let dialog = commands::tower_preview(&p.towers[0]).unwrap();
    assert!(shows(&dialog["roof_area"], 15.16), "{dialog}");
    let calc = commands::calc(&p).unwrap();
    assert!(shows(&calc["towers"][0]["roof_area"], 15.16));
    let b = commands::calc_breakdown(&p).unwrap();
    for top in [
        &dialog["result"]["cap"]["area"],
        &calc["towers"][0]["result"]["cap"]["area"],
        &b["towers"][0]["cap"],
    ] {
        assert!(shows(top, 15.16), "{top}");
    }
}

/// A pyramid of 12.5 m at 60 degrees in four coverings: 78.125 m² a face.
fn pyramid(x: f64, y: f64) -> Project {
    let s = 12.5;
    let w = [
        (x, y, 60.0, 1),
        (x + s, y, 60.0, 2),
        (x + s, y + s, 60.0, 3),
        (x, y + s, 60.0, 4),
    ];
    project(json!({ "name": "pyramid", "parts": [walls("p", 0.0, &w)] }))
}

/// MATH-03: an offer's stored result is not told as changed because the
/// building moved, and the Calculation tab does not mark the formula of a
/// plain pyramid as one that gives another area.
#[test]
fn a_moved_pyramid_keeps_its_stored_areas() {
    let stored = snapshot::take(&pyramid(0.0, 0.0));
    let areas: Vec<f64> = stored.area_by_material.iter().map(|m| m.area).collect();
    assert_eq!(areas, [78.13; 4]);
    assert_eq!(stored.roof_area, 312.5);
    for (x, y) in [(0.0, 0.0), (3.3, 7.1), (1.0, 1.0), (100.1, -33.3)] {
        let p = pyramid(x, y);
        let now = snapshot::take(&p);
        assert_eq!(snapshot::compare(&stored, &now), [], "at ({x}, {y})");
        let b = commands::calc_breakdown(&p).unwrap();
        for f in b["parts"][0]["faces"].as_array().unwrap() {
            assert!(f.get("engine_gross").is_none_or(Value::is_null), "{f}");
            assert!(few_digits(f), "{f}");
            assert!(shows(&f["area"], 78.13), "{f}");
        }
    }
}

/// What a chimney takes leaves the formula's steps adding up: 15.155 m² less
/// 1 m² are 14.155, shown as 14.16, wherever the building stands.
#[test]
fn a_face_with_a_chimney_adds_up_to_its_half_hundredth() {
    for (x, y) in [(0.0, 0.0), (3.3, 7.1), (-5.5, 2.25), (100.1, 33.3)] {
        let [mut p, _] = flat_and_face(3.5, 4.33, x, y);
        let corners = [(1.0, 1.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0)]
            .map(|(a, b)| tectora_core::geom::Point2::new(x + a, y + b));
        p.chimneys.push(tectora_core::Chimney {
            corners: corners.to_vec(),
            height: 9.0,
        });
        let b = commands::calc_breakdown(&p).unwrap();
        let f = &b["parts"][0]["faces"][0];
        assert!(shows(&f["area"], 14.16), "{f}");
        assert!(f.get("engine_gross").is_none_or(Value::is_null), "{f}");
        assert!(few_digits(f), "{f}");
        assert_eq!(snapshot::take(&p).roof_area, 14.16);
    }
}

/// An area that is not on a half stays as it is: 15.1549 m² (3.5 x 4.32997 m)
/// are 15.15.
#[test]
fn an_area_beside_a_half_is_not_moved() {
    for (depth, want) in [(4.3299714, 15.15), (4.33002, 15.16)] {
        for p in flat_and_face(3.5, depth, 3.3, 7.1) {
            let t = roof_totals(&p);
            assert_eq!(snapshot::take(&p).roof_area, want);
            assert!((t.roof_area - 3.5 * depth).abs() < 1e-11, "{t:?}");
        }
    }
}

fn square(x: f64, y: f64, s: f64) -> Value {
    json!([{ "x": x, "y": y }, { "x": x + s, "y": y },
           { "x": x + s, "y": y + s }, { "x": x, "y": y + s }])
}

fn turned(mut p: Project, deg: f64, dx: f64, dy: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let at = |q: &mut tectora_core::geom::Point2| {
        (q.x, q.y) = (q.x * c - q.y * s + dx, q.x * s + q.y * c + dy);
    };
    for part in &mut p.parts {
        part.edges.iter_mut().for_each(|e| at(&mut e.start));
    }
    for o in p.chimneys.iter_mut().chain(&mut p.roof_openings) {
        o.corners.iter_mut().for_each(&at);
    }
    p
}

/// `(hips, valleys)` of the job, and of its buildings added up.
fn counts(p: &Project) -> [(usize, usize); 2] {
    let t = roof_totals(p);
    let parts = (generate_project(p).iter())
        .map(part_quantities)
        .fold((0, 0), |(h, v), q| (h + q.hip_count, v + q.valley_count));
    [(t.hip_count, t.valley_count), parts]
}

/// A job of `part` with squares of 0.6 m at `(a, a)` as its `kind`.
fn on(kind: &str, at: &[f64], part: Value) -> Project {
    let list: Vec<Value> = (at.iter())
        .map(|&a| json!({ "corners": square(a, a, 0.6), "height": 9 }))
        .collect();
    let mut v = json!({ "name": "j", "parts": [part] });
    v[kind] = json!(list);
    project(v)
}

/// MATH-02: a chimney or an opening on a hip or a valley leaves two pieces
/// of one line, which is one hip or valley; the lengths are the pieces'.
#[test]
fn a_hip_or_valley_parted_by_an_object_counts_once() {
    let hip = || {
        walls(
            "hip",
            0.5,
            &[
                (0.0, 0.0, 40.0, 1),
                (10.0, 0.0, 40.0, 1),
                (10.0, 8.0, 40.0, 1),
                (0.0, 8.0, 40.0, 1),
            ],
        )
    };
    let l = || {
        let c = [
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 6.0),
            (6.0, 6.0),
            (6.0, 12.0),
            (0.0, 12.0),
        ];
        walls("l", 0.5, &c.map(|(x, y)| (x, y, 40.0, 1)))
    };
    // The L's outer hips are five, its valley one.
    for (what, p, want) in [
        ("hip", on("chimneys", &[], hip()), (4, 0)),
        ("a chimney", on("chimneys", &[1.2], hip()), (4, 0)),
        ("an opening", on("roof_openings", &[1.2], hip()), (4, 0)),
        ("two chimneys", on("chimneys", &[0.7, 2.2], hip()), (4, 0)),
        ("L", on("chimneys", &[], l()), (5, 1)),
        ("L, chimney", on("chimneys", &[4.2], l()), (5, 1)),
        ("L, opening", on("roof_openings", &[4.2], l()), (5, 1)),
    ] {
        for (deg, dx, dy) in [(0.0, 0.0, 0.0), (0.0, 3.3, 7.1), (37.0, 100.0, -50.0)] {
            let q = turned(p.clone(), deg, dx, dy);
            assert_eq!(counts(&q), [want; 2], "{what}, {deg} at ({dx}, {dy})");
        }
    }
    // 0.6 m of the hip's plan diagonal is gone, 0.99 m on the slope.
    let whole = roof_totals(&on("chimneys", &[], hip())).hip_length;
    let cut = roof_totals(&on("chimneys", &[1.2], hip())).hip_length;
    let t = 40f64.to_radians().tan();
    let gone = 0.6 * (2.0 + t * t).sqrt();
    assert!((whole - cut - gone).abs() < 1e-6, "{whole} {cut} {gone}");
}

/// The same on hip roofs of many sizes and pitches at any turn, a chimney far
/// down one hip and a small opening near its top.
#[test]
fn a_parted_hip_counts_once_at_any_size_pitch_and_turn() {
    for i in 0..120_u32 {
        let k = f64::from(i);
        let (a, b) = (8.0 + 0.137 * k, 6.0 + 0.0913 * (k * 7.0 % 60.0));
        let pitch = 12.0 + k * 11.0 % 62.0;
        let w = [(0.0, 0.0), (a, 0.0), (a, b), (0.0, b)].map(|(x, y)| (x, y, pitch, 1));
        let mut p = on("chimneys", &[0.4], walls("hip", 0.3, &w));
        let top = b / 2.0 - 1.0;
        p.roof_openings.push(tectora_core::Chimney {
            corners: [(0.0, 0.0), (0.3, 0.0), (0.3, 0.3), (0.0, 0.3)]
                .map(|(x, y)| tectora_core::geom::Point2::new(top + x, top + y))
                .to_vec(),
            height: 0.0,
        });
        let q = turned(p, 7.3 * k, 31.7 - k, 0.77 * k);
        assert_eq!(counts(&q), [(4, 0); 2], "{i}: {a} x {b} at {pitch}");
    }
}

/// A hip roof 10 x 8 m of 40 degrees, its front wall in stretches of a
/// covering each: `(from, covering)`; the other walls are of covering 2.
fn hip_with_front(front: &[(f64, u8)]) -> Value {
    let mut w: Vec<(f64, f64, f64, u8)> = front.iter().map(|&(x, m)| (x, 0.0, 40.0, m)).collect();
    w.extend([
        (10.0, 0.0, 40.0, 2),
        (10.0, 8.0, 40.0, 2),
        (0.0, 8.0, 40.0, 2),
    ]);
    walls("hip", 0.0, &w)
}

/// R3-FIG-01: a hip that runs from one covering into another is
/// one line (MODEL-025), also where a chimney takes the place where they
/// meet; the lengths are those of the roof in one covering.
#[test]
fn a_hip_across_coverings_counts_once() {
    let two = [(0.0, 2), (2.0, 4)];
    let three = [(0.0, 2), (1.5, 3), (3.0, 4)];
    let back = [(0.0, 2), (1.5, 3), (3.0, 2)];
    let one = [(0.0, 2)];
    for (what, at, split, whole, want) in [
        (
            "two coverings",
            &[][..],
            hip_with_front(&two),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "three coverings",
            &[],
            hip_with_front(&three),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "one of them twice",
            &[],
            hip_with_front(&back),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "a chimney below the cut",
            &[0.7],
            hip_with_front(&two),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "a chimney over the cut",
            &[1.7],
            hip_with_front(&two),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "a chimney above the cut",
            &[2.5],
            hip_with_front(&two),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "a chimney on each side",
            &[0.7, 2.5],
            hip_with_front(&two),
            hip_with_front(&one),
            (4, 0),
        ),
        (
            "a chimney and three",
            &[1.9],
            hip_with_front(&three),
            hip_with_front(&one),
            (4, 0),
        ),
    ] {
        let whole = roof_totals(&on("chimneys", at, whole));
        let split = on("chimneys", at, split);
        for (deg, dx, dy) in [(0.0, 0.0, 0.0), (0.0, 3.3, 7.1), (37.0, 100.0, -50.0)] {
            let q = turned(split.clone(), deg, dx, dy);
            assert_eq!(counts(&q), [want; 2], "{what}, {deg} at ({dx}, {dy})");
            let t = roof_totals(&q);
            for (a, b) in [
                (t.hip_length, whole.hip_length),
                (t.valley_length, whole.valley_length),
            ] {
                assert!((a - b).abs() < 1e-6, "{what}: {a} for {b}");
            }
        }
    }
}

/// A pyramid roof over `count` walls of 0.5 m in two coverings by turns.
fn strips(count: usize) -> Project {
    let side = count / 4;
    let s = side as f64 / 2.0;
    let w: Vec<(f64, f64, f64, u8)> = (0..4 * side)
        .map(|i| {
            let a = (i % side) as f64 / 2.0;
            let (x, y) = [(a, 0.0), (s, a), (s - a, s), (0.0, s - a)][i / side];
            (x, y, 40.0, 2 + (i % 2) as u8)
        })
        .collect();
    project(json!({ "name": "strips", "parts": [walls("strips", 0.0, &w)] }))
}

/// R3-FIX-01: the faces a change of covering parted are found once for the
/// roof, not anew for every piece of a hip, so a building of 400 walls in two
/// coverings by turns calculates inside the bound every calculation has
/// (`INP-004`), and its hips are four as in one covering.
#[test]
fn a_building_of_many_coverings_by_turns_calculates_inside_the_bound() {
    for (n, deg) in [(100, 0.0), (400, 0.0), (400, 37.0)] {
        let p = turned(strips(n), deg, 0.0, 0.0);
        assert_eq!(p.parts[0].edges.len(), n);
        let calc = commands::calc(&p).unwrap_or_else(|e| panic!("{n} walls, {deg}: {e:?}"));
        for q in [&calc["totals"], &calc["parts"][0]["quantities"]] {
            assert_eq!(q["hip_count"], 4, "{n} walls, {deg}");
            assert_eq!(q["valley_count"], 0, "{n} walls, {deg}");
        }
    }
}

/// The same of a valley: a wing's two valleys climb the front slope of a house
/// whose front wall changes its covering under one of them, whichever building
/// is listed first and with a chimney where the coverings meet.
#[test]
fn a_valley_across_coverings_counts_once() {
    let house = |front: &[(f64, u8)]| {
        let mut w: Vec<(f64, f64, f64, u8)> =
            (front.iter()).map(|&(x, m)| (x, 0.0, 45.0, m)).collect();
        w.extend([
            (10.0, 0.0, 90.0, 2),
            (10.0, 8.0, 45.0, 2),
            (0.0, 8.0, 90.0, 2),
        ]);
        walls("house", 0.0, &w)
    };
    let wing = walls(
        "wing",
        0.0,
        &[
            (3.0, -6.0, 90.0, 2),
            (7.0, -6.0, 45.0, 2),
            (7.0, 2.0, 90.0, 2),
            (3.0, 2.0, 45.0, 2),
        ],
    );
    // The west valley runs from (3, 0) to (5, 2).
    let job = |front: &[(f64, u8)], wing_first: bool, chimney: bool| {
        let mut parts = vec![house(front), wing.clone()];
        if wing_first {
            parts.reverse();
        }
        let chimneys = if chimney {
            json!([{ "corners": square(3.8, 0.8, 0.4), "height": 9 }])
        } else {
            json!([])
        };
        project(json!({ "name": "wing", "parts": parts, "chimneys": chimneys }))
    };
    let mut cut = 0;
    for wing_first in [false, true] {
        for chimney in [false, true] {
            let whole = roof_totals(&job(&[(0.0, 2)], wing_first, chimney)).valley_length;
            for front in [&[(0.0, 2), (4.0, 3)][..], &[(0.0, 2), (3.9, 3), (4.5, 4)]] {
                let p = job(front, wing_first, chimney);
                for (deg, dx, dy) in [(0.0, 0.0, 0.0), (37.0, 100.0, -50.0)] {
                    let q = turned(p.clone(), deg, dx, dy);
                    let what = format!("{front:?}, {wing_first}, {chimney}, {deg}");
                    assert_eq!(counts(&q), [(0, 2); 2], "{what}");
                    let t = roof_totals(&q).valley_length;
                    assert!((t - whole).abs() < 1e-6, "{what}: {t} for {whole}");
                    let pieces = (generate_project(&q).iter().flat_map(|g| &g.lines))
                        .filter(|l| l.dacad_code() == "K")
                        .count();
                    cut += usize::from(pieces > 2 + usize::from(chimney));
                }
            }
        }
    }
    assert!(cut > 0, "no valley was cut");
}

/// Two hips on one line in plan are two: the pyramid's opposite hips; and
/// two houses side by side keep their own.
#[test]
fn hips_of_other_faces_are_counted_apart() {
    assert_eq!(counts(&pyramid(0.0, 0.0)), [(4, 0); 2]);
    // A second house whose first hip runs on the line in space of the first
    // one's: of its own two faces, so a hip of its own.
    let mut two = pyramid(0.0, 0.0);
    let mut other = pyramid(30.0, 30.0);
    for e in &mut other.parts[0].edges {
        e.eave_height = 3.0 + 30.0 * 60f64.to_radians().tan();
    }
    two.parts.extend(other.parts);
    assert_eq!(counts(&two), [(8, 0); 2]);
    // So too where the houses are of two coverings.
    for e in &mut two.parts[1].edges {
        e.material = 3;
    }
    assert_eq!(counts(&two), [(8, 0); 2]);
    // A roof of 10 cm, smaller than the reach a face is asked for a point.
    let tiny = [
        (0.0, 0.0, 40.0, 1),
        (0.1, 0.0, 40.0, 1),
        (0.1, 0.08, 40.0, 1),
        (0.0, 0.08, 40.0, 1),
    ];
    let tiny = project(json!({ "name": "tiny", "parts": [walls("t", 0.0, &tiny)] }));
    assert_eq!(counts(&tiny), [(4, 0); 2]);
}

/// A wing's valley into a house, with a chimney on it: its faces are of two
/// buildings.
#[test]
fn a_valley_between_two_buildings_parted_by_a_chimney_counts_once() {
    let house = walls(
        "house",
        0.0,
        &[
            (0.0, 0.0, 45.0, 1),
            (10.0, 0.0, 90.0, 1),
            (10.0, 8.0, 45.0, 1),
            (0.0, 8.0, 90.0, 1),
        ],
    );
    let wing = walls(
        "wing",
        0.0,
        &[
            (3.0, -6.0, 90.0, 1),
            (7.0, -6.0, 45.0, 1),
            (7.0, 2.0, 90.0, 1),
            (3.0, 2.0, 45.0, 1),
        ],
    );
    // The west valley runs from (3, 0) to (5, 2).
    for chimneys in [
        json!([]),
        json!([{ "corners": square(3.8, 0.8, 0.4), "height": 9 }]),
    ] {
        let p = project(json!({ "name": "wing", "parts": [house, wing], "chimneys": chimneys }));
        assert_eq!(counts(&p), [(0, 2); 2], "{chimneys}");
    }
}

/// MATH-02: a hand-drawn hip or valley without a length is no line.
#[test]
fn a_hand_drawn_line_of_no_length_is_not_counted() {
    let line = |code: &str, b: [f64; 3], length: Value| json!({ "a": [0, 0, 3], "b": b, "code": code, "length": length });
    let p = project(json!({ "name": "hand", "parts": [], "manual_lines": [
        line("K", [1.0, 1.0, 4.0], json!(0)),
        line("G", [0.0, 0.0, 3.0], Value::Null),
        line("G", [1.0, 1.0, 4.0], Value::Null),
        line("K", [0.0, 0.0, 3.0], json!(2.5)),
    ]}));
    let t = roof_totals(&p);
    assert_eq!((t.hip_count, t.valley_count), (1, 1));
    assert_eq!(t.valley_length, 2.5);
}

/// A square tower 4 m wide of `(rise, top width, material)` tiers.
fn tower(tiers: &[(f64, f64, u8)]) -> Project {
    let tiers: Vec<Value> = (tiers.iter())
        .map(|(rise, w, m)| json!({ "rise": rise, "top_width": w, "material": m }))
        .collect();
    project(json!({ "name": "tower", "parts": [], "towers": [{
        "center": { "x": 0, "y": 0 }, "shape": "rectangle", "width": 4, "base_height": 5,
        "tiers": tiers }] }))
}

/// `PROD-007`: the pitch break between two tiers counts for both coverings,
/// whatever tier of no size a stored job has between them (TOW-02): that one
/// has no roof the break could lie along. 4 x 3 m = 12 m.
#[test]
fn a_towers_pitch_break_passes_over_a_tier_of_no_size() {
    for (what, tiers) in [
        ("no empty tier", vec![(1.0, 3.0, 1), (1.5, 0.0, 2)]),
        (
            "empty as above",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 2), (1.5, 0.0, 2)],
        ),
        (
            "empty as below",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 1), (1.5, 0.0, 2)],
        ),
        (
            "tiles above",
            vec![(1.0, 3.0, 2), (0.0, 3.0, 1), (1.5, 0.0, 1)],
        ),
        (
            "two empty tiers",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 2), (0.0, 3.0, 2), (1.5, 0.0, 2)],
        ),
    ] {
        let p = tower(&tiers);
        for material in [1, 2] {
            assert_eq!(
                rows(&p, material, "c"),
                [Some(12.0); 3],
                "{what}: {material}"
            );
        }
        assert_eq!(dacad_line_totals(&p)["c"], 12.0, "{what}");
        let b = commands::calc_breakdown(&p).unwrap();
        let c = (b["lines"].as_array().unwrap().iter())
            .find(|g| g["code"] == "c")
            .unwrap();
        assert_eq!(
            c["items"][0]["coverings"],
            json!([{ "material": 1, "total": 12.0 }, { "material": 2, "total": 12.0 }]),
            "{what}"
        );
    }
}

/// A break between two tiers of one covering is that covering's once, on a
/// roof of several too: 12 m between the tile tiers, 8 m to the sheet metal.
#[test]
fn a_towers_break_within_one_covering_counts_once() {
    let p = tower(&[(1.0, 3.0, 1), (2.0, 2.0, 1), (1.0, 0.0, 2)]);
    assert_eq!(rows(&p, 1, "c"), [Some(20.0); 3]);
    assert_eq!(rows(&p, 2, "c"), [Some(8.0); 3]);
    let b = commands::calc_breakdown(&p).unwrap();
    let c = (b["lines"].as_array().unwrap().iter())
        .find(|g| g["code"] == "c")
        .unwrap();
    assert_eq!(
        c["items"][0]["coverings"],
        json!([{ "material": 1, "total": 12.0 }])
    );
}

/// The coverings with an area, on every surface.
fn covering_areas(p: &Project) -> Vec<(u64, f64)> {
    let calc = commands::calc(p).unwrap();
    let results: Vec<(u64, f64)> =
        serde_json::from_value(calc["totals"]["area_by_material"].clone()).unwrap();
    let b = commands::calc_breakdown(p).unwrap();
    let of = |m: &Value| (m["material"].as_u64().unwrap(), m["area"].as_f64().unwrap());
    let materials = b["materials"].as_array().unwrap();
    assert_eq!(materials.iter().map(of).collect::<Vec<_>>(), results);
    let stored = snapshot::take(p).area_by_material;
    let stored: Vec<u64> = stored.iter().map(|m| u64::from(m.material)).collect();
    assert_eq!(stored, results.iter().map(|m| m.0).collect::<Vec<_>>());
    results
}

/// An empty tier in a tower of one covering changes none of its figures: no
/// line and no row of 0 m² for a covering only that tier has.
#[test]
fn a_tier_of_no_size_gives_no_covering_a_line_or_an_area() {
    for own in [1, 2] {
        let plain = tower(&[(1.0, 3.0, own), (1.5, 0.0, own)]);
        let codes: BTreeMap<String, f64> = dacad_line_totals(&plain);
        for m in [1, 2, 3] {
            let p = tower(&[(1.0, 3.0, own), (0.0, 3.0, m), (1.5, 0.0, own)]);
            let what = format!("{m} between {own}");
            assert_eq!(dacad_line_totals(&p), codes, "{what}");
            assert_eq!(covering_areas(&p), covering_areas(&plain), "{what}");
            let split = covering_lines_of(&p, &generate_project(&p));
            assert_eq!(split, None, "{what}");
            let (now, before) = (snapshot::take(&p), snapshot::take(&plain));
            assert_eq!(now.figures, before.figures, "{what}");
            assert_eq!(snapshot::compare(&before, &now), [], "{what}");
            // What MCP `calc` and the CLI give as the lines by material.
            assert_eq!(lines_by_material(&p), lines_by_material(&plain), "{what}");
        }
        assert_eq!(lines_by_material(&plain), [(own, codes)]);
    }
}

/// The lines by material (MCP `calc`, the CLI) are those of the coverings of
/// the Results panel: a break under a tier of a real covering counts for the
/// nearest tier below that has a size, past an empty one (12 m, 4 x 3 m).
#[test]
fn a_towers_lines_by_material_are_those_of_its_coverings() {
    for p in [
        tower(&[(1.0, 3.0, 1), (0.0, 3.0, 2), (1.5, 0.0, 2)]),
        tower(&[(1.0, 3.0, 1), (0.0, 3.0, 3), (1.5, 0.0, 2)]),
    ] {
        let by = lines_by_material(&p);
        let materials: Vec<u8> = by.iter().map(|m| m.0).collect();
        assert_eq!(materials, [1, 2], "{by:?}");
        for (material, codes) in by {
            assert_eq!(codes["c"], 12.0, "{material}");
            for (code, length) in codes {
                let shown = rows(&p, material, &code);
                assert_eq!(shown, [Some(length); 3], "{material} {code}");
            }
        }
    }
}

/// A covering with a real tier keeps its area, whatever empty tier it has too,
/// and so does the flat top on an empty tier: 4 x 4 m less nothing.
#[test]
fn an_empty_tier_beside_a_real_one_leaves_the_coverings_area() {
    let p = tower(&[(1.0, 3.0, 1), (0.0, 3.0, 2), (1.5, 0.0, 2)]);
    let plain = tower(&[(1.0, 3.0, 1), (1.5, 0.0, 2)]);
    assert_eq!(covering_areas(&p), covering_areas(&plain));
    let flat = covering_areas(&tower(&[(0.0, 4.0, 3)]));
    assert_eq!(flat, [(3, 16.0)]);
}

/// MATH-04: nothing deducted and no wall are 0, never "-0.0" (as audit r23
/// MATH-2202 decided for the totals): the breakdown of a building without a
/// roof.
#[test]
fn a_building_without_a_roof_deducts_no_negative_zero() {
    let crossed = [
        (0.0, 0.0, 40.0, 1),
        (10.0, 0.0, 40.0, 1),
        (0.0, 8.0, 40.0, 1),
        (10.0, 8.0, 40.0, 1),
    ];
    let p = project(json!({ "name": "crossed", "parts": [walls("x", 0.0, &crossed)] }));
    let b = commands::calc_breakdown(&p).unwrap();
    assert_eq!(b["parts"][0]["calculated"], false);
    assert_eq!(b["parts"][0]["deducted"].to_string(), "0.0");
}

/// MATH-04: the steps of a face with a corner on an axis, some of whose
/// products are 0 times a negative coordinate.
#[test]
fn a_step_of_the_area_has_no_negative_zero() {
    for [p, hand] in
        [(0.0, -4.0), (-3.5, 0.0), (-3.5, -4.33)].map(|(x, y)| flat_and_face(3.5, 4.33, x, y))
    {
        for p in [p, hand] {
            let b = commands::calc_breakdown(&p).unwrap();
            let face = match b["parts"].get(0) {
                Some(part) => &part["faces"][0],
                None => &b["manual_faces"][0],
            };
            let steps = face["products"].to_string();
            assert!(steps.contains("0.0"), "{steps}");
            assert!(
                !steps.contains("-0.0,") && !steps.contains("-0.0]"),
                "{steps}"
            );
        }
    }
}

/// MATH-04: a tower without a vertical tier has a wall area of 0.
#[test]
fn a_tower_without_walls_has_no_negative_zero() {
    let p = tower(&[(1.0, 3.0, 1), (1.5, 0.0, 1)]);
    let b = commands::calc_breakdown(&p).unwrap();
    assert_eq!(b["towers"][0]["wall_area"].to_string(), "0.0");
    let c = commands::calc(&p).unwrap();
    assert_eq!(c["towers"][0]["wall_area"].to_string(), "0.0");
}

/// MATH-04: a face without a hole deducts 0 in the export's summary.
#[test]
fn a_face_without_a_hole_deducts_no_negative_zero() {
    let p = project(json!({ "name": "g", "parts": [gable(10_000, 0.0, 1)] }));
    let s = list_summary(&p, &ListOptions::new("g", "s"));
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["faces"].as_array().unwrap().len(), 2);
    for f in v["faces"].as_array().unwrap() {
        assert_eq!(f["deducted"].to_string(), "0.0", "{f}");
    }
}
