//! Outlines whose corners are rounded go back onto common lines (MODEL-026).
//! What is expected follows from the outline as it was meant and from the
//! rounding: a corner is moved by it by at most `grid * sqrt(2) / 2`.

mod common;

use common::*;
use tectora_roof::{Line, LineKind, Profile, V2, straightened};

/// A house of 15 by 5 m with a wing of 5 by 2.5 m in front: the two walls
/// beside the wing (corners 2, 3 and 6, 7) are on one line.
const T_HOUSE: [(f64, f64); 8] = [
    (5.0, 0.0),
    (10.0, 0.0),
    (10.0, 2.5),
    (15.0, 2.5),
    (15.0, 7.5),
    (0.0, 7.5),
    (0.0, 2.5),
    (5.0, 2.5),
];

fn points(pts: &[(f64, f64)]) -> Vec<V2> {
    pts.iter().map(|&(x, y)| V2::new(x, y)).collect()
}

/// `pts` turned by `deg` about the origin, on a grid of `grid` metres (0:
/// as calculated).
fn turned(pts: &[(f64, f64)], deg: f64, grid: f64) -> Vec<V2> {
    let (s, c) = deg.to_radians().sin_cos();
    let on = |v: f64| {
        if grid == 0.0 {
            v
        } else {
            (v / grid).round() * grid
        }
    };
    pts.iter()
        .map(|&(x, y)| V2::new(on(x * c - y * s), on(x * s + y * c)))
        .collect()
}

/// How far `p` lies beside the line through `a` and `b`.
fn beside(a: V2, b: V2, p: V2) -> f64 {
    let along = b - a;
    (along.cross(p - a) / along.len()).abs()
}

/// The T house turned by a whole degree and rounded: its front is one line
/// again and every corner square, exactly, and no corner is farther from
/// where it was meant than two wall lines each off by the rounding put it
/// (`sqrt(2) * r`), and the fitted direction over the 15 m of the house:
/// its error is no larger than the ends of its longest wall allow,
/// `2 r / 15` per metre, so another `r` at most over half its length.
#[test]
fn a_turned_and_rounded_outline_goes_back_onto_its_lines() {
    for grid in [1e-3, 1e-2] {
        let r = grid * std::f64::consts::SQRT_2 / 2.0;
        let reach = (std::f64::consts::SQRT_2 + 1.0) * r;
        for deg in (1..90).map(f64::from) {
            let rounded = turned(&T_HOUSE, deg, grid);
            let meant = turned(&T_HOUSE, deg, 0.0);
            // At 11 degrees all corners happen to be rounded onto the lines
            // of the house turned by 10.9998: there is nothing to move.
            let p = &straightened(std::slice::from_ref(&rounded))
                .map_or(rounded, |mut out| out.remove(0));
            for k in [3, 6] {
                let off = beside(p[2], p[7], p[k]);
                assert!(off < 1e-9, "{deg} at {grid}: corner {k} is {off} m out");
            }
            for k in 0..8 {
                let (before, after) = (p[k] - p[(k + 7) % 8], p[(k + 1) % 8] - p[k]);
                let skew = before.dot(after) / (before.len() * after.len());
                assert!(skew.abs() < 1e-9, "{deg} at {grid}: corner {k} {skew}");
                let off = (p[k] - meant[k]).len();
                assert!(off <= reach, "{deg} at {grid}: corner {k} went {off} m");
            }
        }
    }
}

/// What is drawn exactly moves nowhere: along the axes on any grid, turned
/// without rounding, far from the origin.
#[test]
fn an_outline_drawn_exactly_is_left_alone() {
    assert!(straightened(&[points(&T_HOUSE)]).is_none());
    for deg in (0..90).map(f64::from) {
        assert!(
            straightened(&[turned(&T_HOUSE, deg, 0.0)]).is_none(),
            "{deg}"
        );
    }
    let far: Vec<V2> = turned(&T_HOUSE, 33.0, 0.0)
        .into_iter()
        .map(|p| p + V2::new(5e5, -3e5))
        .collect();
    assert!(straightened(&[far]).is_none());
}

/// Nothing says of a general outline that its walls are meant along each
/// other, even where two of them nearly are: a quadrilateral whose front
/// and back are 3 mm off parallel over 10 m, and stars of many corners.
#[test]
fn a_general_outline_is_left_alone() {
    let four = [(0.0, 0.0), (10.0, 0.0), (11.3, 6.003), (0.7, 6.0)];
    assert!(straightened(&[points(&four)]).is_none());
    let mut rng = Rng(7);
    for case in 0..500 {
        let pts = star(&mut rng);
        assert!(straightened(&[points(&pts)]).is_none(), "{case}: {pts:?}");
    }
}

