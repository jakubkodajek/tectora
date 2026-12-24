//! The faces and lines of a roof put together from its strips, lines
//! joined and seams taken out.

use super::*;

/// Adds what `layer` gives to `roof`.
pub(super) fn assemble(roof: &mut Roof, layer: &Layer) {
    let (out, owner) = (&layer.out, &layer.owner);
    let wall_of = |e: usize| owner.get(e).copied().flatten();
    // Faces: the strips of one edge and one profile segment, the keys in
    // order and the strips of each in the order the sweep made them (a
    // stable sort of their indices, grouped once). The work is counted as
    // when each key looked through all strips.
    let key = |i: usize| (out.strips[i].edge, out.strips[i].seg);
    let mut order: Vec<usize> = (0..out.strips.len()).collect();
    order.sort_by_key(|&i| key(i));
    for group in order.chunk_by(|&i, &j| key(i) == key(j)) {
        crate::work::tick(out.strips.len());
        let (e, seg) = key(group[0]);
        let strips: Vec<&Strip> = group.iter().map(|&i| &out.strips[i]).collect();
        let edge = &out.edges[e];
        let slope = edge.profile.slope_of(seg);
        for polygon in outlines(edge, &strips) {
            let area = area3(&polygon);
            if polygon.len() < 3 || area <= POINT_EPS_SQ {
                continue;
            }
            match wall_of(e) {
                Some(wall) if slope > 0.0 => roof.faces.push(Face {
                    wall,
                    segment: seg + layer.shift.get(e).copied().unwrap_or(0),
                    slope,
                    polygon,
                    area,
                }),
                wall => roof.uprights.push(Upright {
                    wall,
                    polygon,
                    area,
                }),
            }
        }
    }
    // Lines along the paths of the front's corners.
    let mut lines: Vec<Line> = Vec::new();
    for c in &out.creases {
        if c.joint {
            continue;
        }
        let (a, b) = (&out.edges[c.first], &out.edges[c.second]);
        let (sa, sb) = (
            a.profile.slope_after(c.z0) > 0.0,
            b.profile.slope_after(c.z0) > 0.0,
        );
        // A verge on a face that leans runs out with it (MODEL-023).
        let square = a.u.dot(b.u).abs() <= PARALLEL_EPS.sqrt()
            && a.profile.slope_after(c.z0) >= -SEAM_EPS
            && b.profile.slope_after(c.z0) >= -SEAM_EPS;
        let kind = match (sa, sb, c.convex) {
            (true, true, true) => LineKind::Hip,
            (true, true, false) => LineKind::Valley,
            (false, false, _) => continue,
            (_, _, false) => LineKind::WallValley,
            _ if !square => LineKind::VergeOblique,
            // The plane comes second along the front: the line is at the
            // start of its eave, which is its left seen from outside.
            (false, true, true) => LineKind::VergeLeft,
            (true, false, true) => LineKind::VergeRight,
        };
        // With an upright face the plane's wall is named first.
        let walls = if sa || sb {
            if sa {
                [wall_of(c.first), wall_of(c.second)]
            } else {
                [wall_of(c.second), wall_of(c.first)]
            }
        } else {
            [None, None]
        };
        // A line that flat is named as a horizontal one (MODEL-010).
        let kind = match kind {
            LineKind::Hip if flat(c.z1 - c.z0, (c.p1 - c.p0).len()) => LineKind::Ridge,
            LineKind::VergeOblique if flat(c.z1 - c.z0, (c.p1 - c.p0).len()) => LineKind::ShedTop,
            kind => kind,
        };
        let (a, b) = ([c.p0.x, c.p0.y, c.z0], [c.p1.x, c.p1.y, c.z1]);
        lines.push(Line { kind, a, b, walls });
    }
    for t in &out.tops {
        let (a, b) = (&out.edges[t.a], &out.edges[t.b]);
        let (sa, sb) = (
            a.profile.slope_before(t.z) > 0.0,
            b.profile.slope_before(t.z) > 0.0,
        );
        let kind = match (sa, sb) {
            (true, true) => LineKind::Ridge,
            (false, false) => continue,
            _ => LineKind::ShedTop,
        };
        lines.push(Line {
            kind,
            a: [t.p.x, t.p.y, t.z],
            b: [t.q.x, t.q.y, t.z],
            walls: [wall_of(t.a), wall_of(t.b)],
        });
    }
    for l in &out.levels {
        let p = &out.edges[l.edge].profile;
        let kind = match (p.slope_of(l.below) > 0.0, p.slope_of(l.above) > 0.0) {
            (false, true) => LineKind::Eave,
            (true, _) => LineKind::Break,
            (false, false) => continue,
        };
        lines.push(Line {
            kind,
            a: [l.p.x, l.p.y, l.z],
            b: [l.q.x, l.q.y, l.z],
            walls: [wall_of(l.edge), None],
        });
    }
    // Where a plane ended on a parallel one that goes on at another pitch
    // the line is a break (MODEL-008).
    let mut over: Vec<Line> = Vec::new();
    for c in &out.cuts {
        let (loser, winner) = (&out.edges[c.loser], &out.edges[c.winner]);
        // A loser upright up to this height has no plane below the line,
        // whether or not its plane would start there (MODEL-008).
        let upright = loser.slope_to(c.z) <= 0.0;
        if loser.is_step() || upright {
            // The top of a cheek or of an upright wall a plane passes
            // over: the plane's lower edge there, an eave on an upright
            // face. Not where the plane
            // closes against another at this very height: there the line
            // is that ridge or shed top.
            let d = c.q - c.p;
            let len = d.len();
            // A plane that came in to its wall line at this very height has
            // its edge there all along its side already.
            let starts = winner.profile.first_knot().filter(|_| winner.came > 0.0);
            if len <= POINT_EPS || starts.is_some_and(|k| same_height(k, c.z)) {
                continue;
            }
            let u = d * (1.0 / len);
            let mut closed: Vec<(f64, f64)> = out
                .tops
                .iter()
                .filter(|t| {
                    (t.a == c.winner || t.b == c.winner)
                        && same_height(t.z, c.z)
                        && u.cross(t.p - c.p).abs() <= POINT_EPS
                        && u.cross(t.q - c.p).abs() <= POINT_EPS
                })
                .map(|t| {
                    let (a, b) = (u.dot(t.p - c.p), u.dot(t.q - c.p));
                    (a.min(b).max(0.0), a.max(b).min(len))
                })
                .filter(|(a, b)| b - a > POINT_EPS)
                .collect();
            closed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut at = 0.0;
            let mut open = Vec::new();
            for (a, b) in closed {
                if a - at > POINT_EPS {
                    open.push((at, a));
                }
                at = at.max(b);
            }
            if len - at > POINT_EPS {
                open.push((at, len));
            }
            for (a, b) in open {
                let (p, q) = (c.p + u * a, c.p + u * b);
                over.push(Line {
                    kind: LineKind::Eave,
                    a: [p.x, p.y, c.z],
                    b: [q.x, q.y, c.z],
                    walls: [wall_of(c.winner), None],
                });
            }
        } else if loser.slope_to(c.z) > 0.0 && winner.profile.slope_after(c.z) > 0.0 {
            // Where the plane that ends goes on beneath the other, an
            // overhang, the line is a valley (MODEL-017).
            lines.push(Line {
                kind: if c.under {
                    LineKind::Valley
                } else {
                    LineKind::Break
                },
                a: [c.p.x, c.p.y, c.z],
                b: [c.q.x, c.q.y, c.z],
                walls: [wall_of(c.loser), wall_of(c.winner)],
            });
        } else if loser.slope_to(c.z) > 0.0 {
            // A plane with priority that ended on an upright face: level
            // against it, seen from its eave (MODEL-008, MODEL-010).
            lines.push(Line {
                kind: LineKind::WallFront,
                a: [c.p.x, c.p.y, c.z],
                b: [c.q.x, c.q.y, c.z],
                walls: [wall_of(c.loser), wall_of(c.winner)],
            });
        }
    }
    // A plane that changes its pitch at the height where it passes over an
    // upright face has its lower edge there, not a break in itself.
    let lines: Vec<Line> = lines
        .into_iter()
        .flat_map(|l| {
            if l.kind == LineKind::Break && l.walls[1].is_none() {
                let cutters: Vec<&Line> =
                    over.iter().filter(|o| o.walls[0] == l.walls[0]).collect();
                without(l, &cutters)
            } else {
                vec![l]
            }
        })
        .chain(over.iter().cloned())
        .collect();
    // Where a plane ends on a parallel one that starts at that height the
    // line is their break, not also the eave of the one that goes on.
    let breaks: Vec<Line> = lines
        .iter()
        .filter(|l| l.kind == LineKind::Break && l.walls[1].is_some())
        .cloned()
        .collect();
    let mut kept = Vec::with_capacity(lines.len());
    for l in lines {
        if l.kind != LineKind::Eave {
            kept.push(l);
            continue;
        }
        let cutters: Vec<&Line> = breaks.iter().filter(|b| b.walls[1] == l.walls[0]).collect();
        kept.extend(without(l, &cutters));
    }
    roof.lines.extend(kept);
}

