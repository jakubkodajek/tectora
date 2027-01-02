//! A corner in line but for the rounding of a drawing stored to the
//! millimetre is a joint in a straight wall, also where no frame says so
//! (MODEL-026, joints). What is expected follows from the rounding: it moves
//! each of three corners by at most `r = 0.5 mm * sqrt(2)`, so the middle one
//! comes to lie at most `2 r` beside the line through the others.

mod common;

use common::*;
use tectora_roof::{V2, straightened};

/// An outline, its joints and the two ends of the wall they lie in.
type Case<'a> = (&'a [(f64, f64)], &'a [usize], [usize; 2]);

const TWO_R: f64 = 1e-3 * std::f64::consts::SQRT_2;

/// No two walls square to each other; corner 2 on the line from 1 to 3.
const FREE: [(f64, f64); 6] = [
    (0.0, 0.0),
    (9.0, 0.0),
    (10.0, 2.5),
    (11.0, 5.0),
    (4.0, 9.0),
    (-1.0, 6.0),
];

/// `pts` turned by `deg` about the origin and stored to the millimetre.
fn stored(pts: &[(f64, f64)], deg: f64) -> Vec<V2> {
    let (s, c) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    pts.iter()
        .map(|&(x, y)| V2::new(mm(x * c - y * s), mm(x * s + y * c)))
        .collect()
}

fn points(pts: &[(f64, f64)]) -> Vec<V2> {
    pts.iter().map(|&(x, y)| V2::new(x, y)).collect()
}

/// How far `p` lies beside the line through `a` and `b`.
fn beside(a: V2, b: V2, p: V2) -> f64 {
    let along = b - a;
    (along.cross(p - a) / along.len()).abs()
}

/// `rings` as the kernel takes them.
fn taken(rings: &[Vec<V2>]) -> Vec<Vec<V2>> {
    straightened(rings).unwrap_or_else(|| rings.to_vec())
}

/// The points `joints` of `out` are on the line through `ends`, no farther from
/// where they were `drawn` than rounding, and all others where they were, but
/// for the ends of a wall that has come to run along the axes: that one has a
/// frame, and its ends share the line.
fn is_straight(what: &str, out: &[V2], drawn: &[V2], joints: &[usize], ends: [usize; 2]) {
    for k in 0..drawn.len() {
        let went = (out[k] - drawn[k]).len();
        let framed = |v: f64| v.abs() <= 2.0 * TWO_R;
        let whole = drawn[ends[1]] - drawn[ends[0]];
        let most = match (joints.contains(&k), ends.contains(&k)) {
            (true, _) => TWO_R + 1e-9,
            (_, true) if framed(whole.x) || framed(whole.y) => TWO_R + 1e-9,
            // Two walls exactly on one line are put on it to a micrometre.
            (_, true) => 1e-6,
            _ => 1e-12,
        };
        assert!(went <= most, "{what}: point {k} went {went}");
    }
    for &k in joints {
        let off = beside(out[ends[0]], out[ends[1]], out[k]);
        assert!(off < 1e-12, "{what}: joint {k} is {off} off");
    }
}

/// In every tenth of a degree the joint goes back onto its wall and nothing
/// else moves; done once it is done.
#[test]
fn a_joint_goes_back_onto_its_wall_where_no_frame_says_so() {
    let two = [
        (0.0, 0.0),
        (3.0, 0.5),
        (6.0, 1.0),
        (12.0, 2.0),
        (10.0, 9.0),
        (1.0, 7.0),
    ];
    let cases: [Case; 2] = [(&FREE, &[2], [1, 3]), (&two, &[1, 2], [0, 3])];
    for (pts, joints, ends) in cases {
        for k in 0..3600 {
            let deg = f64::from(k) / 10.0;
            let drawn = stored(pts, deg);
            let out = taken(std::slice::from_ref(&drawn)).remove(0);
            is_straight(&format!("{deg}"), &out, &drawn, joints, ends);
            assert!(straightened(&[out]).is_none(), "{deg}: twice");
        }
    }
}

