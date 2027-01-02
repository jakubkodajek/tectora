//! MODEL-006, MODEL-012, MODEL-017: the houses of
//! `tectora-roof/tests/gable_fronts.rs` as jobs, in poses with the corners
//! stored to a millimetre: a pitch break in the overhang of a gable and two
//! hips that meet on its eave line.

use std::collections::BTreeMap;

use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, EdgeDef, HalfHip, PitchBreak, RoofPart};

/// A wall from its first corner: `x`, `y`, pitch, eave height, overhang, the
/// half-hip and the break as `(height, pitch)`, none where the pitch is 0.
type Drawn = (f64, f64, f64, f64, f64, (f64, f64), (f64, f64));

const NONE: (f64, f64) = (0.0, 0.0);

/// The repro `01_halfhip_flare_oh044`.
const FLARE: &[Drawn] = &[
    (0.0, 0.0, 40.0, 3.0, 0.5, NONE, NONE),
    (10.0, 0.0, 90.0, 3.0, 0.44, (5.0, 30.0), (5.25, 55.0)),
    (10.0, 8.0, 40.0, 3.0, 0.5, NONE, NONE),
    (0.0, 8.0, 90.0, 3.0, 0.5, NONE, NONE),
];
/// The repro `01_halfhip_mansard_oh058`.
const MANSARD: &[Drawn] = &[
    (0.0, 0.0, 40.0, 3.0, 0.5, NONE, NONE),
    (10.0, 0.0, 90.0, 3.0, 0.58, (3.5, 60.0), (4.5, 30.0)),
    (10.0, 8.0, 40.0, 3.0, 0.5, NONE, NONE),
    (0.0, 8.0, 90.0, 3.0, 0.5, NONE, NONE),
];
/// The repro `02_gable_front_eave_10cm_lower`.
const BESIDE: &[Drawn] = &[
    (0.0, 0.0, 35.0, 3.0, 0.5, NONE, NONE),
    (6.0, 0.0, 35.0, 2.9, 0.5, NONE, NONE),
    (6.0, 3.0, 90.0, 3.0, 1.0, NONE, NONE),
    (0.0, 3.0, 60.0, 3.0, 0.5, NONE, (5.5, 20.0)),
];
/// The repro `04_house`.
const TEE: &[Drawn] = &[
    (0.0, 0.0, 30.0, 3.0, 0.5, NONE, NONE),
    (7.0, 0.0, 30.0, 3.0, 0.5, NONE, (3.62, 50.0)),
    (7.0, 3.0, 30.0, 3.23, 0.1, NONE, NONE),
    (4.0, 3.0, 90.0, 3.0, 0.5, (5.26, 45.0), NONE),
    (4.0, 7.0, 30.0, 3.0, 0.5, NONE, NONE),
    (1.0, 7.0, 30.0, 3.0, 0.5, NONE, NONE),
    (1.0, 3.0, 30.0, 3.32, 0.5, NONE, NONE),
    (0.0, 3.0, 20.0, 3.42, 0.5, NONE, NONE),
];
/// The repro `04_second_house`.
const JOG: &[Drawn] = &[
    (0.0, 0.0, 30.0, 3.07, 1.0, NONE, NONE),
    (13.41, 0.0, 90.0, 3.09, 1.0, NONE, NONE),
    (13.41, 8.65, 20.0, 3.0, 1.0, NONE, NONE),
    (13.11, 8.65, 30.0, 3.24, 0.0, NONE, NONE),
    (13.11, 8.7, 30.0, 3.0, 1.0, NONE, NONE),
    (1.0, 8.7, 90.0, 3.0, 1.0, (3.75, 45.0), NONE),
    (1.0, 8.65, 89.0, 3.0, 0.1, NONE, (3.9, 50.0)),
    (0.0, 8.65, 30.0, 3.0, 1.0, NONE, NONE),
];

