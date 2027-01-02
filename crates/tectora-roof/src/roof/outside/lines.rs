//! The lines of the roof built outside the walls, named and joined.

use super::*;

/// The lines with every stretch that is named before it left out: two faces name
/// the seam between them once each, whichever comes first, and the side of a
/// piece that is a carried band too is named as both (`MODEL-010`).
pub(super) fn once_each(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    // Where in `out` the lines of one kind are, those of an edge by its plane: a
    // seam is of two.
    let mut named = std::collections::HashMap::<_, Vec<usize>>::new();
    for l in lines {
        let of = l.walls[0].filter(|_| !seam(l.kind));
        let there = named
            .entry((std::mem::discriminant(&l.kind), of))
            .or_default();
        crate::work::tick(1 + there.len());
        let mut rest = vec![l];
        for &o in there.iter() {
            rest = rest
                .into_iter()
                .flat_map(|r| match lying_on(&r, &out[o]) {
                    Some(c) => without_stretch(&r, c),
                    None => vec![r],
                })
                .collect();
            if rest.is_empty() {
                break;
            }
        }
        there.extend(out.len()..out.len() + rest.len());
        out.extend(rest);
    }
    out
}

/// The stretch (0 to 1 along it) of the line `l` that lies in plan in the
/// closed convex `y`, if any.
pub(super) fn stretch_near_convex(l: &Line, y: &Poly) -> Option<(f64, f64)> {
    let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let n = y.len();
    let turn = signed_area(&y.iter().map(|(q, _)| *q).collect::<Vec<_>>()).signum();
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for k in 0..n {
        let (p, q) = (y[k].0, y[(k + 1) % n].0);
        let Some(t) = (q - p).unit() else { continue };
        // Inside: turn·t × (x - p) >= 0. A line along the side is in it, one
        // across it ends where it crosses: an end moved out by a tolerance
        // would depend on which side it is.
        let fa = turn * t.cross(a - p);
        let fb = turn * t.cross(b - p);
        if (fa - fb).abs() <= POINT_EPS_X16 {
            if fa.min(fb) < -POINT_EPS_X16 {
                return None;
            }
            continue;
        }
        if fa < 0.0 && fb < 0.0 {
            return None;
        }
        if fa < 0.0 {
            lo = lo.max(fa / (fa - fb));
        } else if fb < 0.0 {
            hi = hi.min(fa / (fa - fb));
        }
    }
    ((hi - lo) * l.length() > POINT_EPS).then_some((lo, hi))
}

/// Whether a line of kind `k` is one between two faces that go on from it.
fn seam(k: LineKind) -> bool {
    matches!(
        k,
        LineKind::Hip | LineKind::Valley | LineKind::Ridge | LineKind::Break
    )
}

/// Hips, valleys, ridges and breaks between the same surfaces, and edges of
/// one wall's plane, that go on from each other in one direction, as one
/// line, whichever way each was found: a hip or a verge continued outside
/// the walls is one line with its part inside (`MODEL-010`).
pub(super) fn continued(lines: Vec<Line>) -> Vec<Line> {
    // Only lines of one kind between the same two walls, or edges of one
    // wall's plane, go on from each other: merge within each such group, the groups where they first
    // appear.
    let key = |l: &Line| {
        let (a, b) = (l.walls[0], l.walls[1]);
        let (a, b) = if seam(l.kind) {
            (a.min(b), a.max(b))
        } else {
            (a, None)
        };
        (std::mem::discriminant(&l.kind), a, b)
    };
    let mut groups: Vec<Vec<Line>> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for l in lines {
        crate::work::tick(1);
        let g = *index.entry(key(&l)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(l);
    }
    groups.into_iter().flat_map(continued_in).collect()
}

/// `continued` within one group of lines of one kind between two walls.
pub(super) fn continued_in(mut lines: Vec<Line>) -> Vec<Line> {
    let near = |a: [f64; 3], b: [f64; 3]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= POINT_EPS_X4 && (a[2] - b[2]).abs() <= SEAM_EPS
    };
    let between = |x: &Line, y: &Line| {
        if seam(x.kind) {
            x.walls == y.walls || x.walls == [y.walls[1], y.walls[0]]
        } else {
            x.walls[0] == y.walls[0]
        }
    };
    let dir = |l: &Line| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        [d[0] / n, d[1] / n, d[2] / n]
    };
    let mut k = 0;
    while k < lines.len() {
        let mut merged = false;
        for j in 0..lines.len() {
            crate::work::tick(1);
            if j == k || lines[j].kind != lines[k].kind || !between(&lines[j], &lines[k]) {
                continue;
            }
            let (x, y) = (&lines[k], &lines[j]);
            let (dx, dy) = (dir(x), dir(y));
            let dot = dx[0] * dy[0] + dx[1] * dy[1] + dx[2] * dy[2];
            if dot.abs() < 1.0 - 1e-9 {
                continue;
            }
            // The two far ends, where the near ends meet.
            let ends = if near(x.b, y.a) {
                Some((x.a, y.b))
            } else if near(x.b, y.b) {
                Some((x.a, y.a))
            } else if near(x.a, y.b) {
                Some((y.a, x.b))
            } else if near(x.a, y.a) {
                Some((y.b, x.b))
            } else {
                None
            };
            let Some((a, b)) = ends else { continue };
            // On one line and going on, not folding back.
            let (la, lb) = (x.length() + y.length(), {
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            });
            if (la - lb).abs() > 1e-9 * la.max(1.0) {
                continue;
            }
            let mut l = lines[k].clone();
            if !seam(l.kind) && l.walls[1] != y.walls[1] {
                l.walls[1] = None;
            }
            l.a = a;
            l.b = b;
            lines[k] = l;
            lines.swap_remove(j);
            merged = true;
            break;
        }
        if !merged {
            k += 1;
        } else if k >= lines.len() {
            break;
        } else {
            k = 0;
        }
    }
    lines
}

