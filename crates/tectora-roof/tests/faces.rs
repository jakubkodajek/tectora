//! MODEL-014: where pieces of one plane are joined into one face, a corner
//! that stands out of the line between its neighbours by less than a
//! sliver (a triangle of at most `BESIDE_EPS²` = 1e-8 m², here a notch of
//! depth `d` across a side of width `w`, area `w * d / 2`) is no corner of
//! the face; a deeper notch stays.

use tectora_roof::V2;
use tectora_roof::faces::union;

/// Two strips of a 0.01 m wide, 1 m long face, split along `x = 0.005`;
/// the end of the split lies `d` below the top side, so the joined
/// outline has a notch of depth `d` across the width 0.01 there.
fn halves(d: f64) -> [Vec<V2>; 2] {
    let notch = V2::new(0.005, 1.0 - d);
    [
        vec![
            V2::new(0.0, 0.0),
            V2::new(0.005, 0.0),
            notch,
            V2::new(0.0, 1.0),
        ],
        vec![
            V2::new(0.005, 0.0),
            V2::new(0.01, 0.0),
            V2::new(0.01, 1.0),
            notch,
        ],
    ]
}

fn has_notch(rings: &[Vec<V2>], d: f64) -> bool {
    rings
        .iter()
        .flatten()
        .any(|p| (p.x - 0.005).abs() < 1e-12 && (p.y - (1.0 - d)).abs() < 1e-12)
}

#[test]
fn a_notch_of_a_sliver_goes_from_the_joined_outline() {
    // 0.01 * 1.5e-6 / 2 = 7.5e-9 m², under 1e-8: the notch goes and the
    // face is the four corners of the strip. Its depth is more than the
    // distance at which two corners are one (1.6e-6 m from the corner
    // beside it is 0.005 m) and its sides turn by more than a straight
    // line allows (cross 0.01 * 1.5e-6 = 1.5e-8 against 1e-7 * 0.01 =
    // 1e-9), so only the sliver rule takes it out.
    let d = 1.5e-6;
    let rings = union(&halves(d)).expect("two strips side by side join");
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert!(!has_notch(&rings, d), "{rings:?}");
    assert_eq!(rings[0].len(), 4, "{rings:?}");
}

#[test]
fn a_notch_deeper_than_a_sliver_stays_in_the_joined_outline() {
    // 0.01 * 2.5e-6 / 2 = 1.25e-8 m², over 1e-8: the notch is a corner.
    let d = 2.5e-6;
    let rings = union(&halves(d)).expect("two strips side by side join");
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert!(has_notch(&rings, d), "{rings:?}");
    assert_eq!(rings[0].len(), 5, "{rings:?}");
}

/// MODEL-011, MODEL-012: pieces of one plane that together make one
/// connected piece are one face, whichever piece and corner the joining
/// starts from and in either hand. Here the L `(1, 0) (2, 0) (2, 2) (0, 2)
/// (0, 1) (1, 1)` without the triangle `(1, 1) (1.5, 1.5) (1, 1.5)`, which
/// touches the L's inside corner `(1, 1)`, in two pieces: `(1, 0) (2, 0)
/// (2, 2) (1.5, 1.5) (1, 1)` (1.5 m²) and `(0, 1) (1, 1) (1, 1.5) (1.5,
/// 1.5) (2, 2) (0, 2)` (1.375 m²). They share the side `(1.5, 1.5)-(2,
/// 2)`; what is left is one outline that passes `(1, 1)` twice, round the
/// L and round the triangle: one face of `3 - 0.125 = 2.875` m². Before,
/// a ring closed as soon as it came back to the point it started from, so
/// started at `(1, 1)` it closed round the L alone, the triangle was left
/// as an outline the wrong way round and the pieces stayed apart.
#[test]
fn pieces_round_a_hole_that_touches_their_outline_join_alike_from_every_start() {
    let a = [(1.0, 0.0), (2.0, 0.0), (2.0, 2.0), (1.5, 1.5), (1.0, 1.0)];
    let b = [
        (0.0, 1.0),
        (1.0, 1.0),
        (1.0, 1.5),
        (1.5, 1.5),
        (2.0, 2.0),
        (0.0, 2.0),
    ];
    let area = |r: &[V2]| {
        (0..r.len())
            .map(|i| r[i].cross(r[(i + 1) % r.len()]))
            .sum::<f64>()
            / 2.0
    };
    for mirrored in [false, true] {
        let poly = |p: &[(f64, f64)], s: usize| -> Vec<V2> {
            let mut v: Vec<V2> = p
                .iter()
                .map(|q| {
                    if mirrored {
                        V2::new(-q.0, q.1)
                    } else {
                        V2::new(q.0, q.1)
                    }
                })
                .collect();
            if mirrored {
                v.reverse();
            }
            let n = v.len();
            v.rotate_left(s % n);
            v
        };
        for sa in 0..a.len() {
            for sb in 0..b.len() {
                for swap in [false, true] {
                    let (pa, pb) = (poly(&a, sa), poly(&b, sb));
                    let pieces = if swap { vec![pb, pa] } else { vec![pa, pb] };
                    let rings = union(&pieces).unwrap_or_else(|| {
                        panic!("mirrored {mirrored}, starts {sa} {sb}, swapped {swap}: not joined")
                    });
                    assert_eq!(
                        rings.len(),
                        1,
                        "mirrored {mirrored}, starts {sa} {sb}: {rings:?}"
                    );
                    assert!(
                        (area(&rings[0]) - 2.875).abs() <= 1e-12,
                        "mirrored {mirrored}, starts {sa} {sb}: {rings:?}"
                    );
                }
            }
        }
    }
}

