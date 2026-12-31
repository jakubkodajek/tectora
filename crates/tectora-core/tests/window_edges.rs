//! MODEL-019, INP-006: a roof window whose foot corner lies on the edge of a
//! roof face, or a hair past it, stands on that face. The house is 12 x 8 m
//! with a gable roof of 45 degrees over the long walls, eaves at 3 m and a
//! 0.5 m overhang: 13 x 9 m in plan, `117·√2` = 165.463 m² of roof, from which
//! a window of 0.78 x 1.18 m takes 0.9204 m².

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::onroof::misplaced;
use tectora_core::edit::plain_edge;
use tectora_core::edit::position::{bare_roof, place};
use tectora_core::edit::transform::{ItemKind, ItemRef};
use tectora_core::geom::Point2;
use tectora_core::model::{PitchBreak, Project, RoofPart, RoofWindow};
use tectora_core::planar::window_outline;

const BARE: f64 = 117.0 * std::f64::consts::SQRT_2;
const WINDOW: f64 = 0.78 * 1.18;
/// What rounding the corners of a turned house to millimetres may change of
/// its area (`MODEL-012`), m².
const POSE: f64 = 1e-3;
/// The same with the window's corner on a corner of its face: stored up to
/// `√½` mm aside, past both edges, it loses up to `√½ mm · (1.18 + 0.78·√2)`
/// = 1.6e-3 m².
const POSE_AT_A_CORNER: f64 = 2e-3;

fn part(pitches: [f64; 4]) -> RoofPart {
    let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    let edges = (corners.iter().zip(pitches))
        .map(|(&(x, y), pitch)| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5))
        .collect();
    RoofPart::new("House", edges)
}

fn job(pitches: [f64; 4], window: Option<(f64, f64)>) -> Project {
    let mut p = Project::new("House");
    p.parts.push(part(pitches));
    p.windows.extend(window.map(|(x, y)| RoofWindow {
        x,
        y,
        width: 0.78,
        height: 1.18,
    }));
    p
}

fn gable(window: Option<(f64, f64)>) -> Project {
    job([45.0, 90.0, 45.0, 90.0], window)
}

