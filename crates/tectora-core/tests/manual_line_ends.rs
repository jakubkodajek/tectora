//! `GEO-012`: a hand-drawn line lies on the roof it is drawn on, so it
//! counts its true length. The house is 12 x 8 m with a gable roof of 40
//! degrees over the long walls, eaves at 3 m, no overhang: its ridge runs
//! along y = 4 at `3 + 4 tan 40`.

use serde_json::{Value, json};
use tectora_core::calc::generate_project;
use tectora_core::commands::{calc, item_geometry};
use tectora_core::edit::plain_edge;
use tectora_core::edit::probe::{face_on_roof, line_end_at};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine, Project, RoofPart};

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
        material: 1,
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

/// A gable house off every grid: `L` x `W` m, 40 degrees, eaves at 3 m and
/// overhangs of `OH` all round, turned by `deg`, moved and mirrored or not.
struct Turned {
    project: Project,
    deg: f64,
    mirrored: bool,
}

const L: f64 = 11.37;
const W: f64 = 7.83;
const OH: f64 = 0.3;

impl Turned {
    fn all() -> Vec<Turned> {
        let mut out = Vec::new();
        for deg in [0.0, 37.0, 90.0, 211.3] {
            for mirrored in [false, true] {
                out.push(Turned::new(deg, mirrored));
            }
        }
        out
    }

    fn new(deg: f64, mirrored: bool) -> Turned {
        let mut house = Turned {
            project: Project::new("Turned"),
            deg,
            mirrored,
        };
        let mut corners = [(0.0, 0.0), (L, 0.0), (L, W), (0.0, W)];
        if mirrored {
            corners.reverse();
        }
        let edges = (corners.iter().zip([40.0, 90.0, 40.0, 90.0]))
            .map(|(&(x, y), pitch)| plain_edge(house.at(x, y), pitch, 3.0, OH))
            .collect();
        house.project.parts.push(RoofPart::new("House", edges));
        house
    }

    /// Where the house's own (x, y) lies in the plan.
    fn at(&self, x: f64, y: f64) -> Point2 {
        let (sin, cos) = self.deg.to_radians().sin_cos();
        let x = if self.mirrored { -x } else { x };
        Point2::new(1.23 + x * cos - y * sin, -4.56 + x * sin + y * cos)
    }

    /// The end the core gives the house's own point, as (x, y) there and z.
    fn end(&self, x: f64, y: f64) -> [f64; 3] {
        self.own(line_end_at(&generate_project(&self.project), self.at(x, y)))
    }

    fn own(&self, q: [f64; 3]) -> [f64; 3] {
        let (sin, cos) = self.deg.to_radians().sin_cos();
        let (dx, dy) = (q[0] - 1.23, q[1] + 4.56);
        let x = dx * cos + dy * sin;
        let x = if self.mirrored { -x } else { x };
        [x, dy * cos - dx * sin, q[2]]
    }

    /// The ends the editor gets for clicks (`clicked`) the grid drew at `drawn`.
    fn clicked(&self, clicked: &[Point2], drawn: &[Point2]) -> Vec<[f64; 3]> {
        let request = json!({ "op": "line_ends", "project": self.project, "points": drawn, "clicked": clicked });
        let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
        serde_json::from_value(v["ends"].clone()).unwrap()
    }

    /// Height of the roof over the house's own `y`.
    fn z(y: f64) -> f64 {
        3.0 + ((y + OH).min(W + OH - y)) * tan40()
    }
}

fn length(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt()
}

fn same(got: [f64; 3], want: [f64; 3], what: &str) {
    assert!(length(got, want) < 1e-6, "{what}: {got:?} is not {want:?}");
}

#[test]
fn an_end_within_25_cm_of_an_eave_or_a_verge_lies_on_it_however_the_house_is_turned() {
    for h in Turned::all() {
        let name = format!("{} deg, mirrored {}", h.deg, h.mirrored);
        for out in [0.0, 0.001, 0.24] {
            // Both eaves, then both verges, each away from every roof point.
            same(h.end(3.1, -OH - out), [3.1, -OH, 3.0], &name);
            same(h.end(3.1, W + OH + out), [3.1, W + OH, 3.0], &name);
            same(h.end(-OH - out, 1.7), [-OH, 1.7, Turned::z(1.7)], &name);
            same(
                h.end(L + OH + out, 6.1),
                [L + OH, 6.1, Turned::z(6.1)],
                &name,
            );
        }
        same(h.end(3.1, -OH - 0.26), [3.1, -OH - 0.26, 0.0], &name);
        same(h.end(L + OH + 0.26, 6.1), [L + OH + 0.26, 6.1, 0.0], &name);
        // Over the roof it stays where it is given.
        same(
            h.end(3.1, 0.05 - OH),
            [3.1, 0.05 - OH, 3.0 + 0.05 * tan40()],
            &name,
        );
        same(h.end(5.0, 3.0), [5.0, 3.0, Turned::z(3.0)], &name);
    }
}

