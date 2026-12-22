use crate::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS, V2};
use crate::roof::{Line, LineKind};

use super::hidden::{runs_along, through};
use super::pairs::{XReach, lying_on_each_other, side_by_side};
use super::strips::level_as_a_whole;
use super::*;

fn line(part: usize, kind: LineKind, a: [f64; 3], b: [f64; 3]) -> JoinedLine {
    JoinedLine {
        part,
        line: Line {
            kind,
            a,
            b,
            walls: [None, None],
        },
    }
}

/// MODEL-018: a line both of whose ends lie within `SURFACE_EPS` of a
/// plane lies in it and passes through it nowhere. MODEL-018,
/// MODEL-025 (seed 25403): pieces of one line whose ends the join
/// leaves a fraction of a micrometre apart are one line, level or not
/// as a whole. A valley piece from p = (7.65285608, 6.65285608,
/// 4.99359164) to q = (5.39869261, 6.63973878, 5.00277647) and a piece
/// on its line from 0.2 µm beyond q (the seed had 0.104 µm) to
/// (5.33072658, 6.63934327, 5.00305341): by hand one line 2.322188 m
/// long falling 5.00305341 - 4.99359164 = 9.46 mm, more than
/// `FLAT_RISE`: a valley over both pieces. Alone the short piece
/// (0.068 m, 0.28 mm) is level: it was a gutter in one pose.
#[test]
fn pieces_of_a_valley_a_fraction_of_a_micrometre_apart_are_one_valley() {
    let named = Some((LineKind::Gutter, LineKind::Valley));
    let (p, q): ([f64; 3], [f64; 3]) = (
        [7.65285608, 6.65285608, 4.99359164],
        [5.39869261, 6.63973878, 5.00277647],
    );
    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let beyond = [0, 1, 2].map(|k| q[k] + d[k] / n * 2e-7);
    let mut lines = vec![
        line(0, LineKind::Valley, p, q),
        line(
            0,
            LineKind::Gutter,
            beyond,
            [5.33072658, 6.63934327, 5.00305341],
        ),
    ];
    let rise = 5.00305341f64 - 4.99359164;
    assert!(rise > crate::predicates::FLAT_RISE);
    level_as_a_whole(&mut lines, &[named, named]);
    assert!(
        lines.iter().all(|l| l.line.kind == LineKind::Valley),
        "{lines:?}"
    );
}

/// MODEL-018 (the harness job 88500): a line is named as a longer one
/// only where that one's line passes through both of its outermost
/// points. A level gutter at 4.11202 m from c = (13.5448347, 0.6120198)
/// to (14.5, 0.57398), 0.955922 m, with a piece 0.35 um long at c on
/// its line, and a valley leaving c up to (4.1977, 0.7981, 4.2981),
/// 9.35 m in plan, falling 0.186 m: the short piece lies within
/// `ON_LINE` of the valley's line, the gutter does not (its far end is
/// 0.96 m off it). By hand the gutter is level (it rises 0): `S`, and
/// so is the short piece with it; the valley stays a valley. As drawn
/// the gutter took the valley's name.
#[test]
fn a_gutter_with_a_piece_at_a_valleys_corner_keeps_its_name() {
    let named = Some((LineKind::Gutter, LineKind::Valley));
    let z: f64 = 4.11202;
    let c = [13.5448347, 0.6120198, z];
    let e = [14.5, 0.57398, z];
    let d: [f64; 2] = [e[0] - c[0], e[1] - c[1]];
    let n = d[0].hypot(d[1]);
    let tiny = [c[0] - d[0] / n * 3.5e-7, c[1] - d[1] / n * 3.5e-7, z];
    let mut lines = vec![
        line(0, LineKind::Valley, [4.1977, 0.7981, 4.2981], c),
        line(0, LineKind::Gutter, tiny, c),
        line(0, LineKind::Gutter, c, e),
    ];
    level_as_a_whole(&mut lines, &[named, named, named]);
    let kinds: Vec<LineKind> = lines.iter().map(|l| l.line.kind).collect();
    assert_eq!(
        kinds,
        [LineKind::Valley, LineKind::Gutter, LineKind::Gutter],
        "{lines:?}"
    );
}

