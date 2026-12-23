//! The checks every roof passes before it is returned: above its wall
//! line, and the self-check (MODEL-014).

use std::cell::OnceCell;

use super::*;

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

/// The plane of a face: how it rises and the mean of its corners.
fn slant(q: &[[f64; 3]]) -> Option<(V2, [f64; 3])> {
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
fn height((g, c): &(V2, [f64; 3]), p: V2) -> f64 {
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
/// Returns where it fails: each wall and sample along it.
pub(super) fn above_its_wall_line(
    groups: &[Group],
    roof: &Roof,
    passed_too: bool,
) -> Vec<(usize, usize)> {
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
    // The box of the samples of a wall from `p` to `q`, a micrometre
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
        crate::work::tick(m);
        let passed = passed_too && !passers(groups, g).is_empty();
        let k = 64;
        let at = |j: usize| w.a + w.u * (DRAWN_EPS + (len - 2.0 * DRAWN_EPS) * j as f64 / k as f64);
        // Only the sides and faces whose boxes the samples' box meets
        // can be asked of the samples: off them a sample is off the box.
        let back = run(at(0) - n * w.overhang, at(k) - n * w.overhang);
        let beside = run(at(0) + n * BESIDE_EPS, at(k) + n * BESIDE_EPS);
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
        // The sides of those faces the samples can lie on.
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
        for j in 0..=k {
            crate::work::tick(roof.faces.len());
            // Not within `DRAWN_EPS` of its ends: where a plane ends that
            // close to the corner it ends there as drawn.
            let t = DRAWN_EPS + (len - 2.0 * DRAWN_EPS) * j as f64 / k as f64;
            let on = w.a + w.u * t;
            let p = on + n * BESIDE_EPS;
            // Only a face over the point and too high there fails: without
            // one nothing more is asked of the point.
            let high = near_faces.iter().any(|(f, m, s)| {
                near_box(m, p)
                    && s.as_ref().is_some_and(|s| !fine(height(s, p)))
                    && over_plan(&f.polygon, p)
            });
            if !high {
                continue;
            }
            if ends_on_a_gable(groups, roof, g, [on - n * w.overhang, p]) {
                continue;
            }
            if !passed && !on_a_side(on - n * w.overhang, near_sides.get_or_init(find_sides)) {
                continue;
            }
            // A point on the edge of a face in plan is no sample: which side
            // it falls on is rounding.
            if on_a_side(p, edges.get_or_init(find_edges)) {
                continue;
            }
            let mut over = near_faces
                .iter()
                .filter(|(f, m, _)| near_box(m, p) && over_plan(&f.polygon, p))
                .filter_map(|(f, _, s)| s.as_ref().map(|s| (height(s, p), f.wall)));
            // Where two faces lie over the point, one is an overhang over a
            // lower roof: that is roof twice, and this bound is not asked.
            let (Some((z, of)), None) = (over.next(), over.next()) else {
                continue;
            };
            if fine(z) {
                continue;
            }
            if (0..m).any(|o| label(&groups[o]) == of && strip(o, p)) {
                continue;
            }
            fails.push((g, j));
        }
    }
    fails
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