fn job(walls: &[Drawn], place: impl Fn(f64, f64) -> (f64, f64)) -> Project {
    let edge = |&(x, y, pitch_deg, eave_height, overhang, hip, turn): &Drawn| {
        let (x, y) = place(x, y);
        EdgeDef {
            start: Point2::new(x, y),
            pitch_deg,
            eave_height,
            overhang,
            half_hip: (hip != NONE).then_some(HalfHip {
                height: hip.0,
                pitch_deg: hip.1,
            }),
            breaks: (turn != NONE)
                .then_some(PitchBreak {
                    height: turn.0,
                    pitch_deg: turn.1,
                })
                .into_iter()
                .collect(),
            priority: 0,
            direction_rad: None,
            clad: false,
            roof_continues: false,
            source: None,
            material: DEFAULT_MATERIAL,
        }
    };
    let mut p = Project::new("gable front");
    p.parts.push(RoofPart {
        name: "P".into(),
        height: None,
        drawn_to: 0.0,
        edges: walls.iter().map(edge).collect(),
    });
    p
}

/// The area, the highest point and the total of every line code.
fn figures(p: &Project) -> BTreeMap<String, f64> {
    let roof = generate_project(p);
    let mut out = BTreeMap::new();
    for g in &roof {
        for f in &g.faces {
            *out.entry("area".to_string()).or_insert(0.0) += f.area;
            for q in &f.polygon {
                let top = out.entry("top".to_string()).or_insert(f64::MIN);
                *top = top.max(q[2]);
            }
        }
        for l in &g.lines {
            *out.entry(l.dacad_code().to_string()).or_insert(0.0) += l.length();
        }
    }
    out
}

/// The areas by hand (worked out at the tests of `gable_fronts.rs`), each as
/// drawn, moved and turned with the corners stored to a millimetre. Rounding
/// moves a corner by up to 0.7 mm, so the area of a house with 45 m of eave
/// line by up to 0.03 m² and a line by some millimetres.
#[test]
fn a_gables_overhang_is_roofed_the_same_in_every_pose() {
    let mut wrong = Vec::new();
    for (name, walls, area) in [
        ("flare", FLARE, 129.125),
        ("mansard", MANSARD, 131.217),
        ("break beside", BESIDE, 41.391),
        ("T", TEE, 54.327),
        ("jog", JOG, 187.719),
    ] {
        let drawn = figures(&job(walls, |x, y| (x, y)));
        if (drawn["area"] - area).abs() > 6e-4 {
            wrong.push(format!("{name}: {} by hand {area}", drawn["area"]));
        }
        let mut ask = |pose: String, p: Project, slack: f64| {
            let got = figures(&p);
            let codes: std::collections::BTreeSet<_> = drawn.keys().chain(got.keys()).collect();
            for code in codes {
                let at = |m: &BTreeMap<String, f64>| m.get(code).copied().unwrap_or(0.0);
                if (at(&got) - at(&drawn)).abs() > slack {
                    wrong.push(format!(
                        "{name} {pose}: {code} {} drawn {}",
                        at(&got),
                        at(&drawn)
                    ));
                }
            }
        };
        for (dx, dy) in (0..50).map(|k| {
            (
                f64::from(k % 10) * 7.0 - 24.0,
                f64::from(k / 10) * 9.0 - 17.0,
            )
        }) {
            ask(
                format!("moved {dx} {dy}"),
                job(walls, |x, y| (x + dx, y + dy)),
                1e-4,
            );
        }
        ask(
            "far".into(),
            job(walls, |x, y| (x + 1234.567, y - 987.654)),
            1e-4,
        );
        for deg in [90.0f64, 180.0, 37.3] {
            let (s, c) = deg.to_radians().sin_cos();
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            let turned = job(walls, |x, y| (mm(c * x - s * y), mm(s * x + c * y)));
            ask(format!("turned {deg}"), turned, 0.03);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
