//! `MODEL-012` far from the origin: a house has the roof it has at the
//! origin anywhere in the range a job may have coordinates in
//! (`model::MAX_COORD`), whichever way it is turned.

use tectora_core::Project;
use tectora_core::calc::{generate_project, wall_area};
use tectora_core::check::WarningKind;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, RoofPart, RoofWindow};
use tectora_core::result::RoofGeometry;

/// A plan point turned by `deg` and moved.
type Pose<'a> = &'a dyn Fn(f64, f64) -> Point2;

fn wall(at: Point2, pitch: f64, eave: f64, overhang: f64) -> tectora_core::EdgeDef {
    plain_edge(at, pitch, eave, overhang)
}

/// A gable house 10 x 8 m of 40 degrees.
fn gable(name: &str, (x, y): (f64, f64), (w, d): (f64, f64), at: Pose) -> RoofPart {
    let corners = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)];
    let edges = (corners.iter().enumerate())
        .map(|(i, &(x, y))| wall(at(x, y), [40.0, 90.0][i % 2], 3.0, 0.5))
        .collect();
    RoofPart::new(name, edges)
}

/// The jobs: a house alone; with a gable dormer, a chimney and a window;
/// with a wing against it and a house apart.
fn jobs(at: Pose, turn: f64) -> Vec<(&'static str, Project)> {
    let mut plain = Project::new("plain");
    plain
        .parts
        .push(gable("House", (0.0, 0.0), (10.0, 8.0), at));
    let mut objects = plain.clone();
    objects.dormers.push(Dormer {
        edges: [((4.0, 3.0), 45.0), ((4.0, 1.0), 90.0), ((6.0, 1.0), 45.0)]
            .iter()
            .map(|&((x, y), pitch)| wall(at(x, y), pitch, 5.0, 0.2))
            .collect(),
        end: at(6.0, 3.0),
        host_wall: None,
    });
    let square = |x: f64, y: f64, s: f64| {
        [(x, y), (x + s, y), (x + s, y + s), (x, y + s)].map(|(x, y)| at(x, y))
    };
    objects.chimneys.push(Chimney {
        corners: square(8.0, 5.0, 0.6).to_vec(),
        height: 8.0,
    });
    if turn == 0.0 {
        let p = at(1.0, 1.0);
        objects.windows.push(RoofWindow {
            x: p.x,
            y: p.y,
            width: 0.8,
            height: 1.2,
        });
    }
    let mut two = plain.clone();
    two.parts.push(gable("Wing", (10.0, 1.0), (5.0, 5.0), at));
    two.parts.push(gable("Apart", (30.0, 1.0), (7.0, 6.0), at));
    vec![("plain", plain), ("objects", objects), ("two", two)]
}

fn posed(deg: f64, dx: f64, dy: f64) -> impl Fn(f64, f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    move |x, y| Point2::new(x * c - y * s + dx, x * s + y * c + dy)
}

/// The area, the length of each kind of line, the number of faces and the
/// findings of a roof.
type Figures = (f64, Vec<(String, f64)>, usize, Vec<WarningKind>);

/// The figures of each building, but for the notice of the distance.
fn figures(geos: &[RoofGeometry]) -> Vec<Figures> {
    (geos.iter())
        .map(|g| {
            assert!(g.error.is_none(), "{:?}", g.error);
            let mut said: Vec<WarningKind> = (g.warnings.iter().map(|w| w.kind))
                .filter(|k| *k != WarningKind::FarFromOrigin)
                .collect();
            said.sort_by_key(|k| format!("{k:?}"));
            let mut lines: Vec<(String, f64)> = Vec::new();
            for l in &g.lines {
                let key = format!("{:?} {:?}", l.kind, l.side);
                let len = (0..3)
                    .map(|i| (l.a[i] - l.b[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                match lines.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, sum)) => *sum += len,
                    None => lines.push((key, len)),
                }
            }
            lines.sort_by(|a, b| a.0.cmp(&b.0));
            (
                g.faces.iter().map(|f| f.area).sum(),
                lines,
                g.faces.len(),
                said,
            )
        })
        .collect()
}