/// The joint is one up to `2 r` beside the line, that included, and a corner
/// beyond it; 2 mm, 5 mm and 1 cm are corners. All corners are stored to the
/// millimetre, so on a wall at 45 degrees a step in x and one back in y is
/// `2 r`, and the next farther place is one and a half times that. A wall no
/// longer than `2 r` says no direction.
#[test]
fn a_corner_farther_off_than_rounding_puts_a_joint_stays() {
    // Corner 1 on the wall from 0 to 2, at 45 degrees and along the axis.
    let slanted = [(0.0, 0.0), (4.0, 4.0), (9.0, 9.0), (3.1, 12.2), (-2.3, 7.6)];
    let level = [(0.0, 0.0), (4.0, 0.0), (9.0, 0.0), (11.1, 5.2), (3.3, 7.6)];
    let aside = |of: &[(f64, f64)], x: f64, y: f64| {
        let mut p = points(of);
        p[1] = p[1] + V2::new(x * 1e-3, y * 1e-3);
        p
    };
    for side in [1.0, -1.0] {
        for (of, x, y) in [
            (&slanted, 1.0, -1.0),
            (&slanted, 0.0, 1.0),
            (&slanted, 5.0, 4.0),
            (&level, 0.0, 1.0),
        ] {
            let drawn = aside(of, side * x, side * y);
            let out = taken(std::slice::from_ref(&drawn)).remove(0);
            is_straight(&format!("{x}, {y}, {side}"), &out, &drawn, &[1], [0, 2]);
        }
        for (of, x, y) in [
            (&slanted, 2.0, -1.0),
            (&slanted, 4.0, -4.0),
            (&level, 0.0, 2.0),
            (&level, 0.0, 5.0),
            (&level, 0.0, 10.0),
        ] {
            let drawn = aside(of, side * x, side * y);
            assert!(straightened(&[drawn]).is_none(), "{x}, {y}, {side}");
        }
    }
    let mut short = points(&slanted);
    short[1] = V2::new(0.001, 0.0);
    assert!(straightened(&[short]).is_none(), "a wall of a millimetre");
}

/// Of corners each in line with its neighbours, but not all with one line, those
/// stay that make the bow: every point left out is as near what is left as a
/// joint is, so the bow keeps its shape. A ring that is nothing else stays as it
/// is drawn, and so does an outline that would be left without a plan.
#[test]
fn a_bow_keeps_its_shape_and_a_ring_and_a_sliver_stay() {
    // 1 mm beside the line of its neighbours each, 25 mm in the middle.
    let mut bow = vec![V2::new(0.0, 0.0)];
    bow.extend((1..10).map(|k| {
        let x = f64::from(k);
        V2::new(x, -0.001 * x * (10.0 - x))
    }));
    bow.extend(points(&[(10.0, 0.0), (11.3, 6.1), (4.0, 9.7)]));
    let out = taken(std::slice::from_ref(&bow)).remove(0);
    for (k, (p, q)) in out.iter().zip(&bow).enumerate() {
        assert!((*p - *q).len() <= TWO_R + 1e-9, "{k}");
    }
    let ring: Vec<V2> = (0..720)
        .map(|k| {
            let (s, c) = (f64::from(k) / 2.0).to_radians().sin_cos();
            V2::new(20.0 * c, 20.0 * s)
        })
        .collect();
    assert!(straightened(&[ring]).is_none());
    let thin = points(&[(0.0, 0.0), (5.0, 1.4995), (10.0, 3.0), (5.0, 1.5005)]);
    assert!(straightened(&[thin]).is_none());
}

/// A wall at an angle to a house that has its frame has its joints, too, typed
/// off the whole centimetres here, between its ends where these have gone.
#[test]
fn a_joint_in_a_wall_at_an_angle_to_the_frame_is_one() {
    let house = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 3.0),
        (15.0, 3.0),
        (15.0, 6.0),
        (14.1234, 6.5844),
        (12.0011, 7.9992666),
        (9.0, 10.0),
        (0.0, 10.0),
    ];
    for k in 0..3600 {
        let deg = f64::from(k) / 10.0;
        let out = taken(&[stored(&house, deg)]).remove(0);
        for joint in [5, 6] {
            let off = beside(out[4], out[7], out[joint]);
            assert!(off < 1e-9, "{deg}: joint {joint} is {off} off");
        }
    }
}

/// The points stored at a joint (a wall without length, the corner of the house
/// beside it) go with it.
#[test]
fn what_is_drawn_at_a_joint_goes_with_it() {
    let mut with_point = FREE.to_vec();
    with_point.insert(3, FREE[2]);
    let beside_it = [(10.0, 2.5), (15.0, 1.0), (17.0, 6.0), (11.0, 5.0)];
    for k in 0..3600 {
        let deg = f64::from(k) / 10.0;
        let drawn = stored(&with_point, deg);
        let out = taken(std::slice::from_ref(&drawn)).remove(0);
        is_straight(&format!("{deg}"), &out, &drawn, &[2, 3], [1, 4]);
        assert_eq!(out[2], out[3], "{deg}");
        let drawn = [stored(&FREE, deg), stored(&beside_it, deg)];
        let out = taken(&drawn);
        is_straight(&format!("{deg}"), &out[0], &drawn[0], &[2], [1, 3]);
        assert_eq!(out[0][2], out[1][0], "{deg}");
        assert_eq!(out[0][3], out[1][3], "{deg}");
    }
}

