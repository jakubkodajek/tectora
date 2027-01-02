//! Where a tower's shaft meets the calculated roofs.

use super::*;

/// The height of the roof at a plan point: the highest face that holds
/// it, `None` beside the roofs.
pub fn roof_height_at(geos: &[crate::result::RoofGeometry], p: Point2) -> Option<f64> {
    let faces = plan_faces(geos, |_| true);
    highest(&faces_at(&faces, p), p)
}

/// A roof face as a shaft reads it: its outline in plan and its plane.
struct PlanFace {
    plan: Vec<Point2>,
    /// A point of the plane and its normal (Newell's).
    o: [f64; 3],
    n: [f64; 3],
}

impl PlanFace {
    /// The height of the face's plane at `p`.
    fn height(&self, p: Point2) -> f64 {
        let (o, [nx, ny, nz]) = (self.o, self.n);
        o[2] - (nx * (p.x - o[0]) + ny * (p.y - o[1])) / nz
    }
}

/// The faces of `geos` that are no walls and whose plan `keep` takes.
fn plan_faces(
    geos: &[crate::result::RoofGeometry],
    keep: impl Fn(&[Point2]) -> bool,
) -> Vec<PlanFace> {
    let mut out = Vec::new();
    for f in geos.iter().flat_map(|g| &g.faces) {
        if f.polygon.len() < 3 || f.pitch_deg >= 89.9 {
            continue;
        }
        crate::work::tick(f.polygon.len());
        let plan: Vec<Point2> = f.polygon.iter().map(|v| Point2::new(v[0], v[1])).collect();
        if !keep(&plan) {
            continue;
        }
        let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
        let n = f.polygon.len();
        for i in 0..n {
            let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
            nx += (a[1] - b[1]) * (a[2] + b[2]);
            ny += (a[2] - b[2]) * (a[0] + b[0]);
            nz += (a[0] - b[0]) * (a[1] + b[1]);
        }
        if nz.abs() < 1e-12 {
            continue;
        }
        out.push(PlanFace {
            plan,
            o: f.polygon[0],
            n: [nx, ny, nz],
        });
    }
    out
}

/// The faces that hold the plan point `p`.
fn faces_at(faces: &[PlanFace], p: Point2) -> Vec<&PlanFace> {
    faces
        .iter()
        .filter(|f| {
            crate::work::tick(f.plan.len());
            point_in(&f.plan, p) || on_outline(&f.plan, p)
        })
        .collect()
}

/// The highest of the planes of `faces` at `p`, `None` without a face.
fn highest(faces: &[&PlanFace], p: Point2) -> Option<f64> {
    faces
        .iter()
        .map(|f| f.height(p))
        .filter(|z| z.is_finite())
        .reduce(f64::max)
}

/// How near a face's outline in plan a point is on it: float noise at
/// building size. Two faces that meet on a ridge share it only to such
/// noise (the own core's planes), so a point on the ridge may lie inside
/// neither by [`point_in`] alone.
const ON_OUTLINE: f64 = 1e-9;

/// Whether `p` lies on a side of `poly` to [`ON_OUTLINE`].
fn on_outline(poly: &[Point2], p: Point2) -> bool {
    let n = poly.len();
    (0..n).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (qx, qy) = (a.x + t * dx - p.x, a.y + t * dy - p.y);
        qx * qx + qy * qy <= ON_OUTLINE * ON_OUTLINE
    })
}

pub(super) fn point_in(poly: &[Point2], p: Point2) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Where a tower's shaft meets the roofs: the roof height at each corner of
/// its footprint (the ground, 0 m, beside the roofs) and
/// the area of the shaft's walls from there up to the tower's base.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shaft {
    /// The footprint's corners where the shaft leaves the roof or the
    /// ground.
    pub bottom: Vec<[f64; 3]>,
    /// Area of the shaft's walls above the roof, m².
    pub wall_area: f64,
    /// Whether the shaft stands in a roof at all.
    pub on_roof: bool,
    /// Whether some of the roof around it is higher than the tower's base.
    pub base_below_roof: bool,
    /// Whether the roof around it is higher than the eave its overhang
    /// carries down and out (audit r3 MATH-005).
    pub eave_below_roof: bool,
    /// The shaft stands in a building whose roof is not calculated (an
    /// error, or input the calculation left out): it is not beside the
    /// roofs, and its walls have no figure (`wall_area` is 0) until that
    /// roof is (audit ERR-005).
    pub roof_failed: bool,
}