/// The grid of the plan, 0.5 m, as the editor draws a click on it.
fn on_grid(p: Point2) -> Point2 {
    Point2::new((p.x * 2.0).round() / 2.0, (p.y * 2.0).round() / 2.0)
}

#[test]
fn a_click_on_a_roof_edge_or_ridge_stays_on_it_beside_the_grid() {
    for h in Turned::all() {
        let name = format!("{} deg, mirrored {}", h.deg, h.mirrored);
        let ends = |a: (f64, f64), b: (f64, f64)| {
            let at = [h.at(a.0, a.1), h.at(b.0, b.1)];
            let e = h.clicked(&at, &at.map(on_grid));
            (e[0], e[1])
        };
        // 3.5 m of the ridge from its end, and a piece in its middle.
        for (from, to) in [(L + OH, L + OH - 3.5), (2.7, 6.2)] {
            let (a, b) = ends((from, W / 2.0), (to, W / 2.0));
            assert!((length(a, b) - 3.5).abs() < 1e-6, "{name}: {a:?} {b:?}");
        }
        // The rafter from the eave to the ridge, a finger's width beside both.
        let (a, b) = ends((3.1, -OH - 0.02), (3.1, W / 2.0 + 0.02));
        let want = (W / 2.0 + OH) / 40f64.to_radians().cos();
        assert!((length(a, b) - want).abs() < 1e-6, "{name}: {a:?} {b:?}");
        // On the slope, away from every line, the grid holds; beside the
        // house too, at height 0.
        let (p, q) = (h.at(5.0, 1.5), h.at(3.0, -2.0));
        let e = h.clicked(&[p, q], &[on_grid(p), on_grid(q)]);
        assert_eq!([e[0][0], e[0][1]], [on_grid(p).x, on_grid(p).y], "{name}");
        assert!((e[0][2] - Turned::z(h.own(e[0])[1])).abs() < 1e-6, "{name}");
        assert_eq!(e[1], [on_grid(q).x, on_grid(q).y, 0.0], "{name}");
        // A coarse grid (zoomed out) that would pull a click off the roof, or
        // onto it, does not: the click says which.
        let (inside, outside) = (h.at(3.0, 0.2), h.at(3.0, -1.0));
        let e = h.clicked(&[inside, outside], &[outside, inside]);
        same(h.own(e[0]), [3.0, 0.2, Turned::z(0.2)], &name);
        same(h.own(e[1]), [3.0, -1.0, 0.0], &name);
    }
}

#[test]
fn a_click_needs_its_point_and_coordinates_in_range() {
    let ask = |clicked: Value| {
        let request = json!({ "op": "line_ends", "project": house(), "points": [{ "x": 1.0, "y": 1.0 }], "clicked": clicked });
        item_geometry(&serde_json::from_value(request).unwrap())
    };
    assert!(ask(json!([{ "x": 1.0, "y": 1.0 }])).is_ok());
    assert!(ask(json!([])).is_ok());
    assert!(ask(json!([{ "x": 1e300, "y": 0.0 }])).is_err());
    assert!(ask(json!([{ "x": 1.0, "y": 1.0 }, { "x": 1.0, "y": 1.0 }])).is_err());
}

#[test]
fn where_roofs_lie_over_each_other_the_end_lies_on_the_highest() {
    // A low lean-to whose corner lies under the big roof.
    let mut p = house();
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 0.5, 0.0);
    p.parts.push(RoofPart::new(
        "Low",
        vec![
            e(3.1, 1.1, 10.0),
            e(5.1, 1.1, 90.0),
            e(5.1, 2.1, 10.0),
            e(3.1, 2.1, 90.0),
        ],
    ));
    let geos = generate_project(&p);
    let q = line_end_at(&geos, Point2::new(3.0, 1.0));
    assert!((q[2] - 3.0 - tan40()).abs() < 1e-6, "{q:?}");
}