/// The eave walls with an overhang whose plane the walls' roof does not
/// carry anywhere on their wall line and whose Front is not roofed by
/// another plane either (a neighbour's round an outside corner, among the
/// plans `outside`): taken without their overhang, named (`MODEL-024`). A
/// half-hip whose plane the walls' roof does not reach is
/// roofed in front as a gable is, by the faces on its wall line, and is not
/// named.
pub(super) fn without_overhang(groups: &[Group], w: &Roof, outside: &[Poly]) -> Vec<usize> {
    let carries = carried(groups, w);
    let bare = |i: usize| {
        let left = front_left(groups, i, outside);
        left.iter().map(area).sum::<f64>() > BARE_EPS
    };
    let mut out: Vec<usize> = groups
        .iter()
        .zip(&carries)
        .enumerate()
        .filter(|(i, (g, c))| g.eave_wall && g.overhang > POINT_EPS && c.is_empty() && bare(*i))
        .map(|(_, (g, _))| w.lead.get(g.lead).copied().unwrap_or(g.lead))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether `p` lies on a side of the polygon `x`.
fn on_side(x: &[V2], p: V2) -> bool {
    let n = x.len();
    (0..n).any(|k| segment_distance(p, x[k], x[(k + 1) % n]) <= POINT_EPS_X16)
}

/// Whether `p` and `q` lie on the line of a wall, also past its ends: a
/// line of the walls' roof along a cheek top may run on past the wall it
/// stands on.
fn on_wall_line(groups: &[Group], p: V2, q: V2) -> bool {
    groups.iter().any(|g| {
        let off = |x: V2| g.u.cross(x - g.a).abs();
        off(p) <= POINT_EPS_X16 && off(q) <= POINT_EPS_X16
    })
}

/// The direction of the wall labelled `label`.
fn dir_of(groups: &[Group], w: &Roof, label: usize) -> Option<V2> {
    groups
        .iter()
        .find(|g| w.lead.get(g.lead) == Some(&label))
        .map(|g| g.u)
}

/// What the lines outside the walls are named against: the walls, the
/// walls' roof and its faces, and the bands carried over it.
#[derive(Clone, Copy)]
struct Sides<'a> {
    groups: &'a [Group],
    w: &'a Roof,
    yields: &'a [Poly],
    carried: &'a [(Vec<V2>, Plane)],
    walls: &'a [V2],
    inner: &'a [(Vec<V2>, Plane, usize)],
}

/// A face of the roof outside the walls, in plan.
struct PlanFace {
    plan: Vec<V2>,
    plane: Option<Plane>,
    wall: usize,
    seg: usize,
}

/// The roof's lines: those of the walls' roof, but for its lines on a wall
/// line where a piece outside goes on from them, and the lines of the faces' sides
/// outside the walls, named by what is across them (`MODEL-010`).
pub(super) fn lines(
    groups: &[Group],
    w: &Roof,
    yields: &[Poly],
    outside: &[Part],
    carried: &[(Vec<V2>, Plane)],
    faces: &[Face],
) -> Vec<Line> {
    let walls: Vec<V2> = groups.iter().map(|g| g.a).collect();
    let mut out: Vec<Line> = Vec::new();
    // The faces of the walls' roof, to see what stands across a wall line.
    let inner: Vec<(Vec<V2>, Plane, usize)> = w
        .faces
        .iter()
        .filter_map(|f| {
            let plan: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
            Plane::of(&f.polygon).map(|pl| (plan, pl, f.wall))
        })
        .collect();
    let s = Sides {
        groups,
        w,
        yields,
        carried,
        walls: &walls,
        inner: &inner,
    };
    let (attached, steps, tops) = piece_sides(&s, outside);
    let w_lines = walls_lines(&s);
    let mut w_edges = edges_on_wall_lines(&s, &w_lines, &attached, &mut out);
    let mut feet: Vec<(Line, usize)> = Vec::new();
    for (l, wall) in tops {
        feet.push((l.clone(), wall));
        out.push(l);
    }
    for st in steps {
        // Not where the walls' roof already names that line.
        if !out
            .iter()
            .chain(&w_edges)
            .any(|l| lying_on(l, &st).is_some() && lying_on(&st, l).is_some())
        {
            out.push(st);
        }
    }
    face_sides(&s, faces, &mut out, &mut feet);
    w_edges = cheek_feet(w_edges, &feet);
    out.extend(w_edges);
    out
}