#[test]
fn a_line_lying_in_a_plane_does_not_pass_through_it() {
    // Its two ends in the plane up to rounding, of either sign, and
    // either way round (4.4e-16 and -1.8e-15 put a cut at 0.2 of a
    // valley in its own plane).
    for (h0, h1) in [
        (4.4e-16, -1.8e-15),
        (-1.8e-15, 4.4e-16),
        (-4.4e-16, 1.8e-15),
        (1e-9, -1e-9),
        (0.0, -1e-12),
        (SURFACE_EPS, -SURFACE_EPS),
    ] {
        assert_eq!(through(h0, h1), None, "{h0} {h1}");
    }
    // A line that leaves the plane is cut where it passes through:
    // 1 mm above at one end, 3 mm below at the other, at 1 / 4.
    assert_eq!(through(1e-3, -3e-3), Some(0.25));
    assert_eq!(through(-3e-3, 1e-3), Some(0.75));
    // One end in the plane, the other 2 µm below: no cut inside it.
    assert_eq!(through(0.0, -2e-6).filter(|t| *t > 0.0 && *t < 1.0), None);
}

#[test]
fn a_side_on_a_line_runs_along_it_at_any_angle() {
    // A line 1.0345 m long, and the side of a face from its start to
    // 1.9e-9 m beside its end (taken as crossing, it cut the line
    // 1.1 µm from its start, and that stretch was lost as drawn and
    // kept when moved).
    let (p0, p1) = (
        V2::new(11.687408854223618, 8.02173013069373),
        V2::new(11.492382377645207, 9.037730130693731),
    );
    let d = p1 - p0;
    let off = V2::new(11.492382375731202, 9.03773013032605);
    assert!(runs_along(p0, d, p0, off));
    assert!(runs_along(p0, d, off, p0));
    // Moved by (1, 0), and with the side's ends 0.9e-7 m off on
    // either side of the line.
    let one = V2::new(1.0, 0.0);
    assert!(runs_along(p0 + one, d, p0 + one, off + one));
    let n = d.unit().map(V2::left).expect("a line with a length");
    assert!(runs_along(p0, d, p0 + n * 0.9e-7, p1 - n * 0.9e-7));
    // A side that leaves the line by more than that crosses it.
    assert!(!runs_along(p0, d, p0 + n * 2e-7, p1 - n * 2e-7));
    assert!(!runs_along(p0, d, p0, p0 + n));
}

/// MODEL-018 (definition changed): a hip of one building from (0, 0, 3)
/// to (1, 0, 3.5) and a valley of another. Drawn 1.7 mm beside it all
/// along, the valley runs side by side with it over 1 m and is one line
/// with it: the hip, named first in MODEL-010, stays alone. Starting at
/// the hip's own start and ending 4 mm beside its end, the valley meets
/// the hip there and is never more than 4 mm from it over the metre
/// they share: one line too, the hip alone. Ending 6 mm beside the
/// hip's end, it is more than `DRAWN_EPS` from it there: two lines,
/// both whole.
#[test]
fn lines_that_meet_at_an_end_and_stay_within_drawn_are_one_line() {
    let hip = line(0, LineKind::Hip, [0.0, 0.0, 3.0], [1.0, 0.0, 3.5]);
    let of = [(0, None), (1, None)];
    let beside = line(1, LineKind::Valley, [0.0, 0.0017, 3.0], [1.0, 0.0017, 3.5]);
    let (kept, strips) = side_by_side(vec![hip.clone(), beside], &of);
    let kinds: Vec<LineKind> = kept
        .iter()
        .filter(|l| l.line.length() > POINT_EPS)
        .map(|l| l.line.kind)
        .collect();
    assert_eq!(kinds, vec![LineKind::Hip]);
    assert!(strips.is_empty());
    let meeting = line(1, LineKind::Valley, [0.0, 0.0, 3.0], [1.0, 0.004, 3.5]);
    let (kept, _) = side_by_side(vec![hip.clone(), meeting], &of);
    assert_eq!(kept, vec![hip.clone()]);
    let apart = line(1, LineKind::Valley, [0.0, 0.0, 3.0], [1.0, 0.006, 3.5]);
    let (kept, _) = side_by_side(vec![hip.clone(), apart.clone()], &of);
    assert_eq!(kept, vec![hip, apart]);
}

