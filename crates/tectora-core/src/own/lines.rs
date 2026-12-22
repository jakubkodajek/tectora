//! The roof lines after the join, whole from their pieces. The rules for
//! a dormer's end lines are the kernel's (`tectora_roof::dormer_ends`).

use crate::result::{RoofGeometry, RoofLine};

/// The lines of `g` whole (`whole_roof_lines`), without a whole line no
/// longer than `DRAWN_EPS` (with `SURFACE_EPS`): shorter than is drawn,
/// it is no line of the roof, in any result of the own core (MODEL-025;
/// review own-core-44 GAP-MATH-004 and own-core-45, decided: a hip roof
/// 10.004 x 10 m kept a ridge of 4 mm alone and lost it with a chimney).
pub(super) fn whole_and_drawn(g: &mut RoofGeometry) {
    g.lines = whole_roof_lines(std::mem::take(&mut g.lines));
    g.lines.retain(|l| {
        l.length() > tectora_roof::predicates::DRAWN_EPS + tectora_roof::predicates::SURFACE_EPS
    });
}

/// The lines of one part's result whole: pieces of one code that lie on
/// one straight line in space (within `PIECE_EPS`, the longer one's
/// line) and share an end (within `PIECE_EPS`), or overlap with the one
/// going on past the other's end, are one line, from the
/// one's far end to the other's, measured along its longest piece,
/// wherever the join parted them and whatever faces lie beside each piece
/// (MODEL-025; review own-core-43 MATH-005 and MATH-007). The count of a
/// code is then its straight lines; its length is unchanged but for the
/// gaps of up to `PIECE_EPS` the join left between the pieces. A piece
/// that lies wholly over another rather than going on from or past its
/// end is not joined to it; joined to both through a third piece, the set is one line
/// from its lowest to its highest end (a piece left doubled counts once).
/// Each line stays where its first piece was in the list. The pieces are paired by a sweep of
/// their runs in x, so the work grows with the pairs whose boxes meet, not
/// with all pairs of lines.
pub(super) fn whole_roof_lines(lines: Vec<RoofLine>) -> Vec<RoofLine> {
    use tectora_roof::PIECE_EPS;
    use tectora_roof::predicates::POINT_EPS;
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let len = |v: [f64; 3]| v[0].hypot(v[1]).hypot(v[2]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Where `p` lies along the line through `x` (m from `x.a`), and how
    // far from it.
    let from = |x: &RoofLine, p: [f64; 3]| {
        let d = sub(x.b, x.a);
        let n = len(d);
        let t = dot(sub(p, x.a), d) / n;
        let w = sub(sub(p, x.a), [d[0] * t / n, d[1] * t / n, d[2] * t / n]);
        (t, len(w))
    };
    let usable = |l: &RoofLine| {
        let n = l.length();
        n.is_finite() && n > POINT_EPS && l.a.iter().chain(&l.b).all(|v| v.is_finite())
    };
    // One straight line on from the other's end: on the longer one's
    // line (a short piece's direction is the less certain), on the far
    // side of the shared end, within PIECE_EPS: the join leaves the
    // ends of its pieces micrometres apart.
    let runs_on = |x: &RoofLine, y: &RoofLine| {
        if x.kind != y.kind || x.side != y.side || !usable(x) || !usable(y) {
            return false;
        }
        let (x, y) = if y.length() > x.length() {
            (y, x)
        } else {
            (x, y)
        };
        let n = x.length();
        let ((ta, oa), (tb, ob)) = (from(x, y.a), from(x, y.b));
        if !(oa <= PIECE_EPS && ob <= PIECE_EPS) {
            return false;
        }
        let (lo, hi) = (ta.min(tb), ta.max(tb));
        // From the end or overlapping it, and on past it (review
        // own-core-45 MATH-002: pieces the join left overlapping by half
        // a millimetre stayed two, by pose).
        (lo - n).abs() <= PIECE_EPS
            || hi.abs() <= PIECE_EPS
            || (lo <= n + PIECE_EPS && hi > n + PIECE_EPS)
            || (hi >= -PIECE_EPS && lo < -PIECE_EPS)
    };
    // Both lie on the longer one's line.
    let in_line = |x: &RoofLine, y: &RoofLine| {
        let (x, y) = if y.length() > x.length() {
            (y, x)
        } else {
            (x, y)
        };
        from(x, y.a).1 <= PIECE_EPS && from(x, y.b).1 <= PIECE_EPS
    };
    let n = lines.len();
    let mut root: Vec<usize> = (0..n).collect();
    // The longest piece of each set, at its root.
    let mut longest: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    // The pairs asked: two pieces of one code whose boxes meet, by a sweep
    // of their runs in x (the work grows with the pairs of pieces whose
    // runs overlap, not with all pairs of lines).
    let run = |l: &RoofLine, k: usize| (l.a[k].min(l.b[k]), l.a[k].max(l.b[k]));
    let mut runs: Vec<usize> = (0..n).filter(|&i| usable(&lines[i])).collect();
    runs.sort_by(|&i, &j| run(&lines[i], 0).0.total_cmp(&run(&lines[j], 0).0));
    for (k, &i) in runs.iter().enumerate() {
        let x = &lines[i];
        let (_, xhi) = run(x, 0);
        for &j in &runs[k + 1..] {
            let y = &lines[j];
            if run(y, 0).0 > xhi + PIECE_EPS {
                break;
            }
            crate::work::tick(1);
            let apart = |c: usize| {
                let ((a0, a1), (b0, b1)) = (run(x, c), run(y, c));
                b0 > a1 + PIECE_EPS || a0 > b1 + PIECE_EPS
            };
            if apart(1) || apart(2) || !runs_on(x, y) {
                continue;
            }
            let (x, y) = (find(&mut root, i), find(&mut root, j));
            // A piece shorter than PIECE_EPS lies on every line
            // through its end: two sets are one only where their
            // longest pieces lie on one line, so such a piece never
            // joins two lines at an angle.
            if x == y || !in_line(&lines[longest[x]], &lines[longest[y]]) {
                continue;
            }
            let (keep, gone) = (x.min(y), x.max(y));
            root[gone] = keep;
            if lines[longest[gone]].length() > lines[longest[keep]].length() {
                longest[keep] = longest[gone];
            }
        }
    }
    // Of each set: its lowest end along its longest line and that end,
    // its highest and that end (along its first line a piece square to the
    // line and under a micrometre long would give it that piece's ends,
    // MATH-005 of own-core-43).
    type Span = (f64, [f64; 3], f64, [f64; 3]);
    let mut span: Vec<Option<Span>> = vec![None; n];
    for i in 0..n {
        let r = find(&mut root, i);
        if r == i && longest[r] == r {
            continue;
        }
        let base = &lines[longest[r]];
        for e in [lines[i].a, lines[i].b] {
            let t = from(base, e).0;
            let s = span[r].get_or_insert((0.0, base.a, base.length(), base.b));
            if t < s.0 {
                (s.0, s.1) = (t, e);
            }
            if t > s.2 {
                (s.2, s.3) = (t, e);
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    for (i, mut l) in lines.into_iter().enumerate() {
        if find(&mut root, i) != i {
            continue;
        }
        if let Some((_, a, _, b)) = span[i] {
            (l.a, l.b) = (a, b);
        }
        out.push(l);
    }
    out
}
/// Sloped area, m², of a dormer's roof above its host plane below which
/// it has none (MODEL-020).
pub(super) const ROOF_EPS: f64 = 1e-9;
/// Plan area two buildings' roofs must lose to each other to be joined,
/// m².
pub(super) const JOIN_EPS: f64 = 1e-4;

/// The part of the plane polygon `poly` below the plane `z = p[0] x +
/// p[1] y + p[2]` by more than `SURFACE_EPS`: the polygon cut where its
/// own plane passes through that one, which is a straight line across it.
pub(super) fn below_plane(poly: &[[f64; 3]], p: [f64; 3]) -> Vec<[f64; 3]> {
    let h = |q: &[f64; 3]| {
        (p[0] * q[0] + p[1] * q[1] + p[2]) - q[2] - tectora_roof::predicates::SURFACE_EPS
    };
    let n = poly.len();
    crate::work::tick(n);
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ha, hb) = (h(&a), h(&b));
        if ha > 0.0 {
            out.push(a);
        }
        if (ha > 0.0) != (hb > 0.0) {
            let t = ha / (ha - hb);
            out.push([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    }
    out
}

/// The plane `z = a x + b y + c` of the plane polygon `poly` (by Newell's
/// normal); none for an upright one.
pub(super) fn plane_of(poly: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = poly.len();
    let mut m = [0.0f64; 3];
    for i in 0..n {
        let (u, v) = (poly[i], poly[(i + 1) % n]);
        m[0] += (u[1] - v[1]) * (u[2] + v[2]);
        m[1] += (u[2] - v[2]) * (u[0] + v[0]);
        m[2] += (u[0] - v[0]) * (u[1] + v[1]);
    }
    let len = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
    if n < 3 || m[2].abs() <= 1e-9 * len.max(f64::MIN_POSITIVE) {
        return None;
    }
    let (a, b) = (-m[0] / m[2], -m[1] / m[2]);
    let c = poly.iter().map(|q| q[2] - a * q[0] - b * q[1]).sum::<f64>() / n as f64;
    Some([a, b, c])
}
