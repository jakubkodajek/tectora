//! `GEO-012`: a hand-drawn line lies on the roof it is drawn on, so it
//! counts its true length. The house is 12 x 8 m with a gable roof of 40
//! degrees over the long walls, eaves at 3 m, no overhang: its ridge runs
//! along y = 4 at `3 + 4 tan 40`.

use serde_json::{Value, json};
use tectora_core::calc::generate_project;
use tectora_core::commands::{calc, item_geometry};
use tectora_core::edit::plain_edge;
use tectora_core::edit::probe::line_end_at;
use tectora_core::geom::Point2;
use tectora_core::model::{ManualLine, Project, RoofPart};

fn tan40() -> f64 {
    40f64.to_radians().tan()
}

fn house() -> Project {
    let mut p = Project::new("House");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 90.0),
            e(12.0, 8.0, 40.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    p
}

/// The length a line of `code` drawn from `a` to `b` adds to the total `key`.
fn counted(code: &str, key: &str, a: (f64, f64), b: (f64, f64)) -> f64 {
    let mut p = house();
    let total = |p: &Project| {
        serde_json::to_value(calc(p).unwrap()).unwrap()["totals"][key]
            .as_f64()
            .unwrap()
    };
    let before = total(&p);
    let request = json!({ "op": "line_ends", "project": p, "points": [{ "x": a.0, "y": a.1 }, { "x": b.0, "y": b.1 }] });
    let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
    let end = |i: usize| -> [f64; 3] { serde_json::from_value(v["ends"][i].clone()).unwrap() };
    p.manual_lines.push(ManualLine {
        a: end(0),
        b: end(1),
        code: code.into(),
        length: None,
        label: String::new(),
    });
    total(&p) - before
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.006, "{a} is not {b}");
}

#[test]
fn a_line_along_the_ridge_counts_its_length_in_plan() {
    near(counted("F", "ridge_length", (12.0, 4.0), (8.5, 4.0)), 3.5);
    // Neither end near a roof point.
    near(counted("F", "ridge_length", (3.0, 4.0), (6.5, 4.0)), 3.5);
}

#[test]
fn a_line_down_the_slope_counts_its_true_length() {
    let c = 40f64.to_radians().cos();
    near(counted("G", "hip_length", (3.0, 4.0), (3.0, 0.0)), 4.0 / c);
    near(counted("G", "hip_length", (3.0, 1.0), (3.0, 3.0)), 2.0 / c);
    // Across the slope: 3 m along the eave, 2 m up it in plan.
    let up = 2.0 * tan40();
    near(
        counted("G", "hip_length", (3.0, 1.0), (6.0, 3.0)),
        (9.0f64 + 4.0 + up * up).sqrt(),
    );
}

#[test]
fn an_end_beside_every_roof_lies_at_0() {
    let geos = generate_project(&house());
    assert_eq!(line_end_at(&geos, Point2::new(-2.0, 4.0)), [-2.0, 4.0, 0.0]);
    assert_eq!(line_end_at(&[], Point2::new(3.0, 1.0)), [3.0, 1.0, 0.0]);
    let on = line_end_at(&geos, Point2::new(3.0, 1.0));
    assert!((on[2] - 3.0 - tan40()).abs() < 1e-9, "{on:?}");
}

#[test]
fn coordinates_out_of_range_are_refused() {
    let ask = |points: Value| {
        item_geometry(
            &serde_json::from_value(
                json!({ "op": "line_ends", "project": house(), "points": points }),
            )
            .unwrap(),
        )
    };
    assert!(ask(json!([{ "x": 1e300, "y": 0.0 }])).is_err());
    assert_eq!(ask(json!([])).unwrap()["ends"], json!([]));
}

#[test]
fn a_footprint_being_drawn_names_the_walls_that_cross_or_run_back() {
    let ask = |pts: &[(f64, f64)]| -> Vec<(u64, String)> {
        let points: Vec<Value> = pts
            .iter()
            .map(|&(x, y)| json!({ "x": x, "y": y }))
            .collect();
        let v = item_geometry(
            &serde_json::from_value(json!({ "op": "check_draft", "points": points })).unwrap(),
        )
        .unwrap();
        (v["walls"].as_array().unwrap().iter())
            .map(|w| {
                (
                    w["wall"].as_u64().unwrap(),
                    w["code"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    let cross = |i| (i, "walls_cross".to_string());
    let back = |i| (i, "walls_overlap".to_string());
    // A sound house at every corner, and an L on its way round.
    for n in 1..=4 {
        assert_eq!(
            ask(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)][..n]),
            [],
            "{n}"
        );
    }
    let l = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (6.0, 4.0),
        (6.0, 9.0),
        (0.0, 9.0),
    ];
    for n in 1..=l.len() {
        assert_eq!(ask(&l[..n]), [], "{n}");
    }
    // Along one line there is nothing to say yet.
    assert_eq!(ask(&[(0.0, 0.0), (5.0, 0.0), (9.0, 0.0)]), []);
    // The bow tie: only closing it would cross.
    assert_eq!(
        ask(&[(0.0, 0.0), (10.0, 0.0), (0.0, 8.0), (10.0, 8.0)]),
        [cross(3)]
    );
    // The third wall drawn across the first.
    assert_eq!(
        ask(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (5.0, -3.0)])[0],
        cross(2)
    );
    // 10 m to the right and 10 m back, or 4 m back.
    assert_eq!(ask(&[(0.0, 0.0), (10.0, 0.0), (0.0, 0.0)]), [back(1)]);
    assert_eq!(ask(&[(0.0, 0.0), (10.0, 0.0), (6.0, 0.0)]), [back(1)]);
    // The pointer resting on the last corner is no wall.
    assert_eq!(
        ask(&[(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (10.0, 8.0)]),
        []
    );
}
