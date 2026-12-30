//! Houses turned by a general angle and drawn to a grid (MODEL-012,
//! MODEL-026): the own core gives the roof of the house as it was meant,
//! changed by no more than the moved corners themselves change it.
//!
//! Every house is one the departure cases draw along the axes; its areas are
//! closed forms, and the bounds are derived in MODEL-012 from how far
//! rounding moves a corner.

mod support;
use std::collections::BTreeMap;
use std::f64::consts::SQRT_2;

use support::wings::*;
use support::*;
use tectora_core::Project;
use tectora_core::check::{RoofWarning, WarningKind};
use tectora_core::geom::Point2;

/// `p` turned by `deg` about the origin, its corners on a grid of `per`
/// steps a metre.
fn on_the_grid(p: &Project, deg: f64, per: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let on = |v: f64| (v * per).round() / per;
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|q| q.edges.iter_mut()) {
        let (x, y) = (e.start.x, e.start.y);
        e.start = Point2::new(on(x * c - y * s), on(x * s + y * c));
    }
    out
}

/// Where the rounded house stands: a drawing is no other for having been
/// moved off its grid or turned back (MODEL-012).
#[derive(Debug, Clone, Copy)]
enum Pose {
    Rounded,
    MovedALittle,
    MovedAway,
    TurnedBack,
}

const POSES: [Pose; 4] = [
    Pose::Rounded,
    Pose::MovedALittle,
    Pose::MovedAway,
    Pose::TurnedBack,
];

/// `p`, turned by `deg` and rounded, in `pose`.
fn in_pose(p: Project, deg: f64, pose: Pose) -> Project {
    let mut out = p;
    let (s, c) = deg.to_radians().sin_cos();
    for e in out.parts.iter_mut().flat_map(|q| q.edges.iter_mut()) {
        let Point2 { x, y } = e.start;
        e.start = match pose {
            Pose::Rounded => e.start,
            Pose::MovedALittle => Point2::new(x + 0.0003, y),
            Pose::MovedAway => Point2::new(x + 3.33333, y + 7.77777),
            Pose::TurnedBack => Point2::new(x * c + y * s, y * c - x * s),
        };
    }
    out
}

/// The notices of a roof but [`WarningKind::WallsNearLine`], and how often
/// it has that one.
fn notices(roof: &Roof) -> (Vec<WarningKind>, usize) {
    let mut kinds = kinds(roof, 0);
    let all = kinds.len();
    kinds.retain(|k| *k != WarningKind::WallsNearLine);
    let near = all - kinds.len();
    (kinds, near)
}

/// What the unturned house must be: the plan of its surfaces, the length of
/// their eave outlines, its number of faces, its notices and its line sums
/// by code, each with its number of lines. All pitches are 40 degrees.
struct Meant {
    plan: f64,
    outline: f64,
    faces: usize,
    notices: Vec<WarningKind>,
    lines: BTreeMap<&'static str, (f64, usize)>,
    /// Whether its ridge runs between the tops of two hips.
    ridge_between_hips: bool,
}

fn same_roof(what: &str, roof: &Roof, meant: &Meant, r: f64) {
    let geo = &roof.geos[0];
    assert!(geo.error.is_none(), "{what}: {:?}", geo.error);
    assert_eq!(notices(roof).0, meant.notices, "{what}");
    assert_eq!(geo.faces.len(), meant.faces, "{what}");
    let (area, within) = (meant.plan / cos(40.0), r * meant.outline / cos(40.0));
    assert!(
        (roof.area - area).abs() <= within + 1e-6,
        "{what}: area {} for {area} within {within}",
        roof.area
    );
    let codes: Vec<&str> = roof.lines.keys().map(|k| k.as_ref()).collect();
    // A line of no length as meant is one only rounding can bring.
    let want: Vec<&str> = (meant.lines.iter())
        .filter(|(code, (length, _))| *length > 0.0 || roof.lines.contains_key(**code))
        .map(|(code, _)| *code)
        .collect();
    assert_eq!(codes, want, "{what}: {:?}", roof.lines);
    for (code, &(length, count)) in &meant.lines {
        let each = if *code == "F" && meant.ridge_between_hips {
            4.0 * r
        } else {
            2.0 * SQRT_2 * r / cos(40.0)
        };
        let within = count as f64 * each + 1e-6;
        let got = roof.line(code);
        assert!(
            (got - length).abs() <= within,
            "{what}: {code} {got} for {length} within {within}"
        );
    }
}

/// The house as drawn, exactly, and in `turns` turns over a right angle on a
/// grid of `per` steps a metre, in every pose. Drawn exactly or to
/// millimetres it is never said to be drawn unclearly, and to centimetres
/// or 5 mm in no more than one turn of `near_line`.
fn turned_and_rounded(
    name: &str,
    house: &Project,
    meant: &Meant,
    per: f64,
    turns: u32,
    near_line: u32,
) {
    let r = SQRT_2 / 2.0 / per;
    let drawn = calc(house);
    same_roof(name, &drawn, meant, 0.0);
    assert_eq!(notices(&drawn).1, 0, "{name}");
    for pose in POSES {
        let mut near = 0;
        for k in 0..turns {
            let deg = 90.0 * f64::from(k) / f64::from(turns);
            let what = format!("{name} turned {deg} at 1/{per}, {pose:?}");
            let roof = calc(&in_pose(on_the_grid(house, deg, per), deg, pose));
            same_roof(&what, &roof, meant, r);
            near += notices(&roof).1 as u32;
        }
        assert!(near * near_line <= turns, "{name} 1/{per} {pose:?}: {near}");
        let coarse = per <= 200.0;
        assert!(coarse || near == 0, "{name} 1/{per} {pose:?}: {near}");
    }
}

/// The turns looked at: every tenth of a degree.
const TURNS: u32 = 900;

/// The grids a house is drawn to: how many steps a metre has, and how many
/// turns are looked at.
const GRIDS: [(f64, u32); 5] = [
    (100.0, TURNS),
    (200.0, TURNS),
    (1000.0, TURNS),
    (2000.0, 180),
    (10_000.0, 180),
];