/// MODEL-018: lines that meet and run apart are not side by side, also
/// where each comes in pieces (the join parts a line where the pieces
/// of a face under it end). A hip of one building from (0, 0, 3) to (1,
/// 0, 3.5) in two pieces parted at x = 0.15, and a valley of another
/// from the same start to (1, 0.024, 3.5), 1.4 degrees off it, in two
/// pieces parted at x = 0.05. Between x = 0.05 and 0.15 the valley's
/// second piece and the hip's first lie 1.2 to 3.6 mm apart, but the
/// two lines meet at (0, 0, 3) and run apart from there: every piece
/// stays whole and no strip is cut. Before, the hip's first piece lost
/// that stretch to the valley (the turned chimney side beside a dormer
/// valley of capture R2_0610). MODEL-018: of a left and a right verge
/// of two buildings on one line, their faces as large as built, the
/// lower face's verge stays. A left verge of building 0 and a right
/// verge of building 1 from (0, 0, 3) to (0, 4, 5); both faces 10 m²,
/// their middles at 5 m and 4 m: building 1's verge stays, 4.472136 m
/// (sqrt(16 + 4)), and building 0's goes.
#[test]
fn of_two_verges_with_faces_as_large_the_lower_faces_stays() {
    let (a, b) = ([0.0, 0.0, 3.0], [0.0, 4.0, 5.0]);
    let lines = vec![
        line(0, LineKind::VergeLeft, a, b),
        line(1, LineKind::VergeRight, a, b),
    ];
    let kept = lying_on_each_other(&[], lines, &[Some((10.0, 5.0)), Some((10.0, 4.0))]);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!((kept[0].part, kept[0].line.kind), (1, LineKind::VergeRight));
}

/// MODEL-018: lines of two buildings that run side by side over less
/// than `DRAWN_EPS` are one only where they lie on each other. A
/// valley of building 0 from (0, 0, 3) to (1, 0, 3.5) and a hip of
/// building 1 from (0.997, 0.002, 3.4985) to (2, 0.002, 4): they share
/// 3 mm along x, 2 mm apart in plan: two lines, both whole.
#[test]
fn lines_side_by_side_over_less_than_drawn_stay_two() {
    let lines = vec![
        line(0, LineKind::Valley, [0.0, 0.0, 3.0], [1.0, 0.0, 3.5]),
        line(1, LineKind::Hip, [0.997, 0.002, 3.4985], [2.0, 0.002, 4.0]),
    ];
    let of = [(0, None), (1, None)];
    let (kept, strips) = side_by_side(lines.clone(), &of);
    assert_eq!(kept, lines);
    assert!(strips.is_empty(), "{strips:?}");
}

/// MODEL-018: of two lines of one building and kind side by side within
/// `DRAWN_EPS`, the line its roof has alone stays and the one where a
/// face of it ends on another goes. A ridge building 0 has alone from
/// (0, 0, 5) to (4, 0, 5) and a ridge where its face 2 ends on another
/// building, 2 mm beside it, from (0, 0.002, 5) to (4, 0.002, 5): the
/// first stays, 4 m, the second goes.
#[test]
fn of_two_lines_of_one_building_beside_each_other_its_own_stays() {
    let lines = vec![
        line(0, LineKind::Ridge, [0.0, 0.0, 5.0], [4.0, 0.0, 5.0]),
        line(0, LineKind::Ridge, [0.0, 0.002, 5.0], [4.0, 0.002, 5.0]),
    ];
    let of = [(0, None), (0, Some(2))];
    let (kept, _) = side_by_side(lines.clone(), &of);
    assert_eq!(kept, vec![lines[0].clone()]);
}

