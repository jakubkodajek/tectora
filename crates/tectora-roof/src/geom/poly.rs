//! The polygon layer of the kernel: roof planes as heights over the plan,
//! convex polygons whose sides carry what made them, and the cuts, the
//! common parts, the triangles and the point tests on them.

use crate::geom::boxes::{apart, boxed, span};
use crate::predicates::{POINT_EPS, V2, area_by, signed_area};
use crate::predicates::{POINT_EPS_SQ, POINT_EPS_X4, POINT_EPS_X8, POINT_EPS_X16};
use crate::roof::RoofError;

/// A roof plane as a height over the plan: `g·p + c`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plane {
    pub(crate) g: V2,
    pub(crate) c: f64,
}

impl Plane {
    pub(crate) fn at(&self, p: V2) -> f64 {
        self.g.dot(p) + self.c
    }

    /// The plane through a face's corners (Newell's normal).
    pub(crate) fn of(poly: &[[f64; 3]]) -> Option<Plane> {
        let n = poly.len();
        let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            nx += (a[1] - b[1]) * (a[2] + b[2]);
            ny += (a[2] - b[2]) * (a[0] + b[0]);
            nz += (a[0] - b[0]) * (a[1] + b[1]);
        }
        if !nz.is_finite() || nz.abs() <= POINT_EPS_SQ {
            return None;
        }
        let g = V2::new(-nx / nz, -ny / nz);
        let c = poly
            .iter()
            .map(|p| p[2] - g.dot(V2::new(p[0], p[1])))
            .sum::<f64>()
            / n as f64;
        (g.is_finite() && c.is_finite()).then_some(Plane { g, c })
    }
}

/// What the side of a convex piece lies on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Tag {
    /// The outline of the face itself.
    Own,
    /// A cut that is no line of the roof.
    Inner,
    /// The roof plane of another building: its part and face.
    Plane(usize, usize),
    /// The wall of another building: its part and the side of its outline.
    Wall(usize, usize),
    /// The side of a chimney or an opening.
    Block(usize),
    /// Where a dormer meets the plane of the roof it stands on.
    Host,
    /// Where a dormer's solid ends on the plane of the roof it stands on:
    /// the upright face under an end above the roof (MODEL-020). The
    /// dormer's part.
    End(usize),
}

/// A convex polygon, counter-clockwise; the tag names the side that starts
/// at the corner.
pub(crate) type Poly = Vec<(V2, Tag)>;

pub(crate) fn area(p: &Poly) -> f64 {
    area_by(p.len(), |i| p[i].0)
}

/// The part of `poly` with `n·p <= c`; the new side is tagged `tag`.
pub(crate) fn clip(poly: &Poly, n: V2, c: f64, tag: Tag) -> Poly {
    let mut out: Poly = Vec::with_capacity(poly.len() + 2);
    clip_into(poly, n, c, tag, &mut out);
    out
}

/// `clip` where the new side is the line two planes meet, on a wall line of
/// the other building: a side of `poly` that lies on that line (that wall,
/// or a cut that is no line, along its overhang) is that line too. Two
/// dormers whose walls touch: each face ends on the other's wall at the
/// height of the roof that starts from that wall, so the wall shows nothing
/// and the line is where the two planes meet, a gutter, over the walls and
/// over the overhangs beyond them, as with a gap between them (MODEL-018,
/// MODEL-010).
pub(crate) fn clip_meeting(poly: &Poly, n: V2, c: f64, tag: Tag) -> Poly {
    let mut out = clip(poly, n, c, tag);
    let m = out.len();
    for i in 0..m {
        let (a, b) = (out[i].0, out[(i + 1) % m].0);
        if matches!(out[i].1, Tag::Wall(..) | Tag::Inner | Tag::End(..))
            && (n.dot(a) - c).abs() <= POINT_EPS
            && (n.dot(b) - c).abs() <= POINT_EPS
        {
            out[i].1 = tag;
        }
    }
    out
}