/// Free outlines of 3 to 9 corners with a joint in one wall, wherever along it,
/// turned by any angle: a roof with the hips all round is that of the same
/// corners without the joint.
#[test]
fn a_free_outline_with_a_joint_has_the_roof_it_has_without() {
    let mut rng = Rng(26);
    let mut bad = Vec::new();
    for case in 0..2000 {
        let cm = |v: f64| (v * 100.0).round() / 100.0;
        let mut pts: Vec<(f64, f64)> = (star(&mut rng).iter())
            .map(|&(x, y)| (cm(x), cm(y)))
            .collect();
        let n = pts.len();
        let i = (rng.next() % n as u64) as usize;
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        // On the line but for its last digits; no nearer an end than 20 cm.
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let t = (0.2 + rng.unit() * (len - 0.4)) / len;
        if len < 0.5 {
            continue;
        }
        pts.insert(i + 1, (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
        let deg = 360.0 * rng.unit();
        let with = taken(&[stored(&pts, deg)]).remove(0);
        let mut plain = with.clone();
        plain.remove(i + 1);
        let built = |ring: &[V2]| {
            let ring: Vec<(f64, f64)> = ring.iter().map(|p| (p.x, p.y)).collect();
            let defs = vec![(eave(40.0, 3.0), 0.0); ring.len()];
            build(&ring, &defs).map(|r| {
                let lines: f64 = r.lines.iter().map(tectora_roof::Line::length).sum();
                let area: f64 = r.faces.iter().map(|f| f.area).sum();
                (lines, area)
            })
        };
        match (built(&with), built(&plain)) {
            (Ok(w), Ok(p)) => {
                if (w.0 - p.0).abs() > 1e-5 || (w.1 - p.1).abs() > 1e-5 {
                    bad.push(format!("{case}, {deg} deg: {w:?} for {p:?}: {pts:?}"));
                }
            }
            (Err(_), Err(_)) => {}
            other => bad.push(format!("{case}, {deg} deg: {other:?}: {pts:?}")),
        }
    }
    assert!(
        bad.is_empty(),
        "{}:\n{}",
        bad.len(),
        bad[..bad.len().min(5)].join("\n")
    );
}

/// However finely the corners are stored, the walls on the two sides of a joint
/// are parallel to what the kernel asks of two directions (`PARALLEL_EPS`): a
/// nanometre across a wall of 0.4 m is not. Nothing else moves for it, and done
/// once it is done.
#[test]
fn the_walls_beside_a_joint_are_parallel_however_finely_it_is_stored() {
    let front = [(0.0, 0.0), (4.0, 0.0), (4.4, 0.0), (9.0, 0.0)];
    let square = [(9.0, 6.0), (0.0, 6.0)];
    let free = [(10.1, 6.2), (-0.7, 7.0)];
    let mut bad = Vec::new();
    for (name, back) in [("square", square), ("free", free)] {
        let outline = [&front[..], &back[..]].concat();
        for decimals in [3, 6, 9, 12] {
            let most = 10f64.powi(-decimals) * std::f64::consts::SQRT_2 + 1e-9;
            for deg in 1..90 {
                let (s, c) = f64::from(deg).to_radians().sin_cos();
                let to = |v: f64| format!("{v:.*}", decimals as usize).parse::<f64>().unwrap();
                let drawn: Vec<V2> = (outline.iter())
                    .map(|&(x, y)| V2::new(to(x * c - y * s), to(x * s + y * c)))
                    .collect();
                let out = taken(std::slice::from_ref(&drawn)).remove(0);
                let what = format!("{name}, {deg} deg, {decimals} decimals");
                let dir = |k: usize| (out[k + 1] - out[k]).unit().unwrap();
                let turn = f64::max(dir(0).cross(dir(1)).abs(), dir(1).cross(dir(2)).abs());
                if turn >= 1e-9 {
                    bad.push(format!("{what}: a turn of {turn:e}"));
                }
                for (k, (p, q)) in out.iter().zip(&drawn).enumerate() {
                    let went = (*p - *q).len();
                    assert!(went <= most, "{what}: corner {k} went {went}");
                }
                assert!(straightened(&[out]).is_none(), "{what}: twice");
            }
        }
    }
    let first = bad[..bad.len().min(5)].join("\n");
    assert!(bad.is_empty(), "{}:\n{first}", bad.len());
}