#[test]
fn lines_that_meet_and_run_apart_in_pieces_are_not_side_by_side() {
    let at = |a: [f64; 3], b: [f64; 3], t: f64| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let (h0, h1) = ([0.0, 0.0, 3.0], [1.0, 0.0, 3.5]);
    let (v0, v1) = ([0.0, 0.0, 3.0], [1.0, 0.024, 3.5]);
    let lines = vec![
        line(0, LineKind::Hip, h0, at(h0, h1, 0.15)),
        line(0, LineKind::Hip, at(h0, h1, 0.15), h1),
        line(1, LineKind::Valley, v0, at(v0, v1, 0.05)),
        line(1, LineKind::Valley, at(v0, v1, 0.05), v1),
    ];
    let of = [(0, None), (0, None), (1, None), (1, None)];
    let (kept, strips) = side_by_side(lines.clone(), &of);
    assert_eq!(kept, lines);
    assert!(strips.is_empty(), "{strips:?}");
}

/// MODEL-018 (definition changed): lines that cross where they run
/// beside each other are one line where they stay within `DRAWN_EPS`
/// of each other over the stretch they share, and two lines where
/// they do not. A hip of one building along y = 0 from x = −10 to 10
/// (z = 3 + 0.1 x, sqrt(20² + 2²) = 20.099751 m) and a valley of
/// another along y = k x at the same heights: they cross at (0, 0, 3)
/// and are |k x| apart, at most 10 |k| at the ends. With k = 0.00035
/// (0.02°) that is 3.5 mm: one line, the hip alone (20.099751 m),
/// whole and in pieces (the hip parted at x = −5, the valley at x =
/// −4). With k = 0.00052 it is 5.2 mm: two lines, every line as it is
/// and no strip cut, whole and in pieces. Before, the first pair was
/// two lines (40.199502 m), measured by how far the valley runs
/// across the hip (7 mm) rather than by how far from it it is.
#[test]
fn lines_that_cross_are_one_line_only_where_they_stay_within_drawn() {
    let p = |x: f64, y: f64| [x, y * x, 3.0 + 0.1 * x];
    let hip = 20.0f64.hypot(2.0);
    // The same lines, made again from their ends (to the last bit).
    let same = |a: &JoinedLine, b: &JoinedLine| {
        a.part == b.part
            && a.line.kind == b.line.kind
            && (0..3).all(|k| {
                (a.line.a[k] - b.line.a[k]).abs() <= 1e-15
                    && (a.line.b[k] - b.line.b[k]).abs() <= 1e-15
            })
    };
    for (k, one) in [(0.00035, true), (0.00052, false)] {
        let whole = vec![
            line(0, LineKind::Hip, p(-10.0, 0.0), p(10.0, 0.0)),
            line(1, LineKind::Valley, p(-10.0, k), p(10.0, k)),
        ];
        let (kept, strips) = side_by_side(whole.clone(), &[(0, None), (1, None)]);
        if one {
            assert_eq!(kept, whole[..1].to_vec(), "{k}");
        } else {
            assert_eq!(kept, whole, "{k}");
            assert!(strips.is_empty(), "{k}: {strips:?}");
        }
        let pieces = vec![
            line(0, LineKind::Hip, p(-10.0, 0.0), p(-5.0, 0.0)),
            line(0, LineKind::Hip, p(-5.0, 0.0), p(10.0, 0.0)),
            line(1, LineKind::Valley, p(-10.0, k), p(-4.0, k)),
            line(1, LineKind::Valley, p(-4.0, k), p(10.0, k)),
        ];
        let of = [(0, Some(0)), (0, Some(0)), (1, Some(0)), (1, Some(0))];
        let (kept, strips) = side_by_side(pieces.clone(), &of);
        if one {
            let total: f64 = kept.iter().map(|l| l.line.length()).sum();
            assert!((total - hip).abs() < 1e-9, "{k}: {total} {kept:?}");
            assert!(kept.iter().all(|l| l.line.kind == LineKind::Hip), "{k}");
        } else {
            assert_eq!(kept.len(), pieces.len(), "{k}: {kept:?}");
            assert!(
                kept.iter().zip(&pieces).all(|(a, b)| same(a, b)),
                "{k}: {kept:?}"
            );
            assert!(strips.is_empty(), "{k}: {strips:?}");
        }
    }
}