/// `clip` written into `out`, whatever it held before. Whether tidying it
/// took a corner away.
fn clip_into(poly: &Poly, n: V2, c: f64, tag: Tag, out: &mut Poly) -> bool {
    out.clear();
    let m = poly.len();
    crate::work::tick(m);
    let Some(&first) = poly.first() else {
        return false;
    };
    let d_first = n.dot(first.0) - c;
    let (mut a, mut ta, mut da) = (first.0, first.1, d_first);
    for i in 0..m {
        let ((b, tb), db) = match poly.get(i + 1) {
            Some(&next) => (next, n.dot(next.0) - c),
            None => (first, d_first),
        };
        let (ia, ib) = (da <= POINT_EPS, db <= POINT_EPS);
        match (ia, ib) {
            (true, true) => out.push((a, ta)),
            (true, false) => {
                if da >= -POINT_EPS {
                    // On the line: the new side starts here.
                    out.push((a, tag));
                } else {
                    out.push((a, ta));
                    out.push((a + (b - a) * (da / (da - db)), tag));
                }
            }
            (false, true) => {
                if db < -POINT_EPS {
                    out.push((a + (b - a) * (da / (da - db)), ta));
                }
            }
            (false, false) => {}
        }
        (a, ta, da) = (b, tb, db);
    }
    tidy(out)
}

/// Sides without length go; a polygon without area is empty. Whether a
/// corner went: a polygon that keeps them all is as it was, and tidying
/// it again changes nothing.
fn tidy(p: &mut Poly) -> bool {
    let n = p.len();
    if n > 0 {
        let first = p[0].0;
        let mut kept = 0;
        for i in 0..n {
            let next = if i + 1 < n { p[i + 1].0 } else { first };
            let d = p[i].0 - next;
            if d.dot(d) > POINT_EPS_SQ {
                if kept < i {
                    p[kept] = p[i];
                }
                kept += 1;
            }
        }
        p.truncate(kept);
    }
    if p.len() < 3 || area(p) <= POINT_EPS_SQ {
        p.clear();
    }
    p.len() < n
}

/// A polygon cut by one side after the other: each cut gives what
/// [`clip_into`] gives, but a side no corner lies beyond copies nothing.
struct Cut<'a> {
    /// The polygon given, while nothing has changed it.
    given: &'a Poly,
    /// The polygon once something has.
    held: &'a mut Poly,
    next: &'a mut Poly,
    changed: bool,
    /// Tidying it changes nothing.
    tidied: bool,
}

impl<'a> Cut<'a> {
    fn new(given: &'a Poly, held: &'a mut Poly, next: &'a mut Poly) -> Self {
        Cut {
            given,
            held,
            next,
            changed: false,
            tidied: false,
        }
    }

    fn poly(&self) -> &Poly {
        if self.changed { self.held } else { self.given }
    }

    /// `clip_into` of the polygon in its own place. Whether anything is
    /// left of it.
    fn keep(&mut self, n: V2, c: f64, tag: Tag) -> bool {
        if self.poly().iter().all(|(q, _)| n.dot(*q) - c <= POINT_EPS) {
            // Every corner stays: only the tidying can change it.
            crate::work::tick(self.poly().len());
            if !self.tidied {
                if !self.changed {
                    self.held.clone_from(self.given);
                    self.changed = true;
                }
                self.tidied = !tidy(self.held);
            }
        } else {
            let from = if self.changed {
                &*self.held
            } else {
                self.given
            };
            self.tidied = !clip_into(from, n, c, tag, self.next);
            std::mem::swap(self.held, self.next);
            self.changed = true;
        }
        !self.poly().is_empty()
    }
}

/// Two polygons kept between cuts to save their allocations.
#[derive(Default)]
pub(crate) struct Scratch(Poly, Poly);

/// The outward normal and offset of side `i` of a convex polygon.
fn side(p: &Poly, i: usize) -> Option<(V2, f64)> {
    let (a, b) = (p[i].0, p[(i + 1) % p.len()].0);
    let u = (b - a).unit()?;
    let n = -u.left();
    Some((n, n.dot(a)))
}

/// What `a` and the convex `b` have in common; sides cut by `b` carry its
/// tags.
pub(crate) fn common(a: &Poly, b: &Poly) -> Poly {
    crate::work::tick(a.len() + b.len());
    // Two outlines whose boxes lie apart have nothing in common.
    if apart(&span(a), &span(b), POINT_EPS) {
        return Vec::new();
    }
    common_within(a, b, &sides(b), &mut Scratch::default()).to_vec()
}

/// A convex polygon with its box and sides found once, for `common` of
/// many outlines with it.
#[derive(Default)]
pub(crate) struct Convex {
    poly: Poly,
    span: [f64; 4],
    sides: Sides,
}