/// A line with one end on the roof and the other at height 0 counts the
/// height of the house with it; it is told whatever its code.
#[test]
fn a_line_from_the_roof_down_to_height_0_is_told() {
    let told = |code: &str, a: [f64; 3], b: [f64; 3]| -> Vec<(String, Option<String>)> {
        let mut p = Turned::new(0.0, false).project;
        for e in &mut p.parts[0].edges {
            e.start = Point2::new(e.start.x - 1.23, e.start.y + 4.56);
        }
        p.manual_lines.push(ManualLine {
            a,
            b,
            code: code.into(),
            length: None,
            label: String::new(),
            material: 1,
        });
        let geos = generate_project(&p);
        (geos.iter().flat_map(|g| &g.warnings))
            .map(|w| {
                let v = serde_json::to_value(w).unwrap();
                (
                    v["kind"].as_str().unwrap().to_string(),
                    v["code"].as_str().map(str::to_string),
                )
            })
            .collect()
    };
    let one = vec![("line_not_level".to_string(), Some("on_ground".to_string()))];
    let ridge = Turned::z(W / 2.0);
    let top = [3.0, W / 2.0, ridge];
    for code in ["WS", "G", "OL", "T", "F"] {
        assert_eq!(told(code, [3.0, -0.5, 0.0], top), one, "{code}");
        assert_eq!(told(code, top, [3.0, -0.5, 0.0]), one, "{code}");
        // Stored before GEO-012, over the roof but at height 0.
        assert_eq!(told(code, [3.0, 0.5, 0.0], top), one, "{code}");
    }
    // Not counted, on the roof with both ends, or beside it with both.
    assert_eq!(told("M", [3.0, -0.5, 0.0], top), []);
    assert_eq!(told("WS", [3.0, -OH, 3.0], top), []);
    assert_eq!(told("WS", [3.0, -2.0, 0.0], [6.0, -2.0, 0.0]), []);
}

/// The check of an outline while it is drawn, at any angle and with corners
/// rounded to the millimetre as the plan stores them.
#[test]
fn a_footprint_drawn_at_an_angle_names_the_same_walls() {
    for h in Turned::all() {
        let name = format!("{} deg, mirrored {}", h.deg, h.mirrored);
        let ask = |pts: &[(f64, f64)]| -> Vec<(u64, String)> {
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            let points: Vec<Value> = (pts.iter().map(|&(x, y)| h.at(x, y)))
                .map(|p| json!({ "x": mm(p.x), "y": mm(p.y) }))
                .collect();
            let request = json!({ "op": "check_draft", "points": points });
            let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
            (v["walls"].as_array().unwrap().iter())
                .map(|w| {
                    (
                        w["wall"].as_u64().unwrap(),
                        w["code"].as_str().unwrap().into(),
                    )
                })
                .collect()
        };
        assert_eq!(ask(&[(0.0, 0.0), (L, 0.0), (L, W), (0.0, W)]), [], "{name}");
        assert_eq!(
            ask(&[(0.0, 0.0), (L, 0.0), (L, W), (5.3, -3.1)])[0],
            (2, "walls_cross".into()),
            "{name}"
        );
        assert_eq!(
            ask(&[(0.0, 0.0), (L, 0.0), (L - 4.13, 0.0)]),
            [(1, "walls_overlap".into())],
            "{name}"
        );
    }
}

/// Three measures of the triangle of a wall on a house off the grid: they
/// agree as typed to the centimetre, and 5 cm off they do not.
#[test]
fn three_measures_of_a_turned_house_agree_or_are_refused() {
    use tectora_core::commands::roof_helper_preview;
    let h = Turned::new(37.0, true);
    let (width, ridge) = (W / 2.0, Turned::z(W / 2.0));
    for (off, fits) in [(0.0, true), (0.05, false)] {
        for with_overhang in [false, true] {
            let width = if with_overhang { width + OH } else { width };
            let rafter = (W / 2.0 + OH) / 40f64.to_radians().cos();
            let cm = |v: f64| (v * 1000.0).round() / 1000.0;
            let request = json!({ "tool": "triangle", "width": cm(width), "rafter": cm(rafter) + off,
                "ridge": cm(ridge), "width_includes_overhang": with_overhang });
            let v =
                roof_helper_preview(&h.project, 0, 0, &serde_json::from_value(request).unwrap())
                    .unwrap();
            let v = serde_json::to_value(v).unwrap();
            assert_eq!(v["refused"].is_null(), fits, "{off} {with_overhang}: {v}");
        }
    }
}