/// The sides of pieces on a wall line with their planes, the steps, and the
/// cheek tops with the wall of the face under them.
type PieceSides = (Vec<(Line, Plane)>, Vec<Line>, Vec<(Line, usize)>);

/// The sides of the pieces `outside` that lie on a wall line; the steps
/// where a face of the walls' roof across one rises above its piece; the
/// tops of the cheeks where one lies below it, with the wall of that face.
fn piece_sides(s: &Sides<'_>, outside: &[Part]) -> PieceSides {
    let Sides { groups, .. } = *s;
    // The sides of the pieces outside that lie on a wall line.
    let mut attached: Vec<(Line, Plane)> = Vec::new();
    let mut steps: Vec<Line> = Vec::new();
    // The sides of pieces on a wall line over a lower face of the walls'
    // roof across it, with the wall of that face.
    let mut tops: Vec<(Line, usize)> = Vec::new();
    for p in outside {
        let n = p.plan.len();
        // Each side, cut where a wall ends on it.
        let mut sides: Vec<(V2, V2)> = Vec::new();
        for k in 0..n {
            let (a, b) = (p.plan[k], p.plan[(k + 1) % n]);
            let Some(t) = (b - a).unit() else { continue };
            let len = (b - a).len();
            let mut cuts = vec![0.0, len];
            crate::work::tick(groups.len());
            for g in groups {
                for c in [g.a, g.b] {
                    let s = t.dot(c - a);
                    if t.cross(c - a).abs() <= POINT_EPS_X16 && s > POINT_EPS && s < len - POINT_EPS
                    {
                        cuts.push(s);
                    }
                }
            }
            cuts.sort_by(f64::total_cmp);
            for c in cuts.windows(2) {
                if c[1] - c[0] > POINT_EPS {
                    sides.push((a + t * c[0], a + t * c[1]));
                }
            }
        }
        for (a, b) in sides {
            if on_wall_line(groups, a, b) {
                let side = Line {
                    kind: LineKind::Eave,
                    a: [a.x, a.y, p.plane.at(a)],
                    b: [b.x, b.y, p.plane.at(b)],
                    walls: [Some(p.wall), None],
                };
                side_against(s, p, a, b, &mut steps, &mut tops);
                attached.push((side, p.plane));
            }
        }
    }
    (attached, steps, tops)
}

/// How far along `t` from `a` the border of `ring` meets that line: at its
/// corners on the line, and where a side of it runs across. So a stretch of
/// the line between two of them is inside the ring or outside it as a whole,
/// and its middle is on no border.
fn meets_line(ring: &[V2], a: V2, t: V2) -> impl Iterator<Item = f64> {
    let next = ring.iter().cycle().skip(1);
    ring.iter().zip(next).filter_map(move |(&c, &d)| {
        let (h, k) = (t.cross(c - a), t.cross(d - a));
        if h.abs() <= POINT_EPS_X16 {
            Some(t.dot(c - a))
        } else if k.abs() > POINT_EPS_X16 && (h > 0.0) != (k > 0.0) {
            Some(t.dot(c - a) + t.dot(d - c) * h / (h - k))
        } else {
            None
        }
    })
}

