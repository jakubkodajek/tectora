//! Narrow strips taken out of the cut faces, the lines carried over
//! them, and the naming of the lines where two planes meet.

use crate::geom::boxes::{apart, boxed, span};
use crate::geom::poly::all_without;
use crate::geom::poly::{Plane, Poly, Tag, area};
use crate::geom::sets;
use crate::predicates::{BESIDE_EPS, DRAWN_EPS, POINT_EPS, SURFACE_EPS, V2, flat, square_as_drawn};
use crate::predicates::{POINT_EPS_SQ, POINT_EPS_X4};
use crate::roof::{Line, LineKind};

use super::cut::Named;
use super::hidden::face_beside;
use super::pairs::hull;
use super::prepare::Part;
use super::{Block, BlockKind, Building, JoinedLine, PIECE_EPS, Piece};
use crate::geom::grid::Grid;

/// The sine of a degree (MODEL-018: a face narrowing to a corner of more
/// than a degree on a line keeps its roof there, and is no strip).
pub(super) const CORNER_SIN: f64 = 0.017_452_406_437_283_51;

/// The convex pieces of one face without the strips narrower than drawn
/// that the join left of it (MODEL-018): a strip of roof narrower than
/// `DRAWN_EPS` is no roof and carries no lines. A strip is what lies
/// between two sides of the outline of the pieces that face each other and
/// run side by side within `DRAWN_EPS` of each other, as lines do
/// (MODEL-018): each side taken as its whole side (the sides of its
/// direction on the line through it, each on the other's line to
/// `PIECE_EPS`, that touch), over the stretch the two whole sides share,
/// longer than `DRAWN_EPS`, within `DRAWN_EPS` at both of its ends,
/// measured in plan. A face that narrows to a corner is no strip: two sides
/// that meet at an end of what they share at more than a degree bound a
/// corner, however short they are. At least one of the two sides is one the
/// join made: a face's own outline is its building's roof (MODEL-001 to
/// MODEL-017). A strip no wider than `PIECE_EPS` is the join's rounding,
/// not drawn: the lines where faces meet are found along it. Nor is a strip
/// both of whose sides end on another roof or the host: there the lines
/// side by side decide. But a strip between two upright faces facing each
/// other (two walls, or a wall and the upright face under a raised dormer
/// end) is a slot that is no roof: no roof meets either wall there, so it
/// carries no abutment on either and nothing is carried over it.
pub(super) fn without_narrow_strips(pieces: &mut Vec<Poly>, marks: &[(V2, V2, Tag)]) -> Vec<Carry> {
    let out = outline_sides(pieces, marks);
    if out.iter().all(|s| s.own) {
        return Vec::new();
    }
    // A side where the face ends on an upright face: a wall, or the
    // upright face under a raised dormer end.
    let upright = |s: &Side| matches!(s.ends, Some(Tag::Wall(..) | Tag::End(..)));
    let (strips, carries) = strips_of(&out, |si, sj| {
        !(si.own && sj.own)
            && (!(si.ends.is_some() && sj.ends.is_some()) || upright(si) && upright(sj))
    });
    for strip in &strips {
        all_without(pieces, strip);
    }
    long_carries(&carries)
}

/// The strips between the pairs of sides of `out` that `asked` names, and the
/// lines they carry over.
fn strips_of(out: &[Side], asked: impl Fn(&Side, &Side) -> bool) -> (Vec<Poly>, Vec<Carry>) {
    let (group, pairs) = side_pairs(out, asked);
    let (mut strips, mut carries) = (Vec::new(), Vec::new());
    for (i, j) in pairs {
        crate::work::tick(out.len());
        strip_between(out, &group, i, j, &mut strips, &mut carries);
    }
    (strips, carries)
}

