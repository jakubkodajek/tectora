//! The lines where overhang parts meet: faces joined, side by side,
//! together and along each other.

use super::*;

/// The faces of the pieces `of` of one plane: each set that lies side by
/// side joined by itself, so a piece that only touches another at a corner
/// does not keep the rest from being joined, however the pieces were cut.
/// A piece cut down to no area is none, but where the others close round it,
/// or their outline is simpler with it, they are joined over it: a piece of
/// 0.1 mm at a hip's foot left out on one hand of the plan only would leave a
/// notch with lines of its own there (raised mixed roof P/2/21/4407). A piece
/// as narrow as two lines that are one is a line and has no area either,
/// however long it is.
pub(super) fn faces_of_plane(parts: &[Part], of: &[usize], out: &mut Vec<Face>) {
    let counted: Vec<usize> = (of.iter().copied())
        .filter(|&j| parts[j].whole.is_some() || counts(&parts[j].plan))
        .collect();
    let sets = side_by_side(parts, &counted);
    let gaps = counted.len() < of.len();
    for set in &sets {
        let from = out.len();
        let joined = set.len() > 1 && union_of(parts, set, out);
        if gaps && sets.len() == 1 && set.len() > 1 {
            let mut all = Vec::new();
            if union_of(parts, of, &mut all) && (!joined || simpler(&all, &out[from..])) {
                out.truncate(from);
                out.append(&mut all);
                continue;
            }
        }
        if !joined {
            pieces_apart(parts, set, out);
        }
    }
}

/// Whether the piece `plan` has an area.
fn counts(plan: &[V2]) -> bool {
    let long = (plan.iter().zip(plan.iter().cycle().skip(1)))
        .map(|(a, b)| (*b - *a).len())
        .fold(0.0, f64::max);
    signed_area(plan).abs() > BESIDE_EPS_SQ.max(POINT_EPS_X4 * long)
}

/// Whether `a` has fewer corners than `b`, in no more outlines.
fn simpler(a: &[Face], b: &[Face]) -> bool {
    let corners = |f: &[Face]| f.iter().map(|f| f.polygon.len()).sum::<usize>();
    a.len() <= b.len() && corners(a) < corners(b)
}

/// The outlines of the pieces `set` as faces, where they join into simple
/// outlines.
fn union_of(parts: &[Part], set: &[usize], out: &mut Vec<Face>) -> bool {
    let plans: Vec<Vec<V2>> = set.iter().map(|&j| parts[j].plan.clone()).collect();
    let Some(rings) = union(&plans) else {
        return false;
    };
    out.extend(rings.iter().map(|r| {
        let plan: Poly = r.iter().map(|q| (*q, Tag::Inner)).collect();
        parts[set[0]].cut(&plan).face()
    }));
    true
}

/// The faces of the pieces `set` of one plane that do not join into simple
/// outlines (they would close round a hole): the face as its sweep made it
/// stays by itself and the pieces cut from other sweeps are joined without
/// it.
fn pieces_apart(parts: &[Part], set: &[usize], out: &mut Vec<Face>) {
    let (swept, cut): (Vec<usize>, Vec<usize>) =
        set.iter().partition(|&&j| parts[j].whole.is_some());
    if swept.is_empty() || cut.len() < 2 {
        out.extend(set.iter().map(|&j| parts[j].face()));
        return;
    }
    out.extend(swept.iter().map(|&j| parts[j].face()));
    for sub in side_by_side(parts, &cut) {
        if sub.len() < 2 || !union_of(parts, &sub, out) {
            out.extend(sub.iter().map(|&j| parts[j].face()));
        }
    }
}