/// The side `a` to `b` of the piece `p` on a wall line against the faces
/// of the walls' roof across it: a step where one rises above the piece,
/// the top of a cheek where one lies below it.
fn side_against(
    s: &Sides<'_>,
    p: &Part,
    a: V2,
    b: V2,
    steps: &mut Vec<Line>,
    tops: &mut Vec<(Line, usize)>,
) {
    let Sides {
        groups,
        w,
        yields,
        carried,
        walls,
        inner,
    } = *s;
    // A face of the walls' roof across the wall line that rises
    // above the piece: the piece runs into its upright face.
    // Decided along the whole side: cut where the piece and a
    // face across are level, or a carried band begins or ends.
    if let Some(t) = (b - a).unit() {
        let len = (b - a).len();
        let off = t.left() * BESIDE_EPS_X4;
        let mut cuts = vec![0.0, len];
        crate::work::tick(inner.len());
        for (_, pl, _) in inner {
            let (fa, fb) = (pl.at(a) - p.plane.at(a), pl.at(b) - p.plane.at(b));
            // Not the piece's own plane, which is level with it all along.
            if fa.min(fb) < -SURFACE_EPS && fa.max(fb) > SURFACE_EPS {
                cuts.push(len * fa / (fa - fb));
            }
        }
        cuts.extend(carried.iter().flat_map(|(ring, _)| meets_line(ring, a, t)));
        cuts.retain(|c| *c >= 0.0 && *c <= len);
        cuts.sort_by(f64::total_cmp);
        for c in cuts.windows(2) {
            if c[1] - c[0] <= POINT_EPS {
                continue;
            }
            let (u, v) = (a + t * c[0], a + t * c[1]);
            let mid = (u + v) * 0.5;
            // Just across the side, inside the walls.
            let q = if matches!(locate(walls, mid + off), Where::Inside) {
                mid + off
            } else {
                mid - off
            };
            // A band carried on across it, or a face that yields
            // to one there: no step. The middle of a stretch is on a border
            // of the band only on the seam of two of its pieces.
            let there = |x: &[V2]| !matches!(locate(x, q), Where::Outside);
            if carried
                .iter()
                .any(|(x, pl)| one_plane_at_points(pl, &p.plane, &[u, v]) && there(x))
                || yields
                    .iter()
                    .any(|y| there(&y.iter().map(|(z, _)| *z).collect::<Vec<_>>()))
            {
                continue;
            }
            let up = inner.iter().find(|(plan, pl, _)| {
                matches!(locate(plan, q), Where::Inside) && pl.at(mid) > p.plane.at(mid) + SEAM_EPS
            });
            if let Some((_, _, wall)) = up {
                steps.push(Line {
                    kind: LineKind::WallValley,
                    a: [u.x, u.y, p.plane.at(u)],
                    b: [v.x, v.y, p.plane.at(v)],
                    walls: [Some(p.wall), Some(*wall)],
                });
                continue;
            }
            // A face of the walls' roof across that lies below
            // the piece: the piece's side is the top of an
            // upright cheek on the wall line, that face's edge
            // its foot.
            let down = inner.iter().find(|(plan, pl, _)| {
                matches!(locate(plan, q), Where::Inside) && pl.at(mid) < p.plane.at(mid) - SEAM_EPS
            });
            if let Some((_, _, wall)) = down {
                let into = mid - q;
                let (zu, zv) = (p.plane.at(u), p.plane.at(v));
                let kind = if flat(zv - zu, c[1] - c[0]) {
                    if p.plane.g.dot(into) <= 0.0 {
                        LineKind::ShedTop
                    } else {
                        LineKind::Eave
                    }
                } else {
                    match groups
                        .iter()
                        .find(|g| w.lead.get(g.lead) == Some(&p.wall))
                        .map(|g| g.u)
                    {
                        Some(gu) if square_as_drawn(t, gu) => {
                            if into.dot(gu) > 0.0 {
                                LineKind::VergeLeft
                            } else {
                                LineKind::VergeRight
                            }
                        }
                        _ => LineKind::VergeOblique,
                    }
                };
                tops.push((
                    Line {
                        kind,
                        a: [u.x, u.y, zu],
                        b: [v.x, v.y, zv],
                        walls: [Some(p.wall), None],
                    },
                    *wall,
                ));
            }
        }
    }
}

/// The walls' roof's lines, but where its faces yield to a carried band
/// and where a band goes on across a seam of it in one plane.
fn walls_lines(s: &Sides<'_>) -> Vec<Line> {
    let Sides {
        w,
        yields,
        carried,
        inner,
        ..
    } = *s;
    let mut w_lines: Vec<Line> = w.lines.clone();
    // A piece as narrow as a line is wide covers no line along it.
    let wide = |y: &&Poly| {
        let sides = |k: usize| (y[(k + 1) % y.len()].0 - y[k].0).len();
        2.0 * area(y) > POINT_EPS_X16 * (0..y.len()).map(sides).sum::<f64>()
    };
    for y in yields.iter().filter(wide) {
        w_lines = w_lines
            .into_iter()
            .flat_map(|l| match stretch_near_convex(&l, y) {
                Some(c) => without_stretch(&l, c),
                None => vec![l],
            })
            .collect();
    }
    // A band carried on from a face of the walls' roof of its own plane
    // over the face beside it: the line of the walls' roof between the two
    // faces lies under the band's side, and the surface goes on across it
    // in one plane, so it is no line there (`MODEL-010`), as the band's
    // side is none.
    for (x, pl) in carried {
        let n = x.len();
        crate::work::tick(n * inner.len());
        for k in 0..n {
            let (p, q) = (x[k], x[(k + 1) % n]);
            // On a side this short every plane that meets the band there is level
            // with it at both ends.
            if (q - p).len() <= BESIDE_EPS {
                continue;
            }
            let Some(t) = (q - p).unit() else { continue };
            let mid = (p + q) * 0.5;
            // The band lies on the side of its farthest corner, and a piece of it
            // narrower than the usual step is looked into no deeper than it is; how the
            // planes part from the side is asked at the usual step all the same.
            let depth = (x.iter().map(|c| t.cross(*c - p)))
                .fold(0.0f64, |m, d| if d.abs() > m.abs() { d } else { m });
            let into = t.left() * depth.signum();
            let under = mid + into * BESIDE_EPS_X4.min(0.25 * depth.abs());
            let z = mid - into * BESIDE_EPS_X4;
            let deep = mid + into * BESIDE_EPS_X4;
            // Across the side a face of the band's plane, under the band a
            // face of another plane below it.
            let across = inner.iter().any(|(plan, ipl, _)| {
                matches!(locate(plan, z), Where::Inside) && one_plane_at_points(ipl, pl, &[p, q])
            });
            let below = inner.iter().any(|(plan, ipl, _)| {
                matches!(locate(plan, under), Where::Inside)
                    && ipl.at(deep) < pl.at(deep) - SEAM_EPS
            });
            // Not a side between two pieces of the bands.
            let banded = carried
                .iter()
                .any(|(y, _)| !matches!(locate(y, z), Where::Outside));
            if banded || !across || !below {
                continue;
            }
            let seam = Line {
                kind: LineKind::Hip,
                a: [p.x, p.y, pl.at(p)],
                b: [q.x, q.y, pl.at(q)],
                walls: [None, None],
            };
            w_lines = w_lines
                .into_iter()
                .flat_map(|l| {
                    match lying_on(&l, &seam).filter(|_| {
                        matches!(l.kind, LineKind::Hip | LineKind::Valley | LineKind::Ridge)
                    }) {
                        Some(c) => without_stretch(&l, c),
                        None => vec![l],
                    }
                })
                .collect();
        }
    }
    w_lines
}

