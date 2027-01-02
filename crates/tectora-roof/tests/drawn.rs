//! Outlines whose corners are rounded go back onto common lines (MODEL-026).
//! What is expected follows from the outline as it was meant and from the
//! rounding: a corner is moved by it by at most `grid * sqrt(2) / 2`.

mod common;

use common::*;
use tectora_roof::{
    Doubt, Line, LineKind, Profile, RoofError, V2, straighten, straighten_said, straightened,
};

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
/// again and every corner square, exactly. Each of its lines runs where it
/// was meant: it lies at the mean of its corners, each moved by at most `r`,
/// so it passes within `r` of the mean of the corners as meant. Its
/// direction is the mean of the walls' own, weighted by the squares of their
/// lengths `l`, each off by at most `2 r / l`: by at most
/// `2 r * sum l / sum l^2` in all.
#[test]
fn a_turned_and_rounded_outline_goes_back_onto_its_lines() {
    let lines: [&[usize]; 7] = [
        &[0, 1],
        &[1, 2],
        &[2, 3, 6, 7],
        &[3, 4],
        &[4, 5],
        &[5, 6],
        &[7, 0],
    ];
    let lengths = [5.0, 2.5, 5.0, 5.0, 15.0, 5.0, 5.0, 2.5];
    let squares: f64 = lengths.iter().map(|l| l * l).sum();
    for grid in [1e-7, 1e-6, 1e-5, 2.5e-4, 1e-3, 2e-3, 5e-3, 1e-2] {
        let r = grid * std::f64::consts::SQRT_2 / 2.0;
        let askew = 2.0 * r * lengths.iter().sum::<f64>() / squares;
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
            }
            let turn = (p[5] - p[4]).unit().unwrap();
            let turn = turn.cross((meant[5] - meant[4]).unit().unwrap()).abs();
            assert!(turn <= askew, "{deg} at {grid}: turned by {turn}");
            for line in lines {
                let sum = line.iter().fold(V2::new(0.0, 0.0), |s, &k| s + meant[k]);
                let off = beside(p[line[0]], p[line[1]], sum * (1.0 / line.len() as f64));
                assert!(
                    off <= r + 1e-9,
                    "{deg} at {grid}: line {line:?} is {off} m off"
                );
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
/// and back are 3 mm off parallel over 10 m, and stars of many corners. But for
/// a joint: a corner no farther than `JOINT_REACH` from the line between its
/// neighbours goes onto that line, and no other corner moves.
#[test]
fn a_general_outline_is_left_alone() {
    let four = [(0.0, 0.0), (10.0, 0.0), (11.3, 6.003), (0.7, 6.0)];
    assert!(straightened(&[points(&four)]).is_none());
    let mut rng = Rng(7);
    let reach = 1e-3 * std::f64::consts::SQRT_2 + 1e-9;
    let mut alone = 0;
    for case in 0..500 {
        let pts = star(&mut rng);
        let drawn = points(&pts);
        let n = drawn.len();
        let beside_it = |k: usize| (drawn[(k + n - 1) % n], drawn[(k + 1) % n]);
        let joints: Vec<usize> = (0..n)
            .filter(|&k| {
                let (a, b) = beside_it(k);
                let between = (drawn[k] - a).dot(b - a) > 0.0 && (b - drawn[k]).dot(b - a) > 0.0;
                between && beside(a, b, drawn[k]) <= reach
            })
            .collect();
        let out = straightened(std::slice::from_ref(&drawn));
        if joints.is_empty() {
            assert!(out.is_none(), "{case}: {pts:?}");
            alone += 1;
            continue;
        }
        println!("star {case}: joints {joints:?}");
        assert_eq!(joints.len(), 1, "{case}: {pts:?}");
        let out = out.unwrap_or_else(|| panic!("{case}: the joint stays: {pts:?}"));
        for k in 0..n {
            if joints.contains(&k) {
                let (a, b) = beside_it(k);
                let off = beside(a, b, out[0][k]);
                assert!(off < 1e-12, "{case}: joint {k} is {off} off");
                let went = (out[0][k] - drawn[k]).len();
                assert!(went <= reach, "{case}: joint {k} went {went}");
            } else {
                let went = (out[0][k] - drawn[k]).len();
                assert!(went < 1e-12, "{case}: corner {k} went {went}");
            }
        }
    }
    assert!(alone >= 490, "only {alone} of 500 have no joint");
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
    for grid in [1e-4, 5e-4, 1e-3, 5e-3, 1e-2] {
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

/// `pts` stored to the millimetre after a turn by `deg`, where it was stored,
/// moved by less than its grid, moved far, and turned back exactly.
fn stored(rings: &[&[(f64, f64)]], deg: f64) -> [(&'static str, Vec<Vec<V2>>); 4] {
    let here: Vec<Vec<V2>> = rings.iter().map(|r| turned(r, deg, 1e-3)).collect();
    let each = |f: &dyn Fn(V2) -> V2| -> Vec<Vec<V2>> {
        (here.iter())
            .map(|r| r.iter().map(|&p| f(p)).collect())
            .collect()
    };
    let (s, c) = (-deg).to_radians().sin_cos();
    [
        ("moved a little", each(&|p| p + V2::new(0.0003, 0.0))),
        ("moved far", each(&|p| p + V2::new(3333.33333, -7777.77777))),
        (
            "turned back",
            each(&|p| V2::new(p.x * c - p.y * s, p.x * s + p.y * c)),
        ),
        ("as stored", here),
    ]
}

/// The drawing `rings` comes back whole in every turn and pose: each corner
/// lies from every other one as it was drawn, along the drawing and across it.
/// So every two parallel wall lines are as far apart as drawn and every
/// joint is at its place on its line, to 1e-9 m.
fn comes_back_whole(what: &str, rings: &[&[(f64, f64)]]) {
    let drawn: Vec<V2> = rings.iter().flat_map(|r| points(r)).collect();
    // The longest wall says how the straightened drawing is turned.
    let long = longest(rings[0]);
    let mut wrong = Vec::new();
    for deg in tenths() {
        for (pose, loops) in stored(rings, deg) {
            let out = straightened(&loops).unwrap_or(loops);
            let u = (out[0][long.1] - out[0][long.0]).unit().unwrap();
            let v = (drawn[long.1] - drawn[long.0]).unit().unwrap();
            let got: Vec<V2> = out.concat();
            let mut worst = (0.0, 0, 0);
            for i in 0..drawn.len() {
                for j in i + 1..drawn.len() {
                    let (a, b) = (got[j] - got[i], drawn[j] - drawn[i]);
                    let off = (a.dot(u) - b.dot(v)).hypot(u.cross(a) - v.cross(b));
                    if off > worst.0 {
                        worst = (off, i, j);
                    }
                }
            }
            if worst.0 > 1e-9 {
                let (off, i, j) = worst;
                wrong.push(format!("{deg} {pose}: corners {i} and {j} {off:.6} m off"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{what}: {} of 3596 drawings, the first {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(4)]
    );
}

/// The two ends of the longest wall of `ring`.
fn longest(ring: &[(f64, f64)]) -> (usize, usize) {
    let p = points(ring);
    let ends = |i: usize| (i, (i + 1) % p.len());
    let len = |i: usize| (p[ends(i).1] - p[i]).len();
    let most = (0..p.len()).max_by(|&i, &j| len(i).total_cmp(&len(j)));
    ends(most.unwrap())
}

/// What was drawn on whole centimetres, turned and stored to the millimetre,
/// has every distance it was drawn with again (MODEL-026): the T house, and
/// a house of odd centimetres.
#[test]
fn a_turned_drawing_on_whole_centimetres_gets_its_distances_back() {
    comes_back_whole("the T house", &[&T_HOUSE]);
    let odd = [
        (0.0, 0.0),
        (11.37, 0.0),
        (11.37, 8.43),
        (6.12, 8.43),
        (6.12, 12.91),
        (0.0, 12.91),
    ];
    comes_back_whole("an L of odd centimetres", &[&odd]);
}

/// A corner between two walls of one line, in the middle of the gable where
/// the ridge ends or anywhere else, is at its place on that line again, and so is
/// a wall without length stored there (MODEL-021, MODEL-026).
#[test]
fn a_joint_in_line_goes_to_its_whole_centimetre() {
    for at in [4.0, 4.37] {
        let house = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0), (0.0, at)];
        comes_back_whole(&format!("a joint at {at}"), &[&house]);
        let stored = [&house[..], &[(0.0, at)]].concat();
        comes_back_whole(&format!("a wall without length at {at}"), &[&stored]);
    }
}

/// A joint that was not drawn on a whole centimetre (4.375 m) stays where it is
/// drawn along its line, while the lines about it go to theirs.
#[test]
fn a_joint_off_the_whole_centimetres_stays_where_it_is_drawn_along_its_line() {
    let house = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 4.375),
    ];
    for deg in tenths() {
        let drawn = turned(&house, deg, 1e-3);
        let out = on_lines(&drawn);
        let depth = beside(out[0], out[1], out[2]);
        assert!((depth - 8.0).abs() < 1e-9, "{deg}: {depth} m deep");
        let along = (out[3] - out[0]).unit().unwrap();
        let went = (out[4] - drawn[4]).dot(along);
        assert!(went.abs() < 1e-9, "{deg}: the joint went {went} m");
        assert!(beside(out[0], out[3], out[4]) < 1e-9, "{deg}: off its line");
    }
}

/// Two outlines drawn together keep the distances between their walls: the
/// back wall of a box beside a house stands under the middle of the house, and
/// that of a box in front of it goes in to there.
#[test]
fn two_outlines_turned_together_keep_the_distance_between_their_lines() {
    let house = rect(10.0, 8.0);
    let beside = [(10.0, 1.0), (13.0, 1.0), (13.0, 4.0), (10.0, 4.0)];
    let within = [(4.0, 0.0), (6.0, 0.0), (6.0, 4.0), (4.0, 4.0)];
    comes_back_whole("a box beside a house", &[&house, &beside]);
    comes_back_whole("a box in a house", &[&house, &within]);
}

/// `ring` turned by `deg` and rounded to `grid` goes onto the lines `want`:
/// where the corners went on 2026-12-29, before a line went to its whole
/// centimetre.
fn goes_to(ring: &[(f64, f64)], grid: f64, deg: f64, want: &[(f64, f64)]) {
    let out = straightened(&[turned(ring, deg, grid)]).expect("rounded");
    assert_eq!(out[0].len(), want.len());
    for (k, (p, q)) in out[0].iter().zip(points(want)).enumerate() {
        let off = (*p - q).len();
        assert!(off < 1e-9, "{deg} at {grid}: corner {k} {off} m off");
    }
}

/// A house with one wall of 8.123 m has a line 2 mm and more off the whole
/// centimetres of the others: nothing says what was drawn, and every line stays
/// at the mean of its corners (MODEL-026).
#[test]
fn a_drawing_typed_to_millimetres_keeps_its_lines() {
    let mut house = T_HOUSE;
    (house[3].0, house[4].0) = (18.123, 18.123);
    for (deg, want) in [
        (
            17.0,
            [
                (4.781999935347637, 1.4620949337832672),
                (9.562913228980726, 2.9238785158588105),
                (8.831998777079042, 5.314409277357488),
                (16.599911184959737, 7.689479923370406),
                (15.137943761646936, 12.470994488645825),
                (-2.1929098973864107, 7.17201586548884),
                (-0.7309424740736112, 2.3905013002134217),
                (4.05108548344595, 3.8526256952819438),
            ],
        ),
        (
            33.3,
            [
                (4.178844919029888, 2.745015864696116),
                (8.358302265581045, 5.4900808060632365),
                (6.98568334062706, 7.579941108988162),
                (13.774844341647011, 12.03905775975996),
                (11.030037087791582, 16.21812276806526),
                (-4.1178726013039615, 6.268985266555762),
                (-1.3730653474485317, 2.0899202582504603),
                (2.8062259940759033, 4.834876167621042),
            ],
        ),
        (
            65.0,
            [
                (2.1129360712534093, 4.531700985483248),
                (4.226003545045655, 9.063169521803298),
                (1.960038753412734, 10.119810754017687),
                (5.3931099008935925, 17.48202425675944),
                (0.862026885517766, 19.59491195841796),
                (-6.797084725559737, 3.169964003739624),
                (-2.2660017101839096, 1.057076302081108),
                (-0.15302872037951243, 5.588342217697637),
            ],
        ),
    ] {
        goes_to(&house, 1e-3, deg, &want);
    }
}

/// So do the lines of a drawing rounded to centimetres that lie 2.9 mm and more
/// off (MODEL-026): how far apart they were drawn is lost.
#[test]
fn a_drawing_rounded_to_centimetres_is_straightened_as_before() {
    for (deg, want) in [
        (
            17.0,
            [
                (4.781016684268003, 1.4589316308658695),
                (9.560244684746502, 2.92145436889488),
                (8.828283782948922, 5.313354300543734),
                (13.612201968081475, 6.777312312575455),
                (12.148979697269391, 11.558826244463557),
                (-2.1915024352984016, 7.170401756014941),
                (-0.7282801644863159, 2.3888878241268396),
                (4.049055782470424, 3.850831562514723),
            ],
        ),
        (
            33.3,
            [
                (4.179095304760967, 2.7476876606628746),
                (8.359812230000843, 5.491595327447451),
                (6.990152015805043, 7.578459148935369),
                (11.16338777052184, 10.317456738926449),
                (8.418727424303274, 14.49932047376457),
                (-4.11763509108785, 6.271396451475309),
                (-1.3729747448692846, 2.089532716637188),
                (2.809435090565166, 4.834551482150793),
            ],
        ),
        (
            71.2,
            [
                (1.6097167339018683, 4.732097960562493),
                (3.2204977636796306, 9.468532760678185),
                (0.8545211967951796, 10.273161206264113),
                (2.4656085417683276, 15.01049671350536),
                (-2.2700641890444135, 16.621018576456517),
                (-7.0998464724653765, 2.4192441196680345),
                (-2.3641737416526345, 0.8087222567168784),
                (-0.7562598325829815, 5.536726406148421),
            ],
        ),
    ] {
        goes_to(&T_HOUSE, 1e-2, deg, &want);
    }
}

/// A corner moved on from where it was rounded to says nothing about how the
/// others are drawn, wherever the drawing lies (MODEL-012): turned back by the
/// exact angle it goes onto the same lines and has the same notices as before.
/// A plain house to millimetres with a corner a tenth of one off has none.
///
/// In a few turns two grids hold the corners, and turned back nothing says
/// which of them it was drawn on:
///
/// - Turned by the angles `COARSE_TOO` all corners of the house to
///   millimetres, or all but one, lie on a grid of centimetres (37.1 and 52.9)
///   or of 5 mm (26, 64 and 72.4) turned against it by a small ratio too; at
///   17.6 degrees all but the far corner of the back wall do, which is not
///   the one moved here. Turned back it is read as drawn to that grid:
///   a corner goes up to 1 cm further onto its lines, and a step of 1 cm is
///   one line then, which is told.
/// - Turned by 20.6 or 69.4 degrees (cosine 117/125) the walls of the house
///   are whole centimetres long along it and along the axes: turned back it is
///   a drawing along its axes, whose moved corner stays where it is.
#[test]
fn a_corner_off_the_grid_is_read_alike_however_the_drawing_is_turned() {
    const COARSE_TOO: [f64; 5] = [26.0, 37.1, 52.9, 64.0, 72.4];
    let cases = [
        (1e-2, 0.0),
        (1e-2, 0.02),
        (5e-3, 0.0),
        (1e-3, 0.0),
        (1e-3, 0.006),
        (1e-3, 0.01),
    ];
    let said = |found: &[Doubt]| -> Vec<_> {
        let of = found.iter();
        of.map(|d| (d.walls, d.joined, (d.gap * 1e7).round()))
            .collect()
    };
    let one_line = |p: &[V2]| beside(p[6], p[7], p[2]) < 1e-9;
    for (grid, step) in cases {
        let mut house = T_HOUSE;
        house[2].1 += step;
        house[3].1 += step;
        for (off, deg) in [1e-6, 1e-4, 1e-3, 5e-3]
            .into_iter()
            .flat_map(|off| tenths().map(move |deg| (off, deg)))
        {
            let mut drawn = turned(&house, deg, grid);
            drawn[2].x += off;
            let (s, c) = deg.to_radians().sin_cos();
            let back = |p: &V2| V2::new(p.x * c + p.y * s, p.y * c - p.x * s);
            let drawn_back: Vec<V2> = drawn.iter().map(back).collect();
            let here = straighten(std::slice::from_ref(&drawn));
            let there = straighten(std::slice::from_ref(&drawn_back));
            let what = format!("{step} at {grid}, {off} off, {deg}");
            let of = |found: &Option<Vec<Vec<V2>>>, as_drawn: Vec<V2>| {
                found.as_ref().map_or(as_drawn, |o| o[0].clone())
            };
            let want: Vec<V2> = of(&here.outlines, drawn).iter().map(back).collect();
            let got = of(&there.outlines, drawn_back);
            let coarse_too = grid == 1e-3 && COARSE_TOO.contains(&deg);
            let within = if coarse_too {
                1e-2
            } else if grid > 1e-3 && [20.6, 69.4].contains(&deg) {
                off
            } else {
                1e-7
            };
            for (p, q) in want.iter().zip(&got) {
                assert!((*p - *q).len() <= within, "{what}: {p:?} {q:?}");
            }
            if coarse_too {
                let told = there.doubts.iter().any(|d| d.joined);
                let flattened = step > 0.0 && one_line(&got) && !one_line(&want);
                assert!(!flattened || told, "{what}");
            } else {
                assert_eq!(said(&here.doubts), said(&there.doubts), "{what}");
            }
            let plain = grid == 1e-3 && step == 0.0 && off <= 1e-4;
            let told = here.doubts.len() + there.doubts.len();
            assert!(!plain || told == 0, "{what}: {told}");
        }
    }
}

/// How far the farthest corner of `drawn` lies off its own in `outline`, laid
/// on it by the turn and the move that make that least. It is sought by a hand
/// of its own: whatever place it ends at, its distance is one that place has.
fn laid_on(drawn: &[V2], outline: &[(f64, f64)]) -> f64 {
    let meant = points(outline);
    let (i, j) = longest(outline);
    let dir = |p: &[V2]| (p[j] - p[i]).unit().unwrap();
    let (from, to) = (dir(&meant), dir(drawn));
    let turn = from.cross(to).atan2(from.dot(to));
    // The least circle round what is left of the corners after the turn: it
    // has two of them across it or three on it.
    let farthest = |turn: f64| {
        let (s, c) = turn.sin_cos();
        let left: Vec<V2> = (drawn.iter().zip(&meant))
            .map(|(d, m)| *d - V2::new(m.x * c - m.y * s, m.x * s + m.y * c))
            .collect();
        let mut middles = Vec::new();
        for (a, p) in left.iter().enumerate() {
            for (b, q) in left.iter().enumerate().take(a) {
                middles.push((*p + *q) * 0.5);
                for o in &left[..b] {
                    let (u, v) = (*q - *p, *o - *p);
                    let twice = 2.0 * u.cross(v);
                    let to = V2::new(
                        v.y * u.dot(u) - u.y * v.dot(v),
                        u.x * v.dot(v) - v.x * u.dot(u),
                    );
                    middles.push(*p + to * (1.0 / twice));
                }
            }
        }
        let round = |m: &V2| left.iter().map(|p| (*p - *m).len()).fold(0.0, f64::max);
        (middles.iter().filter(|m| m.is_finite()))
            .map(round)
            .fold(f64::INFINITY, f64::min)
    };
    let (mut low, mut high) = (turn - 2e-3, turn + 2e-3);
    for _ in 0..60 {
        let third = (high - low) / 3.0;
        if farthest(low + third) <= farthest(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    farthest(f64::midpoint(low, high))
}

/// How far the farthest corner of `drawn` lies off its own in `outline` in x or
/// in y, laid on it by the turn and the move that make that least: the half side of
/// the squares round the corners of `outline` that hold `drawn`.
fn stored_off(drawn: &[V2], outline: &[(f64, f64)]) -> f64 {
    let meant = points(outline);
    let (i, j) = longest(outline);
    let dir = |p: &[V2]| (p[j] - p[i]).unit().unwrap();
    let (from, to) = (dir(&meant), dir(drawn));
    let turn = from.cross(to).atan2(from.dot(to));
    // Moved to the middle of what is left after the turn, in x and in y.
    let farthest = |turn: f64| {
        let left = || (drawn.iter().zip(&meant)).map(|(d, m)| *d - swung(*m, turn));
        let half = |of: fn(V2) -> f64| {
            let most = left().map(of).fold(f64::NEG_INFINITY, f64::max);
            (most - left().map(of).fold(f64::INFINITY, f64::min)) / 2.0
        };
        half(|p| p.x).max(half(|p| p.y))
    };
    let (mut low, mut high) = (turn - 2e-3, turn + 2e-3);
    for _ in 0..80 {
        let third = (high - low) / 3.0;
        if farthest(low + third) <= farthest(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    farthest(f64::midpoint(low, high))
}

/// How far storing to the millimetre moves a corner in x and in y at the most,
/// metres, and what the arithmetic of a turn adds (MODEL-026).
const HALF_A_STEP: f64 = 0.5e-3 + 1e-9;

/// How far storing to the millimetre moves a corner at the most, metres, and
/// what the arithmetic of a turn adds.
const STORED: f64 = 1e-3 * std::f64::consts::SQRT_2 / 2.0 + 1e-9;

/// A step drawn in a drawing to millimetres stays in every turn, also where
/// one wall of the house is drawn askew: rounding puts the two house walls
/// up to 1.42 mm nearer (two lines, each off by `sqrt(2) / 2` mm), and a
/// step is one from `DRAWN_EPS` on. The askew wall says nothing about how
/// coarse the others are. Turned by 37.1 or 52.9 degrees the corners of the
/// house without one happen to lie on a grid of centimetres turned with it,
/// which says nothing: they lie on one of millimetres along the axes. No step
/// of 6.5 or 8 mm is taken for one of 1 cm in any turn (MODEL-026).
#[test]
fn one_wall_askew_does_not_flatten_the_steps_of_the_others() {
    let house = |askew: f64, step: f64| {
        let mut house = T_HOUSE;
        house[2].1 += step;
        house[3].1 += step;
        house[4].0 += askew;
        house
    };
    for askew in [0.0, 0.003, 0.008] {
        for step in [0.0065, 0.008, 0.01] {
            for deg in tenths() {
                let p = on_lines(&turned(&house(askew, step), deg, 1e-3));
                let left = beside(p[2], p[3], p[7]);
                let what = format!("{askew} askew, {step} step, {deg}");
                assert!((left - step).abs() < 1.42e-3, "{what}: {left}");
            }
        }
    }
}

/// One end of the 15 m back wall moved 5 mm across it in a drawing to
/// millimetres: that wall is askew by 0.33 mrad and says no more of the
/// direction of the house than any other, though it is the longest
/// (MODEL-026). Carried over the 10 m between the two pieces of the front,
/// that turn would take 3.3 mm off a step of 6 mm between them, and it was one
/// line in 630 and 623 of 899 turns, in 254 and 280 of them without a word.
/// The direction the other walls agree on leaves the step but where rounding
/// itself hides it: in one turn of nine at the most, of which one in ten says
/// nothing. A step of 1 cm is there in every turn.
#[test]
fn a_corner_of_the_back_wall_off_does_not_take_the_step_of_the_front() {
    for (corner, along_y) in [(4, true), (5, false)] {
        for (step, most, silent) in [(0.006, 100, 8), (0.01, 0, 0)] {
            let mut house = T_HOUSE;
            house[2].1 += step;
            house[3].1 += step;
            let mut lost = Vec::new();
            for deg in tenths() {
                let mut drawn = turned(&house, deg, 1e-3);
                let at = &mut drawn[corner];
                *(if along_y { &mut at.y } else { &mut at.x }) += 5e-3;
                let found = straighten(std::slice::from_ref(&drawn));
                let p = found.outlines.unwrap_or(vec![drawn]).remove(0);
                if beside(p[6], p[7], p[2]) < step / 2.0 {
                    lost.push(found.doubts.is_empty());
                }
            }
            let what = format!("corner {corner}, step {step}: {} lost", lost.len());
            let unsaid = lost.iter().filter(|unsaid| **unsaid).count();
            assert!(lost.len() <= most, "{what}");
            assert!(unsaid <= silent, "{what}, {unsaid} without a word");
        }
    }
}

/// A house whose longest wall is 900 km, every corner on tenths of a
/// millimetre and none on halves of one but for the one that is 0.03 mm off:
/// the square of nine thousand million steps, times another, is no whole
/// number of 128 bits. How the grid is turned is not asked of a wall so long,
/// and the outline is straightened in the few steps any house takes.
#[test]
fn a_very_long_wall_on_a_fine_grid_with_a_corner_off_ends() {
    let long = |v: f64| (v * 6e8).round() / 1e4 + 1e-4 * f64::from((v * 4.0) as i32 % 3);
    let mut house = T_HOUSE.map(|(x, y)| (long(x), long(y)));
    house[4].1 += 3e-5;
    for (deg, grid) in [(0.0, 0.0), (0.3, 1e-4), (17.0, 1e-4)] {
        let mut drawn = turned(&house, deg, grid);
        if deg > 0.0 {
            drawn[4].y += 3e-5;
        }
        STEPS.with(|s| s.set(0));
        let count = |n: u64| STEPS.with(|s| s.set(s.get() + n));
        tectora_roof::work::metered(count, || straightened(&[drawn]));
        let steps = STEPS.with(std::cell::Cell::get);
        assert!((1..20_000).contains(&steps), "{deg}: {steps} steps");
    }
}

/// How narrow a strip in some direction along `x` holds all of `corners`,
/// given as (across, along): its border runs through two of them.
fn narrowest(corners: &[(f64, f64)]) -> f64 {
    let mut least = f64::INFINITY;
    for a in corners {
        for b in corners.iter().filter(|b| (b.1 - a.1).abs() > 1e-9) {
            let slope = (b.0 - a.0) / (b.1 - a.1);
            let off = || corners.iter().map(|c| c.0 - slope * c.1);
            let across = off().fold(f64::MIN, f64::max) - off().fold(f64::MAX, f64::min);
            least = least.min(across);
        }
    }
    least
}

/// What a drawing does not say is told (MODEL-026): the two pieces of the
/// front beside the wing, with a step between them, in every turn. A front
/// taken otherwise than it is meant is told, always. And it is told only
/// where the corners allow the other reading at all: rounding moves a corner
/// by up to `r = g * sqrt(2) / 2` across a line, so the corners of one line
/// lie in a strip `2 r` wide in one direction, and so do those of a step
/// once the one side is moved back by it. A step is one from two of the grid
/// on in a drawing to centimetres or to 5 mm (2 and 1 cm), and from 5 mm on
/// in one to 2.5, 2 or 1 mm.
///
/// How often it is told, of the 899 turns of each step, is measured (the odds
/// it is told at are a decision, `UNCLEAR`), in the order of the steps: of one
/// line in no more than one turn of ten.
#[test]
fn a_front_that_may_be_one_line_or_a_step_is_told() {
    let centimetres = [60..=90, 450..=600, 30..=60, 0..=5];
    let millimetres = [0..=0, 550..=700, 899..=899, 550..=700, 0..=0];
    let two_and_a_half = [40..=75, 899..=899, 580..=680, 15..=45];
    let two = [0..=3, 850..=890];
    let cases = [
        (0.01, &[0.0, 0.01, 0.02, 0.03][..], 0.02, &centimetres[..]),
        (0.005, &[0.0, 0.005, 0.01, 0.015], 0.01, &centimetres),
        (
            0.001,
            &[0.0, 0.004, 0.005, 0.006, 0.008],
            0.005,
            &millimetres,
        ),
        (0.0025, &[0.0, 0.005, 0.0075, 0.01], 0.005, &two_and_a_half),
        (0.002, &[0.0, 0.006], 0.005, &two),
    ];
    for (grid, steps, least, often) in cases {
        let fine = grid < 0.005;
        let mut told = [0, 0];
        for (&step, often) in steps.iter().zip(often) {
            let before = told[0] + told[1];
            let mut house = T_HOUSE;
            house[2].1 += step;
            house[3].1 += step;
            for deg in tenths() {
                let drawn = turned(&house, deg, grid);
                let found = straighten(std::slice::from_ref(&drawn));
                let p = found.outlines.unwrap_or(vec![drawn.clone()]).remove(0);
                let front = (p[5] - p[4]).unit().unwrap();
                let at = |k: usize| {
                    let to = drawn[k] - drawn[7];
                    (front.cross(to), front.dot(to))
                };
                let (left, right) = ([6, 7].map(at), [2, 3].map(at));
                let mean = |c: [(f64, f64); 2]| f64::midpoint(c[0].0, c[1].0);
                let gap = mean(right) - mean(left);
                let joined = beside(p[2], p[3], p[7]) < 1e-9;
                let what = format!("{step} at {grid}, {deg}: {gap} {:?}", found.doubts);
                // A step of one step of the grid is neither.
                let line = step == 0.0 || step < least && fine;
                if joined && step >= least || !joined && line {
                    assert_eq!(found.doubts.len(), 1, "wrong and not told: {what}");
                }
                assert!(found.doubts.len() <= 1, "{what}");
                let Some(d) = found.doubts.first() else {
                    continue;
                };
                assert_eq!((d.walls, d.joined), ([(0, 2), (0, 6)], joined), "{what}");
                assert!((d.gap - gap.abs()).abs() < 1e-9, "{what}");
                let by = match (joined, fine) {
                    (true, _) => least,
                    (false, true) => least.min(gap.abs()),
                    (false, false) => 0.0,
                } * gap.signum();
                let back = right.map(|(across, along)| (across - by, along));
                let strip = narrowest(&[left, back].concat());
                let most = grid * std::f64::consts::SQRT_2 * 1.001;
                assert!(strip <= most, "cannot be otherwise, {strip}: {what}");
                told[usize::from(joined)] += 1;
            }
            let now = told[0] + told[1] - before;
            assert!(often.contains(&now), "{step} at {grid}: told {now} times");
        }
        assert!(told[0] > 0 && told[1] > 0, "at {grid}: {told:?}");
    }
    assert!(straighten(&[points(&T_HOUSE)]).doubts.is_empty());
}

/// The walls of an arc are no walls of the house drawn askew by rounding: a
/// house of 20 by 10 m whose end is a half circle in 44 walls, each turned by
/// 4.09 degrees against the last, the first and the middle ones 2.05 degrees
/// (12.8 mm) off the house. Drawn to millimetres no corner of the arc
/// between two of its walls moves, and none of the house by more than the
/// lines of two walls do, `sqrt(2)` times `2 r` each.
#[test]
fn the_walls_of_an_arc_stay_as_they_are_drawn() {
    let mut house = vec![(0.0, 0.0), (20.0, 0.0)];
    for k in 1..44 {
        let (s, c) = (-90.0 + 180.0 * f64::from(k) / 44.0).to_radians().sin_cos();
        house.push((20.0 + 5.0 * c, 5.0 + 5.0 * s));
    }
    house.extend([(20.0, 10.0), (0.0, 10.0)]);
    let on_arc = 2..house.len() - 2;
    for deg in tenths() {
        let drawn = turned(&house, deg, 1e-3);
        for (k, (p, q)) in on_lines(&drawn).iter().zip(&drawn).enumerate() {
            let went = (*p - *q).len();
            let most = if on_arc.contains(&k) { 1e-12 } else { 2e-3 };
            assert!(went <= most, "{deg}: corner {k} went {went}");
        }
    }
}

/// What is on common lines is there: straightened again it stays, also
/// where a step lies near `DRAWN_EPS`.
#[test]
fn a_straightened_outline_is_not_straightened_again() {
    for grid in [1e-4, 1e-3, 5e-3, 1e-2] {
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

/// A house of 20 by 5 m with two gabled wings of 5 by 2.5 m whose eaves lie
/// 3 m under its own, turned by 19.6 degrees and rounded to a tenth of a
/// micrometre, given to the kernel as it is: its walls on one line are off
/// it by as much as the kernel takes for one point, so strips that thin are
/// cut along their own line again and again. The work stays that of a roof
/// (the unturned house takes some 30,000 steps), and what comes of it is a
/// roof or a reason with a name, never one that says the kernel failed.
#[test]
fn walls_a_hair_off_one_line_take_no_more_work_than_a_roof() {
    let eaves = [2.0, 0.0, 5.0, 0.0, 2.0, 0.0, 5.0, 0.0, 5.0, 0.0, 5.0, 0.0];
    let corners: Vec<(f64, f64)> = HIPPED_WINGS.iter().map(|&(x, y, _)| (x, y)).collect();
    let defs: Vec<(Profile, f64)> = (eaves.iter())
        .map(|&z| (if z > 0.0 { eave(40.0, z) } else { gable() }, 0.5))
        .collect();
    let rounded = turned(&corners, 19.6, 1e-7);
    let pts: Vec<(f64, f64)> = rounded.iter().map(|p| (p.x, p.y)).collect();
    STEPS.with(|s| s.set(0));
    let stop = |n: u64| {
        STEPS.with(|s| s.set(s.get() + n));
        assert!(STEPS.with(std::cell::Cell::get) < 1_000_000);
    };
    let out = tectora_roof::work::metered(stop, || build(&pts, &defs));
    assert!(
        matches!(
            out,
            Ok(_) | Err(RoofError::NotCovered(_) | RoofError::Budget)
        ),
        "{out:?}"
    );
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

/// How far the farthest corner of `got` lies from every other one otherwise
/// than in `drawn`, along the longest wall and across it, metres: 0 where `got`
/// is `drawn` turned and moved.
fn otherwise(got: &[V2], drawn: &[(f64, f64)]) -> f64 {
    let meant = points(drawn);
    let (i, j) = longest(drawn);
    let u = (got[j] - got[i]).unit().unwrap();
    let v = (meant[j] - meant[i]).unit().unwrap();
    let mut worst = 0.0;
    for a in 0..got.len() {
        for b in a + 1..got.len() {
            let (g, m) = (got[b] - got[a], meant[b] - meant[a]);
            let off = (g.dot(u) - m.dot(v)).hypot(u.cross(g) - v.cross(m));
            worst = f64::max(worst, off);
        }
    }
    worst
}

/// Asserts that the line through corners `a` and `b` of `out` runs through the
/// middle between them as they were `drawn`: a line of two corners that went to
/// no whole centimetre runs there (MODEL-026).
fn runs_at_the_mean(what: &str, out: &[V2], drawn: &[V2], (a, b): (usize, usize)) {
    let off = beside(out[a], out[b], (drawn[a] + drawn[b]) * 0.5);
    assert!(
        off < 1e-9,
        "{what}: line {a} to {b} is {off} m off its mean"
    );
}

/// Two lines that are kept apart never go to one whole centimetre (MODEL-026):
/// the two sides of a slot 2 mm wide in a house's front. One of them would have
/// to give up its place, so the drawing was typed finer and each line stays at
/// the mean of its corners. Each of those is stored within `r` of its place, so
/// the two sides are 2 mm apart to `2 r`.
#[test]
fn two_lines_kept_apart_never_go_to_one_whole_centimetre() {
    let slot = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 2.0),
        (5.002, 2.0),
        (5.002, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    for deg in tenths() {
        let drawn = turned(&slot, deg, 1e-3);
        let out = on_lines(&drawn);
        let what = format!("the slot at {deg}");
        for line in [(1, 2), (3, 4), (5, 6), (6, 7), (7, 0)] {
            runs_at_the_mean(&what, &out, &drawn, line);
        }
        let wide = beside(out[1], out[2], out[4]);
        assert!((wide - 0.002).abs() <= 2.0 * STORED, "{what}: {wide}");
    }
}

/// `ring` with a wall without length before its corner `at`: that wall is
/// number `at`, the one before it number `at - 1`.
fn with_point(ring: &[V2], at: usize) -> Vec<V2> {
    [&ring[..=at], &ring[at..]].concat()
}

/// `d` turned by `by` radians, counter-clockwise.
fn swung(d: V2, by: f64) -> V2 {
    let (s, c) = by.sin_cos();
    V2::new(d.x * c - d.y * s, d.x * s + d.y * c)
}

/// How far the frame of walls as long as `lengths`, stored to the millimetre,
/// is turned from what it was drawn along, radians: `2 r * sum l / sum l^2`
/// (MODEL-012).
fn frame_error(lengths: &[f64]) -> f64 {
    let squares: f64 = lengths.iter().map(|l| l * l).sum();
    1e-3 * std::f64::consts::SQRT_2 * lengths.iter().sum::<f64>() / squares
}

/// The directions `straighten_said` gives back for wall `at` of outline `ring`
/// of `loops`, which says `d`; nothing else says any.
fn given_back(loops: &[Vec<V2>], ring: usize, at: usize, d: V2) -> Vec<((usize, usize), V2)> {
    let mut said: Vec<Vec<Option<V2>>> = loops.iter().map(|l| vec![None; l.len()]).collect();
    said[ring][at] = Some(d);
    straighten_said(loops, &said).directions
}

const QUARTER: f64 = std::f64::consts::FRAC_PI_2;

/// A direction said by a wall without length goes back to that of its walls
/// where it lies within the error of their frame from one of its four, and not
/// from there on (MODEL-026): the T house and a rectangle.
#[test]
fn a_said_direction_is_the_frames_within_its_error_and_not_beyond() {
    let house = rect(10.0, 8.0);
    let t_lengths = [5.0, 2.5, 5.0, 5.0, 15.0, 5.0, 5.0, 2.5];
    let cases = [
        (&T_HOUSE[..], 2, frame_error(&t_lengths)),
        (&house[..], 2, frame_error(&[10.0, 8.0, 10.0, 8.0])),
    ];
    for (ring, at, error) in cases {
        for deg in [3.0, 17.0, 33.3, 65.0, 88.1] {
            let loops = [with_point(&turned(ring, deg, 1e-3), at)];
            let out = straightened(&loops).expect("rounded");
            let (i, j) = longest(ring);
            let behind = |k: usize| if k >= at { k + 1 } else { k };
            let u = (out[0][behind(j)] - out[0][behind(i)]).unit().unwrap();
            for turn in 0..4 {
                let along = swung(u, f64::from(turn) * QUARTER);
                for hand in [-1.0, 1.0] {
                    let what = format!("{} walls at {deg}, {turn}, {hand}", ring.len());
                    let within = swung(along, hand * 0.99 * error);
                    let found = given_back(&loops, 0, at, within);
                    assert_eq!(found.len(), 1, "{what}");
                    assert_eq!(found[0].0, (0, at), "{what}");
                    let off = (found[0].1 - along).len();
                    assert!(off < 1e-9, "{what}: {off} off the walls");
                    let beyond = swung(along, hand * 1.01 * error);
                    assert!(given_back(&loops, 0, at, beyond).is_empty(), "{what}");
                }
            }
            // Only a wall without length says one.
            let said = given_back(&loops, 0, at - 1, swung(u, 0.5 * error));
            assert!(said.is_empty(), "a wall with a length: {said:?}");
        }
    }
}

/// Where the wall before a wall without length is in no frame, a wall drawn at
/// an angle, its direction is that of the wall after it (MODEL-026). What is
/// said along the wall at an angle is nobody's and stays.
#[test]
fn a_said_direction_after_a_wall_at_an_angle_is_that_of_the_wall_after() {
    let house = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 5.0),
        (6.0, 8.0),
        (2.0, 8.0),
        (2.0, 6.0),
        (0.0, 6.0),
    ];
    let error = frame_error(&[10.0, 5.0, 4.0, 2.0, 2.0, 6.0]);
    for deg in [3.0, 17.0, 33.3, 65.0, 88.1] {
        let loops = [with_point(&turned(&house, deg, 1e-3), 3)];
        let out = straightened(&loops).expect("rounded").remove(0);
        let after = (out[5] - out[4]).unit().unwrap();
        let before = (out[3] - out[2]).unit().unwrap();
        assert!((after.cross(before).abs() - 0.6).abs() < 1e-3, "3, 4, 5");
        let found = given_back(&loops, 0, 3, swung(after, 0.5 * error));
        assert_eq!(found.len(), 1, "{deg}");
        assert!((found[0].1 - after).len() < 1e-9, "{deg}: {found:?}");
        let found = given_back(&loops, 0, 3, swung(before, 0.5 * error));
        assert!(found.is_empty(), "{deg}: {found:?}");
    }
}

/// Of several outlines each wall without length asks the frame of its own, by
/// its outline and its number there (MODEL-026). An outline of which nothing is
/// said, or fewer directions than it has walls, says nothing.
#[test]
fn a_said_direction_is_asked_of_its_own_outline() {
    let first = with_point(&turned(&T_HOUSE, 17.0, 1e-3), 2);
    let away = |p: &V2| *p + V2::new(40.0, 0.0);
    let second = turned(&rect(10.0, 8.0), 40.0, 1e-3);
    let second = with_point(&second.iter().map(away).collect::<Vec<_>>(), 1);
    let loops = [first, second];
    let out = straightened(&loops).expect("rounded");
    let front = |ring: usize| (out[ring][1] - out[ring][0]).unit().unwrap();
    let near = |ring: usize| Some(swung(front(ring), 5e-5));
    let mut said = vec![vec![None; 9], vec![None; 5]];
    (said[0][2], said[1][1]) = (near(0), near(1));
    let found = straighten_said(&loops, &said).directions;
    let walls: Vec<_> = found.iter().map(|f| f.0).collect();
    assert_eq!(walls, [(0, 2), (1, 1)]);
    for (ring, (_, d)) in found.iter().enumerate() {
        assert!((*d - front(ring)).len() < 1e-9, "outline {ring}: {d:?}");
    }
    // That of the other outline is no direction of this one.
    assert!(given_back(&loops, 1, 1, near(0).unwrap()).is_empty());
    assert!(given_back(&loops, 0, 2, near(1).unwrap()).is_empty());
    for few in [&said[..1], &[said[0][..3].to_vec(), Vec::new()]] {
        let found = straighten_said(&loops, few).directions;
        assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [(0, 2)]);
    }
    assert!(straighten_said(&loops, &[]).directions.is_empty());
}

/// An outline of three or four walls on whole centimetres, and one with a wall
/// at an angle, come back whole in every turn, drawn in either hand and begun
/// at any corner (MODEL-026).
#[test]
fn few_walls_and_a_wall_at_an_angle_come_back_whole() {
    let (house, odd) = (rect(10.0, 8.0), rect(11.37, 8.43));
    let triangle = [(0.0, 0.0), (6.37, 0.0), (0.0, 4.21)];
    let cut = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 5.13),
        (6.71, 8.0),
        (0.0, 8.0),
    ];
    let rings: [(&str, &[(f64, f64)]); 4] = [
        ("a rectangle", &house),
        ("a rectangle of odd centimetres", &odd),
        ("a right triangle", &triangle),
        ("a corner cut off", &cut),
    ];
    for (what, ring) in rings {
        let mirrored: Vec<_> = ring.iter().rev().map(|&(x, y)| (-x, y)).collect();
        for begun in 0..ring.len() {
            for (hand, ring) in [("as drawn", ring), ("mirrored", &mirrored)] {
                let ring = [&ring[begun..], &ring[..begun]].concat();
                comes_back_whole(&format!("{what} {hand} from {begun}"), &[&ring]);
            }
        }
    }
}

/// Walls no two of which are square to each other have no frame, on whole
/// centimetres or not: a free triangle stays as it is stored (MODEL-026).
#[test]
fn a_free_triangle_on_whole_centimetres_stays_as_drawn() {
    let triangle = [(0.0, 0.0), (9.0, 0.0), (3.1, 5.7)];
    for deg in tenths() {
        let drawn = turned(&triangle, deg, 1e-3);
        assert!(straightened(&[drawn]).is_none(), "{deg}");
    }
}

/// The points of an arc lie on no whole centimetre and stay as they are
/// stored, while the house they are part of goes to its own (MODEL-026): the T
/// house, its right end a half circle of 5 m across in 44 walls. Its other
/// seven walls are enough to say what it is drawn on (`FRAME_WALLS`).
#[test]
fn an_arc_stays_as_drawn_in_a_house_that_goes_to_its_centimetres() {
    let mut house = T_HOUSE[..4].to_vec();
    for k in 1..44 {
        let (s, c) = (-90.0 + 180.0 * f64::from(k) / 44.0).to_radians().sin_cos();
        house.push((15.0 + 2.5 * c, 5.0 + 2.5 * s));
    }
    house.extend(&T_HOUSE[4..]);
    for deg in tenths() {
        let drawn = turned(&house, deg, 1e-3);
        let out = on_lines(&drawn);
        let off = otherwise(&[&out[..4], &out[47..]].concat(), &T_HOUSE);
        assert!(off < 1e-9, "{deg}: the house is {off} m off");
        for k in 4..47 {
            assert!((out[k] - drawn[k]).len() < 1e-12, "{deg}: point {k}");
        }
    }
}

/// Of rectangles typed to the millimetre and not on whole centimetres, turned by
/// any angle about any point and stored to the millimetre, one or two in a hundred
/// have every corner within half a millimetre in x and in y of one on whole
/// centimetres and are taken for that (MODEL-026). Every other stays as it is
/// stored, and it is one that has a corner outside the square of its whole
/// centimetre.
///
/// A wall comes out 2 mm longer or shorter at the most: both the typed corner and
/// the whole one lie within half a step in x and in y of the stored one, so
/// up to a step from each other in each, and the two ends of a wall together up to
/// two steps in each, 2.8 mm; and the two lengths are whole millimetres apart.
#[test]
fn a_rectangle_typed_to_the_millimetre_goes_to_centimetres_in_one_or_two_of_a_hundred() {
    let mut rng = Rng(0x26_2026);
    let mut typed = |least: f64, span: f64| ((least + span * rng.unit()) * 1e3).round() / 1e3;
    let cm = |v: f64| (v * 100.0).round() / 100.0;
    let on_centimetres = |v: f64| (v - cm(v)).abs() < 1e-9;
    let (mut turns, mut whole, mut most) = (0, 0, 0.0);
    for _ in 0..20_000 {
        let (w, d, deg) = (typed(4.0, 16.0), typed(4.0, 16.0), typed(0.0, 360.0));
        // About a point that is no corner: a corner turned about itself is never
        // rounded.
        let about = (typed(0.0, 10.0) + 0.000_37, typed(0.0, 10.0) + 0.000_71);
        if on_centimetres(w) && on_centimetres(d) {
            continue;
        }
        turns += 1;
        let drawn = turned_about(&rect(w, d), deg, about, 1e-3);
        let what = format!("{w} by {d} at {deg} about {about:?}");
        let Some(out) = straightened(std::slice::from_ref(&drawn)) else {
            let off = stored_off(&drawn, &rect(cm(w), cm(d)));
            assert!(off > HALF_A_STEP, "{what}: {off} off whole centimetres");
            continue;
        };
        for (k, len) in [w, d, w, d].into_iter().enumerate() {
            let got = (out[0][(k + 1) % 4] - out[0][k]).len();
            assert!((got - cm(got)).abs() < 1e-9, "{what}: wall {k} {got}");
            most = f64::max(most, (got - len).abs());
        }
        whole += 1;
    }
    let share = f64::from(whole) / f64::from(turns);
    assert!((0.014..=0.02).contains(&share), "{share} on centimetres");
    assert!(most <= 2.0e-3 + 1e-9, "a wall {most} m longer or shorter");
}

/// What is drawn exactly is as it is drawn, on whatever grid: a house typed to
/// a tenth of a millimetre moves nowhere along its axes, and none turned without
/// rounding (MODEL-026).
#[test]
fn an_exact_house_on_tenths_of_a_millimetre_does_not_move() {
    let mut house = T_HOUSE;
    for k in [2, 3, 6, 7] {
        house[k].1 = 2.5004;
    }
    (house[3].0, house[4].0) = (15.1237, 15.1237);
    (house[4].1, house[5].1) = (7.4999, 7.4999);
    let rect = rect(9.9996, 8.0003);
    for ring in [&house[..], &rect] {
        assert!(straightened(&[points(ring)]).is_none());
        for deg in tenths() {
            assert!(straightened(&[turned(ring, deg, 0.0)]).is_none(), "{deg}");
        }
    }
}

/// A drawing turned and stored twice has corners up to `2 r` off, and nothing
/// gives its centimetres back but where every corner happens to lie in the
/// square of half a step round its whole centimetre (MODEL-012, Open; MODEL-026):
/// else it is put on common lines as any other, each at the mean of its corners.
/// Two turns that come to a right angle leave it along the axes, an exact
/// drawing, and are not looked at.
///
/// Of the 3,592 turns looked at 585 have every corner in the squares of x and y
/// and come back whole, 119 of them with one on the edge itself, to `EDGE`: the
/// edge counts. 3 have one outside and come back whole all the same: their walls
/// lie on a grid turned another way too, and in the squares of that one, within
/// the half diagonal that holds for every grid.
///
/// In one of the 3,592 (45 and 47.7 degrees) the two ends of the back wall lie
/// 3.8 mm apart across the house, more than storing once can bring: that wall
/// is askew and stays on its line as it is drawn, the others go onto theirs.
#[test]
fn a_drawing_turned_and_stored_twice_goes_onto_its_lines_and_no_further() {
    let lines: [&[usize]; 7] = [
        &[0, 1],
        &[1, 2],
        &[2, 3, 6, 7],
        &[3, 4],
        &[4, 5],
        &[5, 6],
        &[7, 0],
    ];
    const EDGE: f64 = 1e-9;
    let (mut in_squares, mut on_edge, mut other_grid) = (0, 0, 0);
    let (mut as_before, mut askew) = (0, 0);
    for first in [10.0, 33.3, 45.0, 71.2] {
        let once: Vec<_> = (turned(&T_HOUSE, first, 1e-3).iter())
            .map(|p| (p.x, p.y))
            .collect();
        for deg in tenths().filter(|deg| (first + deg - 90.0).abs() > 1e-6) {
            let drawn = turned(&once, deg, 1e-3);
            let out = on_lines(&drawn);
            let what = format!("{first} and {deg}");
            let (off, left) = (stored_off(&drawn, &T_HOUSE), otherwise(&out, &T_HOUSE));
            let whole = left < 1e-9;
            if off < 0.5e-3 + EDGE {
                in_squares += 1;
                on_edge += u32::from(off > 0.5e-3 - EDGE);
                assert!(whole, "{what}: {left} m off");
            } else if whole {
                other_grid += 1;
                let off = laid_on(&drawn, &T_HOUSE);
                assert!(off <= STORED, "{what}: {off} off whole centimetres");
            }
            if whole {
                continue;
            }
            as_before += 1;
            let front = (out[1] - out[0]).unit().unwrap();
            for line in lines {
                let (a, b) = (line[0], line[1]);
                let skew = {
                    let u = (out[b] - out[a]).unit().unwrap();
                    u.cross(front).abs().min(u.dot(front).abs())
                };
                if skew > 1e-9 {
                    let as_drawn =
                        beside(drawn[a], drawn[b], out[a]).max(beside(drawn[a], drawn[b], out[b]));
                    assert!(as_drawn < 1e-6, "{what}: wall {a} {as_drawn} m off");
                    let apart = front.cross(drawn[b] - drawn[a]).abs();
                    let apart = apart.min(front.dot(drawn[b] - drawn[a]).abs());
                    assert!(apart > 2.0 * STORED, "{what}: wall {a} {apart} m askew");
                    askew += 1;
                    continue;
                }
                let sum = line.iter().fold(V2::new(0.0, 0.0), |s, &k| s + drawn[k]);
                let mean = sum * (1.0 / line.len() as f64);
                for &k in &line[1..] {
                    let off = beside(out[a], out[k], mean);
                    assert!(off < 1e-9, "{what}: line {line:?} {off} m off");
                }
            }
        }
    }
    assert_eq!((in_squares, on_edge, other_grid), (585, 119, 3));
    assert!(
        as_before > 3_000 && askew <= 1,
        "{as_before}, {askew} askew"
    );
}

/// `rings` turned by `deg` one after the other, each about its own middle, and
/// stored to the millimetre, and all but the first then moved so that the point
/// `at` is one again: as buildings are turned in the editor.
fn turned_one_by_one(rings: &[&[(f64, f64)]], deg: f64, at: (f64, f64)) -> Vec<Vec<V2>> {
    let mm = |v: f64| (v * 1e3).round() / 1e3;
    let stored = |p: V2| V2::new(mm(p.x), mm(p.y));
    let at = V2::new(at.0, at.1);
    let mut first = None;
    (rings.iter())
        .map(|ring| {
            let sum = points(ring)
                .into_iter()
                .fold(V2::new(0.0, 0.0), |s, p| s + p);
            let middle = stored(sum * (1.0 / ring.len() as f64));
            let turn = |p: V2| stored(middle + swung(p - middle, deg.to_radians()));
            let by = *first.get_or_insert(turn(at)) - turn(at);
            (points(ring).into_iter())
                .map(|p| stored(turn(p) + by))
                .collect()
        })
        .collect()
}

/// `ring` moved by `by`, metres.
fn moved(ring: &[(f64, f64)], by: (f64, f64)) -> Vec<(f64, f64)> {
    ring.iter().map(|&(x, y)| (x + by.0, y + by.1)).collect()
}

/// `rings` turned together by `deg` and stored to the millimetre, number `k` of
/// them then moved by `k` times `by`, whole millimetres.
fn drifting(rings: &[&[(f64, f64)]], deg: f64, by: V2) -> Vec<Vec<V2>> {
    let each = rings.iter().enumerate();
    each.map(|(k, ring)| {
        let on = by * k as f64;
        turned(ring, deg, 1e-3)
            .into_iter()
            .map(|p| p + on)
            .collect()
    })
    .collect()
}

/// Twice as far as storing moves a corner in x and in y, one step of the grid,
/// metres: two buildings turned one after the other lie on one lattice to this
/// in each direction (MODEL-026).
const STORED_TWICE: f64 = 2.0 * HALF_A_STEP;

/// Three buildings, each a millimetre or more on from its place beside the one
/// before: in 2,004 of 2,697 drawings the third is no longer within a step in x
/// and in y of one lattice with the first, but it is with the second, and so all
/// three go onto one and lie as they were drawn (MODEL-026). The order they come
/// in says nothing.
#[test]
fn three_buildings_in_a_chain_go_onto_one_lattice() {
    let house = rect(10.0, 8.0);
    let wing = moved(&rect(4.0, 5.0), (10.0, 1.0));
    let shed = moved(&rect(3.0, 2.5), (14.0, 2.0));
    let drawn = [&house[..], &wing, &shed];
    let (mut chained, mut far) = (0, 0);
    for by in [
        V2::new(1e-3, 0.0),
        V2::new(0.0, -1e-3),
        V2::new(-1e-3, 1e-3),
    ] {
        for deg in tenths() {
            let loops = drifting(&drawn, deg, by);
            let apart = |a: usize, b: usize| {
                let both = [&loops[a][..], &loops[b]].concat();
                stored_off(&both, &[drawn[a], drawn[b]].concat())
            };
            // Two neighbours further apart are no chain.
            if apart(0, 1).max(apart(1, 2)) > STORED_TWICE - 2e-9 {
                continue;
            }
            chained += 1;
            far += u32::from(apart(0, 2) > STORED_TWICE);
            for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
                let given = order.map(|k| loops[k].clone());
                let out = straightened(&given).expect("rounded").concat();
                let off = otherwise(&out, &order.map(|k| drawn[k]).concat());
                assert!(off < 1e-9, "{deg}, {by:?}, {order:?}: {off} m off");
            }
        }
    }
    let count = format!("{chained} chains, the ends of {far} apart");
    assert!(chained == 2_697 && far > 1_900, "{count}");
}

/// The lines of the outlines `out` are where they are put when nothing says
/// what they were drawn on: each at the mean of its two corners as `drawn`.
/// Nothing moves where rounding left every wall there.
fn all_at_the_mean(what: &str, out: &[Vec<V2>], drawn: &[Vec<V2>]) {
    for (k, (to, from)) in out.iter().zip(drawn).enumerate() {
        for a in 0..to.len() {
            let line = (a, (a + 1) % to.len());
            runs_at_the_mean(&format!("{what}, building {k}"), to, from, line);
        }
    }
}

/// Three buildings no two of which have a wall line in common.
const APART: [[(f64, f64); 4]; 3] = [
    [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)],
    [(12.0, 1.0), (16.0, 1.0), (16.0, 6.0), (12.0, 6.0)],
    [(18.0, 2.0), (21.0, 2.0), (21.0, 4.5), (18.0, 4.5)],
];

/// One building that is on no whole centimetres, a wall of it typed 3.004 m,
/// leaves the others where they were: all lines stay at the means of their
/// corners (MODEL-026). Without it the two others go to their centimetres.
#[test]
fn a_building_on_no_whole_centimetres_leaves_the_others_as_they_were() {
    let [house, wing, mut shed] = APART;
    (shed[1].0, shed[2].0) = (21.004, 21.004);
    for deg in tenths() {
        for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
            let rings = order.map(|k| [&house[..], &wing, &shed][k]);
            let loops = turned_one_by_one(&rings, deg, (10.0, 1.0));
            let out = straightened(&loops).unwrap_or_else(|| loops.clone());
            all_at_the_mean(&format!("{deg}, {order:?}"), &out, &loops);
        }
        let loops = turned_one_by_one(&[&house, &wing], deg, (10.0, 1.0));
        let out = straightened(&loops).expect("rounded").concat();
        let off = otherwise(&out, &[house, wing].concat());
        assert!(off < 1e-9, "{deg}: the two alone {off} m off");
    }
}

/// Two buildings, each on whole centimetres, one of them moved from its place
/// beside the other so far that no turn and move has the corners of both within
/// a step in x and in y (3 mm and more in one of them: half the way for each
/// building, and what storing left): they stay as far apart as they are drawn and
/// go to no centimetre (MODEL-026).
#[test]
fn two_centimetre_buildings_too_far_off_each_other_stay_apart() {
    let [house, wing, _] = APART;
    let both = [house, wing].concat();
    for by in [
        V2::new(4e-3, 0.0),
        V2::new(0.0, -4e-3),
        V2::new(3e-3, 3e-3),
        V2::new(-5e-3, 0.0),
    ] {
        for deg in tenths() {
            let loops = drifting(&[&house, &wing], deg, by);
            let what = format!("{deg}, {by:?}");
            let off = stored_off(&loops.concat(), &both);
            assert!(off > STORED_TWICE, "{what}: {off}");
            let out = straightened(&loops).unwrap_or_else(|| loops.clone());
            all_at_the_mean(&what, &out, &loops);
        }
    }
}

/// How much farther than `typed` each corner of the second building lies from
/// each of the first in `out`, along the first wall or across it, at the most.
fn between_the_two(out: &[Vec<V2>], typed: [&[(f64, f64)]; 2]) -> f64 {
    let u = (out[0][1] - out[0][0]).unit().unwrap();
    let mut most = 0.0;
    for (a, p) in out[0].iter().zip(points(typed[0])) {
        for (b, q) in out[1].iter().zip(points(typed[1])) {
            let (got, meant) = (*b - *a, q - p);
            let (along, across) = (got.dot(u) - meant.x, u.cross(got) - meant.y);
            most = f64::max(most, along.abs().max(across.abs()));
        }
    }
    most
}

/// A house and a wing at its wall, every length typed to the millimetre, turned
/// one after the other by any angle: they are taken for two on whole centimetres
/// by chance in about three of ten thousand (MODEL-026: 8 to 13 of 40,000; 4 of
/// these 20,000), less often than one house alone. No corner goes farther than
/// 1.7 mm from where it was stored (0.95 mm here), and no distance between the two
/// is more than 2.0 mm other than typed here.
#[test]
fn a_pair_typed_to_the_millimetre_goes_to_centimetres_in_one_of_a_thousand() {
    let mut rng = Rng(0x1229_2026);
    let mut typed = |least: f64, span: f64| ((least + span * rng.unit()) * 1e3).round() / 1e3;
    let (mut whole, mut went, mut between) = (0, 0.0, 0.0);
    for _ in 0..20_000 {
        let (w, d, deg) = (typed(6.0, 10.0), typed(6.0, 6.0), typed(0.0, 360.0));
        let (y, deep, wide) = (typed(0.5, 2.0), typed(2.0, 4.0), typed(2.0, 3.0));
        let house = rect(w, d);
        let wing = moved(&rect(deep, wide), (w, y));
        let loops = turned_one_by_one(&[&house, &wing], deg, (w, y));
        let Some(out) = straightened(&loops) else {
            continue;
        };
        let u = (out[0][1] - out[0][0]).unit().unwrap();
        let on = |v: f64| (v - (v * 100.0).round() / 100.0).abs() < 1e-8;
        let from = out[0][0];
        if !(out.iter().flatten()).all(|p| on((*p - from).dot(u)) && on(u.cross(*p - from))) {
            continue;
        }
        whole += 1;
        for (p, q) in out.iter().flatten().zip(loops.iter().flatten()) {
            went = f64::max(went, (*p - *q).len());
        }
        between = f64::max(between, between_the_two(&out, [&house, &wing]));
    }
    assert!((1..=40).contains(&whole), "{whole} of 20,000");
    assert!(went <= 1.9e-3, "a corner went {went} m");
    assert!(between <= 3.0e-3 + 1e-9, "{between} m between the two");
}

/// A U house of 12 by 9 m.
const U_HOUSE: [(f64, f64); 8] = [
    (0.0, 0.0),
    (12.0, 0.0),
    (12.0, 9.0),
    (8.5, 9.0),
    (8.5, 4.0),
    (3.5, 4.0),
    (3.5, 9.0),
    (0.0, 9.0),
];

/// `ring` turned by `deg` about `centre` and stored to `grid`.
fn turned_about(ring: &[(f64, f64)], deg: f64, centre: (f64, f64), grid: f64) -> Vec<V2> {
    let (s, c) = deg.to_radians().sin_cos();
    let on = |v: f64| (v / grid).round() * grid;
    (ring.iter())
        .map(|&(x, y)| (x - centre.0, y - centre.1))
        .map(|(x, y)| V2::new(on(x * c - y * s + centre.0), on(x * s + y * c + centre.1)))
        .collect()
}

/// The U house turned by 0.0027 degrees and stored to the millimetre: its wall
/// of 9 m, stored 9 m long to a nanometre, is 9 m long (MODEL-026). Read as
/// drawn along the axes with one wall a step aside it came out 8.999 m.
#[test]
fn a_wall_of_nine_metres_turned_by_a_hair_is_nine_metres_long() {
    let drawn = turned_about(&U_HOUSE, 0.0027, (1.234, 0.777), 1e-3);
    let out = on_lines(&drawn);
    let wall = |p: &[V2]| (p[2] - p[1]).len();
    assert!((wall(&drawn) - 9.0).abs() < 1e-7, "stored {}", wall(&drawn));
    let got = wall(&out);
    assert!((got - 9.0).abs() < 1e-9, "{got} m for 9 m");
}

/// A drawing on whole centimetres turned by a hair, up to 0.2 degrees to either
/// side of an axis or of 45 degrees, and stored once is given back whole like in
/// any other turn (MODEL-012, MODEL-026). Where every corner is rounded back to
/// its place the stored drawing is the drawn one, along the axes, and nothing of
/// it moves.
#[test]
fn a_drawing_turned_by_a_hair_comes_back_whole() {
    let house = rect(10.0, 8.0);
    let ell = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 5.0),
        (4.0, 5.0),
        (4.0, 8.0),
        (0.0, 8.0),
    ];
    let shapes: [(&str, &[(f64, f64)]); 5] = [
        ("a rectangle", &house),
        ("a square of 2 m", &rect(2.0, 2.0)),
        ("an L", &ell),
        ("the T house", &T_HOUSE),
        ("a U", &U_HOUSE),
    ];
    let turns = [
        (0.0, (0.0, 0.0)),
        (0.0, (5.0, 4.0)),
        (0.0, (3.3, -1.7)),
        (45.0, (0.0, 0.0)),
        (90.0, (1.234, 0.777)),
        (180.0, (1.234, 0.777)),
        (270.0, (1.234, 0.777)),
    ];
    let (mut wrong, mut unturned) = (Vec::new(), 0);
    for (what, ring) in shapes {
        for (axis, centre) in turns {
            for grid in [1e-3, 1e-4] {
                for hair in (-2000..=2000).map(|k| f64::from(k) * 1e-4) {
                    let drawn = turned_about(ring, axis + hair, centre, grid);
                    let out = straightened(std::slice::from_ref(&drawn));
                    if otherwise(&drawn, ring) < 1e-9 {
                        unturned += 1;
                        assert!(out.is_none(), "{what} at {axis} and {hair} moved");
                        continue;
                    }
                    let Some(out) = out else {
                        // An exact drawing of its own (below).
                        let off = otherwise(&drawn, ring);
                        if off > EXACT_AS_STORED {
                            wrong.push(format!(
                                "{what} at {axis} and {hair:.4}: {off:.6} as stored"
                            ));
                        }
                        continue;
                    };
                    let off = otherwise(&out[0], ring);
                    if off > 1e-9 {
                        wrong.push(format!("{what} at {axis} and {hair:.4}: {off:.6} m off"));
                    }
                }
            }
        }
    }
    assert!(unturned > 1_000, "{unturned} as drawn");
    let first = wrong[..wrong.len().min(6)].join("\n");
    assert!(
        wrong.is_empty(),
        "{} drawings not whole:\n{first}",
        wrong.len()
    );
}

/// How far a corner of a drawing whose walls are exactly square as stored, and
/// whole steps of its grid long to a micrometre (`SURFACE_EPS`) along each of its
/// two directions, lies off its place at the most, metres.
const EXACT_AS_STORED: f64 = std::f64::consts::SQRT_2 * 1e-6;

/// Rounding leaves a square turned and stored exactly square now and then, and a
/// rectangle in fewer turns: an exact drawing, which stays as it is stored
/// (MODEL-026). Its walls are within a micrometre of what was drawn, no more: a
/// pyramid of 8 m sides turned by atan(1 / 10) and stored to a tenth of a
/// millimetre has them half a micrometre short. In every other turn it comes
/// back whole.
#[test]
fn a_square_stored_exactly_square_stays_within_a_micrometre() {
    let tenth = (0.1_f64).atan().to_degrees();
    for (w, d) in [(10.0, 10.0), (8.0, 8.0), (12.0, 8.0)] {
        let ring = rect(w, d);
        for grid in [1e-3, 5e-4, 1e-4] {
            let mut exact = 0;
            let turns = (1..9_000).map(|k| f64::from(k) * 1e-2);
            for deg in turns.chain([tenth]) {
                let drawn = turned(&ring, deg, grid);
                let what = format!("{w} by {d} at {grid}, {deg}");
                match straightened(std::slice::from_ref(&drawn)) {
                    Some(out) => {
                        let off = otherwise(&out[0], &ring);
                        assert!(off < 1e-9, "{what}: {off} m off");
                    }
                    None => {
                        let off = otherwise(&drawn, &ring);
                        assert!(off <= EXACT_AS_STORED, "{what}: {off} m off");
                        exact += 1;
                    }
                }
            }
            assert!(
                exact > 0 && exact < 300,
                "{w} by {d} at {grid}: {exact} exact"
            );
        }
    }
    let pyramid = turned(&rect(8.0, 8.0), tenth, 1e-4);
    assert!(straightened(std::slice::from_ref(&pyramid)).is_none());
    let side = (pyramid[1] - pyramid[0]).len();
    assert!((side - 7.999_999_5).abs() < 1e-8, "{side} m");
}

/// A notch in the back wall of a house of 12 by 8 m whose tip lies `off` before
/// the front wall (beyond it below 0) and on no whole centimetre, in every
/// degree stored to the millimetre. Where the stored tip is within 1.5 mm
/// (`MM_ALIGNED`) of the line of the front wall it is on that line, as far along
/// it as stored; else it stays as it is stored (MODEL-026). Along the axes the
/// house is an exact drawing, and the tip stays where it is drawn there.
#[test]
fn a_notch_tip_within_a_millimetre_and_a_half_of_a_wall_goes_onto_it() {
    let (mut on, mut stays) = (0, 0);
    for off in [
        0.0, 0.0008, -0.0008, 0.0015, -0.0015, 0.0025, -0.0025, 0.004,
    ] {
        let house = [
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 8.0),
            (8.0, 8.0),
            (6.004, off),
            (4.0, 8.0),
            (0.0, 8.0),
        ];
        for deg in 0..360 {
            let drawn = turned(&house, f64::from(deg), 1e-3);
            let out = on_lines(&drawn);
            let what = format!("{off} m before the wall, {deg} deg");
            let u = (out[1] - out[0]).unit().unwrap();
            let far = u.cross(drawn[4] - out[0]).abs();
            assert!((far - 0.0015).abs() > 1e-9, "{what}: on the limit");
            let went = out[4] - drawn[4];
            if far < 0.0015 && deg % 90 != 0 {
                on += 1;
                let left = u.cross(out[4] - out[0]).abs();
                assert!(left < 1e-9, "{what}: {left} m off the wall");
                assert!(went.dot(u).abs() < 1e-9, "{what}: moved along it");
            } else {
                stays += 1;
                assert!(went.len() < 1e-9, "{what}: moved {} m", went.len());
            }
            if off.abs() >= 0.0025 {
                assert!(far > 0.0015, "{what}: {far}");
            } else if off == 0.0 {
                assert!(far < 0.0015, "{what}: {far}");
            }
        }
    }
    assert!(on > 1_000 && stays > 1_000, "{on} on the wall, {stays} not");
}

/// A house on whole centimetres, drawn along the axes with one corner 1 mm
/// aside in x, in y or in both, is on the edge of the squares, which counts: it
/// is taken for a turned one, and the millimetre goes (MODEL-026, MODEL-027). No
/// wall changes by more than 1.0 mm (one whose end is also a millimetre aside
/// across it is up to 0.2 µm longer than that) and no corner moves by more than
/// 1.4 mm. Two millimetres aside are too far, and the corner is not brought back.
#[test]
fn a_centimetre_house_with_a_corner_a_millimetre_aside_is_taken_for_a_turned_one() {
    const ASIDE: [(f64, f64); 10] = [
        (1e-3, 0.0),
        (-1e-3, 0.0),
        (0.0, 1e-3),
        (0.0, -1e-3),
        (1e-3, 1e-3),
        (1e-3, -1e-3),
        (-1e-3, 1e-3),
        (-1e-3, -1e-3),
        (2e-3, 0.0),
        (-2e-3, 0.0),
    ];
    let l_house = [
        (0.0, 0.0),
        (11.0, 0.0),
        (11.0, 5.0),
        (6.0, 5.0),
        (6.0, 9.0),
        (0.0, 9.0),
    ];
    let rect = rect(12.34, 7.89);
    for ring in [&rect[..], &l_house, &T_HOUSE, &U_HOUSE] {
        for k in 0..ring.len() {
            for (x, y) in ASIDE {
                let mut typed = ring.to_vec();
                typed[k].0 += x;
                typed[k].1 += y;
                let what = format!("{} walls, corner {k} {x}, {y} aside", ring.len());
                let drawn = points(&typed);
                let out = on_lines(&drawn);
                let left = otherwise(&out, ring);
                if x.abs() > 0.0015 {
                    assert!(left > 1e-4, "{what}: {left} m from whole");
                    continue;
                }
                assert!(left < 1e-9, "{what}: {left} m off");
                for (i, (o, d)) in out.iter().zip(&drawn).enumerate() {
                    let next = (i + 1) % ring.len();
                    let longer = (out[next] - *o).len() - (drawn[next] - *d).len();
                    assert!(longer.abs() <= 1.0e-3 + 1e-6, "{what}: wall {i} {longer}");
                    let went = (*o - *d).len();
                    assert!(went <= 1.4e-3, "{what}: corner {i} went {went} m");
                }
            }
        }
    }
}

/// The rectangle 14.608 by 6.540 m turned by 229.136158 degrees and stored to the
/// millimetre lies in the squares of one of 14.61 by 6.54 m and is taken for that,
/// 2 mm longer than typed: as far as it can be (MODEL-026).
#[test]
fn a_typed_wall_comes_out_two_millimetres_longer_at_the_most() {
    let drawn = [
        (4.689, 3.131),
        (-4.869, -7.917),
        (0.077, -12.196),
        (9.635, -1.148),
    ];
    let whole = rect(14.61, 6.54);
    assert!(stored_off(&points(&drawn), &whole) < HALF_A_STEP);
    let off = otherwise(&on_lines(&points(&drawn)), &whole);
    assert!(off < 1e-9, "{off} m off");
}

/// `pts` turned on by the angle of a 3-4-5 triangle, which leaves their digits
/// all but exact: the turn of what lies on a grid that lies on a finer one again.
fn turned_345(pts: &[V2]) -> Vec<V2> {
    let turn = |p: &V2| V2::new(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
    pts.iter().map(turn).collect()
}

/// A drawing on whole centimetres, turned and stored to the millimetre and then
/// turned on by the exact angle of 3-4-5, has the same walls as without that: the
/// squares lie along the grid it was stored to (MODEL-012, MODEL-026). The first
/// is 6.85 by 7.70 m.
#[test]
fn a_stored_drawing_turned_on_by_a_3_4_5_angle_has_the_same_walls() {
    let first = [
        (-3.458, 5.22),
        (-0.329, -0.873),
        (6.521, 2.644),
        (3.392, 8.738),
    ];
    let mut cases = vec![(rect(6.85, 7.70).to_vec(), points(&first))];
    let mut rng = Rng(0x345_2026);
    let mut cm = |least: f64, span: f64| ((least + span * rng.unit()) * 1e2).round() / 1e2;
    for _ in 0..500 {
        let (w, d, a, b) = (cm(6.0, 8.0), cm(6.0, 8.0), cm(2.0, 3.0), cm(2.0, 3.0));
        let l_house = [(0.0, 0.0), (w, 0.0), (w, a), (b, a), (b, d), (0.0, d)];
        for ring in [&rect(w, d)[..], &l_house] {
            let about = (cm(0.0, 10.0) + 0.00037, cm(0.0, 10.0) + 0.00071);
            let drawn = turned_about(ring, cm(0.0, 360.0), about, 1e-3);
            cases.push((ring.to_vec(), drawn));
        }
    }
    let mut wrong = Vec::new();
    for (ring, drawn) in &cases {
        let stored = otherwise(&on_lines(drawn), ring);
        assert!(stored < 1e-9, "{ring:?} as stored: {stored} m off");
        let off = otherwise(&on_lines(&turned_345(drawn)), ring);
        if off > 1e-9 {
            wrong.push(format!("{ring:?}: {off} m off"));
        }
    }
    let first = wrong[..wrong.len().min(3)].join("\n");
    let count = format!("{} of {} differ", wrong.len(), cases.len());
    assert!(wrong.is_empty(), "{count}:\n{first}");
}

/// Rectangles on whole centimetres, turned about any point and stored to 0.2 mm,
/// come back whole: the step along the grid is 0.2 mm, though the grid of the list
/// that holds them is that of 0.1 mm, whose squares are half as large (MODEL-026).
#[test]
fn a_centimetre_drawing_stored_to_a_fifth_of_a_millimetre_comes_back_whole() {
    let mut rng = Rng(0x2_2026);
    let mut on =
        |least: f64, span: f64, per: f64| ((least + span * rng.unit()) * per).round() / per;
    let mut finer = 0;
    for _ in 0..4_000 {
        let ring = rect(on(3.0, 12.0, 1e2), on(3.0, 12.0, 1e2));
        let about = (on(0.0, 10.0, 1e5), on(0.0, 10.0, 1e5));
        let deg = on(0.0, 360.0, 1e3);
        let drawn = turned_about(&ring, deg, about, 2e-4);
        finer += u32::from(stored_off(&drawn, &ring) > 0.5e-4 + 1e-9);
        let off = otherwise(&on_lines(&drawn), &ring);
        assert!(off < 1e-9, "{ring:?} at {deg} about {about:?}: {off} m off");
    }
    // The squares of half a step of 0.1 mm would hold only the others.
    assert!(finer > 2_000, "{finer} of 4,000");
}

/// A drawing with corners on micrometres lies on no grid of the list, however
/// large it is, and half a diagonal of a millimetre along its walls holds then: a
/// rectangle within 0.45 mm in x and in y of one on whole centimetres is taken for
/// that (MODEL-026). The first, 18.53 by 7.96 m, lies within 0.157 mm.
#[test]
fn a_rectangle_on_no_grid_goes_to_its_centimetres_whatever_its_size() {
    let first = [
        (1.278003, -0.247993),
        (19.355963, 3.820987),
        (17.608003, 11.587017),
        (-0.469957, 7.518007),
    ];
    let near = stored_off(&points(&first), &rect(18.53, 7.96));
    assert!(near < 0.158e-3, "{near}");
    let mut wrong = Vec::new();
    let off = otherwise(&on_lines(&points(&first)), &rect(18.53, 7.96));
    if off > 1e-9 {
        wrong.push(format!("18.53 by 7.96 m: {off} m off"));
    }
    let mut rng = Rng(0x45_2026);
    for (least, most) in [(2.0, 5.0), (5.0, 12.0), (12.0, 25.0), (25.0, 60.0)] {
        let (mut close, mut stays) = (0, 0);
        while close < 100 {
            let mut on =
                |least: f64, span: f64, per: f64| ((least + span * rng.unit()) * per).round() / per;
            // Typed a millimetre off whole centimetres at the most, so that many
            // are close.
            let (w, d) = (on(least, most - least, 1e2), on(least, most - least, 1e2));
            let typed = rect(w + on(-1e-3, 2e-3, 1e3), d + on(-1e-3, 2e-3, 1e3));
            let about = (on(0.0, 10.0, 1e5), on(0.0, 10.0, 1e5));
            let mut drawn = turned_about(&typed, on(0.0, 360.0, 1e3), about, 1e-3);
            for p in &mut drawn {
                *p = *p + V2::new(on(-4e-5, 8e-5, 1e6), on(-4e-5, 8e-5, 1e6));
            }
            if stored_off(&drawn, &rect(w, d)) > 0.45e-3 {
                continue;
            }
            close += 1;
            stays += u32::from(otherwise(&on_lines(&drawn), &rect(w, d)) > 1e-9);
        }
        if stays > 0 {
            wrong.push(format!("{least} to {most} m: {stays} of {close} stay"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

/// Outlines two centimetres small, corners upon each other, whose lines have
/// corners spread by exactly what a line may reach over: the last digit of that does
/// not stop the kernel (INP-004, MODEL-026).
#[test]
fn corners_spread_by_just_what_a_line_reaches_do_not_stop_the_kernel() {
    let outlines: [&[&[(f64, f64)]]; 5] = [
        &[&[
            (0.0, 0.02),
            (-0.02, 0.0),
            (0.0, 0.0),
            (-0.01, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
        ]],
        &[&[
            (0.02, 0.01),
            (0.02, 0.0),
            (0.02, 0.0),
            (0.02, 0.0),
            (0.02, 0.02),
            (0.0, 0.0),
            (0.01, 0.0),
        ]],
        &[
            &[
                (0.0, 0.01),
                (0.0, 0.01),
                (-0.01, 0.01),
                (-0.01, 0.01),
                (-0.01, 0.01),
            ],
            &[(0.0, 0.02), (0.0, 0.02), (0.0, 0.0), (-0.02, 0.0)],
            &[
                (-0.02, 0.01),
                (-0.02, 0.01),
                (-0.02, 0.0),
                (-0.02, 0.0),
                (-0.02, 0.0),
            ],
        ],
        &[
            &[
                (0.02, 0.01),
                (0.01, 0.0),
                (0.0, 0.0),
                (0.02, 0.0),
                (0.01, 0.0),
            ],
            &[(0.02, 0.0), (0.0, 0.02), (0.01, 0.0), (0.01, 0.02)],
        ],
        &[&[
            (-0.02, 0.0),
            (-0.02, 0.0),
            (-0.02, 0.02),
            (-0.01, 0.02),
            (-0.02, 0.02),
            (-0.02, 0.02),
            (-0.02, 0.02),
            (0.0, 0.02),
        ]],
    ];
    for loops in outlines {
        let loops: Vec<_> = loops.iter().map(|ring| points(ring)).collect();
        let s = straighten(&loops);
        for (to, from) in s.outlines.iter().flatten().zip(&loops) {
            assert_eq!(to.len(), from.len());
            for (p, q) in to.iter().zip(from) {
                let went = (*p - *q).len();
                assert!(went <= 0.01 + 1e-9, "{q:?} went {went} m");
            }
        }
    }
}