/// The pieces of one face, the chimneys and openings cut out, without the strips
/// narrower than drawn beside those (MODEL-018, MODEL-019): a strip as above
/// between the side of a block (`Tag::Block` of `marks`) and the face's own outline,
/// a line where it ends on another roof, a wall or its host, or another block. It
/// carries no line: the one on its other side is taken along the block. Where the
/// roof goes on in one plane past the face's own side, asked by `goes_on` of the
/// middle of that side beside the block and the way out of the face, the two are
/// one roof and no strip. The strips, each with the plan it took of the face.
pub(super) fn without_strips_beside_blocks(
    pieces: &mut Vec<Poly>,
    marks: &[(V2, V2, Tag)],
    goes_on: impl Fn(V2, V2) -> bool,
) -> Vec<(Poly, f64)> {
    let out = outline_sides(pieces, marks);
    let block = |s: &Side| matches!(s.ends, Some(Tag::Block(_)));
    let seam = |own: &Side, by: &Side| {
        let (s, t) = (place_on(own, by.a).0, place_on(own, by.b).0);
        let k = 0.5 * (s.min(t).max(0.0) + s.max(t).min(1.0));
        let d = own.b - own.a;
        d.unit().is_some_and(|u| goes_on(own.a + d * k, -u.left()))
    };
    let (strips, _) = strips_of(&out, |si, sj| {
        let ends = |s: &Side| s.own || s.ends.is_some();
        (block(si) || block(sj))
            && ends(si)
            && ends(sj)
            && !(si.own && seam(si, sj) || sj.own && seam(sj, si))
    });
    let plan = |of: &[Poly]| of.iter().map(area).sum::<f64>();
    strips
        .into_iter()
        .filter_map(|strip| {
            let before = plan(pieces);
            all_without(pieces, &strip);
            let took = before - plan(pieces);
            (took > 0.0).then_some((strip, took))
        })
        .collect()
}

// The sides of the outline: the stretches of the pieces' sides that no
// other piece lies against, with whether they are the face's own.
struct Side {
    a: V2,
    b: V2,
    own: bool,
    /// Where the face ends on another roof, wall or its host: the
    /// mark it lies on.
    ends: Option<Tag>,
    /// A cut that is no line: a face of the roof lies beyond it.
    inner: bool,
}

/// The sides of the outline of `pieces`.
fn outline_sides(pieces: &[Poly], marks: &[(V2, V2, Tag)]) -> Vec<Side> {
    // The mark of where the face ends on something that a side lies on.
    let mut filed = Grid::new();
    for (ma, mb, _) in marks
        .iter()
        .filter(|_| marks.len() > crate::geom::grid::FEW)
    {
        filed.push(&boxed(&[*ma, *mb]));
    }
    let ends_on = |q: V2, r: V2| {
        let near = if marks.len() > crate::geom::grid::FEW {
            filed.near(&grown(boxed(&[q, r]), POINT_EPS_X4))
        } else {
            (0..marks.len()).collect()
        };
        near.into_iter().find_map(|i| {
            let (ma, mb, tag) = marks[i];
            let u = (mb - ma).unit()?;
            let len = (mb - ma).len();
            let (s, t) = (u.dot(q - ma), u.dot(r - ma));
            (matches!(
                tag,
                Tag::Plane(..) | Tag::Wall(..) | Tag::End(..) | Tag::Host | Tag::Block(..)
            ) && u.cross(q - ma).abs() <= POINT_EPS_X4
                && u.cross(r - ma).abs() <= POINT_EPS_X4
                && s.max(t).min(len) - s.min(t).max(0.0) > POINT_EPS)
                .then_some(tag)
        })
    };
    let boxes: Vec<[f64; 4]> = pieces.iter().map(span).collect();
    // Only pieces whose box reaches a side can lie against it.
    let mut grid = Grid::new();
    for m in &boxes {
        grid.push(m);
    }
    let mut out: Vec<Side> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let n = p.len();
        for k in 0..n {
            let ((q, tag), r) = (p[k], p[(k + 1) % n].0);
            let Some(u) = (r - q).unit() else { continue };
            let len = (r - q).len();
            let m = boxed(&[q, r]);
            let mut cover: Vec<(f64, f64)> = Vec::new();
            for j in grid.near(&grown(m, POINT_EPS_X4)) {
                let (Some(o), Some(bj)) = (pieces.get(j), boxes.get(j)) else {
                    continue;
                };
                crate::work::tick(1);
                if j == i || apart(&m, bj, POINT_EPS_X4) {
                    continue;
                }
                let no = o.len();
                for h in 0..no {
                    let (s, t) = (o[h].0, o[(h + 1) % no].0);
                    if (t - s).dot(u) >= 0.0
                        || u.cross(s - q).abs() > POINT_EPS_X4
                        || u.cross(t - q).abs() > POINT_EPS_X4
                    {
                        continue;
                    }
                    let (x, y) = (u.dot(s - q), u.dot(t - q));
                    cover.push((x.min(y), x.max(y)));
                }
            }
            cover.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut at = 0.0;
            for (lo, hi) in cover.into_iter().chain([(len, len)]) {
                if lo - at > POINT_EPS {
                    let (a, b) = (q + u * at, q + u * lo.min(len));
                    out.push(Side {
                        a,
                        b,
                        own: tag == Tag::Own,
                        ends: if tag == Tag::Own { None } else { ends_on(a, b) },
                        inner: tag == Tag::Inner,
                    });
                }
                at = at.max(hi);
                if at >= len {
                    break;
                }
            }
        }
    }
    out
}