/// One house of 15 by 5 m (eave outline 16 by 6 m) with its ridge along it,
/// and a wing of 5 by 2.5 m in front whose eave at 2.0 m is far below: its
/// surface (6 by 3 m of plan) ends at the house's wall line, under the
/// house's overhang. Lines: the eaves 16 + 16 and the wing's 6, the ridge
/// 16, the wing's top against the wall 6, and the verges: the house's four
/// of plan 3 and the wing's two of plan 3, a left and a right one of each.
fn low_wing() -> (Project, Meant) {
    let verge = 3.0 / cos(40.0);
    let lines = BTreeMap::from([
        ("F", (16.0, 1)),
        ("OL", (3.0 * verge, 3)),
        ("OR", (3.0 * verge, 3)),
        ("T", (38.0, 3)),
        ("WV", (6.0, 1)),
    ]);
    let meant = Meant {
        plan: 96.0 + 18.0,
        outline: 44.0 + 18.0,
        faces: 3,
        notices: Vec::new(),
        lines,
        ridge_between_hips: false,
    };
    (jakub_t(2.0), meant)
}

/// The same with a house of 20 m (eave outline 21 by 6 m) and two wings.
fn two_low_wings() -> (Project, Meant) {
    let verge = 3.0 / cos(40.0);
    let lines = BTreeMap::from([
        ("F", (21.0, 1)),
        ("OL", (4.0 * verge, 4)),
        ("OR", (4.0 * verge, 4)),
        ("T", (54.0, 4)),
        ("WV", (12.0, 2)),
    ]);
    let meant = Meant {
        plan: 126.0 + 36.0,
        outline: 54.0 + 36.0,
        faces: 4,
        notices: Vec::new(),
        lines,
        ridge_between_hips: false,
    };
    (two_wings(2.0, Side::Gable), meant)
}

/// Before MODEL-026 317 of the 900 turns to millimetres were refused and 70
/// gave a wrong area without a word (144.90 for 148.82 m²).
#[test]
fn a_low_wing_turned_and_rounded_keeps_its_roof() {
    let (house, meant) = low_wing();
    for (per, turns) in GRIDS {
        turned_and_rounded("one low wing", &house, &meant, per, turns, 10);
    }
}

/// Before MODEL-026 551 of the 900 turns to millimetres were refused and 15
/// gave a wrong area without a word.
#[test]
fn two_low_wings_turned_and_rounded_keep_their_roof() {
    let (house, meant) = two_low_wings();
    for (per, turns) in GRIDS {
        turned_and_rounded("two low wings", &house, &meant, per, turns, 6);
    }
}

/// The house of `low_wing` hipped at both ends: four planes over 16 by 6 m,
/// a ridge of 16 - 6 = 10 m between the tops of the hips, each hip up 3 m of
/// plan in both directions, and the wing as it is.
#[test]
fn a_hipped_house_turned_and_rounded_keeps_its_roof() {
    let up = 3.0 / cos(40.0);
    let mut house = jakub_t(2.0);
    for e in house.parts[0].edges.iter_mut() {
        if e.start.x == 15.0 && e.start.y == 2.5 || e.start.x == 0.0 && e.start.y == 7.5 {
            (e.pitch_deg, e.eave_height) = (40.0, 5.0);
        }
    }
    let lines = BTreeMap::from([
        ("F", (10.0, 1)),
        ("G", (4.0 * up.hypot(3.0), 4)),
        ("OL", (up, 1)),
        ("OR", (up, 1)),
        ("T", (2.0 * 16.0 + 2.0 * 6.0 + 6.0, 5)),
        ("WV", (6.0, 1)),
    ]);
    let meant = Meant {
        plan: 96.0 + 18.0,
        outline: 44.0 + 18.0,
        faces: 5,
        notices: Vec::new(),
        lines,
        ridge_between_hips: true,
    };
    for (per, turns) in GRIDS {
        turned_and_rounded("a hipped house", &house, &meant, per, turns, 10);
    }
}

/// The two wings hipped: the top of each hip lies on the house's wall line,
/// and rounding puts it a hair before or behind it. Each wing has a front
/// and two sides, 3 m of plan deep, with eaves of 6 and twice 3 m, two hips
/// up 3 m of plan in both directions, and its sides rise along the house's
/// wall for 3 m of plan each. Drawn a few millimetres deeper than half its
/// width by rounding, a wing has a top that long, level against the wall.
#[test]
fn two_low_hipped_wings_turned_and_rounded_keep_their_roof() {
    let up = 3.0 / cos(40.0);
    let hip = up.hypot(3.0);
    let lines = BTreeMap::from([
        ("F", (21.0, 1)),
        ("G", (4.0 * hip, 4)),
        ("OL", (2.0 * up, 2)),
        ("OR", (2.0 * up, 2)),
        ("T", (2.0 * 21.0 + 2.0 * 12.0, 8)),
        ("WS", (4.0 * up, 4)),
        ("WV", (0.0, 2)),
    ]);
    let meant = Meant {
        plan: 126.0 + 36.0,
        outline: 54.0 + 36.0,
        faces: 8,
        notices: Vec::new(),
        lines,
        ridge_between_hips: false,
    };
    for (per, turns) in GRIDS {
        let house = two_wings(2.0, Side::Hip);
        turned_and_rounded("two hipped wings", &house, &meant, per, turns, 6);
    }
}

/// Grids nobody chooses, and what other programs and floating point leave: 2
/// and 2.5 mm, a quarter and a twentieth of one, and 10 micrometres to 10
/// nanometres. No grid is found for most of them, and corners that near one
/// line are on it all the same.
const ODD_GRIDS: [f64; 8] = [500.0, 400.0, 4e3, 2e4, 1e5, 1e6, 1e7, 1e8];