/// Whether the shaft `fp` (or the axis `centre`) reaches a part of
/// `project` with roofed walls that has no roof face in `geos` (same order
/// as `project.parts`): its roof failed or was left out. Reaching is a
/// point within the walls or within the part's largest overhang of them
/// (audit r2 ERR-003: a turret at the wall line with its axis outside).
pub(super) fn in_failed_building(
    project: &crate::Project,
    geos: &[crate::result::RoofGeometry],
    centre: Point2,
    fp: &[Point2],
) -> bool {
    project.parts.iter().enumerate().any(|(i, part)| {
        let roofed = part.edges.iter().any(|e| !e.is_gable());
        let failed = geos
            .get(i)
            .is_none_or(|g| g.error.is_some() || g.faces.is_empty());
        if !(roofed && failed && part.edges.len() >= 3) {
            return false;
        }
        let outline = part.outline();
        let reach = part
            .edges
            .iter()
            .map(|e| e.overhang)
            .filter(|o| o.is_finite())
            .fold(0.0, f64::max)
            + 1e-6;
        let shaft: Vec<Point2> = std::iter::once(centre).chain(fp.iter().copied()).collect();
        shaft
            .iter()
            .any(|&p| point_in(&outline, p) || distance_to_outline(&outline, p) <= reach)
            // A shaft over a whole corner of the building.
            || (fp.len() >= 3 && outline.iter().any(|&c| point_in(fp, c)))
    })
}

/// The plan distance of `p` from the closed polygon `poly`'s edges.
pub(super) fn distance_to_outline(poly: &[Point2], p: Point2) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let s = if l2 > 0.0 {
                (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            p.distance(Point2::new(a.x + dx * s, a.y + dy * s))
        })
        .fold(f64::MAX, f64::min)
}

/// How far outside a shaft's side the roof it stands on is looked for, m:
/// the roof itself is cut out up to the side. A strip of roof narrower than
/// this is none: the roof core's `DRAWN_EPS` (`MODEL-013`, `MODEL-018`).
const BESIDE: f64 = 0.005;

/// The faces of `geos` whose plan comes near the shaft `fp`.
fn faces_near(geos: &[crate::result::RoofGeometry], fp: &[Point2]) -> Vec<PlanFace> {
    let span = |pts: &[Point2]| {
        pts.iter()
            .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
                [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
            })
    };
    let (s, m) = (span(fp), 10.0 * BESIDE);
    plan_faces(geos, |plan| {
        let f = span(plan);
        f[0] <= s[2] + m && f[2] >= s[0] - m && f[1] <= s[3] + m && f[3] >= s[1] - m
    })
}

/// One side's wall of a shaft.
struct SideWall {
    /// Its area from the roof under the side up to the base, m².
    area: f64,
    /// The highest roof under it, m (0: the ground).
    highest: f64,
}