impl Convex {
    /// Makes it the polygon of `corners`, its sides cuts that are no line.
    pub(crate) fn set(&mut self, corners: [V2; 4]) {
        self.poly.clear();
        self.poly.extend(corners.map(|q| (q, Tag::Inner)));
        self.span = span(&self.poly);
        self.sides.clear();
        self.sides
            .extend((0..self.poly.len()).map(|i| side(&self.poly, i)));
    }

    /// `common(a, b)` of `b` this polygon, for an `a` with the box
    /// `span`: the same answer and steps, empty where they have nothing in
    /// common.
    pub(crate) fn common<'s>(
        &self,
        a: &'s Poly,
        span: &[f64; 4],
        scratch: &'s mut Scratch,
    ) -> &'s [(V2, Tag)] {
        crate::work::tick(a.len() + self.poly.len());
        if apart(span, &self.span, POINT_EPS) {
            return &[];
        }
        common_within(a, &self.poly, &self.sides, scratch)
    }
}

/// The sides of a convex polygon as `side` gives them, found once for
/// everything that is cut by it.
type Sides = Vec<Option<(V2, f64)>>;

fn sides(b: &Poly) -> Sides {
    (0..b.len()).map(|i| side(b, i)).collect()
}

/// `common` of two outlines whose boxes reach each other, with the sides
/// of `b`.
fn common_within<'s>(
    a: &'s Poly,
    b: &Poly,
    sides: &Sides,
    scratch: &'s mut Scratch,
) -> &'s [(V2, Tag)] {
    crate::work::tick(a.len() * sides.len());
    // Nothing of `a` is left by a side of `b` that the whole of `a` lies
    // beyond: asked before anything is built.
    if sides
        .iter()
        .flatten()
        .any(|(n, c)| a.iter().all(|(q, _)| n.dot(*q) - c > POINT_EPS))
    {
        return &[];
    }
    let mut cut = Cut::new(a, &mut scratch.0, &mut scratch.1);
    for (i, s) in sides.iter().enumerate() {
        let Some((n, c)) = *s else { continue };
        if !cut.keep(n, c, b[i].1) {
            return &[];
        }
    }
    if cut.changed { cut.held } else { a }
}

/// Every outline of `list` without `b`, in their order: `without` of each,
/// with nothing built anew while `b` meets none of them, and the outlines
/// it does not meet moved, not copied. Whether `b` met any of them.
pub(crate) fn all_without(list: &mut Vec<Poly>, b: &Poly) -> bool {
    let reach = span(b);
    let mut known: Option<Sides> = None;
    let mut scratch = Scratch::default();
    let mut first = None;
    for (i, t) in list.iter().enumerate() {
        crate::work::tick(t.len());
        if !apart(&span(t), &reach, POINT_EPS) {
            let sides = known.get_or_insert_with(|| sides(b));
            if !common_within(t, b, sides, &mut scratch).is_empty() {
                first = Some(i);
                break;
            }
        }
    }
    let (Some(first), Some(sides)) = (first, known) else {
        return false;
    };
    let mut rest = list.split_off(first).into_iter();
    if let Some(t) = rest.next() {
        cut_away(&t, &sides, &mut scratch, list);
    }
    for t in rest {
        crate::work::tick(t.len());
        if !apart(&span(&t), &reach, POINT_EPS)
            && !common_within(&t, b, &sides, &mut scratch).is_empty()
        {
            cut_away(&t, &sides, &mut scratch, list);
        } else {
            list.push(t);
        }
    }
    true
}

/// `a` without the convex `b`, as convex pieces; every cut is an inner one.
pub(crate) fn without(a: &Poly, b: &Poly) -> Vec<Poly> {
    if common(a, b).is_empty() {
        return vec![a.clone()];
    }
    let mut out = Vec::new();
    cut_away(a, &sides(b), &mut Scratch::default(), &mut out);
    out
}

/// `without` for an `a` that is known to have something in common with
/// the polygon of these sides, its pieces added to `out`. A corner within
/// `POINT_EPS` of a side's line is on it and in neither half: a half with no
/// corner beyond the line on its side is none. A strip narrower than that
/// along the line lies on one side, not on both: counted twice, each of
/// several cuts along one line would double it.
fn cut_away(a: &Poly, sides: &Sides, scratch: &mut Scratch, out: &mut Vec<Poly>) {
    let mut cut = Cut::new(a, &mut scratch.0, &mut scratch.1);
    for (n, c) in sides.iter().flatten().copied() {
        let rest = cut.poly();
        crate::work::tick(rest.len());
        let off = rest.iter().map(|(q, _)| n.dot(*q) - c);
        let (within, beyond) = off.fold((false, false), |(within, beyond), d| {
            (within || d < -POINT_EPS, beyond || d > POINT_EPS)
        });
        if beyond {
            let part = clip(rest, -n, -c, Tag::Inner);
            if !part.is_empty() {
                crate::work::hold(1);
                out.push(part);
            }
            if !within {
                break;
            }
        }
        if !cut.keep(n, c, Tag::Inner) {
            break;
        }
    }
}