/// The house has its roof on every one of [`ODD_GRIDS`] in every turn, and
/// on those finer than a millimetre nothing is said to be unclear (to 2 mm
/// and 2.5 mm rounding spreads one line up to 2.8 and 3.5 mm, over half of the
/// 5 mm a step has at the least: a fifth of the turns at the most).
/// To 0.1 micrometres 51 turns of the T house
/// (83 with its wing in the house's plane) were refused with a failure of the
/// kernel, and one of the house with two wings (19.6 degrees) filled the
/// memory.
fn on_odd_grids(name: &str, house: &Project, meant: &Meant) {
    for per in ODD_GRIDS {
        let mut near = 0;
        // Every tenth of a degree where the kernel failed and where the
        // notices are counted, else every seventh of them.
        let all = per == 1e7 || per < 1000.0;
        let (each, turns) = if all { (1, TURNS) } else { (7, TURNS / 7) };
        for deg in (1..turns).map(|k| f64::from(k * each) / 10.0) {
            let what = format!("{name} turned {deg} at 1/{per}");
            let roof = calc(&on_the_grid(house, deg, per));
            same_roof(&what, &roof, meant, SQRT_2 / 2.0 / per);
            near += notices(&roof).1 as u32;
        }
        assert!(5 * near <= turns, "{name} at 1/{per}: {near}");
        assert!(per < 1000.0 || near == 0, "{name} at 1/{per}: {near}");
    }
}

#[test]
fn a_low_wing_on_an_odd_grid_keeps_its_roof() {
    let (house, meant) = low_wing();
    on_odd_grids("one low wing", &house, &meant);
}

#[test]
fn two_low_wings_on_an_odd_grid_keep_their_roof() {
    let (house, meant) = two_low_wings();
    on_odd_grids("two low wings", &house, &meant);
}

/// A house turned and drawn to centimetres, the corner between its front and
/// the wing moved on by a micrometre up to 5 mm: that corner says nothing
/// about how the others are drawn (MODEL-026). Every turn gives the roof as
/// it is meant, changed by no more than the rounding and the move change it,
/// or says that the walls beside the wing may be meant otherwise; a
/// micrometre or a tenth of a millimetre hides nothing.
///
/// Turned by 20.6 or 69.4 degrees (cosine 117/125) every other corner lies on
/// its centimetre exactly: that is no rounded drawing, and with the corner
/// 5 mm along the axis the wing's gable is as askew as it is drawn. Its verge
/// has then a code of its own (`OS`) and the same length.
fn with_a_corner_off_the_grid(name: &str, house: &Project, meant: &Meant) {
    for off in [1e-6, 1e-4, 1e-3, 5e-3] {
        let r = SQRT_2 / 200.0 + off;
        for deg in (1..TURNS).map(|k| f64::from(k) / 10.0) {
            let what = format!("{name} turned {deg}, a corner {off} off");
            let mut drawn = on_the_grid(house, deg, 100.0);
            drawn.parts[0].edges[2].start.x += off;
            let exact = [20.6, 69.4].contains(&deg);
            let mut roof = calc(&drawn);
            assert!(roof.geos[0].error.is_none(), "{what}");
            if off > 1e-4 && notices(&roof).1 > 0 {
                continue;
            }
            let askew = roof.lines.remove("OS").unwrap_or_default();
            assert!(askew == 0.0 || exact && off == 5e-3, "{what}: {askew}");
            *roof.lines.entry("OR".into()).or_default() += askew;
            same_roof(&what, &roof, meant, r);
        }
    }
}

#[test]
fn a_low_wing_with_a_corner_off_the_grid_keeps_its_roof() {
    let (house, meant) = low_wing();
    with_a_corner_off_the_grid("one low wing", &house, &meant);
}

#[test]
fn two_low_wings_with_a_corner_off_the_grid_keep_their_roof() {
    let (house, meant) = two_low_wings();
    with_a_corner_off_the_grid("two low wings", &house, &meant);
}

/// A house under 40 degrees, `plan` square metres of roof in plan within eave
/// outlines of `outline` metres.
struct Drawn<'a> {
    name: &'a str,
    house: Project,
    plan: f64,
    outline: f64,
    /// How many steps of its grid a metre has.
    per: f64,
}

/// Turns, in tenths of a degree, that lost 3 m² of a roof in plan without a
/// word with a corner 5 mm off, as half the walls lay on some finer grid.
const LOST_THREE: [u32; 3] = [384, 568, 706];

/// Every corner of a house in turn moved on along x and along y, after it was turned and rounded: the house always has a
/// roof, its area is the meant one's but for the bound of MODEL-012 (the
/// rounding and the move) or the building says that its walls may be meant
/// otherwise, and turned back by the exact angle it has the same roof with
/// the same notices (MODEL-026). `moves`: how far the corner is moved, and
/// the most of the turns that may have that notice then, as measured and a
/// little more.
fn with_any_corner_off_the_grid(drawn: &Drawn, moves: &[(f64, f64)]) {
    let Drawn {
        name, house, per, ..
    } = drawn;
    let area = drawn.plan / cos(40.0);
    for &(off, often) in moves {
        let within = (SQRT_2 / 2.0 / per + off) * drawn.outline / cos(40.0) + 1e-6;
        let (mut said, mut turns) = (0, 0);
        let corners = 0..house.parts[0].edges.len();
        for (corner, along_y) in corners.flat_map(|k| [(k, false), (k, true)]) {
            // Every seventh tenth of a degree, others for every corner.
            let first = 1 + (2 * corner + usize::from(along_y)) as u32 % 7;
            let turned = (first..TURNS).step_by(7).chain(LOST_THREE);
            for deg in turned.map(|k| f64::from(k) / 10.0) {
                let axis = if along_y { "y" } else { "x" };
                let what = format!(
                    "{name} turned {deg} at 1/{per}, corner {corner} {off} off along {axis}"
                );
                let mut p = on_the_grid(house, deg, *per);
                let at = &mut p.parts[0].edges[corner].start;
                *(if along_y { &mut at.y } else { &mut at.x }) += off;
                let back = calc(&in_pose(p.clone(), deg, Pose::TurnedBack));
                let roof = calc(&p);
                assert!(
                    roof.geos[0].error.is_none(),
                    "{what}: {:?}",
                    roof.geos[0].error
                );
                turns += 1;
                let near = notices(&roof).1;
                said += u32::from(near > 0);
                let right = (roof.area - area).abs() <= within;
                assert!(
                    right || near > 0,
                    "{what}: {} for {area}, not said",
                    roof.area
                );
                // On two grids at once: to centimetres whole steps along
                // the house as well, to millimetres on a grid of
                // centimetres or of 5 mm turned against it.
                let two_grids: &[f64] = if *per < 1000.0 {
                    &[20.6, 69.4]
                } else {
                    &[26.0, 37.1, 52.9, 64.0, 72.4]
                };
                if two_grids.contains(&deg) {
                    continue;
                }
                assert_eq!(kinds(&roof, 0), kinds(&back, 0), "{what}");
                let other = (roof.area - back.area).abs();
                assert!(other < 1e-5, "{what}: turned back {}", back.area);
                assert_eq!(roof.geos[0].faces.len(), back.geos[0].faces.len(), "{what}");
            }
        }
        let share = f64::from(said) / f64::from(turns);
        assert!(share <= often, "{name} at 1/{per}, {off} off: {share}");
    }
}

