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
use tectora_core::calc::Engine;
use tectora_core::check::WarningKind;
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

/// What the unturned house must be: the plan of its surfaces, the length of
/// their eave outlines, its number of faces, its notices and its line sums
/// by code, each with its number of lines. All pitches are 40 degrees.
struct Meant {
    plan: f64,
    outline: f64,
    faces: usize,
    notices: Vec<WarningKind>,
    lines: BTreeMap<&'static str, (f64, usize)>,
}

fn same_roof(what: &str, roof: &Roof, meant: &Meant, r: f64) {
    let geo = &roof.geos[0];
    assert!(geo.error.is_none(), "{what}: {:?}", geo.error);
    assert_eq!(kinds(roof, 0), meant.notices, "{what}");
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
        let within = count as f64 * 2.0 * SQRT_2 * r / cos(40.0) + 1e-6;
        let got = roof.line(code);
        assert!(
            (got - length).abs() <= within,
            "{what}: {code} {got} for {length} within {within}"
        );
    }
}

/// The house as drawn, exactly, and in `turns` turns over a right angle on a
/// grid of `per` steps a metre.
fn turned_and_rounded(name: &str, house: &Project, meant: &Meant, per: f64, turns: u32) {
    let r = SQRT_2 / 2.0 / per;
    by_engine(Engine::Own, || {
        same_roof(name, &calc(house), meant, 0.0);
        for k in 0..turns {
            let deg = 90.0 * f64::from(k) / f64::from(turns);
            let what = format!("{name} turned {deg} at 1/{per}");
            same_roof(&what, &calc(&on_the_grid(house, deg, per)), meant, r);
        }
    });
}

/// The turns looked at: every tenth of a degree.
const TURNS: u32 = 900;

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
    };
    (two_wings(2.0, Side::Gable), meant)
}

/// Before MODEL-026 317 of the 900 turns to millimetres were refused and 70
/// gave a wrong area without a word (144.90 for 148.82 m²).
#[test]
fn a_low_wing_turned_and_rounded_keeps_its_roof() {
    let (house, meant) = low_wing();
    for per in [1000.0, 100.0] {
        turned_and_rounded("one low wing", &house, &meant, per, TURNS);
    }
}

/// Before MODEL-026 551 of the 900 turns to millimetres were refused and 15
/// gave a wrong area without a word.
#[test]
fn two_low_wings_turned_and_rounded_keep_their_roof() {
    let (house, meant) = two_low_wings();
    for per in [1000.0, 100.0] {
        turned_and_rounded("two low wings", &house, &meant, per, TURNS);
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
    };
    for per in [1000.0, 100.0] {
        let house = two_wings(2.0, Side::Hip);
        turned_and_rounded("two hipped wings", &house, &meant, per, TURNS);
    }
}

/// The house of `low_wing` with its front to the right of the wing drawn
/// 2 cm further back: a step (MODEL-026), so the two house planes are no one
/// plane over the wing, and the wing runs on between them to the back plane.
/// Every point of the eave outline is roofed once: the house's 16 by 6 m and
/// the wing's 6 by 2.5 m less the step's 5 by 0.02 m. It is there in every
/// turn drawn to millimetres; drawn to centimetres, where rounding leaves
/// more than 1.1 cm of it.
#[test]
fn a_two_centimetre_step_is_built_as_drawn_in_every_turn() {
    let mut house = jakub_t(2.0);
    for k in [2, 3] {
        house.parts[0].edges[k].start.y += 0.02;
    }
    let area = (96.0 + 15.0 - 5.0 * 0.02) / cos(40.0);
    let check = |what: &str, roof: &Roof, r: f64| {
        assert!(roof.geos[0].error.is_none(), "{what}");
        let within = r * (44.0 + 5.0) / cos(40.0) + 1e-6;
        assert!((roof.area - area).abs() <= within, "{what}: {}", roof.area);
    };
    by_engine(Engine::Own, || {
        check("as drawn", &calc(&house), 0.0);
        let every: Vec<f64> = (0..TURNS).map(|k| f64::from(k) / 10.0).collect();
        for (per, turns) in [(1000.0, every), (100.0, vec![5.6])] {
            for deg in turns {
                let roof = calc(&on_the_grid(&house, deg, per));
                check(
                    &format!("turned {deg} at 1/{per}"),
                    &roof,
                    SQRT_2 / 2.0 / per,
                );
            }
        }
    });
}

/// The house of `low_wing` with the wing's eave at 2.9 m, where its plane is
/// 2.3 mm under the house's: one plane with it (MODEL-027), from the wing's
/// eave to the ridge. The wing adds 6 by 2.5 m to the house's 16 by 6, its
/// two verges end on the house's eave line, whose two pieces beside the
/// wing are 5 m each.
#[test]
fn a_wing_in_the_house_plane_turned_and_rounded_keeps_its_roof() {
    let (house, wing) = (3.0 / cos(40.0), 2.5 / cos(40.0));
    let lines = BTreeMap::from([
        ("F", (16.0, 1)),
        ("OL", (2.0 * house + wing, 3)),
        ("OR", (2.0 * house + wing, 3)),
        ("T", (32.0, 4)),
    ]);
    let meant = Meant {
        plan: 96.0 + 15.0,
        outline: 44.0 + 5.0,
        faces: 2,
        notices: vec![WarningKind::MergedPlanes],
        lines,
    };
    for per in [1000.0, 100.0] {
        turned_and_rounded("a wing in the plane", &jakub_t(2.9), &meant, per, TURNS);
    }
}