/// The stretches of the side `a b` of something cut away that a piece of
/// `pieces` lies against from outside with a side that is a cut: where
/// the face ends there by itself nothing was cut away. `boxes` are the
/// boxes of `pieces`: a piece whose box lies more than `POINT_EPS_X16`
/// from that of `a b` has no side within the `POINT_EPS_X4` asked of it.
pub(crate) fn against(pieces: &[Poly], boxes: &[[f64; 4]], a: V2, b: V2) -> Vec<(V2, V2)> {
    let Some(u) = (b - a).unit() else {
        return Vec::new();
    };
    let len = (b - a).len();
    let reach = boxed(&[a, b]);
    let mut out = Vec::new();
    crate::work::tick(pieces.len());
    for (p, m) in pieces.iter().zip(boxes) {
        if apart(m, &reach, POINT_EPS_X16) {
            continue;
        }
        let n = p.len();
        crate::work::tick(n);
        for i in 0..n {
            let (q, r) = (p[i].0, p[(i + 1) % n].0);
            if p[i].1 == Tag::Own
                || (r - q).dot(u) >= 0.0
                || u.cross(q - a).abs() > POINT_EPS_X4
                || u.cross(r - a).abs() > POINT_EPS_X4
            {
                continue;
            }
            let (s, t) = (u.dot(q - a), u.dot(r - a));
            let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(len));
            if hi - lo > POINT_EPS {
                out.push((a + u * lo, a + u * hi));
            }
        }
    }
    out
}

/// A simple polygon without doubled or straight corners, counter-clockwise.
pub(crate) fn clean(pts: &[V2]) -> Vec<V2> {
    let mut p: Vec<V2> = Vec::with_capacity(pts.len());
    for &q in pts {
        if p.last().is_none_or(|l| (*l - q).len() > POINT_EPS) {
            p.push(q);
        }
    }
    while p.len() > 1 && (p[0] - p[p.len() - 1]).len() <= POINT_EPS {
        p.pop();
    }
    loop {
        let n = p.len();
        crate::work::tick(n);
        if n < 3 {
            return Vec::new();
        }
        let straight = (0..n).find(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (u, v) = (b - a, c - b);
            u.cross(v).abs() <= POINT_EPS * (u.len() + v.len()) && u.dot(v) > 0.0
        });
        match straight {
            Some(i) => {
                p.remove(i);
            }
            None => break,
        }
    }
    if signed_area(&p) < 0.0 {
        p.reverse();
    }
    p
}

/// The triangles of the simple polygon `p` (ear clipping); a side of a
/// triangle that is side `i` of `p` is tagged by `outer(i)`, a diagonal is
/// an inner cut. Each has an area (MODEL-018); an outline that cannot be cut
/// so, a slot or a strip no wider than a point in it, is cut with any ear
/// that turns left.
pub(crate) fn triangles(p: &[V2], outer: impl Fn(usize) -> Tag) -> Result<Vec<Poly>, RoofError> {
    ears(p, &outer, true).or_else(|_| ears(p, &outer, false))
}