#[test]
fn a_house_with_any_corner_off_the_grid_has_its_roof_or_says_so() {
    let line = |name, house, meant: Meant, per| Drawn {
        name,
        house,
        plan: meant.plan,
        outline: meant.outline,
        per,
    };
    let (one, two) = (low_wing(), two_low_wings());
    let one_wing = [(1e-6, 0.1), (1e-4, 0.1), (1e-3, 0.12), (5e-3, 0.24)];
    let two_wings = [(1e-6, 0.1), (1e-4, 0.1), (1e-3, 0.12), (5e-3, 0.3)];
    with_any_corner_off_the_grid(&line("one low wing", one.0, one.1, 100.0), &one_wing);
    with_any_corner_off_the_grid(&line("two low wings", two.0, two.1, 100.0), &two_wings);
    let plane = line(
        "a wing in the plane",
        jakub_t(2.9),
        wing_in_the_plane(),
        100.0,
    );
    with_any_corner_off_the_grid(&plane, &one_wing);
    // To millimetres, with a step of 6 mm, near the least one there is, and
    // of 1 cm (`a_step_of_two_of_the_grid_is_built_or_its_walls_are_named`).
    let near = [(1e-6, 0.75), (1e-4, 0.78), (1e-3, 0.65)];
    let far = [(1e-6, 0.0), (1e-4, 0.0), (1e-3, 0.0)];
    for (back, moves) in [(0.006, near), (0.01, far)] {
        let mut house = jakub_t(2.0);
        for k in [2, 3] {
            house.parts[0].edges[k].start.y += back;
        }
        let drawn = Drawn {
            name: "a step",
            house,
            plan: 96.0 + 15.0 - 5.0 * back,
            outline: 49.0,
            per: 1000.0,
        };
        with_any_corner_off_the_grid(&drawn, &moves);
    }
}

/// The notice names the two pieces of the front beside the wing (walls 2 and
/// 6) and how far apart they are drawn, on every grid. That is the
/// difference of the means of their corners across the direction the house is
/// drawn along, which is the mean of the walls' own directions weighted by
/// the squares of their lengths (MODEL-012): with `y` across the direction
/// the house is turned to and `d` how much farther out across it a wall of
/// length `l` ends than it begins, that is turned on by
/// `t = sum(l d) / sum(l^2)`, and the middles of the two pieces are 10 m
/// apart, so `t` takes `10 t` off their difference.
#[test]
fn the_notice_names_the_walls_near_one_line_and_how_far_apart_they_are() {
    let corners = [
        (5.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.5),
        (15.0, 2.5),
        (15.0, 7.5),
        (0.0, 7.5),
        (0.0, 2.5),
        (5.0, 2.5),
    ];
    // Drawn to millimetres nothing is unclear but a step near half a
    // centimetre.
    for (per, step) in [(100.0, 0.0), (200.0, 0.0), (1000.0, 0.005)] {
        let mut house = jakub_t(2.0);
        for k in [2, 3] {
            house.parts[0].edges[k].start.y += step;
        }
        let mut told = 0;
        for deg in (1..TURNS).map(|k| f64::from(k) / 10.0) {
            let drawn = on_the_grid(&house, deg, per);
            let geos = tectora_core::calc::generate_project(&drawn);
            let near = |w: &&RoofWarning| w.kind == WarningKind::WallsNearLine;
            let Some(notice) = geos[0].warnings.iter().find(near) else {
                continue;
            };
            told += 1;
            assert_eq!(notice.edges, [2, 6], "{deg} at 1/{per}");
            let (s, c) = deg.to_radians().sin_cos();
            // How far each corner lies off where the house without a step
            // has it, along the turned axes.
            let off = |k: usize| {
                let Point2 { x, y } = drawn.parts[0].edges[k % 8].start;
                (
                    x * c + y * s - corners[k % 8].0,
                    y * c - x * s - corners[k % 8].1,
                )
            };
            let (mut ld, mut ll) = (0.0, 0.0);
            for k in 0..8 {
                let ((x0, y0), (x1, y1)) = (corners[k], corners[(k + 1) % 8]);
                let ((ax, ay), (bx, by)) = (off(k), off(k + 1));
                let (lx, ly) = (x1 - x0, y1 - y0);
                ld += lx * (by - ay) - ly * (bx - ax);
                ll += lx * lx + ly * ly;
            }
            let mean = |a: usize, b: usize| (off(a).1 + off(b).1) / 2.0;
            let gap = (mean(2, 3) - mean(6, 7) - 10.0 * ld / ll).abs();
            let value = notice.value;
            assert!(
                (value - gap).abs() < 1e-4,
                "{deg} at 1/{per}: {value} for {gap}"
            );
        }
        assert!(told > 0, "at 1/{per}");
    }
}