fn face(points: Vec<Point2>) -> ManualFace {
    ManualFace {
        points,
        pitch_deg: 40.0,
        label: String::new(),
        material: 1,
    }
}

/// The corners of a face on the front slope of the turned house, from the
/// eave to the ridge, each `off` m beside its line, and its true area.
fn slope_face(h: &Turned, off: f64) -> (Vec<Point2>, f64) {
    let (eave, ridge) = (-OH, W / 2.0);
    let own = [
        (2.1, eave - off),
        (7.4, eave - off),
        (7.4, ridge + off),
        (2.1, ridge - off),
    ];
    let area = 5.3 * (ridge - eave) / 40f64.to_radians().cos();
    (own.map(|(x, y)| h.at(x, y)).to_vec(), area)
}

#[test]
fn a_face_drawn_along_an_eave_and_a_ridge_reaches_both_however_the_house_is_turned() {
    for h in Turned::all() {
        let name = format!("{} deg, mirrored {}", h.deg, h.mirrored);
        for off in [0.0, 0.001, 0.02, 0.2] {
            let (corners, area) = slope_face(&h, off);
            // Clicked in the plan, whose grid draws the corners elsewhere.
            let drawn: Vec<Point2> = corners.iter().copied().map(on_grid).collect();
            let ends = h.clicked(&corners, &drawn);
            for (e, z) in ends
                .iter()
                .zip([3.0, 3.0, Turned::z(W / 2.0), Turned::z(W / 2.0)])
            {
                assert!((e[2] - z).abs() < 1e-6, "{name}, {off}: {e:?}");
            }
            let clicked = face(ends.iter().map(|e| Point2::new(e[0], e[1])).collect());
            assert!(
                (clicked.area() - area).abs() < 1e-6,
                "{name}, {off}: {}",
                clicked.area()
            );
            // Given by its corners, as over MCP: the same face.
            let given = face_on_roof(&generate_project(&h.project), face(corners), &[]);
            for (a, b) in given.points.iter().zip(&clicked.points) {
                assert!(a.distance(*b) < 1e-9, "{name}, {off}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn a_face_moves_only_where_a_roof_line_is_near_and_it_stays_a_face() {
    let h = Turned::new(37.0, true);
    let geos = generate_project(&h.project);
    // Farther than 25 cm from every line, over the roof and beside it.
    let far = face(
        [(2.0, 0.5), (5.0, 0.5), (5.0, 2.0), (3.0, -2.0)]
            .map(|(x, y)| h.at(x, y))
            .to_vec(),
    );
    assert_eq!(face_on_roof(&geos, far.clone(), &[]), far);
    // A strip of 20 cm along the ridge would fold onto it: as given.
    let r = W / 2.0;
    let strip = face(
        [(2.0, r), (5.0, r), (5.0, r - 0.2), (2.0, r - 0.2)]
            .map(|(x, y)| h.at(x, y))
            .to_vec(),
    );
    assert_eq!(face_on_roof(&geos, strip.clone(), &[]), strip);
    // A corner the job holds stays where it is; a new one beside it moves.
    let (corners, _) = slope_face(&h, 0.2);
    let mut stored = face(corners.clone());
    stored.pitch_deg = 30.0;
    assert_eq!(
        face_on_roof(&geos, face(corners.clone()), &[stored]).points,
        corners
    );
    // No roof to lie on.
    assert_eq!(
        face_on_roof(&[], face(corners.clone()), &[]).points,
        corners
    );
}

/// With Alt the plan has no grid and pulls nothing onto a line of the roof the
/// point lies beside.
#[test]
fn a_click_without_the_grid_stays_beside_a_ridge() {
    let h = Turned::new(37.0, false);
    let (beside, on) = (h.at(4.0, W / 2.0 - 0.1), h.at(6.0, W / 2.0 + 0.1));
    let request = json!({ "op": "line_ends", "project": h.project, "points": [beside, on], "clicked": [null, on] });
    let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
    let ends: Vec<[f64; 3]> = serde_json::from_value(v["ends"].clone()).unwrap();
    same(
        h.own(ends[0]),
        [4.0, W / 2.0 - 0.1, Turned::z(W / 2.0 - 0.1)],
        "alt",
    );
    same(h.own(ends[1]), [6.0, W / 2.0, Turned::z(W / 2.0)], "grid");
}

/// A corner clicked on the ridge stays the number it was clicked at.
#[test]
fn a_corner_on_a_roof_line_carries_no_rounding_noise() {
    // 10 x 8 m, its overhangs put the ends of the ridge off the grid.
    let house = tectora_core::examples::find("gable").unwrap().project();
    let geos = generate_project(&house);
    for x in 1..=9 {
        let x = f64::from(x);
        let given = face(
            [(x, 1.0), (x + 0.5, 1.0), (x, 4.0)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
        );
        assert_eq!(face_on_roof(&geos, given.clone(), &[]), given, "{x}");
        // From beside the ridge as well.
        assert_eq!(line_end_at(&geos, Point2::new(x, 4.0))[1], 4.0);
        let beside = face(
            [(x, 1.0), (x + 0.5, 1.0), (x, 3.9)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
        );
        assert_eq!(
            face_on_roof(&geos, beside, &[]).points[2],
            Point2::new(x, 4.0)
        );
    }
}

/// The ends the core gives a line from `a` to `b`: given as two plan points,
/// and clicked there with the plan's grid beside.
fn laid(p: &Project, a: (f64, f64), b: (f64, f64)) -> [Vec<[f64; 3]>; 2] {
    let at = [a, b].map(|q| Point2::new(q.0, q.1));
    let ask = |points: [Point2; 2], clicked: &[Point2]| -> Vec<[f64; 3]> {
        let request =
            json!({ "op": "line_ends", "project": p, "points": points, "clicked": clicked });
        let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
        serde_json::from_value(v["ends"].clone()).unwrap()
    };
    [ask(at, &[]), ask(at.map(on_grid), &at)]
}

/// The gable house of 10 x 8 m, eave 6 m, with a wing of eave 3 m under its
/// verge.
fn with_a_low_wing() -> Project {
    let mut p = Project::new("Wing");
    let e = |x, y, pitch, eave| plain_edge(Point2::new(x, y), pitch, eave, 0.5);
    let part = |x: f64, y: f64, w: f64, d: f64, pitch, eave| {
        let walls = [
            (x, y, pitch),
            (x + w, y, 90.0),
            (x + w, y + d, pitch),
            (x, y + d, 90.0),
        ];
        RoofPart::new("P", walls.map(|(x, y, q)| e(x, y, q, eave)).to_vec())
    };
    p.parts.push(part(0.0, 0.0, 10.0, 8.0, 35.0, 6.0));
    p.parts.push(part(10.0, 2.0, 5.0, 4.0, 30.0, 3.0));
    p
}

/// NEW2-SPECIAL-01: a line along a calculated line lies on it, under a higher
/// roof too, and counts its length.
#[test]
fn a_line_along_a_line_under_a_higher_roof_lies_on_that_line() {
    let p = with_a_low_wing();
    let geos = generate_project(&p);
    let lines: Vec<_> = (geos.iter().flat_map(|g| &g.lines))
        .filter(|l| (l.a[0] - 10.0).abs() < 1e-6 && (l.b[0] - 10.0).abs() < 1e-6)
        .collect();
    assert!(!lines.is_empty());
    for l in lines {
        let long = length(l.a, l.b);
        // From end to end, and a piece in its middle.
        for (s, e) in [(0.0, 1.0), (0.2, 0.7)] {
            let at = |t: f64| (10.0, l.a[1] + t * (l.b[1] - l.a[1]));
            for ends in laid(&p, at(s), at(e)) {
                let got = length(ends[0], ends[1]);
                assert!((got - (e - s) * long).abs() < 1e-6, "{l:?}: {ends:?}");
                assert!(ends[0][2] < 6.0, "on the higher roof: {ends:?}");
            }
        }
    }
    // Across it, on the higher roof, a line lies on that roof as before.
    for ends in laid(&p, (8.0, 3.0), (10.0, 3.0)) {
        assert!(
            (ends[0][2] - ends[1][2]).abs() < 1e-6 && ends[1][2] > 6.0,
            "{ends:?}"
        );
    }
}

/// SPEC-06: a line drawn along the eave of a tower lies on it, one along its
/// hip has the hip's true length, and both are told as doubled; so is one that
/// was laid on the roof under the tower before.
#[test]
fn a_line_along_a_tower_is_told_however_it_was_drawn() {
    use tectora_core::check::WarningKind;
    let mut p = house();
    let mut t = tectora_core::tower::Tower::pyramid(Point2::new(5.0, 4.0), 2.0, 8.0, 2.0);
    t.overhang = 0.3;
    p.towers.push(t);
    let doubled = |p: &Project, ends: &[[f64; 3]], code: &str| -> Option<f64> {
        let mut p = p.clone();
        p.manual_lines = vec![ManualLine {
            a: ends[0],
            b: ends[1],
            code: code.into(),
            length: None,
            label: String::new(),
            material: 1,
        }];
        (generate_project(&p).iter().flat_map(|g| &g.warnings))
            .find(|w| w.kind == WarningKind::DoubledLine)
            .map(|w| w.value)
    };
    let roof = tectora_core::tower::results(&p);
    let lines: Vec<_> = roof.iter().flatten().flat_map(|r| &r.lines).collect();
    let (mut eaves, mut hips) = (0, 0);
    for l in lines {
        for w in l.points.windows(2) {
            let (a, b) = (w[0], w[1]);
            if (a[0] - b[0]).hypot(a[1] - b[1]) < 0.5 {
                continue;
            }
            for flat in [false, true] {
                p.flat_roof = flat;
                for ends in laid(&p, (a[0], a[1]), (b[0], b[1])) {
                    let got = length(ends[0], ends[1]);
                    assert!((got - length(a, b)).abs() < 1e-6, "{}: {ends:?}", l.code);
                    near(doubled(&p, &ends, l.code).unwrap(), got);
                }
                // As stored before: on the roof under the tower, or at 0.
                let geos = generate_project(&p);
                let under = [a, b].map(|q| line_end_at(&geos, Point2::new(q[0], q[1])));
                assert!(doubled(&p, &under, l.code).is_some(), "{under:?}");
                let plan = [a, b].map(|q| [q[0], q[1], 0.0]);
                assert!(doubled(&p, &plan, l.code).is_some(), "{plan:?}");
                // At a height of its own it is another line.
                let above = [a, b].map(|q| [q[0], q[1], q[2] + 1.0]);
                assert_eq!(doubled(&p, &above, l.code), None);
            }
            eaves += usize::from(l.code == "T");
            hips += usize::from(l.code == "G");
        }
    }
    assert!(eaves > 0 && hips > 0, "{eaves} {hips}");
}

/// Each end counts for itself: one placed without the grid lies along a line
/// within 5 cm, as one given over MCP, one on the grid within 25 cm.
#[test]
fn an_end_without_the_grid_runs_along_a_line_only_close_to_it() {
    let p = with_a_low_wing();
    // The wing's lines on the house's wall lie under the house's verge, z < 6.
    let ends = |off: [f64; 2], grid: [bool; 2]| -> Vec<[f64; 3]> {
        let at = [
            Point2::new(10.0 - off[0], 2.5),
            Point2::new(10.0 - off[1], 3.5),
        ];
        let clicked = [0, 1].map(|i| grid[i].then_some(at[i]));
        let request = json!({ "op": "line_ends", "project": p, "points": at, "clicked": clicked });
        let v = item_geometry(&serde_json::from_value(request).unwrap()).unwrap();
        serde_json::from_value(v["ends"].clone()).unwrap()
    };
    let low = |e: &[[f64; 3]]| e.iter().all(|q| q[2] < 6.0 && q[0] == 10.0);
    assert!(low(&ends([0.2, 0.2], [true, true])));
    assert!(low(&ends([0.03, 0.03], [false, false])));
    assert!(low(&ends([0.03, 0.2], [false, true])));
    assert!(low(&ends([0.2, 0.03], [true, false])));
    for (off, grid) in [
        ([0.2, 0.2], [false, false]),
        ([0.2, 0.0], [false, true]),
        ([0.0, 0.2], [true, false]),
    ] {
        let e = ends(off, grid);
        assert!(e.iter().all(|q| q[2] > 6.0), "{off:?} {grid:?}: {e:?}");
    }
}