/// The walls' roof's edges on wall lines, named once the cheeks over them
/// are known; its other lines, and the pitch breaks where a piece goes on
/// from a face of the walls' roof, go to `out`.
fn edges_on_wall_lines(
    s: &Sides<'_>,
    w_lines: &[Line],
    attached: &[(Line, Plane)],
    out: &mut Vec<Line>,
) -> Vec<Line> {
    let Sides { groups, inner, .. } = *s;
    let mut w_edges: Vec<Line> = Vec::new();
    for l in w_lines {
        let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
        let edge = matches!(
            l.kind,
            LineKind::Eave | LineKind::VergeLeft | LineKind::VergeRight | LineKind::VergeOblique
        );
        // The level top of a face is no line where a piece of its plane goes
        // on from it (in front of a gable).
        let top = l.kind == LineKind::ShedTop;
        if !(edge || top) || !on_wall_line(groups, a, b) {
            out.push(l.clone());
            continue;
        }
        let mut rest = vec![l.clone()];
        for (s, plane) in attached {
            if top && !l.walls.contains(&s.walls[0]) {
                continue;
            }
            crate::work::tick(rest.len());
            let mut next = Vec::with_capacity(rest.len());
            for r in rest {
                let Some(c) = lying_on(&r, s) else {
                    next.push(r);
                    continue;
                };
                // The piece goes on from the face of the walls' roof; where
                // the two are planes of one wall's profile, its pitch break.
                let piece = stretch(&r, c.0, c.1);
                let (u, v) = (
                    V2::new(piece.a[0], piece.a[1]),
                    V2::new(piece.b[0], piece.b[1]),
                );
                let face = inner.iter().find(|(plan, _, wall)| {
                    Some(*wall) == r.walls[0]
                        && on_side(plan, (u + v) * 0.5)
                        && on_side(plan, u)
                        && on_side(plan, v)
                });
                if r.walls[0] == s.walls[0]
                    && face.is_some_and(|(_, pl, _)| (pl.g - plane.g).len() > SEAM_EPS)
                {
                    let mut b = piece;
                    b.kind = LineKind::Break;
                    out.push(b);
                }
                next.extend(without_stretch(&r, c));
            }
            rest = next;
        }
        w_edges.extend(rest);
    }
    w_edges
}