/// The house of `low_wing` with its front to the right of the wing drawn
/// 2 cm further back: a step (MODEL-026), so the two house planes are no one
/// plane over the wing, and the wing runs on between them to the back plane.
/// Every point of the eave outline is roofed once: the house's 16 by 6 m and
/// the wing's 6 by 2.5 m less the step's 5 by 0.02 m. It is there in every
/// turn drawn to millimetres. Two steps of the grid (2 cm to centimetres,
/// 1 cm to 5 mm) rounding may leave no more of than it makes of one line: 890
/// and 882 of 900 turns at the least build it, and in the others it is taken for one
/// line, whose roof has the whole 6 by 2.5 m of the wing, and the building
/// says of these two pieces of the front that they may be meant otherwise.
#[test]
fn a_step_of_two_of_the_grid_is_built_or_its_walls_are_named() {
    let line = (96.0 + 18.0) / cos(40.0);
    let cases = [
        (1000.0, 0.02, TURNS),
        (100.0, 0.02, TURNS - TURNS / 90),
        (200.0, 0.01, TURNS - TURNS / 50),
    ];
    for (per, back, least) in cases {
        let mut house = jakub_t(2.0);
        for k in [2, 3] {
            house.parts[0].edges[k].start.y += back;
        }
        let step = (96.0 + 15.0 - 5.0 * back) / cos(40.0);
        let within = |r: f64| r * (44.0 + 5.0) / cos(40.0) + 1e-6;
        let drawn = calc(&house);
        assert!((drawn.area - step).abs() <= within(0.0), "{}", drawn.area);
        let within = within(SQRT_2 / 2.0 / per);
        let mut built = 0;
        for k in 0..TURNS {
            let deg = f64::from(k) / 10.0;
            let roof = calc(&on_the_grid(&house, deg, per));
            let what = format!("turned {deg} at 1/{per}: {}", roof.area);
            assert!(roof.geos[0].error.is_none(), "{what}");
            if (roof.area - step).abs() <= within {
                built += 1;
            } else {
                assert!((roof.area - line).abs() <= within, "{what}");
                let near = |w: &&RoofWarning| w.kind == WarningKind::WallsNearLine;
                let near = roof.geos[0].warnings.iter().filter(near);
                let walls: Vec<&[usize]> = near.map(|w| &w.edges[..]).collect();
                assert_eq!(walls, [&[2, 6][..]], "{what}");
            }
        }
        assert!(built >= least, "1/{per}: built {built} times");
    }
}

/// See `a_low_wing_on_an_odd_grid_keeps_its_roof`.
#[test]
fn a_wing_in_the_house_plane_on_an_odd_grid_keeps_its_roof() {
    on_odd_grids("a wing in the plane", &jakub_t(2.9), &wing_in_the_plane());
}

/// The house of `low_wing` with the wing's eave at 2.9 m, where its plane is
/// 2.3 mm under the house's: one plane with it (MODEL-027), from the wing's
/// eave to the ridge. The wing adds 6 by 2.5 m to the house's 16 by 6, its
/// two verges end on the house's eave line, whose two pieces beside the
/// wing are 5 m each.
fn wing_in_the_plane() -> Meant {
    let (house, wing) = (3.0 / cos(40.0), 2.5 / cos(40.0));
    let lines = BTreeMap::from([
        ("F", (16.0, 1)),
        ("OL", (2.0 * house + wing, 3)),
        ("OR", (2.0 * house + wing, 3)),
        ("T", (32.0, 4)),
    ]);
    Meant {
        plan: 96.0 + 15.0,
        outline: 44.0 + 5.0,
        faces: 2,
        notices: vec![WarningKind::MergedPlanes],
        lines,
        ridge_between_hips: false,
    }
}

#[test]
fn a_wing_in_the_house_plane_turned_and_rounded_keeps_its_roof() {
    let meant = wing_in_the_plane();
    for (per, turns) in GRIDS {
        turned_and_rounded("a wing in the plane", &jakub_t(2.9), &meant, per, turns, 10);
    }
}

/// The house of `wing_in_the_plane`, drawn exactly but for one end of the
/// wing's front, which is `o` off: a front askew by so little is meant along
/// the house (MODEL-027). It goes there about its middle, `o / 2` off, and
/// the wing's part of the common face, 6 m wide with its overhangs, is that
/// much shorter. A millimetre is what storing a turned drawing makes of a house
/// on whole centimetres: that front is where its other end says, `o` 0
/// (MODEL-026). A piece of the house's wall so askew goes onto the line of
/// the other, and the roof is the exact house's. As drawn, the wing's plane
/// would run a hair under the house's: two faces over each other.
#[test]
fn a_wing_in_the_house_plane_drawn_a_little_askew_is_in_it() {
    let roof_of = |corner: usize, o: f64| {
        let mut house = jakub_t(2.9);
        house.parts[0].edges[corner].start.y += o;
        calc(&house)
    };
    for o in [0.001, 0.002, 0.005, 0.01, 0.02]
        .into_iter()
        .flat_map(|o| [o, -o])
    {
        for corner in [0, 1] {
            let roof = roof_of(corner, o);
            let back = if o.abs() > 0.001 { o / 2.0 } else { 0.0 };
            let area = (96.0 + 6.0 * (2.5 - back)) / cos(40.0);
            let what = format!("front corner {corner} {o} off: {}", roof.area);
            assert_eq!(roof.geos[0].error, None, "{what}");
            assert!((roof.area - area).abs() < 1e-6, "{what} for {area}");
            assert_eq!(kinds(&roof, 0), [WarningKind::MergedPlanes], "{what}");
            assert_eq!(roof.geos[0].faces.len(), 2, "{what}");
        }
    }
    for o in [0.001, 0.002, 0.005, 0.01]
        .into_iter()
        .flat_map(|o| [o, -o])
    {
        for corner in [2, 3, 6, 7] {
            let roof = roof_of(corner, o);
            // From `DRAWN_EPS` on the line the askew piece leads to may
            // be the common one: it is `o` off at the most, and with it
            // the wing's 6 m.
            let within = if o.abs() > 0.005 { 6.0 * 0.01 } else { 1e-6 };
            let what = format!("house corner {corner} {o} off: {}", roof.area);
            assert_eq!(roof.geos[0].error, None, "{what}");
            assert!((roof.area - 111.0 / cos(40.0)).abs() <= within, "{what}");
            assert_eq!(kinds(&roof, 0), [WarningKind::MergedPlanes], "{what}");
            let faces = roof.geos[0].faces.len();
            assert!(faces == 2 || o.abs() > 0.005, "{what}: {faces} faces");
        }
    }
}