fn compare(name: &str, near: &Project, far: &Project) {
    let (a, b) = (
        figures(&generate_project(near)),
        figures(&generate_project(far)),
    );
    assert_eq!(a.len(), b.len(), "{name}");
    for (k, (a, b)) in a.iter().zip(&b).enumerate() {
        assert!(
            (a.0 - b.0).abs() <= 1e-6 * a.0,
            "{name} {k}: {} {}",
            a.0,
            b.0
        );
        assert_eq!((a.2, &a.3), (b.2, &b.3), "{name} {k}");
        assert_eq!(a.1.len(), b.1.len(), "{name} {k}: {:?} {:?}", a.1, b.1);
        for (x, y) in a.1.iter().zip(&b.1) {
            let near = (x.1 - y.1).abs() <= 1e-6 * x.1.max(1.0);
            assert!(x.0 == y.0 && near, "{name} {k}: {x:?} {y:?}");
        }
    }
    let (a, b) = (wall_area(near), wall_area(far));
    match (a, b) {
        (Some(a), Some(b)) => assert!((a - b).abs() <= 1e-6 * a, "{name}: walls {a} {b}"),
        _ => assert_eq!(a, b, "{name}: walls"),
    }
}

const TURNS: [f64; 7] = [0.0, 10.0, 33.0, 45.0, 90.0, 137.3, 217.3];
const FAR: [f64; 11] = [
    100.0, 2_000.0, 2_499.0, 2_600.0, 9_000.0, 20_000.0, 50_000.0, 99_000.0, 250_000.0, 500_000.0,
    999_900.0,
];

/// MATH-006: from 0 to the end of the range, along an axis and across.
#[test]
fn a_roof_does_not_depend_on_how_far_out_the_house_stands() {
    for deg in TURNS {
        let near = jobs(&posed(deg, 0.0, 0.0), deg);
        for d in FAR {
            for (dx, dy) in [(d, -d), (-d, 0.0), (0.0, d)] {
                let far = jobs(&posed(deg, dx, dy), deg);
                for ((name, near), (_, far)) in near.iter().zip(&far) {
                    compare(&format!("{name}, {deg} deg at ({dx}, {dy})"), near, far);
                }
            }
        }
    }
}

/// The gable of the review, its corners stored to the millimetre: 9 x 11 m
/// under 40 degrees is 129.24 m2.
#[test]
fn the_turned_gable_at_fifty_kilometres_has_its_roof() {
    let corners = [
        (50000.0, -50000.0),
        (50008.387, -49994.554),
        (50004.03, -49987.844),
        (49995.643, -49993.291),
    ];
    let mut p = Project::new("far");
    let edges = (corners.iter().enumerate())
        .map(|(i, &(x, y))| wall(Point2::new(x, y), [40.0, 90.0][i % 2], 3.0, 0.5))
        .collect();
    p.parts.push(RoofPart::new("House", edges));
    let area = figures(&generate_project(&p))[0].0;
    let want = 9.0 * 11.0 / 40f64.to_radians().cos();
    assert!((area - want).abs() < 0.02, "{area} {want}");
}

/// Two houses of one job at two ends of the range: each has its own roof.
#[test]
fn houses_kilometres_apart_have_their_own_roofs() {
    for deg in TURNS {
        let near = jobs(&posed(deg, 0.0, 0.0), deg);
        for d in [3_000.0, 60_000.0, 900_000.0] {
            let far = jobs(&posed(deg, d, -d), deg);
            for ((name, near), (_, far)) in near.iter().zip(&far) {
                let mut job = near.clone();
                job.parts.extend(far.parts.clone());
                job.dormers.extend(far.dormers.clone());
                job.chimneys.extend(far.chimneys.clone());
                job.windows.extend(far.windows.clone());
                let one = figures(&generate_project(near));
                let both = figures(&generate_project(&job));
                assert_eq!(both.len(), 2 * one.len());
                for (k, b) in both.iter().enumerate() {
                    let a = &one[k % one.len()];
                    let same = (a.0 - b.0).abs() <= 1e-6 * a.0 && (a.2, &a.3) == (b.2, &b.3);
                    assert!(same, "{name}, {deg} deg, {d} m, {k}: {a:?} {b:?}");
                }
            }
        }
    }
}
