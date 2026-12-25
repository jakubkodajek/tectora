//! The checks every roof passes before it is returned: above its wall
//! line, and the self-check (MODEL-014).

use std::cell::OnceCell;

use super::*;
use crate::predicates::BESIDE_EPS_X4;

/// The plan gradient of a face's plane: how much it rises per metre in x
/// and in y. `None` for a face upright in plan.
pub(super) fn gradient(poly: &[[f64; 3]]) -> Option<V2> {
    let n = poly.len();
    let mut nn = [0.0; 3];
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        nn[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nn[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nn[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    (nn[2].abs() > 1e-12).then(|| V2::new(-nn[0] / nn[2], -nn[1] / nn[2]))
}

/// The height of a face's plane over the plan point `p`, where the face
/// lies over it.
#[cfg(test)]
pub(super) fn face_over(f: &Face, p: V2) -> Option<f64> {
    if !over_plan(&f.polygon, p) {
        return None;
    }
    slant(&f.polygon).map(|s| height(&s, p))
}

/// Whether the plan point `p` lies within `q` in plan.
fn over_plan(q: &[[f64; 3]], p: V2) -> bool {
    let n = q.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (q[i], q[if i + 1 < n { i + 1 } else { 0 }]);
        if (a[1] > p.y) != (b[1] > p.y) && p.x < a[0] + (p.y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            inside = !inside;
        }
    }
    inside
}

/// The plan gradient of a face's plane and a point of the face.
type Slope = (V2, [f64; 3]);

/// The plane of a face: how it rises and the mean of its corners.
fn slant(q: &[[f64; 3]]) -> Option<Slope> {
    let n = q.len();
    let g = gradient(q)?;
    let c = q.iter().fold([0.0; 3], |s, v| {
        [
            s[0] + v[0] / n as f64,
            s[1] + v[1] / n as f64,
            s[2] + v[2] / n as f64,
        ]
    });
    Some((g, c))
}

/// The height of a face's plane ([`slant`]) at `p`.
fn height((g, c): &Slope, p: V2) -> f64 {
    c[2] + g.x * (p.x - c[0]) + g.y * (p.y - c[1])
}

/// The plan box of a face, `2 * SURFACE_EPS` wider all round: a point off
/// it is within `SURFACE_EPS` of none of the face's sides and [`face_over`]
/// finds it inside none of them (no side straddles it, or it is left of all
/// that do, an even number). Everywhere for a face with a number that is
/// not finite.
fn sample_box(f: &Face) -> [f64; 4] {
    if f.polygon.iter().flatten().all(|v| v.is_finite()) {
        let b = crate::geom::boxes::plan_box(&f.polygon);
        let e = 2.0 * SURFACE_EPS;
        [b[0] - e, b[1] - e, b[2] + e, b[3] + e]
    } else {
        EVERYWHERE
    }
}

/// The box every point is in.
const EVERYWHERE: [f64; 4] = [
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
    f64::INFINITY,
    f64::INFINITY,
];

/// Whether `p` is not off the box `b` (a point that is not finite is not).
fn near_box(b: &[f64; 4], p: V2) -> bool {
    !(p.x < b[0] || p.y < b[1] || p.x > b[2] || p.y > b[3])
}

/// The box of the side `a b`, twice `SURFACE_EPS` wider all round: off it
/// a point is farther than `SURFACE_EPS` from the side. Everywhere for a
/// side with a number that is not finite.
fn side_box(a: V2, b: V2) -> [f64; 4] {
    if !(a.is_finite() && b.is_finite()) {
        return EVERYWHERE;
    }
    let e = 2.0 * SURFACE_EPS;
    [
        a.x.min(b.x) - e,
        a.y.min(b.y) - e,
        a.x.max(b.x) + e,
        a.y.max(b.y) + e,
    ]
}

/// A side with its [`side_box`].
type Side = (V2, V2, [f64; 4]);

/// Whether `q` lies within `SURFACE_EPS` of one of `sides`.
fn on_a_side(q: V2, sides: &[Side]) -> bool {
    sides
        .iter()
        .any(|(a, b, m)| near_box(m, q) && segment_within(q, *a, *b, SURFACE_EPS))
}

/// Where a roof is above a wall's own plane over its wall line: the wall, and
/// from where to where along it, metres.
#[derive(Clone, Copy)]
pub(super) struct Breach {
    wall: usize,
    from: f64,
    to: f64,
}

/// Whether some of `now` is longer than `BESIDE_EPS_X4` outside all of `known`.
pub(super) fn breaches_more(now: &[Breach], known: &[Breach]) -> bool {
    now.iter().any(|b| {
        crate::work::tick(known.len());
        let mut there: Vec<&Breach> = known.iter().filter(|k| k.wall == b.wall).collect();
        there.sort_by(|x, y| x.from.total_cmp(&y.from));
        let mut at = b.from;
        for k in there {
            if k.from - at > BESIDE_EPS_X4 {
                break;
            }
            at = at.max(k.to);
        }
        // One shorter than that where the other roof has none counts too.
        b.to - at > BESIDE_EPS_X4 || at == b.from && b.to > at
    })
}

/// Where along the line through `p` in the direction `u` the side `a b` meets it:
/// at its ends where it lies on the line, or where it runs across.
fn meets_side(p: V2, u: V2, a: V2, b: V2) -> [Option<f64>; 2] {
    let (h, k) = (u.cross(a - p), u.cross(b - p));
    let (s, t) = (u.dot(a - p), u.dot(b - p));
    if h.abs() <= SURFACE_EPS && k.abs() <= SURFACE_EPS {
        [Some(s), Some(t)]
    } else if (h > 0.0) != (k > 0.0) {
        [Some(s + (t - s) * h / (h - k)), None]
    } else {
        [None, None]
    }
}

/// The stretches of `from` to `to` between the places `cuts`, but for those no
/// longer than `BESIDE_EPS_X4`: a line is asked that far beside a wall, and what is
/// shorter there may be none on the wall line.
fn between(from: f64, to: f64, cuts: Vec<f64>) -> Vec<(f64, f64)> {
    let mut at: Vec<f64> = cuts.into_iter().filter(|c| *c > from && *c < to).collect();
    at.extend([from, to]);
    at.sort_by(f64::total_cmp);
    (at.windows(2).map(|w| (w[0], w[1])))
        .filter(|(a, b)| b - a > BESIDE_EPS_X4)
        .collect()
}

/// The post-condition of a finished roof (MODEL-017): just inside an eave
/// wall's own wall line, wherever its eave line is a side of the eave
/// outline, no face is above that wall's own plane by more than
/// `DRAWN_EPS`, but a wall's own overhang over its own strip. Every plane
/// is the plane of a wall swept in from its eave line, so the first
/// plane to reach a point of a wall's line is at most that wall's own.
/// Not asked of a wall that a parallel plane of another pitch takes over
/// (`MODEL-008`), of a wall with priority, of a wall that leans, of a
/// wall closed in front or taken without its overhang: for those another
/// plane is meant to be there. A wall without a face of its own is asked
/// like any other: a passed wall's eave line is no side of the outline.
/// Every face is asked as far as it lies along the line, its highest point there
/// at an end of that stretch. Returns where it fails.
pub(super) fn above_its_wall_line(groups: &[Group], roof: &Roof, passed_too: bool) -> Vec<Breach> {
    let m = groups.len();
    // The face label of a group: walls in one plane carry one label, that
    // of the first of them, whichever wall is drawn first.
    let label = |g: &Group| roof.lead.get(g.lead).copied().unwrap_or(g.lead);
    let loops: Vec<&Vec<V2>> = std::iter::once(&roof.outline)
        .chain(&roof.courtyards)
        .collect();
    let sides: Vec<Side> = loops
        .iter()
        .flat_map(|l| {
            let k = l.len();
            (0..k).map(move |j| {
                let (a, b) = (l[j], l[(j + 1) % k]);
                (a, b, side_box(a, b))
            })
        })
        .collect();
    // The box of the line beside a wall from `p` to `q`, a micrometre
    // wider for their rounding; everywhere where a number is not finite.
    let run = |p: V2, q: V2| {
        let e = 1e-6;
        let b = [
            p.x.min(q.x) - e,
            p.y.min(q.y) - e,
            p.x.max(q.x) + e,
            p.y.max(q.y) + e,
        ];
        if b.iter().all(|v| v.is_finite()) {
            b
        } else {
            EVERYWHERE
        }
    };
    let meets =
        |a: &[f64; 4], b: &[f64; 4]| !(a[2] < b[0] || a[0] > b[2] || a[3] < b[1] || a[1] > b[3]);
    // The strip of group `k`: between its wall line and its eave line,
    // along it as far as the eave lines beside it.
    let strip = |k: usize, p: V2| {
        let w = &groups[k];
        let (before, after) = (&groups[(k + m - 1) % m], &groups[(k + 1) % m]);
        let along = w.u.dot(p - w.a);
        let out = -w.u.left().dot(p - w.a);
        let len = (w.b - w.a).len();
        along >= -before.overhang - POINT_EPS
            && along <= len + after.overhang + POINT_EPS
            && out >= -2.0 * BESIDE_EPS
            && out <= w.overhang + POINT_EPS
    };
    // The back of a recess that the overhangs of its sides close, and
    // those sides: the recess is roofed over (MODEL-002).
    let closes = |b: usize| {
        let (w, p, q) = (&groups[b], &groups[(b + m - 1) % m], &groups[(b + 1) % m]);
        let inside = p.u.cross(w.u) < -PARALLEL_EPS && w.u.cross(q.u) < -PARALLEL_EPS;
        let facing = (p.u + q.u).len() <= PARALLEL_EPS;
        let both = p.overhang + q.overhang;
        !(w.point || p.point || q.point)
            && inside
            && facing
            && both > POINT_EPS
            && p.u.left().dot(q.a - p.a).abs() <= both + POINT_EPS
    };
    let boxes: Vec<[f64; 4]> = roof.faces.iter().map(sample_box).collect();
    let corners = roof.faces.iter().map(|f| f.polygon.len()).sum();
    let mut fails = Vec::new();
    for (g, w) in groups.iter().enumerate() {
        let len = (w.b - w.a).len();
        if closes(g)
            || closes((g + 1) % m)
            || closes((g + m - 1) % m)
            || w.point
            || !w.eave_wall
            || w.yields
            || len < 4.0 * DRAWN_EPS
            || w.profile.knots().iter().any(|k| k.slope < 0.0)
            || roof.without_overhang.contains(&w.lead)
        {
            continue;
        }
        let Some((_, own, _)) = w.profile.delayed(w.overhang + BESIDE_EPS) else {
            continue;
        };
        let n = w.u.left();
        let rises: Vec<f64> = w
            .profile
            .knots()
            .iter()
            .filter(|k| k.slope > 0.0)
            .map(|k| 1.0 / k.slope)
            .collect();
        crate::work::tick(corners);
        let taken = roof.faces.iter().any(|f| {
            f.wall != label(w)
                && gradient(&f.polygon).is_some_and(|d| {
                    let r = d.len();
                    r > SURFACE_EPS
                        && d.dot(n) >= r * (1.0 - PARALLEL_EPS)
                        && rises.iter().all(|t| (t - r).abs() > SURFACE_EPS)
                })
        });
        if taken {
            continue;
        }
        // A wall that the overhang of a higher eave passes is asked all
        // along its line (MODEL-017).
        crate::work::tick(m + roof.faces.len());
        let passed = passed_too && !passers(groups, g).is_empty();
        let (first, last) = (DRAWN_EPS, len - DRAWN_EPS);
        let on = |t: f64| w.a + w.u * t;
        // Only the sides and faces whose boxes the line's box meets can be asked.
        let foot = |t: f64| on(t) - n * w.overhang;
        let just_in = |t: f64| on(t) + n * BESIDE_EPS;
        let back = run(foot(first), foot(last));
        let beside = run(just_in(first), just_in(last));
        let near_faces: Vec<_> = (0..roof.faces.len())
            .filter(|&i| meets(&boxes[i], &beside))
            .map(|i| (&roof.faces[i], &boxes[i], slant(&roof.faces[i].polygon)))
            .collect();
        // A plane taken over within `DRAWN_EPS` (MODEL-008) is up to
        // `DRAWN_EPS` above: that is no breach, rounding included.
        let fine = |z: f64| z <= own + DRAWN_EPS + SURFACE_EPS;
        let near_sides: OnceCell<Vec<Side>> = OnceCell::new();
        let find_sides = || {
            sides
                .iter()
                .filter(|(_, _, m)| meets(m, &back))
                .copied()
                .collect()
        };
        // The sides of those faces the line can lie on.
        let edges: OnceCell<Vec<Side>> = OnceCell::new();
        let find_edges = || {
            let mut edges = Vec::new();
            for (f, ..) in &near_faces {
                let q = &f.polygon;
                crate::work::tick(q.len());
                for i in 0..q.len() {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    let (a, b) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
                    let m = side_box(a, b);
                    if meets(&m, &beside) {
                        edges.push((a, b, m));
                    }
                }
            }
            edges
        };
        let high = |s: &Slope, t: f64| !fine(height(s, just_in(t)));
        // The stretches along the line under a face that is above its bound at an
        // end of one. Not within `DRAWN_EPS` of the wall's ends: where a plane ends
        // that close to the corner it ends there as drawn.
        let mut above: Vec<(&Slope, usize, f64, f64)> = Vec::new();
        for (f, _, s) in &near_faces {
            let Some(s) = s.as_ref().filter(|s| high(s, first) || high(s, last)) else {
                continue;
            };
            let q = &f.polygon;
            crate::work::tick(q.len());
            let cuts = (0..q.len())
                .flat_map(|i| {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    let (a, b) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
                    meets_side(just_in(0.0), w.u, a, b)
                })
                .flatten()
                .collect();
            above.extend(
                between(first, last, cuts)
                    .into_iter()
                    .filter(|&(from, to)| high(s, from) || high(s, to))
                    .filter(|&(from, to)| over_plan(q, just_in((from + to) * 0.5)))
                    .map(|(from, to)| (s, f.wall, from, to)),
            );
        }
        for (s, of, from, to) in above {
            // What is asked of the point changes along the stretch where the eave
            // line begins or ends to be a side of the outline, where a gable's eave
            // line or the wall's own face on the way to it ends, at the ends of the
            // strips and at the edge of any other face.
            let edges = edges.get_or_init(find_edges);
            let eaves = near_sides.get_or_init(find_sides);
            crate::work::tick(edges.len() + eaves.len() + m);
            let mut cuts: Vec<f64> = (eaves.iter())
                .flat_map(|(a, b, _)| meets_side(foot(0.0), w.u, *a, *b))
                .chain((edges.iter()).flat_map(|(a, b, _)| meets_side(just_in(0.0), w.u, *a, *b)))
                .flatten()
                .collect();
            cuts.extend(gable_cuts(groups, roof, g));
            for o in (0..m).filter(|&o| label(&groups[o]) == of) {
                cuts.extend(strip_cuts(groups, o, just_in(0.0), w.u));
                cuts.extend(upright_cuts(groups, roof, (g, o)));
            }
            for (from, to) in between(from, to, cuts) {
                let (h0, h1) = (high(s, from), high(s, to));
                if !(h0 || h1) {
                    continue;
                }
                let t = (from + to) * 0.5;
                let p = just_in(t);
                // Where two faces lie over the point, one is an overhang over a
                // lower roof: that is roof twice, and this bound is not asked.
                crate::work::tick(near_faces.len());
                let over = near_faces
                    .iter()
                    .filter(|(f, m, _)| near_box(m, p) && over_plan(&f.polygon, p));
                if over.count() != 1 {
                    continue;
                }
                if ends_on_a_gable(groups, roof, g, [foot(t), p]) {
                    continue;
                }
                crate::work::tick(if passed { 0 } else { eaves.len() });
                if !passed && !on_a_side(foot(t), eaves) {
                    continue;
                }
                // Along the edge of a face which side the line falls on is rounding.
                crate::work::tick(edges.len());
                if on_a_side(p, edges) {
                    continue;
                }
                crate::work::tick(m);
                if (0..m).any(|o| {
                    label(&groups[o]) == of
                        && (strip(o, p) || ends_on_an_upright(groups, roof, (g, o), t))
                }) {
                    continue;
                }
                // The part of it that is above the bound.
                let (z0, z1) = (height(s, just_in(from)), height(s, just_in(to)));
                let limit = from + (to - from) * ((own + DRAWN_EPS + SURFACE_EPS - z0) / (z1 - z0));
                fails.push(Breach {
                    wall: g,
                    from: if h0 { from } else { limit },
                    to: if h1 { to } else { limit },
                });
            }
        }
    }
    fails
}

/// Where along the line through `p` in the direction `u` the strip of the wall `o`
/// begins or ends, as [`above_its_wall_line`] has it.
fn strip_cuts(groups: &[Group], o: usize, p: V2, u: V2) -> Vec<f64> {
    let (m, w) = (groups.len(), &groups[o]);
    let (before, after) = (&groups[(o + m - 1) % m], &groups[(o + 1) % m]);
    let len = (w.b - w.a).len();
    let at = |way: V2, ends: [f64; 2]| {
        let (from, per) = (way.dot(p - w.a), way.dot(u));
        ends.into_iter()
            .filter(move |_| per.abs() > PARALLEL_EPS)
            .map(move |e| (e - from) / per)
    };
    at(
        w.u,
        [
            -before.overhang - POINT_EPS,
            len + after.overhang + POINT_EPS,
        ],
    )
    .chain(at(
        w.u.left() * -1.0,
        [-2.0 * BESIDE_EPS, w.overhang + POINT_EPS],
    ))
    .collect()
}

/// Where along the wall `g` the answer of [`ends_on_a_gable`] can change: where the
/// eave line of a gable beside it crosses its eave line or the line it is asked on,
/// and where the edge of its own face crosses the middle of the way between.
fn gable_cuts(groups: &[Group], roof: &Roof, g: usize) -> Vec<f64> {
    let (m, w) = (groups.len(), &groups[g]);
    let own = roof.lead.get(w.lead).copied().unwrap_or(w.lead);
    let n = w.u.left();
    let mut out = Vec::new();
    for gable in [&groups[(g + m - 1) % m], &groups[(g + 1) % m]] {
        if gable.point || !gable.profile.knots().is_empty() {
            continue;
        }
        let past = |p: V2| gable.u.left().dot(p - gable.a) + gable.overhang;
        let (eave, on) = (w.a - n * w.overhang, w.a + n * BESIDE_EPS);
        let per = gable.u.left().dot(w.u);
        let (from, to) = (past(eave), past(on));
        if per.abs() > PARALLEL_EPS {
            out.extend([-from / per, -to / per]);
        }
        let apart = from - to;
        if apart.abs() <= POINT_EPS {
            continue;
        }
        // The point asked, `t` along the wall: a line too.
        let asked = |t: f64| {
            let from = from + per * t;
            eave + w.u * t + (on - eave) * (from / apart / 2.0)
        };
        let (p, q) = (asked(0.0), asked(1.0));
        let step = (q - p).len();
        let Some(u) = (q - p).unit() else { continue };
        for f in roof.faces.iter().filter(|f| f.wall == own) {
            let k = f.polygon.len();
            crate::work::tick(k);
            for i in 0..k {
                let (a, b) = (f.polygon[i], f.polygon[(i + 1) % k]);
                let (a, b) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
                out.extend(
                    meets_side(p, u, a, b)
                        .into_iter()
                        .flatten()
                        .map(|s| s / step),
                );
            }
        }
    }
    out
}

/// The wall line of the wall `o` across the strip of the wall `g`, where the two are
/// not parallel: where the way from `t` along the eave line of `g` straight in to
/// its wall line crosses it, and how that point moves per metre of `t`.
fn crossing(groups: &[Group], (g, o): (usize, usize), t: f64) -> Option<(V2, V2)> {
    let (w, x) = (&groups[g], &groups[o]);
    let (n, into) = (w.u.left(), x.u.left());
    if x.point || !x.eave_wall || x.overhang <= POINT_EPS || n.dot(into) <= PARALLEL_EPS {
        return None;
    }
    let on = w.a + w.u * t;
    let deep = into.dot(x.a - on) / into.dot(n);
    let moves = w.u - n * (into.dot(w.u) / into.dot(n));
    let there = deep < -POINT_EPS && deep > -w.overhang + POINT_EPS;
    there.then_some((on + n * deep, moves))
}

/// Whether the plane of the wall `g` ends, on its way in from `t` along its eave line
/// to its wall line, on the upright face of the wall `o`: below its eave that wall
/// stands on its wall line, from an inside corner on past its end (`MODEL-017`), and
/// its own plane is what lies behind that line. So the way crosses that line past an
/// end that is an inside corner, and the plane of `g` is below the top of the upright
/// face there; its own face lies in front of the line, that of `o` behind it.
fn ends_on_an_upright(
    groups: &[Group],
    roof: &Roof,
    walls @ (g, o): (usize, usize),
    t: f64,
) -> bool {
    let Some((at, _)) = crossing(groups, walls, t) else {
        return false;
    };
    let (w, x) = (&groups[g], &groups[o]);
    let next = |d: usize| {
        let mut j = (o + d) % groups.len();
        while j != o && groups[j].point {
            j = (j + d) % groups.len();
        }
        &groups[j]
    };
    let along = x.u.dot(at - x.a);
    let turn = if along < 0.0 {
        next(groups.len() - 1).u.cross(x.u)
    } else if along > (x.b - x.a).len() {
        x.u.cross(next(1).u)
    } else {
        return false;
    };
    let deep = w.u.left().dot(at - w.a) + w.overhang;
    let own = w.profile.delayed(deep).map(|(_, z, _)| z);
    let below = own.zip(upright_top(x)).is_some_and(|(z, top)| z < top);
    if turn >= -PARALLEL_EPS || !below {
        return false;
    }
    let label = |k: usize| {
        let lead = groups[k].lead;
        roof.lead.get(lead).copied().unwrap_or(lead)
    };
    let beside = x.u.left() * BESIDE_EPS_X4;
    let face_of = |wall: usize, p: V2| {
        crate::work::tick(roof.faces.len());
        (roof.faces.iter()).any(|f| f.wall == wall && over_plan(&f.polygon, p))
    };
    face_of(label(g), at - beside) && face_of(label(o), at + beside)
}

/// How high the upright face on the wall line of `x` goes: to its plane there, less
/// `DRAWN_EPS`, by which two planes are one as drawn (`MODEL-013`).
fn upright_top(x: &Group) -> Option<f64> {
    let (_, z, _) = x.profile.delayed(x.overhang)?;
    Some(z - DRAWN_EPS)
}

/// Where along the wall `g` the answer of [`ends_on_an_upright`] can change: where
/// the wall line of `o` crosses the eave line or the wall line of `g`, where that
/// crossing passes an end of `o` or the plane of `g` the top of the upright face, and
/// where an edge of a face of either ends beside it.
fn upright_cuts(groups: &[Group], roof: &Roof, (g, o): (usize, usize)) -> Vec<f64> {
    let (w, x) = (&groups[g], &groups[o]);
    let (n, into) = (w.u.left(), x.u.left());
    let per = into.dot(w.u);
    if per.abs() <= PARALLEL_EPS {
        return Vec::new();
    }
    let meets = |out: f64| into.dot(x.a - w.a + n * out) / per;
    let ends = [0.0, w.overhang].map(meets);
    let mut cuts = ends.to_vec();
    cuts.extend([x.a, x.b].map(|end| w.u.dot(end - w.a)));
    cuts.extend(upright_top(x).map(|top| meets(w.overhang - w.profile.offset(top))));
    let Some((at, moves)) = ((ends[0] + ends[1]) * 0.5)
        .is_finite()
        .then(|| (ends[0] + ends[1]) * 0.5)
        .and_then(|t| crossing(groups, (g, o), t).map(|(at, v)| (at - v * t, v)))
    else {
        return cuts;
    };
    let (step, Some(u)) = (moves.len(), moves.unit()) else {
        return cuts;
    };
    for beside in [into * BESIDE_EPS_X4, into * -BESIDE_EPS_X4] {
        for f in &roof.faces {
            let k = f.polygon.len();
            crate::work::tick(k);
            for i in 0..k {
                let (a, b) = (f.polygon[i], f.polygon[(i + 1) % k]);
                let (a, b) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
                let met = meets_side(at + beside, u, a, b);
                cuts.extend(met.into_iter().flatten().map(|s| s / step));
            }
        }
    }
    cuts
}

/// Whether the plane of the wall `g` ends on the upright face of a gable
/// beside it on the way from the point `eave` of its eave line to the point
/// `on` straight behind it: from an inside corner a gable's face goes on
/// along its eave line (`MODEL-003`, `MODEL-005`), and where that line runs
/// across the wall's strip the wall's plane lies in front of the face and
/// never gets to `on` (`MODEL-017`).
fn ends_on_a_gable(groups: &[Group], roof: &Roof, g: usize, [eave, on]: [V2; 2]) -> bool {
    let (m, w) = (groups.len(), &groups[g]);
    let own = roof.lead.get(w.lead).copied().unwrap_or(w.lead);
    let ends = |gable: &Group, turn: f64| {
        let past = |p: V2| gable.u.left().dot(p - gable.a) + gable.overhang;
        let (from, to) = (past(eave), past(on));
        if gable.point || !gable.profile.knots().is_empty() || turn > -PARALLEL_EPS {
            return false;
        }
        if from.signum() == to.signum() || from.abs().min(to.abs()) <= POINT_EPS {
            return false;
        }
        let before = eave + (on - eave) * (from / (from - to) / 2.0);
        crate::work::tick(roof.faces.len());
        (roof.faces.iter()).any(|f| f.wall == own && over_plan(&f.polygon, before))
    };
    let (before, after) = (&groups[(g + m - 1) % m], &groups[(g + 1) % m]);
    ends(before, before.u.cross(w.u)) || ends(after, w.u.cross(after.u))
}

/// The self-check (MODEL-014): every number finite, every plane with a
/// positive plan area, and the planes together covering the eave outline
/// exactly once.
pub(super) fn check(roof: Roof, outline: f64) -> Result<Roof, RoofError> {
    let finite = roof
        .faces
        .iter()
        .flat_map(|f| f.polygon.iter().flatten().chain([&f.area]))
        .chain(roof.lines.iter().flat_map(|l| l.a.iter().chain(&l.b)))
        .all(|v| v.is_finite());
    if !finite {
        return Err(RoofError::NotFinite);
    }
    let mut cover = 0.0;
    for f in &roof.faces {
        let a = plan_area(&f.polygon);
        if a < -POINT_EPS {
            return Err(RoofError::Unsound { cover: a, outline });
        }
        cover += a;
    }
    // A face that leans outward is seen from below: its plan area is
    // negative and gives back what the planes above it cover a second
    // time (MODEL-023). A face that stands upright has none.
    for u in &roof.uprights {
        let a = plan_area(&u.polygon);
        if a > POINT_EPS {
            return Err(RoofError::Unsound { cover: a, outline });
        }
        cover += a;
    }
    if (cover - outline).abs() > AREA_EPS * outline.abs().max(1.0) {
        return Err(RoofError::Unsound { cover, outline });
    }
    Ok(roof)
}

/// The stretches of the level line `l` that none of `cutters` lies on.
pub(super) fn without(l: Line, cutters: &[&Line]) -> Vec<Line> {
    let (p, q) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let len = (q - p).len();
    if len <= POINT_EPS {
        return Vec::new();
    }
    let u = (q - p) * (1.0 / len);
    let mut cut: Vec<(f64, f64)> = cutters
        .iter()
        .filter(|b| same_height(b.a[2], l.a[2]) && same_height(b.b[2], l.a[2]))
        .filter_map(|b| {
            let (a, c) = (V2::new(b.a[0], b.a[1]), V2::new(b.b[0], b.b[1]));
            let on = u.cross(a - p).abs() <= POINT_EPS && u.cross(c - p).abs() <= POINT_EPS;
            let (lo, hi) = (
                u.dot(a - p).min(u.dot(c - p)),
                u.dot(a - p).max(u.dot(c - p)),
            );
            (on && hi.min(len) - lo.max(0.0) > POINT_EPS).then_some((lo.max(0.0), hi.min(len)))
        })
        .collect();
    cut.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut at = 0.0;
    for (lo, hi) in cut.into_iter().chain([(len, len)]) {
        if lo - at > POINT_EPS {
            let (a, b) = (p + u * at, p + u * lo);
            out.push(Line {
                a: [a.x, a.y, l.a[2]],
                b: [b.x, b.y, l.b[2]],
                ..l.clone()
            });
        }
        at = at.max(hi);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box test of `above_its_wall_line` skips only what cannot count:
    /// a sample off a face's `sample_box` is on no side of the face and in
    /// it nowhere, for faces of every shape and size, the samples just
    /// beyond the margin among them.
    #[test]
    fn a_sample_off_the_box_of_a_face_is_on_none_of_its_sides_and_in_none_of_it() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut off, mut inside) = (0, 0);
        for case in 0..400 {
            let scale = [1e-3, 1.0, 1e3][case % 3];
            let n = 3 + case % 9;
            let (cx, cy) = (next() * scale * 50.0, next() * scale * 50.0);
            let polygon: Vec<[f64; 3]> = (0..n)
                .map(|k| {
                    let a = std::f64::consts::TAU * (k as f64 + next() * 0.9) / n as f64;
                    let r = scale * (0.2 + next());
                    [cx + r * a.cos(), cy + r * a.sin(), next() * 10.0]
                })
                .collect();
            let f = Face {
                wall: 0,
                segment: 1,
                slope: 1.0,
                polygon,
                area: 0.0,
            };
            let b = sample_box(&f);
            let q = &f.polygon;
            let on_side = |p: V2| {
                (0..q.len()).any(|i| {
                    let (a, c) = (q[i], q[(i + 1) % q.len()]);
                    segment_distance(p, V2::new(a[0], a[1]), V2::new(c[0], c[1])) <= SURFACE_EPS
                })
            };
            for _ in 0..200 {
                let d = [0.0, 1e-12, 1e-9, 1e-7, next() * scale][(next() * 5.0) as usize % 5];
                let (u, v) = (next(), next());
                let p = match (next() * 5.0) as usize {
                    0 => V2::new(b[0] - d, b[1] + u * (b[3] - b[1])),
                    1 => V2::new(b[2] + d, b[1] + u * (b[3] - b[1])),
                    2 => V2::new(b[0] + u * (b[2] - b[0]), b[1] - d),
                    3 => V2::new(b[0] + u * (b[2] - b[0]), b[3] + d),
                    _ => V2::new(b[0] + u * (b[2] - b[0]), b[1] + v * (b[3] - b[1])),
                };
                if near_box(&b, p) {
                    inside += usize::from(face_over(&f, p).is_some());
                    continue;
                }
                off += 1;
                assert!(face_over(&f, p).is_none(), "case {case}: {p:?} in {q:?}");
                assert!(!on_side(p), "case {case}: {p:?} on {q:?}");
            }
        }
        assert!(off > 40_000 && inside > 5_000, "{off} off, {inside} inside");
    }
}