/// The box `m` grown by `by` on every side.
fn grown(m: [f64; 4], by: f64) -> [f64; 4] {
    [m[0] - by, m[1] - by, m[2] + by, m[3] + by]
}

/// Where `p` lies along side `k` (0 to 1) and how far from its line.
fn place_on(k: &Side, p: V2) -> (f64, f64) {
    let d = k.b - k.a;
    let t = (p - k.a).dot(d) / d.dot(d);
    (t, (p - (k.a + d * t)).len())
}

/// Whether side `m` lies on the line of side `k` and within it, to
/// `PIECE_EPS`.
fn lies_on(k: &Side, m: &Side) -> bool {
    let ((s, ds), (t, dt)) = (place_on(k, m.a), place_on(k, m.b));
    let len = (k.b - k.a).len();
    ds <= PIECE_EPS
        && dt <= PIECE_EPS
        && s.min(t) * len <= len + PIECE_EPS
        && s.max(t) * len >= -PIECE_EPS
}

/// The sides of `out` grouped into whole sides (by the first of each
/// group), and the pairs of sides that face each other, `asked` names and may
/// bound a strip.
fn side_pairs(
    out: &[Side],
    asked: impl Fn(&Side, &Side) -> bool,
) -> (Vec<usize>, Vec<(usize, usize)>) {
    let n = out.len();
    let mut root: Vec<usize> = (0..n).collect();
    let sides: Vec<[f64; 4]> = out.iter().map(|s| boxed(&[s.a, s.b])).collect();
    let mut by_side = Grid::new();
    for m in &sides {
        by_side.push(m);
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        for j in by_side.near(&grown(sides[i], DRAWN_EPS + SURFACE_EPS)) {
            if j <= i || j >= n {
                continue;
            }
            crate::work::tick(1);
            if apart(&sides[i], &sides[j], DRAWN_EPS + SURFACE_EPS) {
                continue;
            }
            let (si, sj) = (&out[i], &out[j]);
            let along = (si.b - si.a).dot(sj.b - sj.a);
            if along > 0.0 && lies_on(si, sj) && lies_on(sj, si) {
                let (x, y) = (sets::root(&mut root, i), sets::root(&mut root, j));
                root[x.max(y)] = x.min(y);
            } else if along < 0.0 && asked(si, sj) {
                pairs.push((i, j));
            }
        }
    }
    let group: Vec<usize> = (0..n).map(|k| sets::root(&mut root, k)).collect();
    (group, pairs)
}