/// `p` turned by `deg` about the origin, exactly, and moved by `by`.
fn placed(p: &Project, deg: f64, by: (f64, f64)) -> Project {
    let mut out = on_the_grid(p, deg, 1e12);
    for e in out.parts[0].edges.iter_mut() {
        e.start = Point2::new(e.start.x + by.0, e.start.y + by.1);
    }
    out
}

/// Where a house stands in the cases below: turned by so many degrees and
/// moved by so many metres.
const PLACES: [(f64, (f64, f64)); 6] = [
    (0.0, (0.0, 0.0)),
    (13.0, (0.0, 0.0)),
    (37.0, (0.0, 0.0)),
    (180.0, (0.0, 0.0)),
    (0.0, (100.0, 250.0)),
    (211.3, (3.33333, 7.77777)),
];

/// Two wings in the plane of a house of 20 m, the left end of either front
/// `o` back, as one front line drawn askew gives them (MODEL-027): each goes
/// along the house wall between and beside them about its own middle, never
/// along the other wing's front. The house has 21 by 6 m of plan and each
/// wing 6 by `2.5 - o / 2`: with both 1 cm back 155.94 m² of plan, 203.5652
/// under 40 degrees. A low wing beside the one in the plane has 6 by
/// `3 - o / 2`, up to the house's wall line.
#[test]
fn two_wings_whose_fronts_lean_alike_are_each_along_the_house() {
    let leaning = |fronts: [f64; 2], o: [f64; 2]| {
        let mut p = wings_front(20.0, &[2.5, 12.5], &fronts, Side::Gable);
        for (corner, o) in [0, 4].into_iter().zip(o) {
            p.parts[0].edges[corner].start.y += o;
        }
        p
    };
    let by = [
        [0.006, 0.007],
        [0.01, 0.01],
        [0.01, 0.011],
        [0.01, 0.02],
        [-0.01, -0.01],
        [0.005, 0.005],
        [0.01, -0.01],
    ];
    for (o, (deg, to)) in by.into_iter().flat_map(|o| PLACES.map(|at| (o, at))) {
        let plan = 126.0 + 6.0 * (5.0 - (o[0] + o[1]) / 2.0);
        let roof = calc(&placed(&leaning([2.9, 2.9], o), deg, to));
        let what = format!("{o:?} back, {deg} {to:?}: {}", roof.area);
        assert!((roof.area - plan / cos(40.0)).abs() < 1e-6, "{what}");
        assert_eq!(kinds(&roof, 0), [WarningKind::MergedPlanes; 2], "{what}");
        assert_eq!(roof.geos[0].faces.len(), 2, "{what}");
        // The low wing is built as drawn: its eave line stands
        // `0.5 / cos` of its angle before the wall, second order.
        let plan = 126.0 + 6.0 * (2.5 - o[0] / 2.0) + 6.0 * (3.0 - o[1] / 2.0);
        let roof = calc(&placed(&leaning([2.9, 2.0], o), deg, to));
        let what = format!("{o:?} back, one low, {deg} {to:?}: {}", roof.area);
        assert!((roof.area - plan / cos(40.0)).abs() < 1e-4, "{what}");
        assert_eq!(kinds(&roof, 0), [WarningKind::MergedPlanes], "{what}");
    }
}

/// A front 2 cm askew goes 1 cm at each end, which is as far as a corner may
/// go (MODEL-026), and is in the house's plane wherever the house stands; one
/// a hair more askew is built as drawn there, and it is told (MODEL-012,
/// MODEL-027).
#[test]
fn a_front_two_centimetres_askew_is_in_the_plane_wherever_the_house_stands() {
    const HAIR: f64 = 1e-6;
    for (o, back) in [0.02 - HAIR, 0.02, 0.02 + HAIR]
        .into_iter()
        .flat_map(|o| [(o, o), (o, -o)])
    {
        for ((deg, to), corner) in PLACES.into_iter().flat_map(|at| [(at, 0), (at, 1)]) {
            let mut house = jakub_t(2.9);
            house.parts[0].edges[corner].start.y += back;
            let roof = calc(&placed(&house, deg, to));
            let what = format!("corner {corner} {back} back, {deg} {to:?}: {}", roof.area);
            if o > 0.02 {
                assert_eq!(kinds(&roof, 0), [WarningKind::OverlappingFaces], "{what}");
                continue;
            }
            let area = (96.0 + 6.0 * (2.5 - back / 2.0)) / cos(40.0);
            assert!((roof.area - area).abs() < 1e-6, "{what} for {area}");
            assert_eq!(kinds(&roof, 0), [WarningKind::MergedPlanes], "{what}");
        }
    }
}