/// Math (MODEL-011, MODEL-012): the square `[0, 4]^2` without the triangle
/// `(2, 0)`, `(3, 1)`, `(1, 1)`, whose corner lies on the middle of the
/// bottom side, as three pieces of one plane. By hand one face, `16 - 1 =
/// 15`, its outline passing `(2, 0)` twice: from every order of the
/// pieces, every start corner of each and in both hands. Before, the two
/// bottom sides were joined into one side across `(2, 0)`, the triangle's
/// sides had no corner to go on from, and no face came out.
#[test]
fn pieces_round_a_hole_that_touches_the_middle_of_a_side_join_from_every_start() {
    let pieces: [Vec<(f64, f64)>; 3] = [
        vec![(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (1.0, 4.0), (0.0, 4.0)],
        vec![(2.0, 0.0), (4.0, 0.0), (4.0, 4.0), (3.0, 4.0), (3.0, 1.0)],
        vec![(1.0, 1.0), (3.0, 1.0), (3.0, 4.0), (1.0, 4.0)],
    ];
    let area = |p: &[V2]| {
        (0..p.len())
            .map(|i| p[i].cross(p[(i + 1) % p.len()]))
            .sum::<f64>()
            / 2.0
    };
    for mirror in [false, true] {
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            for start in 0..5 {
                let ps: Vec<Vec<V2>> = order
                    .iter()
                    .map(|&i| {
                        let mut q = pieces[i].clone();
                        if mirror {
                            q = q.iter().rev().map(|&(x, y)| (-x, y)).collect();
                        }
                        let k = start % q.len();
                        q.rotate_left(k);
                        q.iter().map(|&(x, y)| V2::new(x, y)).collect()
                    })
                    .collect();
                let rings = union(&ps).unwrap_or_else(|| {
                    panic!("mirror {mirror} order {order:?} start {start}: no face")
                });
                let a: f64 = rings.iter().map(|r| area(r)).sum();
                assert!(
                    rings.len() == 1 && (a - 15.0).abs() <= 1e-9,
                    "mirror {mirror} order {order:?} start {start}: {} ring(s), area {a}",
                    rings.len()
                );
            }
        }
    }
}

/// MODEL-014: the pieces cover an outline once to 1e-6 of its area, so a hole
/// smaller than that is none. Two halves of a square of 4 m² whose common side has
/// a nick, `base²/4` large: 0.0625 mm² at 0.5 mm, 1 cm² at 2 cm.
#[test]
fn a_hole_smaller_than_the_cover_is_told_is_no_hole() {
    let halves = |base: f64| {
        let v = |x: f64, y: f64| V2::new(x, y);
        let nick = v(1.0 + base / 2.0, 1.0 + base / 2.0);
        let low = vec![v(0.0, 0.0), v(2.0, 0.0), v(2.0, 1.0), v(0.0, 1.0)];
        let (from, to) = (v(1.0, 1.0), v(1.0 + base, 1.0));
        let high = vec![
            v(0.0, 1.0),
            from,
            nick,
            to,
            v(2.0, 1.0),
            v(2.0, 2.0),
            v(0.0, 2.0),
        ];
        union(&[low, high])
    };
    assert_eq!(halves(0.0005).map(|r| r.len()), Some(1));
    assert!(halves(0.02).is_none());
}