/// MODEL-018: two lines that stay within `DRAWN_EPS` of each other
/// over their common stretch are one line whether or not they cross in
/// it. A hip of one building along y = 0 from x = −10 to 10 (z = 3 +
/// 0.1 x, sqrt(20² + 2²) = 20.099751 m long) and a valley of another
/// at the same heights, 0.1 mm from it at x = −10 and 3.1 mm at x =
/// 10: on the same side (no crossing), and 0.1 mm on the other side at
/// x = −10 (they cross 0.6 m from there; 3.2 mm from one end to the
/// other). Both are one line: of the two the hip (named first) stays
/// whole, the valley goes, and the total is 20.099751 m. Before, the
/// crossing pair was kept twice, 40.199502 m.
#[test]
fn lines_within_drawn_of_each_other_are_one_whether_or_not_they_cross() {
    let p = |x: f64, y: f64| [x, y, 3.0 + 0.1 * x];
    let hip = 20.0f64.hypot(2.0);
    for y0 in [0.0001, -0.0001] {
        let lines = vec![
            line(0, LineKind::Hip, p(-10.0, 0.0), p(10.0, 0.0)),
            line(1, LineKind::Valley, p(-10.0, y0), p(10.0, 0.0031)),
        ];
        let (kept, _) = side_by_side(lines.clone(), &[(0, None), (1, None)]);
        let total: f64 = kept.iter().map(|l| l.line.length()).sum();
        assert_eq!(kept, lines[..1].to_vec(), "{y0}");
        assert!((total - hip).abs() < 1e-12, "{y0}: {total}");
    }
}

/// MODEL-018: one measure for every pair, and the result does not
/// depend on where the join parts a line. A hip of one building along
/// y = 0 from x = −10 to 10 (z = 3 + 0.1 x, sqrt(20² + 2²) = 20.099751
/// m) and a valley of another at the same heights, y0 beside it at x =
/// −10 and y1 at x = 10 (in mm), or at heights h0.. h1 mm off the
/// hip's and 0.5 mm beside it in plan. Its distance from the hip
/// changes linearly along the 20 m they share, so the larger of the
/// distances at x = ±10 decides: within 5 mm one line, the hip alone
/// (20.099751 m); more, two lines, the hip and the valley whole
/// (20.099751 m + the valley's sqrt(20² + (y1 − y0)² + (2 + h1 −
/// h0)²)). Each whole, the valley parted at x = −9, at x = 3 and where
/// it crosses the hip, and the hip parted at x = −5 with the valley at
/// x = −4: the same total. Before, ±3.5, ±3 and ±2.6 mm and 0.. 4 mm
/// were two lines, ±2.4 mm and 0.002.. 4 mm one, and −0.1.. 3.1 mm
/// gave 20.0998, 39.1945 or 40.1995 m by where the valley was parted.
#[test]
fn lines_side_by_side_do_not_depend_on_where_the_join_parts_them() {
    let hip_len = 20.0f64.hypot(2.0);
    // (y0, y1, h0, h1) in mm, and whether the pair is one line.
    let rows: [(f64, f64, f64, f64, bool); 12] = [
        (-3.5, 3.5, 0.0, 0.0, true),
        (-3.0, 3.0, 0.0, 0.0, true),
        (-2.4, 2.4, 0.0, 0.0, true),
        (-2.6, 2.6, 0.0, 0.0, true),
        (-0.2, 4.9, 0.0, 0.0, true),
        (0.1, 4.9, 0.0, 0.0, true),
        (0.5, 0.5, -3.0, 3.0, true),
        (-0.1, 3.1, 0.0, 0.0, true),
        (0.0, 4.0, 0.0, 0.0, true),
        (0.002, 4.0, 0.0, 0.0, true),
        (-0.2, 5.2, 0.0, 0.0, false),
        (0.0, 6.0, 0.0, 0.0, false),
    ];
    for (y0, y1, h0, h1, one) in rows {
        let (y0, y1, h0, h1) = (y0 / 1e3, y1 / 1e3, h0 / 1e3, h1 / 1e3);
        let hip = |x: f64| [x, 0.0, 3.0 + 0.1 * x];
        let valley = |x: f64| {
            let t = (x + 10.0) / 20.0;
            [x, y0 + (y1 - y0) * t, 3.0 + 0.1 * x + h0 + (h1 - h0) * t]
        };
        let valley_len = (400.0 + (y1 - y0).powi(2) + (2.0 + h1 - h0).powi(2)).sqrt();
        let want = if one { hip_len } else { hip_len + valley_len };
        // Where the valley crosses the hip in plan, if it does there.
        let cross = (y1 != y0).then(|| -10.0 - 20.0 * y0 / (y1 - y0));
        let mut partings: Vec<(Vec<f64>, Vec<f64>)> = vec![
            (vec![], vec![]),
            (vec![], vec![-9.0]),
            (vec![], vec![3.0]),
            (vec![-5.0], vec![-4.0]),
        ];
        if let Some(c) = cross.filter(|c| *c > -10.0 && *c < 10.0) {
            partings.push((vec![], vec![c]));
        }
        for (hip_at, valley_at) in partings {
            let mut lines = Vec::new();
            let mut of = Vec::new();
            for (part, kind, at, cuts) in [
                (0, LineKind::Hip, &hip as &dyn Fn(f64) -> [f64; 3], &hip_at),
                (1, LineKind::Valley, &valley, &valley_at),
            ] {
                let xs: Vec<f64> = [-10.0]
                    .into_iter()
                    .chain(cuts.iter().copied())
                    .chain([10.0])
                    .collect();
                for w in xs.windows(2) {
                    lines.push(line(part, kind, at(w[0]), at(w[1])));
                    of.push((part, Some(0)));
                }
            }
            let (kept, _) = side_by_side(lines, &of);
            let total: f64 = kept.iter().map(|l| l.line.length()).sum();
            assert!(
                (total - want).abs() < 1e-9,
                "{y0} {y1} {h0} {h1} parted {hip_at:?} {valley_at:?}: {total}, want {want}"
            );
            if one {
                assert!(kept.iter().all(|l| l.line.kind == LineKind::Hip));
            }
        }
    }
}