/// The strip between the sides `i` and `j` of `out`, if they bound one,
/// into `strips`, and the line it carries over to the face beyond into
/// `carries`.
fn strip_between(
    out: &[Side],
    group: &[usize],
    i: usize,
    j: usize,
    strips: &mut Vec<Poly>,
    carries: &mut Vec<Carry>,
) {
    let n = out.len();
    let (si, sj) = (&out[i], &out[j]);
    let len = (si.b - si.a).len();
    let ((sa, da), (sb, db)) = (place_on(si, sj.a), place_on(si, sj.b));
    if (sb - sa).abs() * len <= POINT_EPS || da.min(db) > DRAWN_EPS + len {
        return;
    }
    // The other side lies on the inner side of this one, where the
    // pieces are (they are counter-clockwise).
    let inner = (si.b - si.a).left();
    if inner.dot((sj.a + sj.b) * 0.5 - si.a) <= 0.0 {
        return;
    }
    // The two whole sides along `si`, and the stretch they share.
    let extent = |k: usize| {
        (0..n)
            .filter(|&m| group[m] == group[k])
            .flat_map(|m| [place_on(si, out[m].a).0, place_on(si, out[m].b).0])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| {
                (a.min(t), b.max(t))
            })
    };
    let ((ilo, ihi), (jlo, jhi)) = (extent(i), extent(j));
    let (clo, chi) = (ilo.max(jlo), ihi.min(jhi));
    let along_j = |s: f64| (s - sa) / (sb - sa);
    let at_j = |s: f64| sj.a + (sj.b - sj.a) * along_j(s);
    let far = |s: f64| place_on(si, at_j(s)).1;
    let shared = (chi - clo) * len;
    let (near, wide) = (far(clo).min(far(chi)), far(clo).max(far(chi)));
    // Two sides that meet at an end of what they share at more than
    // a degree are a corner of the face, however short they are.
    let ui = (si.b - si.a) * (1.0 / len);
    let uj = (sj.b - sj.a) * (1.0 / (sj.b - sj.a).len());
    let corner = near <= PIECE_EPS && ui.cross(uj).abs() > CORNER_SIN;
    if shared.is_nan()
        || shared <= DRAWN_EPS
        || wide > DRAWN_EPS + SURFACE_EPS
        || wide <= PIECE_EPS
        || corner
    {
        return;
    }
    // What lies between the two sides over the stretch both of them
    // have of it.
    let (c0, c1) = (sa.min(sb).max(0.0).max(clo), sa.max(sb).min(1.0).min(chi));
    if (c1 - c0) * len <= POINT_EPS {
        return;
    }
    let at_i = |s: f64| si.a + (si.b - si.a) * s;
    let strip: Poly = hull(&[at_i(c0), at_i(c1), at_j(c0), at_j(c1)])
        .into_iter()
        .map(|q| (q, Tag::Inner))
        .collect();
    if area(&strip) > POINT_EPS_SQ {
        strips.push(strip);
        // The line on one side goes to the face beyond the other.
        let line_of = |k: &Side| if k.own { Some(Tag::Own) } else { k.ends };
        let beyond = |k: &Side| k.inner && k.ends.is_none();
        // Square across to the other side's line.
        let onto = |k: &Side, p: V2| {
            let d = k.b - k.a;
            k.a + d * ((p - k.a).dot(d) / d.dot(d))
        };
        if let (Some(tag), true) = (line_of(si), beyond(sj)) {
            carries.push(Carry {
                from: (at_i(c0), at_i(c1)),
                to: (onto(sj, at_i(c0)), onto(sj, at_i(c1))),
                tag,
            });
        } else if let (Some(tag), true) = (line_of(sj), beyond(si)) {
            carries.push(Carry {
                from: (at_j(c1), at_j(c0)),
                to: (onto(si, at_j(c1)), onto(si, at_j(c0))),
                tag,
            });
        }
    }
}

// Only over more than `DRAWN_EPS` in all, the carries of one line that
// touch taken together: a shorter stretch is no line as drawn, and
// where the pieces part it depends on the pose.
fn long_carries(carries: &[Carry]) -> Vec<Carry> {
    let m = carries.len();
    let mut root: Vec<usize> = (0..m).collect();
    for i in 0..m {
        for j in i + 1..m {
            let (p, q) = (&carries[i].from, &carries[j].from);
            let Some(u) = (p.1 - p.0).unit() else {
                continue;
            };
            let (s, t) = (u.dot(q.0 - p.0), u.dot(q.1 - p.0));
            if u.cross(q.0 - p.0).abs() <= PIECE_EPS
                && u.cross(q.1 - p.0).abs() <= PIECE_EPS
                && s.min(t) <= (p.1 - p.0).len() + PIECE_EPS
                && s.max(t) >= -PIECE_EPS
            {
                let (x, y) = (sets::root(&mut root, i), sets::root(&mut root, j));
                root[x.max(y)] = x.min(y);
            }
        }
    }
    let mut total = vec![0.0; m];
    for (k, c) in carries.iter().enumerate() {
        let r = sets::root(&mut root, k);
        total[r] += (c.from.1 - c.from.0).len();
    }
    (0..m)
        .filter(|&k| total[sets::root(&mut root, k)] > DRAWN_EPS)
        .map(|k| carries[k])
        .collect()
}

/// The stretches of `l` (0 to 1 along it) that run along the side a strip
/// was taken from (`c.from`) and that `shown` does not keep.
pub(super) fn carried_stretch(l: &Line, c: &Carry, shown: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let (Some(u), len) = (d.unit(), d.len()) else {
        return Vec::new();
    };
    if u.cross(c.from.0 - p0).abs() > PIECE_EPS || u.cross(c.from.1 - p0).abs() > PIECE_EPS {
        return Vec::new();
    }
    let (s, t) = (u.dot(c.from.0 - p0) / len, u.dot(c.from.1 - p0) / len);
    let (mut lo, hi) = (s.min(t).max(0.0), s.max(t).min(1.0));
    let mut out = Vec::new();
    let mut kept: Vec<(f64, f64)> = shown.to_vec();
    kept.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (a, b) in kept.into_iter().chain([(hi, hi)]) {
        if a.min(hi) - lo > POINT_EPS / len {
            out.push((lo, a.min(hi)));
        }
        lo = lo.max(b);
        if lo >= hi {
            break;
        }
    }
    out
}