fn turn(p: Point2, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// `p` turned round the origin, stored to the millimetre as the editor does.
fn turned(p: &Project, deg: f64) -> Project {
    let to = |x: f64, y: f64| {
        let q = turn(Point2::new(x, y), deg);
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        Point2::new(mm(q.x), mm(q.y))
    };
    let mut p = p.clone();
    for e in p.parts.iter_mut().flat_map(|part| &mut part.edges) {
        e.start = to(e.start.x, e.start.y);
    }
    for w in &mut p.windows {
        let q = to(w.x, w.y);
        (w.x, w.y) = (q.x, q.y);
    }
    p
}

/// The roof area and the kinds of the warnings.
fn figures(p: &Project) -> (f64, Vec<WarningKind>) {
    let geos = generate_project(p);
    assert!(geos.iter().all(|g| g.error.is_none()));
    let area = geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum();
    let kinds = geos.iter().flat_map(|g| &g.warnings).map(|w| w.kind);
    (area, kinds.collect())
}

/// The middle of the first window as it is drawn on its face.
fn middle(p: &Project) -> Point2 {
    let o = window_outline(&bare_roof(p), &p.windows[0]);
    Point2::new((o[0].x + o[2].x) / 2.0, (o[0].y + o[2].y) / 2.0)
}

/// As drawn and turned by every 5 degrees the roof has `area` and the warnings
/// it has as drawn, and the window is drawn on the same face. All that is
/// wrong, in one message.
fn the_same_in_every_pose(what: &str, p: &Project, area: f64, pose: f64) {
    let (drawn, kinds) = figures(p);
    assert!((drawn - area).abs() < 1e-6, "{what}: {drawn}, want {area}");
    let mid = middle(p);
    let mut wrong = Vec::new();
    for deg in (1..72).map(|k| 5.0 * f64::from(k)) {
        let q = turned(p, deg);
        let (got, told) = figures(&q);
        let off = middle(&q).distance(turn(mid, deg));
        if (got - area).abs() >= pose || told != kinds || off > 3e-3 {
            wrong.push(format!("{deg}: {got:.4} {told:?}, drawn {off:.3} m off"));
        }
    }
    let n = wrong.len();
    assert!(
        wrong.is_empty(),
        "{what}: {n} of 71 turns, want {area:.4} {kinds:?}: {}",
        wrong[..n.min(3)].join("; ")
    );
}

/// On the south slope the window's foot corner is its western one, on the
/// north slope its eastern one.
#[test]
fn a_window_on_an_eave_or_a_verge_is_deducted_in_every_pose() {
    for (what, at, pose) in [
        ("south eave", (3.0, -0.5), POSE),
        ("north eave", (3.0, 8.5), POSE),
        ("west verge", (-0.5, 2.0), POSE),
        ("east verge", (12.5, 6.0), POSE),
        ("foot of the west verge", (-0.5, -0.5), POSE_AT_A_CORNER),
    ] {
        let p = gable(Some(at));
        assert_eq!(figures(&p).1, [], "{what}");
        the_same_in_every_pose(what, &p, BARE - WINDOW, pose);
    }
}

/// The long walls at 60 degrees up to 6 m, from there at 30: the window stands
/// on the pitch break and runs up the flatter plane.
#[test]
fn a_window_on_a_pitch_break_is_deducted_from_the_upper_plane_in_every_pose() {
    for (wall, at) in [(0, (3.0, 2.0)), (2, (6.0, 6.0))] {
        let mut p = job([60.0, 90.0, 60.0, 90.0], Some(at));
        for i in [0, 2] {
            p.parts[0].edges[i].breaks = vec![PitchBreak {
                height: 6.0,
                pitch_deg: 30.0,
            }];
        }
        let mut bare = p.clone();
        bare.windows.clear();
        let (area, _) = figures(&bare);
        let it = ItemRef {
            kind: ItemKind::Window,
            index: 0,
        };
        place(&mut p, it, Some(0.0), None, None).unwrap();
        // 3 m up at 60 degrees from the edge of the overhang.
        let up = 3.0 / 60f64.to_radians().tan() - 0.5;
        let y = if wall == 0 { up } else { 8.0 - up };
        assert!((p.windows[0].y - y).abs() < 6e-4, "{:?}", p.windows[0]);
        // As drawn exactly on the break, which is no whole millimetre.
        p.windows[0].y = y;
        assert_eq!(figures(&p).1, [], "wall {wall}");
        the_same_in_every_pose(&format!("break of wall {wall}"), &p, area - WINDOW, POSE);
        p.windows[0].x = if wall == 0 { -0.5 } else { 12.5 };
        the_same_in_every_pose(
            &format!("break of wall {wall} at the verge"),
            &p,
            area - WINDOW,
            POSE_AT_A_CORNER,
        );
    }
}

/// A hip roof of 45 degrees: at (11, 1) on the hip from (12.5, -0.5) the east
/// plane holds most of the window, `y` from 1 to 1.78 and `x` from `11 - a`
/// with `a = 1.18 / √2`, but for the triangle before the hip: the plane is
/// `x >= 12 - y`. In plan `0.78² / 2` lie on it, for the window is higher than
/// wide.
#[test]
fn a_window_on_a_hip_is_deducted_from_one_plane_in_every_pose() {
    let bare = figures(&job([45.0; 4], None)).0;
    let p = job([45.0; 4], Some((11.0, 1.0)));
    let held = 0.78 * 0.78 / 2.0 * std::f64::consts::SQRT_2;
    let (drawn, kinds) = figures(&p);
    assert!((drawn - (bare - held)).abs() < 1e-6, "{drawn}");
    assert_eq!(kinds, [WarningKind::WindowPastFace]);
    // The cut runs along the hip: a millimetre and a half to the side moves
    // it by that times its length of `0.78·√2` and the slope.
    let slack = 1.5e-3 * 0.78 * 2.0 + POSE;
    let mid = middle(&p);
    for deg in (1..72).map(|k| 5.0 * f64::from(k)) {
        let q = turned(&p, deg);
        let (got, told) = figures(&q);
        assert!((got - drawn).abs() < slack, "{deg}: {got}, want {drawn}");
        assert_eq!(told, kinds, "{deg}");
        assert!(middle(&q).distance(turn(mid, deg)) < 3e-3, "{deg}");
    }
}

/// Up to 2 cm past the edge a window is on the roof (`INP-006`), and what of it
/// lies on the face is taken off: the same past the eaves and the verges.
#[test]
fn a_window_typed_a_hair_past_an_edge_is_deducted_on_every_side() {
    let before = gable(None);
    for past in [1e-7, 5e-7, 5e-5, 1e-4, 5e-4, 1e-3, 0.005, 0.01, 0.019, 0.02] {
        // Along the slope the window loses `past·√2` of its height, across it
        // `past` of its width.
        let up = 0.78 * past * std::f64::consts::SQRT_2;
        let across = 1.18 * past;
        for (side, at, off) in [
            ("south", (3.0, -0.5 - past), up),
            ("north", (3.0, 8.5 + past), up),
            ("west", (-0.5 - past, 2.0), across),
            ("east", (12.5 + past, 6.0), across),
        ] {
            let p = gable(Some(at));
            assert!(misplaced(Some(&before), &p).is_none(), "{side} {past}");
            let (area, kinds) = figures(&p);
            let want = BARE - WINDOW + off;
            assert!((area - want).abs() < 1e-6, "{side} {past}: {area} {want}");
            // A hundredth of a square metre past the face is told.
            let told = if off > 0.01 {
                vec![WarningKind::WindowPastFace]
            } else {
                vec![]
            };
            assert_eq!(kinds, told, "{side} {past}");
        }
    }
}

/// Farther than 2 cm off its corner is on no face: refused on both sides.
#[test]
fn a_window_farther_past_an_eave_is_refused_on_both_sides() {
    let before = gable(None);
    for at in [(3.0, -0.53), (3.0, 8.53)] {
        let p = gable(Some(at));
        assert!(misplaced(Some(&before), &p).is_some(), "{at:?}");
        assert!((figures(&p).0 - BARE).abs() < 1e-6, "{at:?}");
    }
}

/// The editor, the warnings and the plan sheet lay a window on the face the
/// calculation takes it off, round every corner of every face and on every
/// side, as drawn and turned: at each distance that decides (`ON_LINE`, 1.5 mm,
/// and `REACH`, 2 cm) on both sides of it.
#[test]
fn a_window_is_drawn_on_the_face_it_is_deducted_from() {
    use tectora_roof::WindowPlan;
    assert_eq!(tectora_core::edit::onroof::MIN_WIDTH, WindowPlan::REACH);
    let mut mansard = gable(None);
    for i in [0, 2] {
        mansard.parts[0].edges[i].pitch_deg = 60.0;
        mansard.parts[0].edges[i].breaks = vec![PitchBreak {
            height: 6.0,
            pitch_deg: 30.0,
        }];
    }
    let corners = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 5.0),
        (6.0, 5.0),
        (6.0, 11.0),
        (0.0, 11.0),
    ];
    let mut ell = Project::new("L");
    let edges = (corners.iter())
        .map(|&(x, y)| plain_edge(Point2::new(x, y), 40.0, 3.0, 0.4))
        .collect();
    ell.parts.push(RoofPart::new("L", edges));
    let (mut taken, mut wrong) = (0, Vec::new());
    for (name, base) in [
        ("gable", gable(None)),
        ("hip", job([45.0, 60.0, 45.0, 30.0], None)),
        ("mansard", mansard),
        ("L", ell),
    ] {
        for deg in [0.0, 20.0, 137.0] {
            let base = turned(&base, deg);
            let bare = bare_roof(&base);
            let mut places = Vec::new();
            for f in bare.iter().flat_map(|g| &g.faces) {
                let n = f.polygon.len();
                for i in 0..n {
                    let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
                    places.push((a[0], a[1]));
                    places.push((0.6 * a[0] + 0.4 * b[0], 0.6 * a[1] + 0.4 * b[1]));
                }
            }
            for (x, y) in places {
                for d in [0.0, 5e-4, 1.4e-3, 1.7e-3, 5e-3, 0.0195, 0.0205] {
                    for way in 0..4 {
                        let q = turn(Point2::new(d, 0.0), 7.0 + 90.0 * f64::from(way));
                        let mut p = base.clone();
                        p.windows.push(RoofWindow {
                            x: x + q.x,
                            y: y + q.y,
                            width: 0.78,
                            height: 1.18,
                        });
                        let geos = generate_project(&p);
                        let cuts: Vec<_> = (geos.iter())
                            .flat_map(|g| g.window_cuts.iter().map(move |c| &g.faces[c.face]))
                            .collect();
                        let [face] = cuts[..] else { continue };
                        taken += 1;
                        // Up the slope of the face, from its outline in space.
                        let o = window_outline(&bare, &p.windows[0]);
                        let (vx, vy) = (o[3].x - o[0].x, o[3].y - o[0].y);
                        let z = plane(&face.polygon);
                        let (len, cross) = (z.0.hypot(z.1), vx * z.1 - vy * z.0);
                        let along = (vx * z.0 + vy * z.1) / len;
                        let high = 1.18 / len.hypot(1.0);
                        if cross.abs() > 1e-6 || (along - high).abs() > 1e-6 {
                            wrong.push(format!("{name} {deg}: ({x:.3}, {y:.3}) + {d} way {way}"));
                        }
                    }
                }
            }
        }
    }
    assert!(taken > 2000, "{taken} windows with a cut");
    let n = wrong.len();
    assert!(n == 0, "{n} of {taken}: {}", wrong[..n.min(5)].join("; "));
}

/// How a face rises along x and y.
fn plane(poly: &[[f64; 3]]) -> (f64, f64) {
    let mut n = [0.0; 3];
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        for (k, n) in n.iter_mut().enumerate() {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            *n += a[u] * b[v] - a[v] * b[u];
        }
    }
    (-n[0] / n[2], -n[1] / n[2])
}
