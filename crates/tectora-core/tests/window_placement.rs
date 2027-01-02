//! INP-006, MODEL-019: where a roof window is measured (`edit::position`) is
//! the face the calculation takes it off, the one that holds its foot, and
//! `place` moves it on that face. The houses are 12 x 8 m with eaves at 3 m and
//! a 0.5 m overhang, the window 0.78 x 1.18 m.

use tectora_core::calc::generate_project;
use tectora_core::edit::plain_edge;
use tectora_core::edit::position::{place, placement};
use tectora_core::edit::transform::{ItemKind, ItemRef};
use tectora_core::geom::Point2;
use tectora_core::model::{PitchBreak, Project, RoofPart, RoofWindow};

const HEIGHT: f64 = 1.18;
const IT: ItemRef = ItemRef {
    kind: ItemKind::Window,
    index: 0,
};
const TURNS: [f64; 3] = [0.0, 33.0, 90.0];

fn turn(x: f64, y: f64, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(x * c - y * s, x * s + y * c)
}

/// The house turned by `deg` round the origin, with a window at `foot`.
fn house(pitches: [f64; 4], deg: f64, foot: (f64, f64)) -> Project {
    let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    let edges = (corners.iter().zip(pitches))
        .map(|(&(x, y), pitch)| plain_edge(turn(x, y, deg), pitch, 3.0, 0.5))
        .collect();
    let mut p = Project::new("House");
    p.parts.push(RoofPart::new("House", edges));
    let at = turn(foot.0, foot.1, deg);
    p.windows.push(RoofWindow {
        x: at.x,
        y: at.y,
        width: 0.78,
        height: HEIGHT,
    });
    p
}

/// The walls of the finding: a ridge between 50 and 25 degrees.
const STEEP: [f64; 4] = [50.0, 90.0, 25.0, 90.0];

/// In plan from the south eave to that ridge: `a·tan 50 = (9 - a)·tan 25`.
fn to_ridge() -> f64 {
    let (steep, flat) = (50f64.to_radians().tan(), 25f64.to_radians().tan());
    9.0 * flat / (steep + flat)
}

