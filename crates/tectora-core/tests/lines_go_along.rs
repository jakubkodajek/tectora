//! `INP-007`, which building a hand-drawn line or face belongs to: one on its
//! roof, the eaves and verges included, however the building is turned. It
//! moves, turns, is mirrored and copied and rises with that building.

use tectora_core::calc::generate_project;
use tectora_core::edit::height::{set_part_eave_height, set_part_height};
use tectora_core::edit::plain_edge;
use tectora_core::edit::probe::calculated_lines;
use tectora_core::edit::transform::{DrawnOn, PlanMap, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine};
use tectora_core::{Project, RoofPart};

const POSES: [f64; 6] = [0.0, 30.0, 45.0, 90.0, 117.3, 200.0];

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn turned(x: f64, y: f64, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(mm(x * c - y * s), mm(x * s + y * c))
}

/// 10 x 8 m at `x`, gables on the short sides, turned about the origin.
fn hall(x: f64, overhang: f64, deg: f64) -> RoofPart {
    let e = |x, y, p| plain_edge(turned(x, y, deg), p, 3.0, overhang);
    let walls = vec![
        e(x, 0.0, 35.0),
        e(x + 10.0, 0.0, 90.0),
        e(x + 10.0, 8.0, 35.0),
        e(x, 8.0, 90.0),
    ];
    RoofPart::new("House", walls)
}

/// An L of two legs 6 m wide.
fn angle(overhang: f64, deg: f64) -> RoofPart {
    let l = [
        (0.0, 0.0),
        (16.0, 0.0),
        (16.0, 6.0),
        (6.0, 6.0),
        (6.0, 14.0),
        (0.0, 14.0),
    ];
    let edge = |(x, y)| plain_edge(turned(x, y, deg), 35.0, 3.0, overhang);
    RoofPart::new("L", l.into_iter().map(edge).collect())
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("Job");
    p.parts = parts;
    p
}

fn line(code: &str, a: [f64; 3], b: [f64; 3]) -> ManualLine {
    ManualLine {
        a,
        b,
        code: code.into(),
        length: None,
        label: String::new(),
        material: 1,
    }
}

/// `p` with every line of its roof drawn over by hand.
fn drawn_over(mut p: Project) -> Project {
    let lines = calculated_lines(&p, &generate_project(&p));
    p.manual_lines = (lines.iter())
        .filter(|(_, (a, b))| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.5)
        .map(|(code, (a, b))| line(code, a.map(mm), b.map(mm)))
        .collect();
    p
}

/// The kind of a line's code. The corners of a turned house are rounded to the
/// millimetre, and a verge a hair off square is an oblique one (`OS`).
fn kind(code: &str) -> &str {
    if code.starts_with('O') { "O" } else { code }
}

/// Every hand-drawn line lies end to end on a calculated line of its kind.
fn all_on_their_lines(p: &Project, what: &str) {
    let lines = calculated_lines(p, &generate_project(p));
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 0.01);
    for l in &p.manual_lines {
        let on = |(code, (a, b)): &(&str, ([f64; 3], [f64; 3]))| {
            kind(code) == kind(&l.code)
                && (near(l.a, *a) && near(l.b, *b) || near(l.a, *b) && near(l.b, *a))
        };
        assert!(lines.iter().any(on), "{what}: {l:?}");
    }
}

/// How long the lines of `p` are by kind, calculated and drawn.
fn lengths(p: &Project) -> std::collections::BTreeMap<String, f64> {
    let mut out = std::collections::BTreeMap::new();
    let calculated = calculated_lines(p, &generate_project(p));
    let long = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let all = (calculated.iter()).map(|(c, (a, b))| (c.to_string(), long(*a, *b)));
    for (code, m) in all.chain(p.manual_lines.iter().map(|l| (l.code.clone(), l.length()))) {
        *out.entry(kind(&code).to_string()).or_insert(0.0) += m;
    }
    out
}