/// A front more askew than that is built as drawn: its corners may not go so
/// far. Its plane is still a few centimetres off the house's, less than 10,
/// and nobody means a roof so little under another. With one end 3 cm back
/// the wing's plane is `0.0022 + 0.8391 * 0.03 * (10 - x) / 5` under the
/// house's at `x`, 3.0 cm at the most; as meant the two are one surface of
/// `96 + 6 * (2.5 - 0.015) = 110.91` m² of plan, 144.7827 under 40 degrees
/// (and 1e-4 for the eave line, which is not level then). As drawn the wing
/// goes on under the house's overhang, up to 6 by 0.5 m of plan are roofed
/// twice, and the building says so, whichever way its front leans.
#[test]
fn a_front_too_askew_for_the_house_plane_is_told() {
    for o in [0.021, 0.025, 0.03, 0.05, 0.07, 0.09]
        .into_iter()
        .flat_map(|o| [o, -o])
    {
        for ((deg, to), corner) in PLACES.into_iter().flat_map(|at| [(at, 0), (at, 1)]) {
            let mut house = jakub_t(2.9);
            house.parts[0].edges[corner].start.y += o;
            let roof = calc(&placed(&house, deg, to));
            let what = format!("corner {corner} {o} back, {deg} {to:?}: {}", roof.area);
            assert_eq!(roof.geos[0].error, None, "{what}");
            let meant = (96.0 + 6.0 * (2.5 - o / 2.0)) / cos(40.0);
            assert!(roof.area > meant - 1e-3, "{what} for {meant}");
            assert_eq!(kinds(&roof, 0), [WarningKind::OverlappingFaces], "{what}");
            let twice = roof.geos[0].warnings[0].value;
            assert!(twice > 0.25 && twice < 3.0 + 1e-3, "{what}: {twice} twice");
            // What is over the meant roof is what is roofed twice.
            if o > 0.0 {
                let over = (roof.area - meant) * cos(40.0);
                assert!((over - twice).abs() < 0.2, "{what}: {over} for {twice}");
            }
        }
    }
    // 12 cm under the house's plane a wing is a low roof of its own.
    let mut low = jakub_t(2.0);
    low.parts[0].edges[0].start.y += 0.03;
    assert_eq!(kinds(&calc(&low), 0), []);
}

/// Turned by a few hundredths of a degree most walls of a house stay along
/// the axes and one or two go a step aside, so nothing says that it was
/// turned: a wing in the house's plane is in it all the same (MODEL-027),
/// also where the two pieces of the house's wall come out a step apart.
#[test]
fn a_wing_in_the_house_plane_barely_turned_is_in_it() {
    let house = jakub_t(2.9);
    let area = (96.0 + 15.0) / cos(40.0);
    for per in [100.0, 200.0, 1000.0] {
        let within = SQRT_2 / 2.0 / per * (44.0 + 5.0) / cos(40.0) + 1e-6;
        for k in (1..=100).chain(89_900..90_000) {
            let deg = f64::from(k) / 1000.0;
            let roof = calc(&on_the_grid(&house, deg, per));
            let what = format!("{deg} at 1/{per}: {}", roof.area);
            assert_eq!(roof.geos[0].error, None, "{what}");
            assert!((roof.area - area).abs() <= within, "{what} for {area}");
            let (of, near) = notices(&roof);
            assert!(near <= 1, "{what}");
            assert_eq!(of, [WarningKind::MergedPlanes], "{what}");
        }
    }
}

/// `p` drawn from its `k`-th corner.
fn from_corner(p: &Project, k: usize) -> Project {
    let mut out = p.clone();
    out.parts[0].edges.rotate_left(k);
    out
}

/// The house of `low_wing` with its front to the right of the wing drawn
/// 3 cm further back. The two pieces of the front are 5 m each as meant:
/// neither is a wing in front of a longer house wall (MODEL-027), also where
/// rounding to millimetres makes one a millimetre or two shorter. So every
/// turn gives the same faces, codes and notices, and the figures of the step
/// (`a_step_of_two_of_the_grid_is_built_or_its_walls_are_named`).
#[test]
fn a_front_as_long_as_the_one_behind_it_is_no_wing_in_any_turn() {
    let mut house = jakub_t(2.0);
    for k in [2, 3] {
        house.parts[0].edges[k].start.y += 0.03;
    }
    let want = calc(&house);
    assert!(want.geos[0].error.is_none());
    assert_eq!(kinds(&want, 0), Vec::new());
    let area = (96.0 + 15.0 - 5.0 * 0.03) / cos(40.0);
    assert!((want.area - area).abs() < 1e-6, "{}", want.area);
    let codes = |r: &Roof| -> Vec<String> { r.lines.keys().map(|k| k.to_string()).collect() };
    for k in 0..TURNS {
        let deg = f64::from(k) / 10.0;
        let roof = calc(&on_the_grid(&house, deg, 1000.0));
        assert_eq!(kinds(&roof, 0), Vec::new(), "{deg}");
        assert_eq!(codes(&roof), codes(&want), "{deg}");
        assert_eq!(roof.geos[0].faces.len(), want.geos[0].faces.len(), "{deg}");
        let within = SQRT_2 / 2000.0 * 49.0 / cos(40.0);
        assert!((roof.area - area).abs() <= within, "{deg}: {}", roof.area);
    }
}

/// The same drawn to centimetres, 2 or 3 cm back: rounding makes one piece
/// up to `2 sqrt(2)` cm longer than the other, which is no longer house wall.
/// Where the piece behind is 10 cm longer as meant it is one in every turn,
/// and the piece in front is put into its plane.
#[test]
fn only_a_wall_longer_than_rounding_makes_it_is_a_house_wall() {
    for back in [0.02, 0.03] {
        for longer in [0.0, 0.1] {
            let mut house = jakub_t(2.0);
            for k in [2, 3] {
                house.parts[0].edges[k].start.y += back;
            }
            for k in [3, 4] {
                house.parts[0].edges[k].start.x += longer;
            }
            for deg in (1..TURNS).map(|k| f64::from(k) / 10.0) {
                let roof = calc(&on_the_grid(&house, deg, 100.0));
                let (kinds, near) = notices(&roof);
                let what = format!("{back} back, {longer} longer, {deg}");
                // Taken for one line, and said so, there is no step.
                let one_line = near > 0 && kinds.is_empty();
                let merged = kinds.contains(&WarningKind::MergedPlanes);
                assert!(merged == (longer > 0.0) || one_line, "{what}: {kinds:?}");
                assert!(merged || kinds.is_empty(), "{what}: {kinds:?}");
            }
        }
    }
}