/// The ears of `p`, one after the other, each a corner less. `wide`: three
/// corners in line, as `clean` asks it, are no ear, and no corner lies within
/// `POINT_EPS` of an ear's new side: cut off there it would be left in line.
fn ears(p: &[V2], outer: &impl Fn(usize) -> Tag, wide: bool) -> Result<Vec<Poly>, RoofError> {
    let n = p.len();
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let tag = |a: usize, b: usize| {
        if (a + 1) % n == b {
            outer(a)
        } else {
            Tag::Inner
        }
    };
    while idx.len() > 3 {
        let m = idx.len();
        let ear = (0..m).find(|&k| {
            crate::work::tick(m);
            let (a, b, c) = (p[idx[(k + m - 1) % m]], p[idx[k]], p[idx[(k + 1) % m]]);
            let (u, v) = (b - a, c - b);
            let least = if wide {
                POINT_EPS * (u.len() + v.len())
            } else {
                POINT_EPS_SQ
            };
            if u.cross(v) <= least {
                return false;
            }
            // No other corner inside the ear or on its new side, within
            // `POINT_EPS` of a side; of one shorter than a metre too, or a slot a
            // tenth of a millimetre wide shuts every ear beside it.
            let mut near = [u, v, a - c].map(|s| -POINT_EPS * s.len().min(1.0));
            if wide {
                near[2] = -POINT_EPS * (a - c).len();
            }
            idx.iter().all(|&j| {
                let q = p[j];
                if [a, b, c].iter().any(|v| (*v - q).len() <= POINT_EPS) {
                    return true;
                }
                let (d1, d2, d3) = (
                    (b - a).cross(q - a),
                    (c - b).cross(q - b),
                    (a - c).cross(q - c),
                );
                !(d1 >= near[0] && d2 >= near[1] && d3 >= near[2])
            })
        });
        let Some(k) = ear else {
            return Err(RoofError::Internal(
                "a face could not be cut into triangles",
            ));
        };
        let (ia, ib, ic) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
        out.push(vec![
            (p[ia], tag(ia, ib)),
            (p[ib], tag(ib, ic)),
            (p[ic], tag(ic, ia)),
        ]);
        idx.remove(k);
    }
    if idx.len() == 3 {
        let (ia, ib, ic) = (idx[0], idx[1], idx[2]);
        out.push(vec![
            (p[ia], tag(ia, ib)),
            (p[ib], tag(ib, ic)),
            (p[ic], tag(ic, ia)),
        ]);
    }
    Ok(out
        .into_iter()
        .map(|mut t| {
            tidy(&mut t);
            t
        })
        .filter(|t| !t.is_empty())
        .collect())
}

/// Where `p` lies in the simple polygon `poly`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Where {
    Inside,
    OnSide,
    Outside,
}

pub(crate) fn locate(poly: &[V2], p: V2) -> Where {
    let n = poly.len();
    crate::work::tick(n);
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        // Farther from the side's box than twice the tolerance it is not
        // on the side; the distance is asked only near it.
        let r = POINT_EPS_X8;
        let near = p.x >= a.x.min(b.x) - r
            && p.x <= a.x.max(b.x) + r
            && p.y >= a.y.min(b.y) - r
            && p.y <= a.y.max(b.y) + r;
        if near && crate::predicates::segment_distance2(p, a, b) <= POINT_EPS_X16 * POINT_EPS {
            return Where::OnSide;
        }
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if x > p.x {
                inside = !inside;
            }
        }
    }
    if inside {
        Where::Inside
    } else {
        Where::Outside
    }
}