const NEAR: PlanMap = PlanMap::Move { dx: 0.8, dy: 0.8 };
const FAR: PlanMap = PlanMap::Move { dx: 40.0, dy: 0.0 };
const TURN: PlanMap = PlanMap::Rotate {
    centre: Point2 { x: 5.0, y: 4.0 },
    deg: 45.0,
};
const MIRROR: PlanMap = PlanMap::Mirror {
    centre: Point2 { x: -2.0, y: 1.0 },
    deg: 20.0,
};

/// R3-UI-01: every line of the roof, drawn by hand, in every pose, with an
/// overhang and without.
#[test]
fn a_line_on_the_roof_goes_with_its_building() {
    for overhang in [0.5, 0.0, 0.3] {
        for deg in POSES {
            for part in [hall(0.0, overhang, deg), angle(overhang, deg)] {
                let p = drawn_over(job(vec![part]));
                let n = p.manual_lines.len();
                assert!(n >= 7, "{n}");
                let pose = format!("{} {overhang} {deg}", p.parts[0].name);
                all_on_their_lines(&p, &pose);
                for m in [NEAR, FAR, TURN, MIRROR] {
                    let what = format!("{pose} {m:?}");
                    let mut q = p.clone();
                    transform_part(&mut q, 0, m, 0);
                    all_on_their_lines(&q, &what);
                }
                for by in [0.5, 3.0, -1.0] {
                    let mut q = p.clone();
                    set_part_height(&mut q, 0, 3.0 + by).unwrap();
                    all_on_their_lines(&q, &format!("{pose} height {by}"));
                    let mut q = p.clone();
                    set_part_eave_height(&mut q, 0, 3.0 + by).unwrap();
                    all_on_their_lines(&q, &format!("{pose} eaves {by}"));
                }
            }
        }
    }
}

/// R3-UI-01: a copied house with its lines has the figures of two houses drawn
/// one by one.
#[test]
fn a_copied_house_has_the_figures_of_two() {
    for overhang in [0.5, 0.0] {
        for deg in POSES {
            let p = drawn_over(job(vec![hall(0.0, overhang, deg)]));
            let mut copied = p.clone();
            let by = turned(30.0, 0.0, deg);
            let m = PlanMap::Move { dx: by.x, dy: by.y };
            transform_part(&mut copied, 0, m, 2);
            assert_eq!(copied.manual_lines.len(), 3 * p.manual_lines.len());
            all_on_their_lines(&copied, &format!("copied {overhang} {deg}"));
            let parts = [0.0, 30.0, 60.0].map(|x| hall(x, overhang, deg));
            let apart = drawn_over(job(parts.to_vec()));
            let (got, want) = (lengths(&copied), lengths(&apart));
            assert_eq!(got.len(), want.len());
            for (code, m) in want {
                assert!((got[&code] - m).abs() < 0.05, "{code}: {} {m}", got[&code]);
            }
        }
    }
}

fn on(p: &[RoofPart], deg: f64, ends: &[(f64, f64)]) -> Vec<bool> {
    let points: Vec<Point2> = ends.iter().map(|&(x, y)| turned(x, y, deg)).collect();
    let drawn = DrawnOn::new(p);
    (0..p.len()).map(|i| drawn.belongs(&points, i)).collect()
}