/// The wall area is that of the walls up to the roof, however the house is
/// turned: the walls stand 0.5 m behind an eave at 5 m under 40 degrees, so
/// they are `h = 5 + 0.5 tan 40` high, the two gables of 5 m rise 2.5 m of
/// plan higher to the ridge, and a wing's walls start at `2 + 0.5 tan 40`:
/// its front of 5 m, and its two sides, which rise over its 2.5 m of depth.
/// The house with one wing has 15 m of back and 10 m of front, the one with
/// two 20 and 10 m. Turned by 0.3 to 1.1 degrees the first had 254.87 m² for
/// 229.61, and rounded the second had the half metre of a wing's sides under
/// the house's overhang twice (291.36 for 286.15), by which of the pieces of
/// its front came out the longest.
#[test]
fn the_wall_area_of_a_turned_house_is_that_of_the_house() {
    let tan = 40f64.to_radians().tan();
    let (high, low) = (5.0 + 0.5 * tan, 2.0 + 0.5 * tan);
    let gables = 2.0 * 5.0 * (high + 2.5 * tan / 2.0);
    let wing = 5.0 * low + 2.0 * 2.5 * (low + 2.5 * tan / 2.0);
    let one = (jakub_t(2.0), 25.0, 1.0);
    let two = (two_wings(2.0, Side::Gable), 30.0, 2.0);
    let area = |p: &Project| tectora_core::calc::wall_area(p);
    for (house, long, wings) in [one, two] {
        let want = long * high + gables + wings * wing;
        let drawn = area(&house).unwrap();
        assert!((drawn - want).abs() < 1e-6, "{drawn} for {want}");
        // The walls as they stand in plan, and how many.
        let (all, walls) = (long + 10.0 + 10.0 * wings, 4.0 + 4.0 * wings);
        for k in 1..TURNS {
            let deg = f64::from(k) / 10.0;
            // Rounded, every seventh of the turns.
            let grids: &[f64] = if k % 7 == 0 {
                &[1e12, 1000.0, 100.0]
            } else {
                &[1e12]
            };
            for &per in grids {
                let got = area(&on_the_grid(&house, deg, per)).unwrap();
                // Rounding makes each wall longer by up to 2 r, times its
                // height of up to `high + 2.5 tan 40`, and puts the planes
                // over all of them up or down by 2 r tan 40.
                let r = SQRT_2 / 2.0 / per;
                let within = 2.0 * r * (walls * (high + 2.5 * tan) + all * tan) + 1e-6;
                let what = format!("{wings} wings, {deg} at 1/{per}: {got} for {want}");
                assert!((got - want).abs() <= within, "{what}");
            }
        }
    }
}

/// The notice of a wing in the house's plane (MODEL-027) names the front
/// wall and the house wall that comes first after it, counter-clockwise: the
/// one to the right of the wing seen from outside, by whatever corner the
/// drawing starts and however it is turned, though the house wall to the
/// left lies in the same line.
#[test]
fn a_wing_in_the_house_plane_names_the_same_house_wall_in_every_pose() {
    let house = jakub_t(2.9);
    let named = |p: &Project| -> Vec<Vec<usize>> {
        let geo = &tectora_core::calc::generate_project(p)[0];
        let merged = |w: &&_| -> bool {
            let w: &RoofWarning = w;
            w.kind == WarningKind::MergedPlanes
        };
        (geo.warnings.iter().filter(merged))
            .map(|w| w.edges.clone())
            .collect()
    };
    for start in 0..8 {
        let want = vec![vec![(8 - start) % 8, (10 - start) % 8]];
        for deg in (0..360).step_by(5).map(f64::from) {
            for per in [1e12, 1000.0, 100.0] {
                let p = from_corner(&on_the_grid(&house, deg, per), start);
                assert_eq!(named(&p), want, "from corner {start}, {deg} at 1/{per}");
            }
        }
    }
}

/// A house of 10 by 8 m with eaves of 40 degrees and 0.5 m of overhang, its
/// west gable in two walls that meet under the ridge, with overhangs of 0.6 m
/// behind the ridge and none in front of it, and no wall without length
/// (HUNT-002). The front eave is 0.5 + 10 = 10.5 m long and the back one
/// 11.1 m; the ridge is 10.5 m, and the back plane goes on 0.6 m past it with a
/// shed top. Drawn on whole centimetres and stored to the millimetre the joint
/// is under the ridge again (MODEL-026), and every figure the drawn one's: a
/// part of a millimetre off it, the ridge was a shed top against a wall.
#[test]
fn a_gable_split_under_the_ridge_turned_and_rounded_keeps_its_lines() {
    let house = project(vec![
        edge(0.0, 0.0, 40.0, 3.0, 0.5),
        edge(10.0, 0.0, G, 3.0, 0.5),
        edge(10.0, 8.0, 40.0, 3.0, 0.5),
        edge(0.0, 8.0, G, 3.0, 0.6),
        edge(0.0, 4.0, G, 3.0, 0.0),
    ]);
    let verge = 4.5 / cos(40.0);
    let area = (10.5 + 11.1) * verge;
    let same = |what: &str, roof: &Roof| -> Option<String> {
        let geo = &roof.geos[0];
        if geo.error.is_some() || !notices(roof).0.is_empty() {
            return Some(format!("{what}: {:?} {:?}", geo.error, geo.warnings));
        }
        let mut lines = BTreeMap::from([("F", 10.5), ("P", 0.6), ("T", 21.6)]);
        lines.extend([("OL", 2.0 * verge), ("OR", 2.0 * verge)]);
        let codes = roof
            .lines
            .keys()
            .map(String::as_str)
            .chain(lines.keys().copied());
        let off = |code: &str| {
            let want = lines.get(code).copied().unwrap_or(0.0);
            (roof.line(code) - want).abs() > 1e-6
        };
        let wrong = codes.into_iter().any(off) || (roof.area - area).abs() > 1e-6;
        wrong.then(|| {
            format!(
                "{what}: {} for {area}, {:?} for {lines:?}",
                roof.area, roof.lines
            )
        })
    };
    assert_eq!(same("as drawn", &calc(&house)), None);
    let mut report = Report::default();
    for pose in POSES {
        for deg in (1..TURNS).map(|k| f64::from(k) / 10.0) {
            let what = format!("turned {deg}, {pose:?}");
            let roof = calc(&in_pose(on_the_grid(&house, deg, 1000.0), deg, pose));
            report.cases += 1;
            report.failures.extend(same(&what, &roof));
        }
    }
    report.finish("a gable split under the ridge");
}