/// Puts `line`, carried over a strip taken out of face `fi` of part `a`,
/// in the plane of the face whose edge it lies on beyond the strip.
pub(super) fn onto_the_face_beyond(
    pieces: &[Piece],
    parts: &[Part],
    (a, fi): (usize, usize),
    line: &mut Line,
) {
    let (p, q) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
    let Some((_, mine)) = parts.get(a).and_then(|pa| pa.faces.get(fi)) else {
        return;
    };
    // One surface with the face as drawn: no farther than `DRAWN_EPS`
    // from it, square to it.
    let near = DRAWN_EPS * (1.0 + mine.g.dot(mine.g)).sqrt() + SURFACE_EPS;
    let mut best: Option<(f64, f64, f64)> = None;
    for piece in pieces {
        if (piece.part, piece.face) == (a, fi) {
            continue;
        }
        let n = piece.polygon.len();
        for i in 0..n {
            let (s, t) = (piece.polygon[i], piece.polygon[(i + 1) % n]);
            let (s, t) = (V2::new(s[0], s[1]), V2::new(t[0], t[1]));
            let Some(u) = (t - s).unit() else { continue };
            let (x, y) = (u.dot(p - s), u.dot(q - s));
            if u.cross(p - s).abs() <= PIECE_EPS
                && u.cross(q - s).abs() <= PIECE_EPS
                && x.max(y).min((t - s).len()) - x.min(y).max(0.0) > POINT_EPS
                && let Some((_, plane)) = parts
                    .get(piece.part)
                    .and_then(|pp| pp.faces.get(piece.face))
            {
                let (zp, zq) = (plane.at(p), plane.at(q));
                let off = (zp - mine.at(p)).abs().max((zq - mine.at(q)).abs());
                if off <= near && best.is_none_or(|b| off < b.0) {
                    best = Some((off, zp, zq));
                }
            }
        }
    }
    if let Some((_, zp, zq)) = best {
        line.a[2] = zp;
        line.b[2] = zq;
    }
}