/// Joins pieces of one line that follow each other straight on.
pub(super) fn join_lines(mut lines: Vec<Line>) -> Vec<Line> {
    lines.retain(|l| l.length() > POINT_EPS);
    let mut out: Vec<Line> = Vec::new();
    let near = |a: [f64; 3], b: [f64; 3]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= POINT_EPS_X4 && (a[2] - b[2]).abs() <= 4.0 * HEIGHT_EPS
    };
    // The lines kept so far by the cell of their end, in cells larger
    // than `near` in plan, so a line asks only those ending nearby, in the
    // order they were kept. Of a few lines all are asked: only those
    // `near` count either way.
    let cell = |p: [f64; 3]| {
        (
            (p[0] / POINT_EPS_X8).floor() as i64,
            (p[1] / POINT_EPS_X8).floor() as i64,
        )
    };
    let few = lines.len() <= FEW;
    let mut ends = Cells::new();
    'next: for l in lines {
        let (all, filed) = if few {
            (out.len(), Vec::new())
        } else {
            (0, ends.around(cell(l.a)))
        };
        crate::work::tick(1 + all + filed.len());
        for k in (0..all).chain(filed) {
            let o = &mut out[k];
            if o.kind != l.kind || o.walls != l.walls || !near(o.b, l.a) {
                continue;
            }
            let (d1, d2) = (
                [o.b[0] - o.a[0], o.b[1] - o.a[1], o.b[2] - o.a[2]],
                [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]],
            );
            let cross = [
                d1[1] * d2[2] - d1[2] * d2[1],
                d1[2] * d2[0] - d1[0] * d2[2],
                d1[0] * d2[1] - d1[1] * d2[0],
            ];
            let c = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            // Going on, not back over it: two faces of one wall name the
            // break between them once each way.
            let on = d1[0] * d2[0] + d1[1] * d2[1] + d1[2] * d2[2] > 0.0;
            if on && c <= 1e-9 * o.length() * l.length() + 1e-12 {
                if !few {
                    ends.remove(cell(o.b), k);
                    ends.push(cell(l.b), k);
                }
                o.b = l.b;
                continue 'next;
            }
        }
        if !few {
            ends.push(cell(l.b), out.len());
        }
        out.push(l);
    }
    out
}