/// INP-004: hips of a hundred buildings, each from x = 0 to x = 1 and
/// 1 m apart in y, are all within reach in x of each other: the
/// 100 · 99 / 2 = 4950 pairs are compared and counted.
#[test]
fn lines_side_by_side_count_the_pairs_they_compare() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STEPS: AtomicU64 = AtomicU64::new(0);
    fn charge(n: u64) {
        STEPS.fetch_add(n, Ordering::Relaxed);
    }
    let n = 100;
    let lines: Vec<JoinedLine> = (0..n)
        .map(|i| {
            let y = i as f64;
            line(i, LineKind::Hip, [0.0, y, 3.0], [1.0, y, 3.5])
        })
        .collect();
    let of: Vec<(usize, Option<usize>)> = (0..n).map(|i| (i, None)).collect();
    let (kept, _) = crate::work::metered(charge, || side_by_side(lines, &of));
    assert_eq!(kept.len(), n);
    let steps = STEPS.load(Ordering::Relaxed);
    assert!(steps >= (n * (n - 1) / 2) as u64, "{steps}");
}

/// INP-004: every pair the reach in x gives is counted, also those of
/// a run whose start is NaN of either sign, in each way such a pair is
/// found: the calls for the lines asked about give at least as many
/// steps as pairs. 150 runs with a negative NaN start (each paired with
/// every later line), 150 with a positive one (with every later NaN);
/// 75 runs 2 m apart before 75 with a negative NaN start (each of the
/// first paired with the 75 NaNs alone); 75 runs from 0 to 1 before 75
/// with a positive NaN start (each of the first paired with the later
/// runs and the 75 NaNs); and 150 runs, a third from 0 to 1, a third
/// with a negative NaN start and a third with a positive one.
#[test]
fn lines_paired_through_a_nan_start_are_counted() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STEPS: AtomicU64 = AtomicU64::new(0);
    fn charge(n: u64) {
        STEPS.fetch_add(n, Ordering::Relaxed);
    }
    let low = -f64::NAN;
    let high = f64::NAN;
    // (name, the runs' spans, how many of the first are asked about)
    type Case = (&'static str, Vec<(f64, f64)>, usize);
    let cases: Vec<Case> = vec![
        ("negative NaNs", vec![(low, low); 150], 150),
        ("positive NaNs", vec![(high, high); 150], 150),
        (
            "runs before negative NaNs",
            (0..150)
                .map(|i| {
                    if i < 75 {
                        (2.0 * i as f64, 2.0 * i as f64 + 1.0)
                    } else {
                        (low, low)
                    }
                })
                .collect(),
            75,
        ),
        (
            "runs before positive NaNs",
            (0..150)
                .map(|i| if i < 75 { (0.0, 1.0) } else { (high, high) })
                .collect(),
            75,
        ),
        (
            "mixed",
            (0..150)
                .map(|i| match i % 3 {
                    0 => (low, low),
                    1 => (high, high),
                    _ => (0.0, 1.0),
                })
                .collect(),
            150,
        ),
    ];
    for (name, spans, asked) in cases {
        let mut reach = XReach::new(&spans, 2.0 * DRAWN_EPS);
        STEPS.store(0, Ordering::Relaxed);
        let pairs = crate::work::metered(charge, || {
            (0..asked).map(|i| reach.of(i).len() as u64).sum::<u64>()
        });
        let steps = STEPS.load(Ordering::Relaxed);
        assert!(
            pairs > 0 && steps >= pairs,
            "{name}: {steps} steps for {pairs} pairs"
        );
    }
}