/// Drawn along the axes, a corner 2 mm out of the front is rounding and
/// goes in line (the front stays where its other corners are); 1 cm out it
/// is a step as drawn (`DRAWN_EPS`, half the centimetre walls are drawn to).
#[test]
fn a_corner_two_millimetres_out_goes_in_line_and_a_centimetre_step_stays() {
    let with = |out: f64| {
        points(&[
            (0.0, -out),
            (6.0, 0.0),
            (12.0, 0.0),
            (12.0, 9.0),
            (0.0, 9.0),
        ])
    };
    let straight = straightened(&[with(0.002)]).expect("2 mm go in line");
    assert!(straight[0][0].len() < 1e-9, "{:?}", straight[0][0]);
    assert!((straight[0][1] - V2::new(6.0, 0.0)).len() < 1e-9);
    assert!(straightened(&[with(0.01)]).is_none());
}

/// Two buildings whose walls are drawn exactly, 1 mm apart, stand apart; a
/// building whose corners all are off by its own rounding is another matter.
#[test]
fn two_exact_buildings_a_millimetre_apart_stay_apart() {
    let house = points(&rect(8.0, 6.0));
    let beside: Vec<V2> = house.iter().map(|&p| p + V2::new(8.001, 0.0)).collect();
    assert!(straightened(&[house, beside]).is_none());
}

/// A fin 1.2 cm thick at a house's end, turned and rounded to millimetres:
/// its two long sides face each other and stay two lines, however near.
#[test]
fn the_two_sides_of_a_thin_piece_stay_two_lines() {
    let fin = [
        (0.0, 0.0),
        (15.0, 0.0),
        (15.0, 3.0),
        (18.0, 3.0),
        (18.0, 3.012),
        (15.0, 3.012),
        (15.0, 7.0),
        (0.0, 7.0),
    ];
    for deg in [0.0, 17.0, 33.3, 71.0] {
        let drawn = turned(&fin, deg, 1e-3);
        let out = straightened(std::slice::from_ref(&drawn)).map_or(drawn, |mut o| o.remove(0));
        let thick = beside(out[2], out[3], out[4]);
        assert!((thick - 0.012).abs() < 2e-3, "{deg}: {thick}");
    }
}

/// The T house moved and turned: the walls beside its wing (corners 2, 3
/// and 6, 7) lie on one line but for the last digits of the arithmetic, by
/// which the ends of each lie on the two sides of the other. They are
/// 5 m apart and do not cross.
#[test]
fn walls_in_one_line_do_not_cross_by_their_last_digit() {
    let pts = [
        (3.650748332497954, 2.54224990244082),
        (5.2589290249551075, 7.2765666282638835),
        (2.891770662043575, 8.080656974492461),
        (4.499951354500729, 12.814973700315527),
        (-0.23436537132233592, 14.42315439277268),
        (-5.058907448693797, 0.2202042153034851),
        (-0.32459072287073226, -1.3879764771536685),
        (1.2835899695864215, 3.3463402486693967),
    ];
    let side = |k: usize| if k % 2 == 1 { gable() } else { eave(40.0, 5.0) };
    let defs: Vec<_> = (0..8).map(|k| (side(k), 0.5)).collect();
    if let Err(e) = build(&pts, &defs) {
        panic!("{e:?}");
    }
}

/// A house of 20 by 5 m, eaves at 5 m, with two hipped wings of 5 by 2.5 m
/// in front, eaves at 2 m, all at 40 degrees with 0.5 m overhang. The top of
/// each wing's hip (half its width behind its front) lies on the house's
/// wall line, so rounding puts it a fraction of a millimetre before or
/// behind it.
const HIPPED_WINGS: [(f64, f64, Option<f64>); 12] = [
    (2.5, 0.0, Some(2.0)),
    (7.5, 0.0, Some(2.0)),
    (7.5, 2.5, Some(5.0)),
    (12.5, 2.5, Some(2.0)),
    (12.5, 0.0, Some(2.0)),
    (17.5, 0.0, Some(2.0)),
    (17.5, 2.5, Some(5.0)),
    (20.0, 2.5, None),
    (20.0, 7.5, Some(5.0)),
    (0.0, 7.5, None),
    (0.0, 2.5, Some(5.0)),
    (2.5, 2.5, Some(2.0)),
];