/// The lines of the faces' sides outside the walls, into `out`; the tops
/// of the cheeks over a lower face across a wall line, into `feet`.
fn face_sides(s: &Sides<'_>, faces: &[Face], out: &mut Vec<Line>, feet: &mut Vec<(Line, usize)>) {
    let Sides {
        groups, carried, ..
    } = *s;
    let fs: Vec<PlanFace> = faces
        .iter()
        .map(|f| PlanFace {
            plan: f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect(),
            plane: Plane::of(&f.polygon),
            wall: f.wall,
            seg: f.segment,
        })
        .collect();
    let boxes: Vec<[f64; 4]> = fs.iter().map(|f| boxed(&f.plan)).collect();
    let wall_boxes: Vec<[f64; 4]> = groups.iter().map(|g| boxed(&[g.a, g.b])).collect();
    for (fi, f) in fs.iter().enumerate() {
        let Some(pf) = f.plane else { continue };
        // The faces and walls near this face: the only ones its sides can
        // meet.
        let fb = boxes[fi];
        let wide = [fb[0] - 0.01, fb[1] - 0.01, fb[2] + 0.01, fb[3] + 0.01];
        crate::work::tick(fs.len() + groups.len());
        let fs_near: Vec<(usize, &PlanFace)> = fs
            .iter()
            .enumerate()
            .filter(|(oi, _)| !apart(&wide, &boxes[*oi], POINT_EPS))
            .collect();
        let groups_near: Vec<&Group> = groups
            .iter()
            .zip(&wall_boxes)
            .filter(|(_, b)| !apart(&wide, b, POINT_EPS))
            .map(|(g, _)| g)
            .collect();
        let n = f.plan.len();
        for k in 0..n {
            let (p, q) = (f.plan[k], f.plan[(k + 1) % n]);
            let Some(t) = (q - p).unit() else { continue };
            let len = (q - p).len();
            // Cut where the side crosses a wall or passes a corner of a face.
            let mut cuts = vec![0.0, len];
            for g in groups_near.iter().copied() {
                let (a, b) = (g.a, g.b);
                let da = t.cross(a - p);
                let db = t.cross(b - p);
                if (da > 0.0) != (db > 0.0) && (da - db).abs() > POINT_EPS {
                    let x = a + (b - a) * (da / (da - db));
                    cuts.push(t.dot(x - p));
                }
                for c in [a, b] {
                    if t.cross(c - p).abs() <= POINT_EPS_X16 {
                        cuts.push(t.dot(c - p));
                    }
                }
            }
            for c in fs_near
                .iter()
                .flat_map(|(_, o)| &o.plan)
                .chain(carried.iter().flat_map(|x| &x.0))
            {
                if t.cross(*c - p).abs() <= POINT_EPS_X16 {
                    cuts.push(t.dot(*c - p));
                }
            }
            // Where the edge of a face crosses the side: that face stands
            // over it on one side of the point only.
            for (_, o) in fs_near.iter().filter(|(oi, _)| *oi != fi) {
                let m = o.plan.len();
                crate::work::tick(m);
                for j in 0..m {
                    let (a, b) = (o.plan[j], o.plan[(j + 1) % m]);
                    let (da, db) = (t.cross(a - p), t.cross(b - p));
                    if (da > POINT_EPS && db < -POINT_EPS) || (da < -POINT_EPS && db > POINT_EPS) {
                        cuts.push(t.dot(a + (b - a) * (da / (da - db)) - p));
                    }
                }
            }
            // And where a face beside it is level with it along the side:
            // a piece's edge is lower on one side of that point and higher
            // on the other (`MODEL-017`, cut where the two are level).
            for (oi, o) in &fs_near {
                if *oi == fi {
                    continue;
                }
                let Some(po) = o.plane else { continue };
                let (fa, fb) = (po.at(p) - pf.at(p), po.at(q) - pf.at(q));
                if (fa > SEAM_EPS && fb < -SEAM_EPS) || (fa < -SEAM_EPS && fb > SEAM_EPS) {
                    cuts.push(len * fa / (fa - fb));
                }
            }
            cuts.retain(|s| *s >= 0.0 && *s <= len);
            cuts.sort_by(f64::total_cmp);
            one_cut_each(&mut cuts, len);
            crate::work::tick(cuts.len() * fs_near.len());
            let side = FaceSide {
                f,
                fi,
                pf,
                fs_near: &fs_near,
                p,
                t,
            };
            for c in cuts.windows(2) {
                side_line(s, &side, c, out, feet);
            }
        }
    }
}

/// Leaves one of the sorted `cuts` of a side of the length `len` where several
/// come to one point: an edge that comes to the side there at an angle is found
/// `POINT_EPS_X16` over its sine away from it (mixed roof 3/23/2784, a hip in two
/// parts 2.9 um apart on one hand of the plan).
fn one_cut_each(cuts: &mut Vec<f64>, len: f64) {
    let near = 4.0 * POINT_EPS_X16;
    if len <= near {
        return;
    }
    cuts.retain(|s| *s <= 0.0 || *s >= len || *s > near && *s < len - near);
    cuts.dedup_by(|b, a| *b < len && *b - *a <= near);
}

/// A side of a face outside the walls, from `p` along `t`, and the faces
/// near it.
struct FaceSide<'f> {
    f: &'f PlanFace,
    fi: usize,
    pf: Plane,
    fs_near: &'f [(usize, &'f PlanFace)],
    p: V2,
    t: V2,
}

/// How far into a face from its side its height is asked for, metres.
const INWARD: f64 = 0.01;

/// The face across the stretch `ab` of a side: that with this side, the seam
/// between the two, or the face below it that it meets on their level line
/// and that goes on beyond: a carried band, or an upper plane that ends on
/// its level line with a lower one.
fn partner_across<'f>(
    side: &FaceSide<'f>,
    [a, b]: [V2; 2],
    inward: V2,
    beside: f64,
) -> Option<&'f PlanFace> {
    let FaceSide {
        fi, pf, fs_near, t, ..
    } = *side;
    let mid = (a + b) * 0.5;
    let across_side = mid - inward * beside;
    let partners: Vec<(usize, &PlanFace)> = fs_near
        .iter()
        .copied()
        .filter(|(oi, o)| {
            *oi != fi
                && o.plane.is_some_and(|po| {
                    let off = |q: V2| po.at(q) - pf.at(q);
                    // Level along the whole of it, not only within the
                    // tolerance of a crossing on a short stretch.
                    [a, mid, b]
                        .iter()
                        .all(|q| off(*q).abs() <= 1e2 * SURFACE_EPS)
                        && (off(b) - off(a)).abs() <= SURFACE_EPS + LEVEL_ALONG * (b - a).len()
                })
                && ({
                    let m = o.plan.len();
                    (0..m).any(|j| {
                        let (c, d) = (o.plan[j], o.plan[(j + 1) % m]);
                        segment_distance(mid, c, d) <= POINT_EPS_X16
                            && t.cross(d - c).abs() <= POINT_EPS_X16 * (d - c).len().max(1.0)
                    })
                } || matches!(locate(&o.plan, across_side), Where::Inside))
        })
        .collect();
    // A side across which a face of its own plane lies, where a
    // face of another plane meets it on their level line too (a
    // band carried on from a face of its plane over a lower one,
    // the overhangs of two walls in line that meet over a lower
    // roof): the surface goes on across the side in one plane, no
    // line, whatever order the faces come in (`MODEL-010`,
    // `MODEL-017`).
    let q1 = mid + inward * INWARD;
    partners
        .iter()
        .copied()
        .find(|(_, o)| {
            o.plane
                .is_some_and(|po| (po.at(q1) - pf.at(q1)).abs() <= 1e2 * SURFACE_EPS)
        })
        .or(partners.first().copied())
        .map(|(_, o)| o)
}