/// INP-004: a thousand hips 1 m long, each 2 m on in x from the one
/// before, are out of each other's reach: each is compared with none,
/// and the count stays within a few steps per line, not 1000 · 999 / 2.
#[test]
fn lines_out_of_reach_in_x_are_not_compared() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static STEPS: AtomicU64 = AtomicU64::new(0);
    fn charge(n: u64) {
        STEPS.fetch_add(n, Ordering::Relaxed);
    }
    let n = 1000;
    // Given from the last in x to the first, so the sweep's order is
    // not the lines' order.
    let lines: Vec<JoinedLine> = (0..n)
        .map(|i| {
            let x = 2.0 * (n - 1 - i) as f64;
            line(i, LineKind::Hip, [x, 0.0, 3.0], [x + 1.0, 0.0, 3.5])
        })
        .collect();
    let of: Vec<(usize, Option<usize>)> = (0..n).map(|i| (i, None)).collect();
    let (kept, _) = crate::work::metered(charge, || side_by_side(lines.clone(), &of));
    assert_eq!(kept, lines);
    let steps = STEPS.load(Ordering::Relaxed);
    assert!(steps <= 4 * n as u64, "{steps}");
}

/// MODEL-018: the pairs of lines looked at, line by line, are those the
/// sweep in x held all at once, in the same order: for runs in x that
/// start and end anywhere, at one place, at infinity or at NaN of
/// either sign.
#[test]
fn lines_are_paired_as_the_sweep_paired_them() {
    // The sweep as it was: every pair at once.
    fn swept(spans: &[(f64, f64)], by: f64) -> Vec<(usize, usize)> {
        let n = spans.len();
        let mut by_x: Vec<usize> = (0..n).collect();
        by_x.sort_by(|&a, &b| spans[a].0.total_cmp(&spans[b].0));
        let mut pairs = Vec::new();
        for (k, &a) in by_x.iter().enumerate() {
            let reach = spans[a].1 + by;
            for &b in &by_x[k + 1..] {
                if spans[b].0 > reach {
                    break;
                }
                pairs.push((a.min(b), a.max(b)));
            }
        }
        pairs.sort_unstable();
        pairs
    }
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let special = [
        f64::NAN,
        -f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        1.0,
    ];
    for round in 0..400 {
        let n = 1 + (next() % 40) as usize;
        let spans: Vec<(f64, f64)> = (0..n)
            .map(|_| {
                let pick = |r: u64| {
                    if r.is_multiple_of(7) {
                        special[(r / 7 % special.len() as u64) as usize]
                    } else {
                        (r % 1000) as f64 / 100.0
                    }
                };
                let (a, b) = (pick(next()), pick(next()));
                // As a line's ends give them: `min` and `max` of two.
                (a.min(b), a.max(b))
            })
            .collect();
        let by = [0.0, 0.01, 0.5][round % 3];
        let want = swept(&spans, by);
        let mut reach = XReach::new(&spans, by);
        let mut got = Vec::new();
        for i in 0..n {
            got.extend(reach.of(i).iter().map(|&j| (i, j)));
        }
        assert_eq!(got, want, "round {round}: {spans:?}");
    }
}