fn cos50() -> f64 {
    50f64.to_radians().cos()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

/// All over the roof every 0.37 m, and with the foot a hair below and above
/// the ridge, the hips and a pitch break.
#[test]
fn a_window_is_measured_on_the_face_it_is_deducted_from() {
    let (mut asked, mut wrong) = (0, Vec::new());
    let mut mansard = house([60.0, 90.0, 60.0, 90.0], 0.0, (0.0, 0.0));
    for i in [0, 2] {
        mansard.parts[0].edges[i].breaks = vec![PitchBreak {
            height: 6.0,
            pitch_deg: 30.0,
        }];
    }
    let breaks = mansard.parts[0].edges[0].breaks.clone();
    let up = 3.0 / 60f64.to_radians().tan() - 0.5;
    let ridge = to_ridge() - 0.5;
    let mut feet: Vec<(f64, f64)> = (0..35)
        .flat_map(|i| {
            (0..25).map(move |k| (-0.45 + 0.37 * f64::from(i), -0.45 + 0.37 * f64::from(k)))
        })
        .collect();
    for d in [-0.3, -0.2, -0.01, -0.003, 0.003, 0.01, 0.2] {
        feet.extend([
            (3.0, ridge + d),
            (4.0, 4.0 + d),
            (3.0, up + d),
            (5.0, 8.0 - up + d),
            (1.5, 1.5 + d),
            (10.5, 1.5 + d),
            (10.5, 6.5 + d),
            (1.5, 6.5 + d),
        ]);
    }
    for (name, pitches) in [
        ("50 and 25", STEEP),
        ("hip", [45.0; 4]),
        ("mixed hip", [45.0, 60.0, 30.0, 50.0]),
        ("mansard", [60.0, 90.0, 60.0, 90.0]),
    ] {
        for deg in TURNS {
            for &foot in &feet {
                let mut p = house(pitches, deg, foot);
                if name == "mansard" {
                    for i in [0, 2] {
                        p.parts[0].edges[i].breaks = breaks.clone();
                    }
                }
                let geo = &generate_project(&p)[0];
                let Some(cut) = geo.window_cuts.first() else {
                    continue;
                };
                asked += 1;
                let face = &geo.faces[cut.face];
                let got = placement(&p, IT).map(|at| (at.edge, at.pitch_deg));
                if !got.is_some_and(|(e, a)| e == face.edge && (a - face.pitch_deg).abs() < 1e-6) {
                    wrong.push(format!(
                        "{name} {deg} {foot:?}: {got:?}, deducted from {} at {}",
                        face.edge, face.pitch_deg
                    ));
                }
            }
        }
    }
    assert!(asked > 9000, "{asked}");
    let n = wrong.len();
    assert!(n == 0, "{n} of {asked}: {}", wrong[..n.min(4)].join("; "));
}

/// R3-TOOLS-06: the foot 0.2 m in plan below the ridge, the middle past it: it
/// was measured on the 25 degree face, 6.52 m from the eave behind the ridge,
/// and no distance brought it down.
#[test]
fn a_window_over_the_ridge_comes_down_on_the_face_of_its_foot() {
    for deg in TURNS {
        let mut p = house(STEEP, deg, (3.0, 1.831));
        let at = placement(&p, IT).unwrap();
        assert_eq!((at.edge, at.pitch_deg), (0, 50.0), "{deg}");
        near(at.from_eave, 2.331 / cos50());
        near(at.from_left, 3.5);
        near(at.from_right, 12.5 - 3.78);
        assert_eq!(place(&mut p, IT, Some(2.0), None, None), Ok(true), "{deg}");
        let want = turn(3.0, -0.5 + 2.0 * cos50(), deg);
        assert!(want.distance(Point2::new(p.windows[0].x, p.windows[0].y)) < 1e-6);
        let at = placement(&p, IT).unwrap();
        assert_eq!(at.edge, 0, "{deg}");
        near(at.from_eave, 2.0);
    }
}

/// The number a refusal names.
fn named(e: &str, before: &str) -> f64 {
    let rest = e.split(before).nth(1).unwrap_or_else(|| panic!("{e}"));
    let number: String = (rest.chars())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    number
        .trim_end_matches('.')
        .parse()
        .unwrap_or_else(|_| panic!("{e}"))
}

/// Its middle stays on its face, so it goes up to half its height below the
/// ridge; the refusal says so to the millimetre.
#[test]
fn a_distance_past_the_ridge_is_refused_with_the_largest_one_taken() {
    let most = to_ridge() / cos50() - HEIGHT / 2.0;
    for deg in TURNS {
        let start = house(STEEP, deg, (3.0, 0.5));
        for asked in [most + 0.01, 3.9, 6.0, 400.0] {
            let mut p = start.clone();
            let e = place(&mut p, IT, Some(asked), None, None).unwrap_err();
            assert_eq!(p, start);
            let told = named(&e, "give a smaller distance, at most ");
            assert!(
                told <= most && told > most - 2e-3,
                "{deg} {asked}: {e}, {most}"
            );
            assert_eq!(place(&mut p, IT, Some(told), None, None), Ok(true), "{e}");
        }
    }
}

/// On a hip the foot or the middle leaves the face first; what the refusal
/// names is taken, and 1 cm more is not.
#[test]
fn a_distance_past_a_hip_is_refused_with_the_largest_one_taken() {
    for deg in TURNS {
        for x in [0.5, 1.5, 9.5, 10.5] {
            let start = house([45.0; 4], deg, (x, -0.3));
            let mut p = start.clone();
            let e = place(&mut p, IT, Some(6.0), None, None).unwrap_err();
            let told = named(&e, "give a smaller distance, at most ");
            assert!(
                place(&mut p, IT, Some(told + 0.01), None, None).is_err(),
                "{deg} {x}: {e}"
            );
            assert_eq!(p, start);
            assert_eq!(
                place(&mut p, IT, Some(told), None, None),
                Ok(true),
                "{deg} {x}: {e}"
            );
            assert_eq!(placement(&p, IT).unwrap().edge, 0);
        }
    }
}

/// One whose middle lies past the ridge moves along it and down, not up.
#[test]
fn a_window_over_the_ridge_goes_no_farther_over_it() {
    for deg in TURNS {
        let start = house(STEEP, deg, (3.0, 1.831));
        let here = 2.331 / cos50();
        for up in [here + 0.01, 6.0] {
            let mut p = start.clone();
            let e = place(&mut p, IT, Some(up), None, None).unwrap_err();
            assert_eq!(p, start, "{deg} {up}");
            let told = named(&e, "give a smaller distance, at most ");
            assert!(told <= here && told > here - 2e-3, "{e}");
        }
        for (down, left) in [
            (None, Some(1.0)),
            (Some(here - 0.1), Some(5.0)),
            (Some(0.0), None),
        ] {
            let mut p = start.clone();
            assert_eq!(
                place(&mut p, IT, down, left, None),
                Ok(true),
                "{deg} {down:?}"
            );
            assert_eq!(placement(&p, IT).unwrap().edge, 0);
        }
    }
}