/// The stretches of `line` (0 to 1 along it), carried from face `fi` of
/// building `a`, that a line of another building's own roof lies on: in
/// plan, and in height one surface as drawn with that face.
pub(super) fn own_on(
    buildings: &[Building<'_>],
    parts: &[Part],
    a: usize,
    fi: usize,
    line: &Line,
) -> Vec<(f64, f64)> {
    let Some((_, mine)) = parts.get(a).and_then(|pa| pa.faces.get(fi)) else {
        return Vec::new();
    };
    let near = DRAWN_EPS * (1.0 + mine.g.dot(mine.g)).sqrt() + SURFACE_EPS;
    let (p, q) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
    let (Some(u), len) = ((q - p).unit(), (q - p).len()) else {
        return Vec::new();
    };
    let z = |x: f64| line.a[2] + (line.b[2] - line.a[2]) * x;
    buildings
        .iter()
        .enumerate()
        .filter(|&(b, _)| b != a)
        .flat_map(|(_, x)| x.roof.lines.iter())
        .filter_map(|l| {
            let (s, t) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
            if u.cross(s - p).abs() > PIECE_EPS || u.cross(t - p).abs() > PIECE_EPS {
                return None;
            }
            let (x, y) = (u.dot(s - p) / len, u.dot(t - p) / len);
            ((l.a[2] - z(x)).abs() <= near && (l.b[2] - z(y)).abs() <= near)
                .then(|| (x.min(y).max(0.0), x.max(y).min(1.0)))
        })
        .filter(|&(lo, hi)| (hi - lo) * len > POINT_EPS)
        .collect()
}

/// A line that ran along a side of a strip taken out (`from`, the way the
/// face's pieces ran along it) and goes to the side across it (`to`), where
/// another face of the roof lies beyond: its tag is the side's (MODEL-018).
#[derive(Clone, Copy, Debug)]
pub(super) struct Carry {
    pub(super) from: (V2, V2),
    pub(super) to: (V2, V2),
    pub(super) tag: Tag,
}

/// Names each line of `lines` where two planes meet or a face ends on a
/// wall (`whole`: its names if it is level and if it is not) as level or
/// not as the whole line is (MODEL-010): all such lines of one kind (a
/// line between planes, a wall abutment) on one line in space that touch
/// or overlap one another, from the faces on both of its sides, taken
/// together, so that its name does not depend on how the join cut the
/// faces into pieces (the pieces of one valley falling 4.9 mm per metre
/// were gutters where they were shorter than about 1 m;: a wall abutment
/// rising 6 mm was level in pieces). Whether a group is level is asked
/// of its two outermost points.
///
/// Two lines are on one line where each lies on the line through the
/// other: the ends of each within `ON_LINE` of the other's line, touching
/// within `PIECE_EPS`. A piece a few tenths of a micrometre long at a
/// corner lies on the lines on both sides of the corner, but they do not
/// lie on its line, which points nowhere in particular: grouped through
/// it, a level gutter and a valley leaving its end were one line, and
/// 3.73 m of gutter was named a valley in one pose. Such a piece takes no
/// part in the grouping; it is named as the longest group it lies on.
pub(super) fn level_as_a_whole(lines: &mut [JoinedLine], whole: &[Named]) {
    /// How far off the line through another a line's ends may be for the
    /// two to lie on one line: a line between two planes is exact to
    /// rounding, and a piece micrometres long at a corner lies on the lines
    /// on both sides of it within `PIECE_EPS`.
    const ON_LINE: f64 = POINT_EPS_X4;
    let mut named: Vec<usize> = (0..lines.len().min(whole.len()))
        .filter(|&i| whole[i].is_some() && lines[i].line.length() > POINT_EPS)
        .collect();
    // In order of their least x in plan: two lines that touch reach each
    // other in x.
    let low = |l: &Line| l.a[0].min(l.b[0]);
    let high = |l: &Line| l.a[0].max(l.b[0]);
    named.sort_by(|&i, &j| low(&lines[i].line).total_cmp(&low(&lines[j].line)));
    // Where `p` is along `l` from its start, and how far off it.
    let along = |l: &Line, p: [f64; 3]| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let u = [d[0] / len, d[1] / len, d[2] / len];
        let v = [p[0] - l.a[0], p[1] - l.a[1], p[2] - l.a[2]];
        let t = v[0] * u[0] + v[1] * u[1] + v[2] * u[2];
        let w = [v[0] - t * u[0], v[1] - t * u[1], v[2] - t * u[2]];
        (t, (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt())
    };
    // Whether `m` lies on the line through `l` and touches or overlaps
    // `l`.
    let on = |l: &Line, m: &Line| {
        let ((s, ds), (t, dt)) = (along(l, m.a), along(l, m.b));
        ds <= ON_LINE
            && dt <= ON_LINE
            && s.min(t) <= l.length() + PIECE_EPS
            && s.max(t) >= -PIECE_EPS
    };
    // Lines within `DRAWN_EPS` of each other are one line too (MODEL-018;
    // the harness job 89580): `m`, in line with `l` within a degree, both
    // longer than `DRAWN_EPS`, its ends within it of the line through `l`,
    // touching or overlapping `l`.
    let beside = |l: &Line, m: &Line| {
        let ((s, ds), (t, dt)) = (along(l, m.a), along(l, m.b));
        let (ll, lm) = (l.length(), m.length());
        let d = |k: &Line, n: f64| {
            [
                (k.b[0] - k.a[0]) / n,
                (k.b[1] - k.a[1]) / n,
                (k.b[2] - k.a[2]) / n,
            ]
        };
        let (u, v) = (d(l, ll), d(m, lm));
        let w = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        ll > DRAWN_EPS
            && lm > DRAWN_EPS
            && (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt() <= CORNER_SIN
            && ds <= DRAWN_EPS + SURFACE_EPS
            && dt <= DRAWN_EPS + SURFACE_EPS
            && s.min(t) <= ll + PIECE_EPS
            && s.max(t) >= -PIECE_EPS
    };
    // The lines that lie on one line in space and touch or overlap, as
    // groups (each line's root); and the pairs `(x, y)` where only `x`
    // lies on `y`.
    let mut root: Vec<usize> = (0..named.len()).collect();
    let mut one_way: Vec<(usize, usize)> = Vec::new();
    for x in 0..named.len() {
        let li = &lines[named[x]].line;
        for y in x + 1..named.len() {
            crate::work::tick(1);
            let lj = &lines[named[y]].line;
            if low(lj) > high(li) + 2.0 * PIECE_EPS {
                break;
            }
            if whole[named[x]].map(|w| w.1) != whole[named[y]].map(|w| w.1) {
                continue;
            }
            match (on(li, lj), on(lj, li)) {
                (true, true) => {
                    let (a, b) = (sets::root(&mut root, x), sets::root(&mut root, y));
                    root[a.max(b)] = a.min(b);
                }
                (true, false) => one_way.push((y, x)),
                (false, true) => one_way.push((x, y)),
                (false, false) => {}
            }
        }
    }
    // Each group's two outermost points along its root line.
    type Ends = ((f64, [f64; 3]), (f64, [f64; 3]));
    let ends_of = |root: &mut Vec<usize>| {
        let mut ends: Vec<Option<Ends>> = vec![None; named.len()];
        for x in 0..named.len() {
            let r = sets::root(root, x);
            let (base, l) = (&lines[named[r]].line, &lines[named[x]].line);
            for p in [l.a, l.b] {
                let s = along(base, p).0;
                let e = ends[r].get_or_insert(((s, p), (s, p)));
                if s < e.0.0 {
                    e.0 = (s, p);
                }
                if s > e.1.0 {
                    e.1 = (s, p);
                }
            }
        }
        ends
    };
    let mut ends = ends_of(&mut root);
    // Whole lines where two planes meet within `DRAWN_EPS` of each other
    // are one line too: the groups, each from its outermost points, so
    // that where the join parts them decides nothing.
    let mut whole_lines: Vec<(usize, Line)> = (0..named.len())
        .filter_map(|x| {
            let e = ends[x]?;
            let mut l = lines[named[x]].line.clone();
            (l.a, l.b) = (e.0.1, e.1.1);
            Some((x, l))
        })
        .collect();
    whole_lines.sort_by(|p, q| low(&p.1).total_cmp(&low(&q.1)));
    let mut merged = false;
    for i in 0..whole_lines.len() {
        let (x, lx) = &whole_lines[i];
        for (y, ly) in &whole_lines[i + 1..] {
            crate::work::tick(1);
            if low(ly) > high(lx) + DRAWN_EPS + SURFACE_EPS {
                break;
            }
            // Of lines where two planes meet: two abutments side by side
            // bound a strip of roof and stay two (MODEL-018).
            let valley = |k: usize| whole[named[k]].map(|w| w.1) == Some(LineKind::Valley);
            if valley(*x) && valley(*y) && beside(lx, ly) && beside(ly, lx) {
                let (a, b) = (sets::root(&mut root, *x), sets::root(&mut root, *y));
                root[a.max(b)] = a.min(b);
                merged = true;
            }
        }
    }
    if merged {
        ends = ends_of(&mut root);
    }
    let extent = |e: &Option<Ends>| e.map_or(0.0, |e| e.1.0 - e.0.0);
    let mut level: Vec<bool> = ends
        .iter()
        .map(|e| {
            e.is_some_and(|((_, p), (_, q))| flat(q[2] - p[2], (q[0] - p[0]).hypot(q[1] - p[1])))
        })
        .collect();
    // A group that lies on a longer one without that one lying on it is
    // named as the longest such group: the whole group, both of its
    // outermost points on that one's line (a gutter with a piece 0.35 um
    // long at the corner of a valley took the valley's name in one pose).
    let mut adopted: Vec<Option<(f64, bool)>> = vec![None; named.len()];
    for &(x, y) in &one_way {
        let (rx, ry) = (sets::root(&mut root, x), sets::root(&mut root, y));
        let (ex, ey) = (extent(&ends[rx]), extent(&ends[ry]));
        let ly = &lines[named[y]].line;
        let whole_on = ends[rx]
            .is_some_and(|e| along(ly, e.0.1).1 <= ON_LINE && along(ly, e.1.1).1 <= ON_LINE);
        if whole_on && rx != ry && ey > ex && adopted[rx].is_none_or(|(b, _)| ey > b) {
            adopted[rx] = Some((ey, level[ry]));
        }
    }
    for (r, a) in adopted.iter().enumerate() {
        if let Some((_, l)) = a {
            level[r] = *l;
        }
    }
    for x in 0..named.len() {
        let r = sets::root(&mut root, x);
        if let Some((lk, nk)) = whole[named[x]] {
            lines[named[x]].line.kind = if level[r] { lk } else { nk };
        }
    }
}

/// The name of the line where `plane`, which lies on the side `into` of it
/// (square to the line), ends on an `upright` face, a wall or a chimney's side,
/// or at the side of an opening (MODEL-010, MODEL-019): a hole's side is an
/// edge of the roof, the lower edge of the plane above it, the top of the plane
/// below it, a verge beside it.
pub(super) fn ended(plane: &Plane, into: V2, level: bool, upright: bool) -> LineKind {
    let rises_from_it = plane.g.dot(into) > 0.0;
    match (upright, level) {
        (true, false) => LineKind::WallValley,
        (true, true) if rises_from_it => LineKind::WallRear,
        (true, true) => LineKind::WallFront,
        (false, true) if rises_from_it => LineKind::Eave,
        (false, true) => LineKind::ShedTop,
        (false, false) => match plane.g.unit() {
            Some(up) if !square_as_drawn(into, up) => LineKind::VergeOblique,
            Some(up) if into.dot(up.left()) < 0.0 => LineKind::VergeLeft,
            _ => LineKind::VergeRight,
        },
    }
}

/// The stretch `s` to `t` of the line `l` between two planes, the faces `mine` of
/// `pa`, in pieces, each with the name it has where the side of a chimney or an
/// opening lies on it, or no more than `DRAWN_EPS` beside it, and the face that is
/// left there: the one on that side is gone (its strip between them is no roof,
/// `without_strips_beside_blocks`), so the other ends on the chimney's wall or in
/// the edge of the opening (MODEL-019).
pub(super) fn against_a_block(
    (pa, mine): (&Part, &[usize]),
    holes: &[Vec<V2>],
    blocks: &[Block<'_>],
    l: &Line,
    s: f64,
    t: f64,
) -> Vec<(f64, f64, Option<(LineKind, usize)>)> {
    let whole = vec![(s, t, None)];
    if !matches!(
        l.kind,
        LineKind::Ridge | LineKind::Hip | LineKind::Valley | LineKind::Break | LineKind::Gutter
    ) {
        return whole;
    }
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let (Some(u), len) = (d.unit(), d.len()) else {
        return whole;
    };
    let (box_of, drawn) = (boxed(&[p0, p1]), DRAWN_EPS + SURFACE_EPS);
    // The stretches of the line that lie on a side, with their name.
    let mut on: Vec<(f64, f64, (LineKind, usize))> = Vec::new();
    for (hole, block) in holes.iter().zip(blocks) {
        let n = hole.len();
        crate::work::tick(n);
        for i in 0..n {
            let (q, r) = (hole[i], hole[(i + 1) % n]);
            if apart(&box_of, &boxed(&[q, r]), drawn) {
                continue;
            }
            let (a, b) = (u.dot(q - p0) / len, u.dot(r - p0) / len);
            let (lo, hi) = (a.min(b).max(0.0), a.max(b).min(1.0));
            let (from, to) = (lo.max(s), hi.min(t));
            if (to - from) * len <= POINT_EPS {
                continue;
            }
            // How far the side is from the line where it runs beside it: on it,
            // no farther than a strip of roof that counts as none beside a line
            // (`seen`), or as the strips are measured.
            let off = |k: f64| {
                let (cq, cr) = (u.cross(q - p0), u.cross(r - p0));
                (cq + (cr - cq) * ((k - a) / (b - a))).abs()
            };
            let side = r - q;
            let far = off(lo).max(off(hi));
            let beside = far <= drawn
                && (hi - lo) * len > DRAWN_EPS
                && u.cross(side).abs() <= CORNER_SIN * side.len();
            if far > BESIDE_EPS && !beside {
                continue;
            }
            // The face on the other side of the line than the block.
            let into = if u.dot(side) > 0.0 {
                -u.left()
            } else {
                u.left()
            };
            let mid = p0 + d * (0.5 * (from + to));
            let Some(fi) = face_beside(pa, mine, mid, into) else {
                continue;
            };
            // Level or not as the whole side is in that plane.
            let level = flat((l.b[2] - l.a[2]) / len * side.len(), side.len());
            let upright = block.kind == BlockKind::Chimney;
            on.push((from, to, (ended(&pa.faces[fi].1, into, level, upright), fi)));
        }
    }
    if on.is_empty() {
        return whole;
    }
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut from = s;
    for (lo, hi, kind) in on {
        // Two sides on one stretch (chimneys that overlap): the first one
        // named it, the next names what lies past it.
        let lo = lo.max(from);
        if (hi - lo) * len <= POINT_EPS {
            continue;
        }
        if (lo - from) * len > POINT_EPS {
            out.push((from, lo, None));
        }
        out.push((lo, hi, Some(kind)));
        from = hi;
    }
    if (t - from) * len > POINT_EPS {
        out.push((from, t, None));
    }
    out
}