/// Takes out the lines along an upright face without height (MODEL-021):
/// where the faces on the two sides of a gable's line are one plane within
/// [`SEAM_EPS`] in direction and [`DRAWN_EPS`] in distance, each ends
/// there on nothing, and the two lines that say so go as far as they lie
/// on each other.
/// The same for a plane without width: a valley and a hip on each other
/// with one plane beyond both.
pub(super) fn without_seams(roof: &mut Roof) {
    use LineKind::*;
    let edge = |k: LineKind| matches!(k, VergeLeft | VergeRight | VergeOblique | WallValley);
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let len = |a: [f64; 3]| dot(a, a).sqrt();
    // The unit normal of the face of `wall` that holds `p` and `q`.
    let normal = |wall: Option<usize>, p: [f64; 3], q: [f64; 3]| -> Option<[f64; 3]> {
        let lead = *roof.lead.get(wall?)?;
        roof.faces.iter().filter(|f| f.wall == lead).find_map(|f| {
            let m = f.polygon.len();
            let mut n = [0.0; 3];
            for i in 0..m {
                let c = cross(f.polygon[i], f.polygon[(i + 1) % m]);
                n = [n[0] + c[0], n[1] + c[1], n[2] + c[2]];
            }
            let l = len(n);
            if m < 3 || l <= POINT_EPS_SQ {
                return None;
            }
            let n = [n[0] / l, n[1] / l, n[2] / l];
            let on = |x: [f64; 3]| dot(n, sub(x, f.polygon[0])).abs() <= DRAWN_EPS;
            (on(p) && on(q)).then_some(n)
        })
    };
    let n = roof.lines.len();
    // For every line the stretches (along it, in metres) that go.
    let mut gone: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    // Only edges with edges and hips with valleys are ever a pair: each
    // line asks those of the other kind, in their order.
    let of = |f: &dyn Fn(LineKind) -> bool| -> Vec<usize> {
        (0..n).filter(|&j| f(roof.lines[j].kind)).collect()
    };
    let (edges, hips, valleys) = (of(&edge), of(&|k| k == Hip), of(&|k| k == Valley));
    for i in 0..n {
        let with: &[usize] = match roof.lines[i].kind {
            k if edge(k) => &edges,
            Hip => &valleys,
            Valley => &hips,
            _ => &[],
        };
        let from = with.partition_point(|&j| j <= i);
        crate::work::tick(1 + with.len() - from);
        for &j in &with[from..] {
            let (l, o) = (&roof.lines[i], &roof.lines[j]);
            // A valley and a hip on each other: a plane without width
            // between the two faces beyond it.
            let sliver = matches!((l.kind, o.kind), (Hip, Valley) | (Valley, Hip));
            if !sliver && (!edge(l.kind) || !edge(o.kind) || l.walls[0] == o.walls[0]) {
                continue;
            }
            let d = sub(l.b, l.a);
            let ll = len(d);
            if ll <= POINT_EPS {
                continue;
            }
            let u = [d[0] / ll, d[1] / ll, d[2] / ll];
            let off = |x: [f64; 3]| len(cross(sub(x, l.a), u));
            // The two lines of a plane without width lie apart by more
            // than the step between the faces beyond, by how flat the
            // plane crosses them: the step itself is asked below, square
            // to the faces.
            let apart = if sliver { 4.0 * DRAWN_EPS } else { DRAWN_EPS };
            if off(o.a) > apart || off(o.b) > apart {
                continue;
            }
            // Parallel as lines too: a short line across is within
            // `DRAWN_EPS` of this one at both ends without lying on it.
            let od = sub(o.b, o.a);
            if len(cross(od, u)) > SEAM_EPS * len(od).max(POINT_EPS) + 2.0 * POINT_EPS {
                continue;
            }
            let (t0, t1) = (dot(sub(o.a, l.a), u), dot(sub(o.b, l.a), u));
            let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(ll));
            if hi - lo <= POINT_EPS {
                continue;
            }
            let at = |t: f64| [l.a[0] + u[0] * t, l.a[1] + u[1] * t, l.a[2] + u[2] * t];
            let lead = |w: Option<usize>| w.and_then(|w| roof.lead.get(w).copied());
            // The walls of the two faces beyond: for a plane without
            // width the two walls the lines do not share.
            let (wa, wb) = if sliver {
                let shared = |x: usize, y: usize| {
                    lead(l.walls[x]).is_some() && lead(l.walls[x]) == lead(o.walls[y])
                };
                match (0..2)
                    .flat_map(|x| (0..2).map(move |y| (x, y)))
                    .find(|&(x, y)| shared(x, y))
                {
                    Some((x, y)) => (l.walls[1 - x], o.walls[1 - y]),
                    None => continue,
                }
            } else {
                (l.walls[0], o.walls[0])
            };
            let (Some(a), Some(b)) = (normal(wa, at(lo), at(hi)), normal(wb, at(lo), at(hi)))
            else {
                continue;
            };
            if len(cross(a, b)) > SEAM_EPS {
                continue;
            }
            gone[i].push((lo, hi));
            let back = |t: f64| (t - t0) * (t1 - t0).signum();
            gone[j].push((back(lo).min(back(hi)), back(lo).max(back(hi))));
        }
    }
    if gone.iter().all(Vec::is_empty) {
        return;
    }
    let mut out = Vec::with_capacity(n);
    for (l, mut cuts) in std::mem::take(&mut roof.lines).into_iter().zip(gone) {
        if cuts.is_empty() {
            out.push(l);
            continue;
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let d = sub(l.b, l.a);
        let ll = len(d);
        let at = |t: f64| {
            let f = t / ll;
            [l.a[0] + d[0] * f, l.a[1] + d[1] * f, l.a[2] + d[2] * f]
        };
        let mut from = 0.0;
        for (lo, hi) in cuts.into_iter().chain([(ll, ll)]) {
            if lo - from > POINT_EPS {
                out.push(Line {
                    a: at(from),
                    b: at(lo),
                    ..l.clone()
                });
            }
            from = from.max(hi);
        }
    }
    roof.lines = out;
}