/// How far `p` lies from the simple polygon `poly`, 0 in it and on its sides
/// (`locate`); `None` farther off than `by`.
pub(crate) fn distance_within(poly: &[V2], p: V2, by: f64) -> Option<f64> {
    crate::work::tick(poly.len());
    let beyond = |of: fn(&V2) -> f64| {
        poly.iter().all(|q| of(q) - of(&p) > by) || poly.iter().all(|q| of(&p) - of(q) > by)
    };
    if beyond(|q| q.x) || beyond(|q| q.y) {
        return None;
    }
    if locate(poly, p) != Where::Outside {
        return Some(0.0);
    }
    let n = poly.len();
    let away = (0..n)
        .map(|i| crate::predicates::segment_distance2(p, poly[i], poly[(i + 1) % n]))
        .fold(f64::INFINITY, f64::min)
        .sqrt();
    (away <= by).then_some(away)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face with a slot 0.12 mm wide and 0.36 mm high in its side: every
    /// ear along that side passes the slot's corners, and is one all the
    /// same. The triangles have the area of the face.
    #[test]
    fn a_face_with_a_slot_a_tenth_of_a_millimetre_wide_is_cut_into_triangles() {
        let p = [
            (14.856080193, -0.654027015),
            (13.566802979, 2.025920217),
            (13.566802979, 1.680378334),
            (13.566921355, 1.680378334),
            (13.566802979, 1.680021128),
            (13.566802979, -0.654027015),
        ]
        .map(|(x, y)| V2::new(x, y));
        let cut = triangles(&p, |_| Tag::Own).unwrap();
        let sum: f64 = cut.iter().map(area).sum();
        assert_eq!(cut.len(), 4);
        assert!((sum - signed_area(&p)).abs() <= 1e-12, "{sum}");
    }

    /// `p` cut into triangles: their areas sum to its area, none is lower
    /// than a point is wide, and each side of `p` is the side of exactly one.
    fn cut_whole(name: &str, p: &[V2]) {
        let cut = triangles(p, |i| Tag::Wall(0, i)).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let (sum, whole) = (cut.iter().map(area).sum::<f64>(), signed_area(p));
        assert!(
            (sum - whole).abs() <= 1e-9 * whole,
            "{name}: {sum} of {whole}"
        );
        let mut on = vec![0; p.len()];
        for t in &cut {
            let n = t.len();
            let longest = (0..n)
                .map(|i| (t[(i + 1) % n].0 - t[i].0).len())
                .fold(0.0, f64::max);
            let high = 2.0 * area(t) / longest;
            assert!(high > POINT_EPS, "{name}: a triangle {high:e} m high");
            for (i, (a, tag)) in t.iter().enumerate() {
                let b = t[(i + 1) % n].0;
                if let Tag::Wall(_, w) = *tag {
                    assert!(
                        *a == p[w] && b == p[(w + 1) % p.len()],
                        "{name}: side {w} is not whole"
                    );
                    on[w] += 1;
                }
            }
        }
        assert!(on.iter().all(|c| *c == 1), "{name}: sides {on:?}");
    }

    /// MODEL-018, MODEL-012: outlines with two walls (a Z) and three walls
    /// (a comb) on one line, turned, as the turning leaves them and rounded to
    /// millimetres, from every start corner and mirrored. Two walls in line and
    /// the corner between them are no ear.
    #[test]
    fn walls_in_one_line_are_cut_into_triangles_that_have_an_area() {
        let z = [
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 6.0),
            (16.0, 6.0),
            (16.0, 12.0),
            (9.0, 12.0),
            (9.0, 6.0),
            (0.0, 6.0),
        ];
        let comb = [
            (0.0, 0.0),
            (15.0, 0.0),
            (15.0, 6.0),
            (12.0, 6.0),
            (12.0, 4.0),
            (9.0, 4.0),
            (9.0, 6.0),
            (6.0, 6.0),
            (6.0, 4.0),
            (3.0, 4.0),
            (3.0, 6.0),
            (0.0, 6.0),
        ];
        for (shape, pts) in [("Z", &z[..]), ("comb", &comb[..])] {
            for deg in [0.0_f64, 10.0, 20.0, 40.0, 53.0, 70.0, 137.0] {
                for (grid, digits) in [("as turned", None), ("in mm", Some(1e3))] {
                    for mirrored in [false, true] {
                        let (sin, cos) = deg.to_radians().sin_cos();
                        let mut p: Vec<V2> = pts
                            .iter()
                            .map(|&(x, y)| {
                                let q = V2::new(3.0 + cos * x - sin * y, sin * x + cos * y - 1.0);
                                let q = digits.map_or(q, |d: f64| {
                                    V2::new((q.x * d).round() / d, (q.y * d).round() / d)
                                });
                                V2::new(if mirrored { -q.x } else { q.x }, q.y)
                            })
                            .collect();
                        if mirrored {
                            p.reverse();
                        }
                        for start in 0..p.len() {
                            cut_whole(
                                &format!("{shape}, {deg}, {grid}, mirrored {mirrored}, {start}"),
                                &p,
                            );
                            p.rotate_left(1);
                        }
                    }
                }
            }
        }
    }

    /// A regular outline of 250 walls with a joint in the middle of each, 500
    /// corners, every other one of them in line with its neighbours.
    #[test]
    fn five_hundred_corners_with_joints_are_cut_into_triangles() {
        let at = |i: usize| {
            let (sin, cos) = (std::f64::consts::TAU * i as f64 / 250.0).sin_cos();
            V2::new(50.0 * cos, 50.0 * sin)
        };
        let p: Vec<V2> = (0..250)
            .flat_map(|i| [at(i), (at(i) + at(i + 1)) * 0.5])
            .collect();
        cut_whole("500 corners", &p);
    }

    /// An outline all of whose corners lie on one line within a point has no
    /// ear with an area; it is cut as far as it goes, and the cutting ends.
    #[test]
    fn an_outline_without_an_area_ends_the_cutting() {
        for n in 3..12 {
            let p: Vec<V2> = (0..n)
                .map(|i| {
                    let x = i as f64;
                    V2::new(x, 0.1 * POINT_EPS * x * (x - n as f64))
                })
                .collect();
            let cut = triangles(&p, |_| Tag::Own).unwrap_or_default();
            assert!(cut.iter().map(area).sum::<f64>() < 1e-4, "{n}");
        }
    }

    /// A strip of 5 m by 0.8 of `POINT_EPS` along the line y = 0, its ends
    /// slanted by a millimetre (upright they would have no length), and ten
    /// times a piece below that line that reaches past both its ends, with a
    /// corner in the middle of its upper side: two sides on one line, as the
    /// pieces of a cut plane have them. Every corner of the strip is on the
    /// line, so none of it lies beyond either side and nothing is left.
    /// Given to both halves at each side the strip was left twice by each
    /// piece, 1024 times by ten.
    #[test]
    fn a_strip_thinner_than_a_point_is_not_doubled_by_the_cuts_along_it() {
        let corners = |from: (f64, f64), to: (f64, f64)| -> Poly {
            let at = [
                (from.0, from.1),
                (to.0, from.1),
                (to.0, to.1),
                (from.0, to.1),
            ];
            at.map(|(x, y)| (V2::new(x, y), Tag::Inner)).to_vec()
        };
        let half = 0.4 * POINT_EPS;
        let mut strip = corners((0.0, -half), (5.0, half));
        strip[2].0.x += 1e-3;
        strip[3].0.x += 1e-3;
        let mut below = corners((-1.0, -1.0), (6.0, 0.0));
        below.insert(3, (V2::new(2.5, 0.0), Tag::Inner));
        let mut left = vec![strip];
        for _ in 0..10 {
            left = left.iter().flat_map(|p| without(p, &below)).collect();
        }
        assert!(left.is_empty(), "{} pieces", left.len());
    }

    thread_local! {
        static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    /// Every piece a cut leaves is counted as held, 128 steps for its some 200
    /// bytes (INP-004): a square with a square cut out of its middle is four
    /// pieces. Without them the cut is a few steps for each of its corners.
    #[test]
    fn the_pieces_of_a_cut_are_counted_as_held() {
        let square = |from: f64, to: f64| -> Poly {
            let at = [(from, from), (to, from), (to, to), (from, to)];
            at.map(|(x, y)| (V2::new(x, y), Tag::Inner)).to_vec()
        };
        let (whole, middle) = (square(0.0, 3.0), square(1.0, 2.0));
        STEPS.with(|s| s.set(0));
        let charge = |n: u64| STEPS.with(|s| s.set(s.get() + n));
        let pieces = crate::work::metered(charge, || without(&whole, &middle));
        assert_eq!(pieces.len(), 4);
        let steps = STEPS.with(std::cell::Cell::get);
        assert!(steps >= 128 * 4, "{steps} steps");
    }

    /// `against` with the box test skipping nothing.
    fn against_unfiltered(pieces: &[Poly], a: V2, b: V2) -> Vec<(V2, V2)> {
        let all = [
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::INFINITY,
        ];
        against(pieces, &vec![all; pieces.len()], a, b)
    }

    /// The box test of `against` (P2) skips no piece that has a side
    /// within `POINT_EPS_X4` of the side asked: pieces just inside and
    /// outside both tolerances, beside and beyond its ends, give what they
    /// give with no box test.
    #[test]
    fn against_box_test_skips_only_what_cannot_lie_against() {
        let (a, b) = (V2::new(0.0, 0.0), V2::new(1.0, 0.0));
        let offsets = [0.0, 3.9, 4.0, 4.1, 15.9, 16.0, 16.1, 20.0];
        let mut found = false;
        for &dy in &offsets {
            for &dx in &[0.0, 15.9, 16.0, 16.1] {
                for sign in [1.0, -1.0] {
                    let (y, x) = (sign * dy * POINT_EPS, 1.0 + dx * POINT_EPS);
                    // A square below the side whose top runs back along it,
                    // and one beyond its end.
                    let square = |x0: f64, x1: f64| -> Poly {
                        [
                            V2::new(x0, y - 1.0),
                            V2::new(x1, y - 1.0),
                            V2::new(x1, y),
                            V2::new(x0, y),
                        ]
                        .into_iter()
                        .map(|q| (q, Tag::Inner))
                        .collect()
                    };
                    let pieces = vec![square(0.25, 0.75), square(x, x + 1.0)];
                    let boxes: Vec<[f64; 4]> = pieces.iter().map(span).collect();
                    found |= !against(&pieces, &boxes, a, b).is_empty();
                    assert_eq!(
                        against(&pieces, &boxes, a, b),
                        against_unfiltered(&pieces, a, b),
                        "dy {dy}, dx {dx}, sign {sign}"
                    );
                }
            }
        }
        assert!(found, "some of the pieces lie against the side");
    }

    /// Cutting by one side after the other gives, bit for bit, what cutting
    /// a copy by every side gives: triangles against triangles and bands
    /// that share corners, sides and lines with them, up to and past
    /// `POINT_EPS`. And nothing is lost or counted twice by it: what is cut
    /// away and what is common are as large as the whole, but for a strip
    /// `POINT_EPS` high along each of the cuts, none longer than the polygon
    /// is round.
    #[test]
    fn a_side_that_cuts_nothing_changes_nothing() {
        let plain_common = |a: &Poly, b: &Poly| -> Poly {
            // Boxes apart, or all of `a` beyond one side: nothing.
            let beyond = |(n, c): &(V2, f64)| a.iter().all(|(q, _)| n.dot(*q) - c > POINT_EPS);
            if apart(&span(a), &span(b), POINT_EPS) || sides(b).iter().flatten().any(beyond) {
                return Vec::new();
            }
            let mut out = a.clone();
            for (i, s) in sides(b).iter().enumerate() {
                let Some((n, c)) = *s else { continue };
                out = clip(&out, n, c, b[i].1);
                if out.is_empty() {
                    break;
                }
            }
            out
        };
        let plain_without = |a: &Poly, b: &Poly| -> Vec<Poly> {
            if plain_common(a, b).is_empty() {
                return vec![a.clone()];
            }
            let (mut rest, mut out) = (a.clone(), Vec::new());
            for (n, c) in sides(b).iter().flatten().copied() {
                // Which half has a corner that is not on the line.
                let off: Vec<f64> = rest.iter().map(|(q, _)| n.dot(*q) - c).collect();
                if off.iter().any(|d| *d > POINT_EPS) {
                    out.push(clip(&rest, -n, -c, Tag::Inner));
                    if off.iter().all(|d| *d >= -POINT_EPS) {
                        break;
                    }
                }
                rest = clip(&rest, n, c, Tag::Inner);
                if rest.is_empty() {
                    break;
                }
            }
            out.retain(|p| !p.is_empty());
            out
        };
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut unit = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut met, mut cut) = (0, 0);
        for case in 0..40_000 {
            // Corners on a coarse net, some of them a hair off it.
            let mut corner = |k: usize| {
                let mut v = || {
                    let hair =
                        [0.0, 0.0, 0.0, 0.5, 0.99, 1.01, -0.99, -3.0][(unit() * 8.0) as usize % 8];
                    (unit() * 4.0).floor() + hair * POINT_EPS
                };
                (V2::new(v(), v()), Tag::Block(k))
            };
            let mut poly = |of: usize| -> Poly {
                let mut p: Poly = (0..3).map(|k| corner(of + k)).collect();
                if area(&p) < 0.0 {
                    p.reverse();
                }
                p
            };
            let a = poly(0);
            let mut b = poly(3);
            if case % 3 == 0
                && let Some(n) = (b[1].0 - b[0].0).unit().map(V2::left)
            {
                // A narrow band along a side.
                let (p, q) = (b[0].0, b[1].0);
                b = [p, q, q + n * 1e-4, p + n * 1e-4]
                    .map(|q| (q, Tag::Inner))
                    .to_vec();
            }
            let want = plain_common(&a, &b);
            assert_eq!(common(&a, &b), want, "case {case}");
            let left = without(&a, &b);
            assert_eq!(left, plain_without(&a, &b), "case {case}");
            let round = |p: &Poly| -> f64 {
                let sides = p.iter().zip(p.iter().cycle().skip(1));
                sides.map(|((q, _), (r, _))| (*r - *q).len()).sum()
            };
            let lost = area(&a) - area(&want) - left.iter().map(area).sum::<f64>();
            let within = POINT_EPS * round(&a) * b.len() as f64;
            assert!(lost.abs() <= within, "case {case}: {lost} m² lost");
            met += usize::from(!want.is_empty());
            cut += usize::from(left.len() > 1);
        }
        assert!(met > 5_000 && cut > 5_000, "{met} met, {cut} cut");
    }
}