/// MODEL-018 to MODEL-020: a join that takes the faces an earlier join of
/// the same parts cut gives, bit for bit, what a join that cuts them anew
/// gives, whatever blocks and dormers came between: a gable roof 12 x 8 m
/// with a lower one across its end, two dormers, a chimney and an opening.
#[test]
fn faces_cut_by_an_earlier_join_are_those_cut_anew() {
    use crate::profile::{Knot, Profile};
    let walls = |corners: &[(f64, f64, f64)], eave: f64| -> Vec<Wall> {
        let n = corners.len();
        (0..n)
            .map(|i| {
                let ((x, y, pitch), (u, v, _)) = (corners[i], corners[(i + 1) % n]);
                let sloped = pitch < 90.0;
                Wall {
                    a: V2::new(x, y),
                    b: V2::new(u, v),
                    overhang: if sloped { 0.5 } else { 0.0 },
                    profile: if sloped {
                        Profile::new(vec![Knot {
                            z: eave,
                            slope: 1.0 / f64::to_radians(pitch).tan(),
                        }])
                        .expect("a profile")
                    } else {
                        Profile::vertical()
                    },
                    yields: false,
                    eave_wall: sloped,
                    direction: None,
                }
            })
            .collect()
    };
    let house = |x: f64, y: f64, w: f64, h: f64, eave: f64| {
        walls(
            &[
                (x, y, 40.0),
                (x + w, y, 90.0),
                (x + w, y + h, 40.0),
                (x, y + h, 90.0),
            ],
            eave,
        )
    };
    let dormer = |x: f64, y: f64| {
        walls(
            &[
                (x, y, 90.0),
                (x + 1.5, y, 30.0),
                (x + 1.5, y + 3.0, 90.0),
                (x, y + 3.0, 30.0),
            ],
            4.5,
        )
    };
    let all = [
        house(0.0, 0.0, 12.0, 8.0, 3.0),
        house(10.0, 2.0, 6.0, 4.0, 2.5),
        dormer(3.0, 0.5),
        dormer(6.0, 0.5),
    ];
    let roofs = all
        .each_ref()
        .map(|w| crate::roof::roof(w).expect("a roof"));
    let buildings = [0, 1].map(|k| Building {
        walls: &all[k],
        roof: &roofs[k],
    });
    let t = f64::to_radians(40.0).tan();
    let dormers = [2, 3].map(|k| Dormer {
        walls: &all[k],
        roof: &roofs[k],
        host: [0.0, t, 3.0 + 0.5 * t],
    });
    let square = |x: f64, y: f64| {
        [(0.0, 0.0), (0.8, 0.0), (0.8, 0.8), (0.0, 0.8)].map(|(u, v)| V2::new(x + u, y + v))
    };
    let (chimney, opening) = (square(8.5, 3.6), square(2.0, 5.0));
    let blocks = [
        Block {
            outline: &chimney,
            kind: BlockKind::Chimney,
        },
        Block {
            outline: &opening,
            kind: BlockKind::Opening,
        },
    ];
    let mut joiner = Joiner::new(&buildings);
    // Dormers and blocks of every join, one after the other.
    for (d, b) in [
        (0..0, 0),
        (0..0, 2),
        (0..2, 0),
        (0..2, 0),
        (0..2, 2),
        (0..2, 1),
        (0..1, 1),
        (1..2, 1),
        (1..2, 0),
        (0..1, 0),
        (0..0, 0),
        (0..2, 2),
    ] {
        let (d, blocks) = (&dormers[d], &blocks[..b]);
        let got = joiner.join(d, blocks).expect("a join");
        let anew = join_all(&buildings, d, blocks).expect("a join");
        assert_eq!(format!("{got:?}"), format!("{anew:?}"), "{} {b}", d.len());
        assert_eq!(got.taken.is_empty(), b == 0);
    }
    let with = join_all(&buildings, &dormers, &[]).expect("a join");
    let bare = join_all(&buildings, &[], &[]).expect("a join");
    assert!(with.pieces.iter().any(|p| p.part >= 2) && with != bare);
}