/// The house goes on past the wing's top as one plane, whichever side of
/// the wall line rounding puts that top on: per house side one face of 21 by
/// 3 m of plan and per wing three, the eaves 21 + 21 and 6 + 3 + 3 a wing.
/// At 0.4 degrees to millimetres the top lies 0.17 mm before the wall line
/// and the house's plane came in two faces; at 72.2 degrees to centimetres
/// 1.075 m of the wall line under the plane was an eave. Two sides of each
/// wing rise along the house's wall for 3 m of plan; with the top a few
/// micrometres before the wall line all but their overhangs was no line.
#[test]
fn a_hip_that_ends_a_hair_off_the_wall_line_leaves_no_line_in_the_plane_above() {
    let corners: Vec<(f64, f64)> = HIPPED_WINGS.iter().map(|&(x, y, _)| (x, y)).collect();
    for (deg, grid) in [(0.4, 1e-3), (72.2, 1e-2), (0.1, 1e-4), (89.4, 1e-4)] {
        let on_lines = straightened(&[turned(&corners, deg, grid)]).expect("rounded");
        let pts: Vec<(f64, f64)> = on_lines[0].iter().map(|p| (p.x, p.y)).collect();
        let defs: Vec<(Profile, f64)> = (HIPPED_WINGS.iter())
            .map(|&(_, _, at)| match at {
                Some(z) => (eave(40.0, z), 0.5),
                None => (gable(), 0.5),
            })
            .collect();
        let r = build(&pts, &defs).unwrap_or_else(|e| panic!("{deg}: {e:?}"));
        // Pieces a few micrometres wide are joined to no face yet.
        if grid > 1e-4 {
            assert_eq!(r.faces.len(), 8, "{deg}: faces");
        }
        let sum = |kind: LineKind| -> f64 {
            let of = r.lines.iter().filter(|l| l.kind == kind);
            of.map(Line::length).sum()
        };
        let eaves = sum(LineKind::Eave);
        // Eight stretches, each off by the rounding of its two ends.
        let within = 8.0 * 2.0 * grid;
        assert!((eaves - 66.0).abs() <= within, "{deg}: eaves {eaves}");
        let sides = sum(LineKind::WallValley);
        let want = 4.0 * 3.0 / cos(40.0);
        assert!((sides - want).abs() <= within, "{deg}: sides {sides}");
    }
}

/// `pts` as straightened, as they are where nothing moves.
fn on_lines(pts: &[V2]) -> Vec<V2> {
    straightened(&[pts.to_vec()]).map_or_else(|| pts.to_vec(), |mut o| o.remove(0))
}

/// The turns the drawings below are looked at in, degrees.
fn tenths() -> impl Iterator<Item = f64> {
    (1..900).map(|k| f64::from(k) / 10.0)
}

/// How a drawing is rounded is read from its walls, not from where it lies:
/// moved off its grid, turned back exactly, mirrored, or begun at another
/// corner it goes onto the same lines (MODEL-012), on every grid.
#[test]
fn a_rounded_outline_is_straightened_alike_wherever_it_lies() {
    let from = |a: V2, d: V2| V2::new(a.x + d.x, a.y + d.y);
    for grid in [1e-4, 5e-4, 1e-3, 1e-2] {
        for deg in tenths() {
            let drawn = turned(&T_HOUSE, deg, grid);
            let here = on_lines(&drawn);
            let same = |what: &str, got: &[V2], want: &[V2]| {
                for (k, (a, b)) in got.iter().zip(want).enumerate() {
                    let off = (*a - *b).len();
                    assert!(
                        off < 1e-7,
                        "{deg} at {grid}, {what}: corner {k} {off} m off"
                    );
                }
            };
            for by in [V2::new(0.0003, 0.0), V2::new(3.33333, 7.77777)] {
                let moved: Vec<V2> = drawn.iter().map(|&p| from(p, by)).collect();
                let want: Vec<V2> = here.iter().map(|&p| from(p, by)).collect();
                same("moved", &on_lines(&moved), &want);
            }
            let (s, c) = (-deg).to_radians().sin_cos();
            let back = |p: &V2| V2::new(p.x * c - p.y * s, p.x * s + p.y * c);
            let turned_back: Vec<V2> = drawn.iter().map(back).collect();
            let want: Vec<V2> = here.iter().map(back).collect();
            same("turned back", &on_lines(&turned_back), &want);
            let mirror =
                |v: &[V2]| -> Vec<V2> { v.iter().rev().map(|p| V2::new(-p.x, p.y)).collect() };
            same("mirrored", &on_lines(&mirror(&drawn)), &mirror(&here));
            let from_third = |v: &[V2]| [&v[3..], &v[..3]].concat();
            same(
                "from another corner",
                &on_lines(&from_third(&drawn)),
                &from_third(&here),
            );
        }
    }
}

/// A step drawn in a drawing to millimetres stays in every turn, also where
/// one wall of the house is drawn askew: rounding puts the two house walls
/// up to 1.42 mm nearer (two lines, each off by `sqrt(2) / 2` mm), and a
/// step is one from `DRAWN_EPS` on. The askew wall says nothing about how
/// coarse the others are.
#[test]
fn one_wall_askew_does_not_flatten_the_steps_of_the_others() {
    for askew in [0.003, 0.008] {
        for step in [0.0065, 0.008, 0.01] {
            let mut house = T_HOUSE;
            house[2].1 += step;
            house[3].1 += step;
            house[4].0 += askew;
            for deg in tenths() {
                let p = on_lines(&turned(&house, deg, 1e-3));
                let left = beside(p[2], p[3], p[7]);
                assert!(
                    (left - step).abs() < 2e-3,
                    "{askew} askew, {step} step, {deg}: {left}"
                );
            }
        }
    }
}