/// The wall of the shaft's side `a` to `b`, `out` its outward normal, up to
/// `base` (`GEO-015`): from the roof under the side's own line, from the
/// ground where there is none. The faces are found on the line `BESIDE`
/// outside; between two of its crossings with their outlines they are the
/// same ones, so an eave, verge or ridge across the side is met where it
/// lies and not to the next sample.
fn side_wall(faces: &[PlanFace], a: Point2, b: Point2, out: Point2, base: f64) -> SideWall {
    let len = a.distance(b);
    let mut wall = SideWall {
        area: 0.0,
        highest: 0.0,
    };
    if !(len > 1e-9) {
        return wall;
    }
    let u = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
    let at = |s: f64, d: f64| Point2::new(a.x + u.x * s + out.x * d, a.y + u.y * s + out.y * d);
    // The crossings as (along the line outside, along the side): an outline
    // that ends at the shaft is carried on to the side in its own direction,
    // unless it runs almost along it.
    let reach = 10.0 * BESIDE;
    let mut cuts = vec![(-reach, 0.0), (len + reach, len)];
    for f in faces {
        crate::work::tick(f.plan.len());
        for i in 0..f.plan.len() {
            let local = |p: Point2| {
                let (x, y) = (p.x - a.x, p.y - a.y);
                (x * u.x + y * u.y, x * out.x + y * out.y)
            };
            let (p, q) = (local(f.plan[i]), local(f.plan[(i + 1) % f.plan.len()]));
            if (p.1 > BESIDE) == (q.1 > BESIDE) {
                continue;
            }
            let per = (q.0 - p.0) / (q.1 - p.1);
            let s = p.0 + (BESIDE - p.1) * per;
            if !(s > -reach && s < len + reach) {
                continue;
            }
            let shift = BESIDE * per;
            let own = if shift.abs() <= reach { s - shift } else { s };
            cuts.push((s, own.clamp(0.0, len)));
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut from = 0.0;
    for w in cuts.windows(2) {
        let to = w[1].1;
        if !(to - from > 1e-9) {
            continue;
        }
        let here = faces_at(faces, at((w[0].0 + w[1].0) / 2.0, BESIDE));
        // Under several faces the highest counts, which may change on the
        // way: steps of at most 5 cm, as one plane needs only one.
        let steps = if here.len() > 1 {
            (((to - from) / 0.05).ceil() as usize).clamp(1, 400)
        } else {
            1
        };
        let roof = |k: usize| {
            let s = from + (to - from) * k as f64 / steps as f64;
            highest(&here, at(s, 0.0)).unwrap_or(0.0)
        };
        let mut z0 = roof(0);
        wall.highest = wall.highest.max(z0);
        for k in 1..=steps {
            let z1 = roof(k);
            wall.highest = wall.highest.max(z1);
            wall.area += (to - from) / steps as f64 * mean_above(base - z0, base - z1);
            z0 = z1;
        }
        from = to;
    }
    wall
}

/// The mean of a height that runs straight from `h0` to `h1`, its part below
/// zero counted as none.
fn mean_above(h0: f64, h1: f64) -> f64 {
    let (lo, hi) = (h0.min(h1), h0.max(h1));
    if lo >= 0.0 {
        (lo + hi) / 2.0
    } else if hi <= 0.0 {
        0.0
    } else {
        hi * hi / (2.0 * (hi - lo))
    }
}

/// The shaft of tower `t` on the calculated roofs `geos` of `project`.
pub fn shaft(t: &Tower, project: &crate::Project, geos: &[crate::result::RoofGeometry]) -> Shaft {
    let fp = t.footprint();
    let n = fp.len();
    let faces = faces_near(geos, &fp);
    // The outward normal of each side: to the right of the outline, which
    // runs counter-clockwise.
    let out: Vec<Point2> = (0..n)
        .map(|i| {
            let (a, b) = (fp[i], fp[(i + 1) % n]);
            let l = a.distance(b).max(1e-12);
            Point2::new((b.y - a.y) / l, (a.x - b.x) / l)
        })
        .collect();
    let mut on_roof = false;
    let mut below = false;
    let mut bottom = Vec::with_capacity(n);
    for (i, &p) in fp.iter().enumerate() {
        // `BESIDE` out from both sides that meet here.
        let (u, v) = (out[(i + n - 1) % n], out[i]);
        let k = BESIDE / (1.0 + u.x * v.x + u.y * v.y).max(0.1);
        let q = Point2::new(p.x + k * (u.x + v.x), p.y + k * (u.y + v.y));
        let z = match highest(&faces_at(&faces, q), p) {
            Some(z) => {
                on_roof = true;
                z
            }
            None => 0.0,
        };
        if z > t.base_height + 1e-6 {
            below = true;
        }
        bottom.push([p.x, p.y, z.min(t.base_height)]);
    }
    // The walls from the roof up to the base (`GEO-015`), side by side. The
    // same heights say whether the roof rises over the base between the
    // corners (a ridge or hip under the shaft, audit r22 MATH-2101).
    let mut wall_area = 0.0;
    for i in 0..n {
        let side = side_wall(&faces, fp[i], fp[(i + 1) % n], out[i], t.base_height);
        wall_area += side.area;
        below |= side.highest > t.base_height + 1e-6;
    }
    let roof_failed = !on_roof && in_failed_building(project, geos, t.center, &fp);
    Shaft {
        bottom,
        wall_area: if roof_failed || !wall_area.is_finite() {
            0.0
        } else {
            wall_area
        },
        on_roof,
        base_below_roof: below,
        eave_below_roof: eave_below(t, geos) > 0.0,
        roof_failed,
    }
}

/// How far the roofs `geos` rise above the eave of tower `t`'s overhang at
/// its highest, m (0 when they stay under it or there is no overhang).
pub fn eave_below(t: &Tower, geos: &[crate::result::RoofGeometry]) -> f64 {
    let samples = t.eave_samples();
    if samples.is_empty() {
        return 0.0;
    }
    let faces = plan_faces(geos, |_| true);
    samples
        .iter()
        .filter_map(|&(p, z)| highest(&faces_at(&faces, p), p).map(|r| r - z))
        .filter(|d| *d > 1e-6)
        .fold(0.0, f64::max)
}