/// The pieces `of` of `parts` in sets that lie side by side: two pieces
/// are in one set where a chain of pieces, each sharing a side with the
/// next, joins them. Each set in the order of its first piece.
fn side_by_side(parts: &[Part], of: &[usize]) -> Vec<Vec<usize>> {
    let polys: Vec<Poly> = of
        .iter()
        .map(|&j| parts[j].plan.iter().map(|q| (*q, Tag::Inner)).collect())
        .collect();
    let boxes: Vec<[f64; 4]> = of.iter().map(|&j| parts[j].bounds()).collect();
    let mut set: Vec<usize> = (0..of.len()).collect();
    for i in 0..of.len() {
        crate::work::tick(of.len());
        for j in i + 1..of.len() {
            if !apart(&boxes[i], &boxes[j], POINT_EPS) && share_a_side(&polys[i], &polys[j]) {
                let (a, b) = (sets::root(&mut set, i), sets::root(&mut set, j));
                set[a.max(b)] = a.min(b);
            }
        }
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut first: Vec<Option<usize>> = vec![None; of.len()];
    for (k, &j) in of.iter().enumerate() {
        let r = sets::root(&mut set, k);
        match first[r] {
            Some(s) => out[s].push(j),
            None => {
                first[r] = Some(out.len());
                out.push(vec![j]);
            }
        }
    }
    out
}

/// Whether two convex pieces lie side by side: a side of one runs along a
/// side of the other for more than `BESIDE_EPS`.
pub(super) fn share_a_side(a: &Poly, b: &Poly) -> bool {
    share_more(a, b, BESIDE_EPS)
}

/// Whether a side of one of two convex pieces runs along a side of the other for
/// more than `least`.
pub(super) fn share_more(a: &Poly, b: &Poly, least: f64) -> bool {
    let (n, m) = (a.len(), b.len());
    (0..n).any(|i| {
        let (p, q) = (a[i].0, a[(i + 1) % n].0);
        let Some(u) = (q - p).unit() else {
            return false;
        };
        let len = (q - p).len();
        (0..m).any(|j| {
            let (c, d) = (b[j].0, b[(j + 1) % m].0);
            u.cross(c - p).abs() <= POINT_EPS_X16 && u.cross(d - p).abs() <= POINT_EPS_X16 && {
                let (s, t) = (u.dot(c - p), u.dot(d - p));
                s.max(t).min(len) - s.min(t).max(0.0) > least
            }
        })
    })
}

/// MODEL-017: checks the roof put together from several sweeps and returns
/// the plan area that is roofed more than once. Every piece lies within
/// the eave outline, together they cover all of it, and where two lie over
/// each other the upper one is an overhang and lies above the lower one.
/// Anything else is an overhang the model cannot place.
pub(super) fn together(
    parts: &[Part],
    outline: &[V2],
    leaning: bool,
) -> Result<(f64, f64), RoofError> {
    let whole = signed_area(outline);
    let tol = AREA_EPS * whole.abs().max(1.0);
    let boxes: Vec<[f64; 4]> = parts.iter().map(Part::bounds).collect();
    let mut cover = 0.0;
    for p in parts {
        let a = signed_area(&p.plan);
        if (overlap::common(&p.plan, outline, None) - a).abs() > tol {
            return Err(RoofError::NotCovered(Refusal::Ends));
        }
        cover += a;
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut twice = 0.0;
    let mut leant = 0.0;
    let mut one_sweep: Vec<(usize, usize)> = Vec::new();
    for i in 0..parts.len() {
        crate::work::tick(parts.len());
        for j in i + 1..parts.len() {
            if apart(&boxes[i], &boxes[j], POINT_EPS) {
                continue;
            }
            let shared = overlap::common(&parts[i].plan, &parts[j].plan, None);
            if shared.abs() <= tol * 1e-2 {
                continue;
            }
            // Only an overhang lies over another piece, and above it; in
            // one sweep only a plane above a face that leans outward
            // (MODEL-023).
            let over = |lower: &Part, upper: &Part| {
                let above = Half {
                    n: upper.plane.g - lower.plane.g,
                    c: lower.plane.c - upper.plane.c - POINT_EPS_X16,
                };
                (overlap::common(&parts[i].plan, &parts[j].plan, Some(above)) - shared).abs()
                    <= tol * 1e-2
            };
            let fine = if parts[i].layer == parts[j].layer {
                leaning && (over(&parts[i], &parts[j]) || over(&parts[j], &parts[i]))
            } else if parts[i].layer < parts[j].layer {
                over(&parts[i], &parts[j])
            } else {
                over(&parts[j], &parts[i])
            };
            if !fine {
                return Err(RoofError::NotCovered(Refusal::Ends));
            }
            // What lies over a leaning face the faces that lean take
            // off again in the roof's own check.
            if parts[i].layer == parts[j].layer {
                // Only below the overhangs: the leaning faces of an
                // overhang's own sweep are not carried into the roof.
                if parts[i].layer != 0 {
                    return Err(RoofError::NotCovered(Refusal::LeansUnder));
                }
                leant += shared;
                one_sweep.push((i, j));
            } else {
                twice += shared;
            }
            pairs.push((i, j));
        }
    }
    // Three over each other: under the overhangs of two heights, or the
    // two planes at a leaning face under one overhang. The first lie
    // under an overhang three times over, the second twice.
    let mut thrice = 0.0;
    let mut counted = 0.0;
    for (a, &(i, j)) in pairs.iter().enumerate() {
        crate::work::tick(pairs.len());
        for &(k, l) in &pairs[a + 1..] {
            if k == i && pairs.contains(&(j, l)) {
                let all = overlap::common3(&parts[i].plan, &parts[j].plan, &parts[l].plan);
                thrice += all;
                let lean = [(i, j), (i, l), (j, l)]
                    .iter()
                    .any(|p| one_sweep.contains(p));
                counted += if lean { all } else { 2.0 * all };
            }
        }
    }
    if (cover - twice - leant + thrice - whole).abs() > tol {
        return Err(RoofError::NotCovered(Refusal::Ends));
    }
    Ok((twice - counted, leant))
}

/// The stretches of the line `l` of the sweep `layer` (0 to 1 along it)
/// that are lines of the roof put together: a piece of the roof lies
/// beside it in its plane, for a line of an overhang's sweep a piece of
/// that overhang, and not one plane on both sides.
pub(super) fn along(parts: &[Part], l: &Line, layer: usize) -> Vec<(f64, f64)> {
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let len3 = l.length();
    let dlen = d.len();
    if dlen <= POINT_EPS || len3 <= POINT_EPS {
        return Vec::new();
    }
    let reach = [boxed(&[p0, p1])].map(|b| {
        [
            b[0] - BESIDE_EPS,
            b[1] - BESIDE_EPS,
            b[2] + BESIDE_EPS,
            b[3] + BESIDE_EPS,
        ]
    })[0];
    // The pieces whose plane the line lies in, and those parallel to one
    // of them that are one plane with it as drawn (MODEL-013).
    let close: Vec<(&Part, bool)> = parts
        .iter()
        .filter(|p| !apart(&p.bounds(), &reach, POINT_EPS))
        .map(|p| {
            let lies = (p.plane.at(p0) - l.a[2]).abs() <= SEAM_EPS
                && (p.plane.at(p1) - l.b[2]).abs() <= SEAM_EPS;
            (p, lies)
        })
        .collect();
    let lying: Vec<&Part> = close.iter().filter(|c| c.1).map(|c| c.0).collect();
    if lying.is_empty() {
        return Vec::new();
    }
    let within: Vec<&Part> = close
        .iter()
        .filter(|(p, lies)| *lies || lying.iter().any(|o| one_as_drawn(&o.plane, &p.plane)))
        .map(|c| c.0)
        .collect();
    let mut cuts = vec![0.0, 1.0];
    for p in &within {
        let m = p.plan.len();
        crate::work::tick(m);
        for i in 0..m {
            let (a, b) = (p.plan[i], p.plan[(i + 1) % m]);
            let e = b - a;
            let det = d.cross(e);
            if det.abs() <= PARALLEL_EPS * (dlen * e.len()).max(POINT_EPS) {
                for q in [a, b] {
                    cuts.push((q - p0).dot(d) / d.dot(d));
                }
                continue;
            }
            cuts.push((a - p0).cross(e) / det);
        }
    }
    cuts.retain(|t| t.is_finite() && *t >= 0.0 && *t <= 1.0);
    cuts.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in cuts.windows(2) {
        let (s, t) = (w[0], w[1]);
        if (t - s) * len3 <= POINT_EPS {
            continue;
        }
        let mid = p0 + d * (0.5 * (s + t));
        // The pieces on the side `k` of the line here: those the line
        // runs through, and those with a side along it and their inside
        // on that side. No crossing lies between two cuts.
        let (mut left, mut right): (Vec<&&Part>, Vec<&&Part>) = (Vec::new(), Vec::new());
        for p in &within {
            let (l, r) = match locate(&p.plan, mid) {
                Where::Inside => (true, true),
                Where::Outside => continue,
                Where::OnSide => {
                    let m = p.plan.len();
                    let (mut l, mut r) = (false, false);
                    // Of a sliver the point lies on the side it is nearest to, not
                    // on the other one 0.4 µm beyond it as well (MODEL-012). No
                    // tolerance here: within any, a sliver thinner than it has the
                    // point on both sides again. A tie is two sides on one line; run
                    // they the same way, either says the same.
                    let mut nearest = f64::INFINITY;
                    for i in 0..m {
                        let (a, b) = (p.plan[i], p.plan[(i + 1) % m]);
                        let e = b - a;
                        if segment_within(mid, a, b, POINT_EPS_X4)
                            && d.cross(e).abs()
                                <= PARALLEL_EPS.sqrt() * (dlen * e.len()).max(POINT_EPS)
                        {
                            let off = e.cross(mid - a).abs() / e.len();
                            if off < nearest {
                                (l, r, nearest) = (false, false, off);
                            }
                            if off == nearest {
                                l |= d.dot(e) > 0.0;
                                r |= d.dot(e) < 0.0;
                            }
                        }
                    }
                    (l, r)
                }
            };
            if l {
                left.push(p);
            }
            if r {
                right.push(p);
            }
        }
        // A line is drawn only beside a piece in its own plane: a plane
        // one as drawn with it only parts or hides it (MODEL-013).
        let own = |p: &&&Part| lying.iter().any(|o| std::ptr::eq::<Part>(*o, **p));
        if !left.iter().chain(&right).any(own) {
            continue;
        }
        if layer > 0 && !left.iter().chain(&right).any(|p| p.layer == layer) {
            continue;
        }
        // One plane going on on both sides is no line.
        // Two parallel planes no more than `DRAWN_EPS` apart are one as
        // drawn: no line lies between them (MODEL-013).
        let as_drawn = |a: &Part, b: &Part| one_as_drawn(&a.plane, &b.plane);
        let flat = left.first().is_some_and(|a| {
            !right.is_empty() && left.iter().chain(&right).all(|b| as_drawn(a, b))
        });
        // A plane that goes on over the line, with everything else that
        // ends on the line below it: a roof under an overhang ends there
        // on the underside of the overhang's plane (MODEL-017).
        let side = d.left() * (BESIDE_EPS / dlen);
        let has = |set: &[&&Part], b: &Part| set.iter().any(|o| std::ptr::eq::<Part>(**o, b));
        // Hidden under a plane is only what lies under that very plane:
        // two planes one as drawn are parted by the lines between them
        // here, and drop them together in `without_seams` (MODEL-013).
        let at = [mid];
        let same = |a: &Part, b: &Part| {
            one_plane_at_points(&a.plane, &b.plane, &at)
                && (a.plane.g - b.plane.g).len() <= SEAM_EPS
        };
        // The plane going on may lie on either side. Asked from one side
        // the test is the same as from the other: a plane `over` on the
        // left with its like `b` on the right is the plane `b` on the
        // right with its like `over` on the left, and every other part
        // lies under both or under neither (they are one plane to
        // `SEAM_EPS`), so a roof and its mirror image agree (MODEL-012).
        // So it is asked once (on 11,500 random roofs, 1,500 of them in
        // every pose, the two sides never disagreed in 370,000 lines
        // found hidden).
        let over_from = |one: &[&&Part], other: &[&&Part]| {
            one.iter().any(|over| {
                other.iter().any(|b| same(over, b))
                    && left.iter().chain(&right).all(|b| {
                        if same(over, b) {
                            return true;
                        }
                        let k = match (has(&left, b), has(&right, b)) {
                            (true, false) => 1.0,
                            (false, true) => -1.0,
                            _ => return false,
                        };
                        let q = mid + side * k;
                        b.plane.at(q) < over.plane.at(q)
                    })
            })
        };
        let hidden = over_from(&left, &right);
        if flat || hidden {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last.1 - s).abs() * len3 <= POINT_EPS => last.1 = t,
            _ => out.push((s, t)),
        }
    }
    out
}

/// Where `b` lies on `a`, along `a` (0 to 1).
pub(super) fn lying_on(a: &Line, b: &Line) -> Option<(f64, f64)> {
    let d = [a.b[0] - a.a[0], a.b[1] - a.a[1], a.b[2] - a.a[2]];
    let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if l2 <= POINT_EPS_SQ {
        return None;
    }
    let along = |p: [f64; 3]| {
        let v = [p[0] - a.a[0], p[1] - a.a[1], p[2] - a.a[2]];
        let t = (v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) / l2;
        let w = [v[0] - t * d[0], v[1] - t * d[1], v[2] - t * d[2]];
        (t, (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt())
    };
    let ((s, ds), (t, dt)) = (along(b.a), along(b.b));
    if ds > SEAM_EPS || dt > SEAM_EPS {
        return None;
    }
    let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(1.0));
    ((hi - lo) * l2.sqrt() > POINT_EPS).then_some((lo, hi))
}

/// `l` without its stretch `cut` (0 to 1 along it).
pub(super) fn without_stretch(l: &Line, cut: (f64, f64)) -> Vec<Line> {
    let len = l.length();
    let mut out = Vec::new();
    if cut.0 * len > POINT_EPS {
        out.push(stretch(l, 0.0, cut.0));
    }
    if (1.0 - cut.1) * len > POINT_EPS {
        out.push(stretch(l, cut.1, 1.0));
    }
    out
}

/// `from`, `to` and the stretches beyond of `reach_along`.
pub(super) type Reach = (f64, f64, Vec<(f64, f64)>);

/// How far along its line the strip of group `w` reaches, `from <= n x p
/// <= to` with `n` its inward normal: past an end where the outline goes
/// on in its line with a wall drawn without an overhang (walls without
/// length between part nothing) the strip ends square at that end, since
/// in front of such a wall there is no roof but a lower roof's own
/// overhang (MODEL-017); elsewhere it is not bounded. With the stretches
/// of the strip beyond the far end of such a wall, which are not in front
/// of it (a bay beyond it lies in the strip within the walls).
pub(super) fn reach_along(groups: &[Group], w: usize) -> Reach {
    let m = groups.len();
    let g = &groups[w];
    let n = g.u.left();
    let (mut from, mut to) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut past = Vec::new();
    if g.point {
        return (from, to, past);
    }
    for (d, end) in [(1, g.b), (m - 1, g.a)] {
        let mut j = (w + d) % m;
        while j != w && groups[j].point {
            j = (j + d) % m;
        }
        let o = &groups[j];
        if j != w
            && !o.point
            && o.overhang <= POINT_EPS
            && same_direction(o.u, g.u)
            && n.dot(o.a - g.a).abs() <= POINT_EPS
        {
            // `n x p` falls along the wall's direction: its end `b` bounds
            // the strip from below, its end `a` from above.
            let c = n.cross(end);
            if d == 1 {
                from = from.max(c);
                past.push((f64::NEG_INFINITY, n.cross(o.b)));
            } else {
                to = to.min(c);
                past.push((n.cross(o.a), f64::INFINITY));
            }
        }
    }
    (from, to, past)
}

/// The verges where the strip of group `g` ends square at the end of its
/// wall (`reach_along`), from its eave line to its wall line, as lines of
/// its plane `own` in the sweep of its height, one per segment of its
/// profile within the overhang.
pub(super) fn strip_ends(g: &Group, from: f64, to: f64, own: usize) -> Vec<Line> {
    let n = g.u.left();
    let mut out = Vec::new();
    let (Some(eave), Some((_, top, _))) = (g.profile.first_knot(), g.profile.delayed(g.overhang))
    else {
        return out;
    };
    let mut heights = vec![(0.0, eave)];
    for k in g.profile.knots().iter().skip(1) {
        let d = g.profile.offset(k.z);
        if d > POINT_EPS && d < g.overhang - POINT_EPS {
            heights.push((d, k.z));
        }
    }
    heights.push((g.overhang, top));
    let lo = n.dot(g.a) - g.overhang;
    for (c, kind) in [(from, LineKind::VergeRight), (to, LineKind::VergeLeft)] {
        if !c.is_finite() {
            continue;
        }
        // The point of the line `n·p = k` at `n x p = c`.
        let at = |k: f64| n * k + n.left() * c;
        for pair in heights.windows(2) {
            let (p, q) = (at(lo + pair[0].0), at(lo + pair[1].0));
            out.push(Line {
                kind,
                a: [p.x, p.y, pair[0].1],
                b: [q.x, q.y, pair[1].1],
                walls: [Some(own), None],
            });
        }
    }
    out
}