/// What is on common lines is there: straightened again it stays, also
/// where a step lies near `DRAWN_EPS`.
#[test]
fn a_straightened_outline_is_not_straightened_again() {
    for grid in [1e-4, 1e-3, 1e-2] {
        for step in [0.0, 0.0045, 0.0049, 0.0051, 0.006, 0.01, 0.02] {
            let mut house = T_HOUSE;
            house[2].1 += step;
            house[3].1 += step;
            for deg in tenths() {
                let once = on_lines(&turned(&house, deg, grid));
                let again = straightened(std::slice::from_ref(&once));
                assert!(
                    again.is_none(),
                    "{step} step at {grid}, {deg}: {once:?} {again:?}"
                );
            }
        }
    }
}

/// A notch 1 cm deep, less than rounding to centimetres can hold, is no
/// reason to leave the rest as rounded: the two pieces of the front beside
/// it are one line, square to the ends of the house.
#[test]
fn a_shallow_notch_does_not_stop_the_other_walls() {
    for width in [0.2, 1.0] {
        let notch = [
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, 0.01),
            (5.0 + width, 0.01),
            (5.0 + width, 0.0),
            (12.0, 0.0),
            (12.0, 8.0),
            (0.0, 8.0),
        ];
        for deg in tenths() {
            let drawn = turned(&notch, deg, 1e-2);
            // Rounded onto each other two corners leave no notch but a bend.
            let lost = |k: usize| (drawn[k + 1] - drawn[k]).len() < 1e-9;
            let p = on_lines(&drawn);
            if lost(1) || lost(3) {
                assert!((p[0] - drawn[0]).len() > 1e-6, "{width} wide, {deg}");
                continue;
            }
            for (a, b, c) in [(0, 1, 5), (0, 4, 5)] {
                let off = beside(p[a], p[c], p[b]);
                assert!(off < 1e-9, "{width} wide, {deg}: corner {b} {off} m out");
            }
            let (front, end) = (p[5] - p[0], p[6] - p[5]);
            let skew = front.dot(end) / (front.len() * end.len());
            assert!(skew.abs() < 1e-9, "{width} wide, {deg}: {skew}");
        }
    }
}

thread_local! {
    static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Outlines no roof has: they are left alone, and it ends.
#[test]
fn an_outline_of_nonsense_is_left_alone() {
    let p = |x: f64, y: f64| V2::new(x, y);
    let none = |loops: &[Vec<V2>]| assert!(straightened(loops).is_none(), "{loops:?}");
    none(&[]);
    none(&[vec![]]);
    none(&[vec![], points(&T_HOUSE), vec![p(1.0, 1.0)]]);
    none(&[vec![p(2.0, 3.0); 9]]);
    none(&[vec![p(0.0, 0.0), p(f64::NAN, 1.0), p(1.0, 1.0)]]);
    none(&[vec![p(0.0, 0.0), p(f64::INFINITY, 1.0), p(1.0, 1.0)]]);
    // Every corner of a turned house three times: the walls without length
    // go where their corner goes.
    let drawn = turned(&T_HOUSE, 23.0, 1e-2);
    let thrice: Vec<V2> = drawn.iter().flat_map(|&q| [q; 3]).collect();
    let (one, three) = (on_lines(&drawn), on_lines(&thrice));
    assert!((one[2] - drawn[2]).len() > 1e-4);
    for (k, q) in three.iter().enumerate() {
        assert!((*q - one[k / 3]).len() < 1e-9, "{k}");
    }
    // A comb of 2,000 walls and a ring of 2,000 walls no two of which run
    // alike: the work stays within a few steps per pair of walls.
    let comb: Vec<(f64, f64)> = (0..500)
        .flat_map(|k| {
            let x = f64::from(k);
            [(x, 0.0), (x, 1.0), (x + 0.5, 1.0), (x + 0.5, 0.0)]
        })
        .collect();
    let ring: Vec<V2> = (0..2000)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 2000.0;
            p(50.0 * a.cos(), 30.0 * a.sin())
        })
        .collect();
    for (what, outline) in [("comb", turned(&comb, 7.0, 1e-2)), ("ring", ring)] {
        STEPS.with(|s| s.set(0));
        tectora_roof::work::metered(
            |n| STEPS.with(|s| s.set(s.get() + n)),
            || straightened(&[outline]),
        );
        let steps = STEPS.with(std::cell::Cell::get);
        assert!((2000..40_000_000).contains(&steps), "{what}: {steps}");
    }
}