/// Whether `ab` is the verge of a roof whose gable ends there: on the
/// gable's wall line or on its eave line, along its Front and the Corner
/// zones at its two ends, as far as the eave lines of the walls beside it.
/// On the same line further on the gable ends nothing.
fn on_a_gable(groups: &[Group], a: V2, b: V2) -> bool {
    let n = groups.len();
    let all = |o: &Group, on: &dyn Fn(f64) -> bool| {
        let f = Frame::of(o);
        [a, b].iter().all(|x| on(f.d(*x)))
    };
    groups.iter().enumerate().any(|(i, g)| {
        !g.eave_wall
            && [0.0, -g.overhang]
                .iter()
                .any(|d| all(g, &|x| (x - d).abs() <= POINT_EPS_X16))
            && [&groups[(i + n - 1) % n], &groups[(i + 1) % n]]
                .iter()
                .all(|o| all(o, &|x| x >= -o.overhang - POINT_EPS_X16))
    })
}

/// The line of the stretch `c` of a face's side: a seam with the face
/// across, a step against a higher one, or an edge named by its own plane.
fn side_line(
    s: &Sides<'_>,
    side: &FaceSide<'_>,
    c: &[f64],
    out: &mut Vec<Line>,
    feet: &mut Vec<(Line, usize)>,
) {
    let Sides {
        groups,
        carried,
        walls,
        inner,
        ..
    } = *s;
    let FaceSide {
        f,
        fi,
        pf,
        fs_near,
        p,
        t,
    } = *side;
    let (s0, s1) = (c[0], c[1]);
    if s1 - s0 <= POINT_EPS {
        return;
    }
    let (a, b) = (p + t * s0, p + t * s1);
    let mid = (a + b) * 0.5;
    // How far beside the side a face is looked for: near the end of a short
    // stretch the face beyond the corner is no nearer than that.
    let beside = BESIDE_EPS_X4.min(0.25 * (s1 - s0));
    // Into this face from the side, whichever way round its
    // polygon runs.
    let inward = if matches!(locate(&f.plan, mid + t.left() * beside), Where::Inside) {
        t.left()
    } else {
        -t.left()
    };
    // Outside the walls, or on a side of a band carried over the
    // walls' roof, of the band's plane (not only level with it
    // along the side), or where a face of the walls' roof is cut off
    // under such a band.
    let outside_walls = matches!(locate(walls, mid), Where::Outside);
    let across = mid - inward * beside;
    let of_this_plane =
        |pl: &Plane| one_plane_at_points(pl, &pf, &[a, b]) && (pl.g - pf.g).len() <= SEAM_EPS;
    let of_a_band = carried
        .iter()
        .any(|(x, pl)| on_side(x, mid) && of_this_plane(pl));
    let cut_off = !outside_walls && !of_a_band;
    crate::work::tick(if cut_off { inner.len() } else { 0 });
    if cut_off
        && !inner
            .iter()
            .any(|(x, pl, _)| matches!(locate(x, across), Where::Inside) && of_this_plane(pl))
    {
        return;
    }
    let partner = partner_across(side, [a, b], inward, beside);
    // The line where a face cut off is level with the band is the band's.
    if cut_off && partner.is_some() {
        return;
    }
    let (za, zb) = (pf.at(a), pf.at(b));
    let line = |kind: LineKind, other: Option<usize>| Line {
        kind,
        a: [a.x, a.y, za],
        b: [b.x, b.y, zb],
        walls: [Some(f.wall), other],
    };
    if let Some(o) = partner {
        // Each face names the seam with its partner; a seam
        // both name is kept once (`once_each`).
        let po = o.plane.unwrap_or(pf);
        // Faces of one plane in space (walls of one run) have
        // no line between them.
        let q1 = mid + inward * INWARD;
        if (po.at(q1) - pf.at(q1)).abs() <= 1e2 * SURFACE_EPS {
            return;
        }
        let kind = if o.wall == f.wall && o.seg != f.seg {
            LineKind::Break
        } else {
            let convex_up = po.at(q1) > pf.at(q1);
            if convex_up {
                if flat(zb - za, s1 - s0) {
                    // Two planes close in a ridge; a plane that ends on a
                    // parallel one that goes on is a break (`MODEL-010`).
                    if pf.g.dot(po.g) > 0.0 {
                        LineKind::Break
                    } else {
                        LineKind::Ridge
                    }
                } else {
                    LineKind::Hip
                }
            } else {
                LineKind::Valley
            }
        };
        out.push(line(kind, Some(o.wall)));
        return;
    }
    // A level bottom edge outside the walls is an eave also
    // there: water leaves a plane over its level lower edge,
    // whatever stands beside it (`MODEL-017`, decided 2026-12-21).
    let level = flat(zb - za, s1 - s0);
    let level_foot = outside_walls && level && pf.g.dot(inward) > 0.0;
    // A higher surface across it: a sloping side is closed there up to that
    // surface, whether it ends above the side or goes on over the piece. A
    // level side under a surface that goes on over it is named by its own
    // plane, as where nothing lies over it (`MODEL-017`, Fable decision
    // 2026-12-22, OPEN-008; withdraws the sloping half of overhang direct4
    // D2).
    let by_own_plane = level || on_a_gable(groups, a, b);
    let here = mid + inward * beside;
    let higher = fs_near.iter().copied().find(|(oi, o)| {
        *oi != fi
            && matches!(locate(&o.plan, across), Where::Inside)
            && o.plane
                .is_some_and(|po| po.at(mid) > pf.at(mid) + SURFACE_EPS)
            && !(by_own_plane && matches!(locate(&o.plan, here), Where::Inside))
    });
    if let Some((_, o)) = higher
        && !level_foot
    {
        out.push(line(LineKind::WallValley, Some(o.wall)));
        return;
    }
    if cut_off {
        return;
    }
    // A band's side over a lower face across a wall line: the
    // top of a cheek, whose foot is that face's edge.
    if on_wall_line(groups, a, b)
        && let Some((_, o)) = fs_near.iter().copied().find(|(oi, o)| {
            *oi != fi
                && matches!(locate(&o.plan, across), Where::Inside)
                && o.plane.is_some_and(|po| po.at(mid) < pf.at(mid) - SEAM_EPS)
        })
    {
        feet.push((line(LineKind::Eave, None), o.wall));
    }
    out.push(line(edge_kind(s, side, inward, level), None));
}