/// Which of two houses that touch or stand apart a line belongs to.
#[test]
fn a_line_on_two_buildings_goes_with_neither() {
    for deg in POSES {
        // Wall to wall, without and with overhangs.
        let row = [hall(0.0, 0.0, deg), hall(10.0, 0.0, deg)];
        assert_eq!(on(&row, deg, &[(0.0, 0.0), (10.0, 0.0)]), [true, false]);
        assert_eq!(on(&row, deg, &[(12.0, 0.0), (18.0, 0.0)]), [false, true]);
        assert_eq!(on(&row, deg, &[(10.0, 0.0), (10.0, 8.0)]), [false, false]);
        assert_eq!(on(&row, deg, &[(5.0, 0.0), (15.0, 0.0)]), [false, false]);
        let wide = [hall(0.0, 0.5, deg), hall(10.0, 0.5, deg)];
        assert_eq!(on(&wide, deg, &[(10.0, 2.0), (10.0, 6.0)]), [false, false]);
        // The verge of the first over the roof of the second.
        assert_eq!(on(&wide, deg, &[(10.5, -0.5), (10.5, 4.0)]), [true, false]);
        // Within the walls of the first, under the overhang of the second.
        assert_eq!(on(&wide, deg, &[(9.7, 2.0), (9.7, 6.0)]), [true, false]);
        // Apart: up to a grid step beside the eave, and farther.
        let far = [hall(0.0, 0.5, deg), hall(30.0, 0.5, deg)];
        assert_eq!(on(&far, deg, &[(2.0, -0.55), (8.0, -0.55)]), [true, false]);
        assert_eq!(on(&far, deg, &[(2.0, -0.6), (8.0, -0.6)]), [false, false]);
        assert_eq!(on(&far, deg, &[(5.0, 4.0), (35.0, 4.0)]), [false, false]);
    }
    let one = DrawnOn::new(&[hall(0.0, 0.5, 0.0)]);
    let nan = Point2::new(f64::NAN, 0.0);
    assert!(!one.belongs(&[], 0) && !one.belongs(&[nan, nan], 0));
    assert!(!one.belongs(&[Point2::new(5.0, 4.0)], 7));
    assert!(!DrawnOn::new(&[]).belongs(&[Point2::new(5.0, 4.0)], 0));
}

/// Faces by the same rule: one under the overhang, one over the whole roof.
#[test]
fn a_face_on_the_roof_goes_with_its_building() {
    for deg in POSES {
        let mut p = job(vec![hall(0.0, 0.5, deg), hall(10.0, 0.5, deg)]);
        let face = |c: [(f64, f64); 4]| ManualFace {
            points: c.map(|(x, y)| turned(x, y, deg)).to_vec(),
            pitch_deg: 35.0,
            label: String::new(),
            material: 1,
        };
        p.manual_faces = vec![
            face([(2.0, -0.5), (6.0, -0.5), (6.0, -0.1), (2.0, -0.1)]),
            face([(-0.5, -0.5), (10.5, -0.5), (10.5, 8.5), (-0.5, 8.5)]),
            face([(14.0, 12.0), (16.0, 12.0), (16.0, 14.0), (14.0, 14.0)]),
        ];
        let was = p.manual_faces.clone();
        transform_part(&mut p, 0, FAR, 0);
        let moved = |i: usize| p.manual_faces[i] != was[i];
        assert_eq!([moved(0), moved(1), moved(2)], [true, true, false], "{deg}");
    }
}

/// R3-UI-04: a mirror turns a left verge into a right one, as it does the
/// house's own; twice, it gives the job back.
#[test]
fn a_mirrored_verge_line_changes_its_side() {
    for deg in [0.0, 90.0] {
        let m = PlanMap::Mirror {
            centre: Point2::new(3.0, 1.0),
            deg,
        };
        let mut p = drawn_over(job(vec![hall(0.0, 0.5, 0.0)]));
        for code in ["OS", "T", "WS", "M"] {
            p.manual_lines
                .push(line(code, [2.0, 1.0, 3.0], [2.0, 3.0, 4.0]));
        }
        let mut q = p.clone();
        transform_part(&mut q, 0, m, 0);
        let mut looked = 0;
        for (was, is) in p.manual_lines.iter().zip(&q.manual_lines) {
            let want = match was.code.as_str() {
                "OL" => "OR",
                "OR" => "OL",
                code => code,
            };
            looked += usize::from(want != was.code);
            assert_eq!(is.code, want);
        }
        assert_eq!(looked, 4);
        transform_part(&mut q, 0, m, 0);
        assert_eq!(q.manual_lines, p.manual_lines);
        let corners = |p: &Project| p.parts[0].outline();
        assert_eq!(corners(&q).len(), corners(&p).len());
        for c in corners(&p) {
            assert!(corners(&q).contains(&c), "{c:?}");
        }
        // Two copies: the second is not mirrored.
        let mut two = p.clone();
        two.manual_lines.retain(|l| l.code == "OL");
        two.manual_lines.truncate(1);
        transform_part(&mut two, 0, m, 2);
        let codes: Vec<&str> = two.manual_lines.iter().map(|l| l.code.as_str()).collect();
        assert_eq!(codes, ["OL", "OR", "OL"]);
    }
}