/// What an edge of a face is that nothing goes on from: its eave or its top
/// where it is level, otherwise its verge.
fn edge_kind(s: &Sides<'_>, side: &FaceSide<'_>, inward: V2, level: bool) -> LineKind {
    let FaceSide { f, pf, t, .. } = *side;
    if level {
        // The level upper end of a plane that nothing goes on
        // from: its top.
        return if pf.g.dot(inward) <= 0.0 {
            LineKind::ShedTop
        } else {
            LineKind::Eave
        };
    }
    match dir_of(s.groups, s.w, f.wall) {
        Some(u) if square_as_drawn(t, u) => {
            if inward.dot(u) > 0.0 {
                LineKind::VergeLeft
            } else {
                LineKind::VergeRight
            }
        }
        _ => LineKind::VergeOblique,
    }
}

/// The walls' roof's edges with the foot of each cheek in `feet` (a piece
/// that stands over the edge across a wall line) as a `WallValley`.
fn cheek_feet(mut w_edges: Vec<Line>, feet: &[(Line, usize)]) -> Vec<Line> {
    for (top, wall) in feet {
        let plan = |l: &Line| Line {
            a: [l.a[0], l.a[1], 0.0],
            b: [l.b[0], l.b[1], 0.0],
            ..l.clone()
        };
        let mut next = Vec::with_capacity(w_edges.len());
        for r in w_edges {
            crate::work::tick(1);
            match lying_on(&plan(&r), &plan(top)) {
                Some(c) if r.walls.contains(&Some(*wall)) && r.kind != LineKind::WallValley => {
                    let mut foot = stretch(&r, c.0, c.1);
                    foot.kind = LineKind::WallValley;
                    foot.walls = [Some(*wall), top.walls[0]];
                    next.push(foot);
                    next.extend(without_stretch(&r, c));
                }
                _ => next.push(r),
            }
        }
        w_edges = next;
    }
    w_edges
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A band's border cuts a side of a piece where it runs across it, not
    /// only at a corner on it (MODEL-017): a kite from (1, 0) up to (2, 1),
    /// across to (4, -1) and back crosses the x axis at 1, its corner there,
    /// and at 3, half way down from height 1 to -1 over 2 m.
    #[test]
    fn a_band_is_cut_where_its_border_meets_the_side() {
        let kite = [(1.0, 0.0), (2.0, 1.0), (4.0, -1.0)].map(|(x, y)| V2::new(x, y));
        let along = V2::new(1.0, 0.0);
        let mut at: Vec<f64> = meets_line(&kite, V2::new(0.5, 0.0), along).collect();
        at.sort_by(f64::total_cmp);
        assert_eq!(at, [0.5, 2.5]);
        let above = meets_line(&kite, V2::new(0.0, 2.0), along);
        assert_eq!(above.count(), 0);
    }
}
