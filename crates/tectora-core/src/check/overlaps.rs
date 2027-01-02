//! The objects of a job that lie on top of each other, said beside the
//! calculated roof ([`WarningKind::ObjectsOverlap`]). No edit makes such a
//! pair (`INP-005`, `crate::edit::overlap`); a job saved with one is
//! calculated as it is and gets this warning.

use super::objects::nearest_part;
use super::same_place::{Places, behind_front, dormer_of, on_roof, wide};
use super::*;
use crate::edit::transform::{ItemKind, ItemRef};

/// How far behind its front wall a dormer counts beside another dormer, m.
const DORMER_STRIP: f64 = 0.25;

/// How far beside its walls a dormer is asked for an object, m: farther out
/// there is only its overhang, which claims no place. Its walls and its roof
/// are the same but for the rounding of the calculation, in centimetres.
const ASKED_ASIDE: f64 = 0.05;

/// The plan of an object with its box.
struct PlanShape {
    of: ItemRef,
    /// Its first corner, where the building it is told on is looked for.
    at: Point2,
    plan: MultiPolygon<f64>,
    bbox: [f64; 4],
}

/// `[min x, min y, max x, max y]`.
fn box_of(s: &[Point2]) -> [f64; 4] {
    let none = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    s.iter().fold(none, |b, p| {
        [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
    })
}

fn boxes_meet(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[2] > b[0] && b[2] > a[0] && a[3] > b[1] && b[3] > a[1]
}

impl PlanShape {
    /// `None` for an outline without area.
    fn new(of: ItemRef, s: &[Point2]) -> Option<PlanShape> {
        let ok = s.len() >= 3
            && s.iter().all(|p| p.x.is_finite() && p.y.is_finite())
            && signed_area(s) != 0.0;
        ok.then(|| PlanShape {
            of,
            at: s[0],
            plan: MultiPolygon::new(vec![to_geo(s)]),
            bbox: box_of(s),
        })
    }

    fn near(&self, other: &PlanShape) -> bool {
        boxes_meet(&self.bbox, &other.bbox)
    }

    /// Whether the two claim one place (`INP-005`); two dormers, which no edit
    /// is refused for, where they share more than a sliver.
    fn meets(&self, other: &PlanShape) -> bool {
        let both = clip::intersection(&self.plan, &other.plan);
        if self.of.kind == ItemKind::Dormer && other.of.kind == ItemKind::Dormer {
            return both.unsigned_area() >= MIN_PIECE;
        }
        wide(&both).is_some()
    }
}

/// The pairs told on each building: how many, and the first by name.
struct Told(Vec<(usize, Vec<ItemRef>)>);

impl Told {
    fn add(&mut self, building: usize, a: ItemRef, b: ItemRef) {
        if let Some((n, first)) = self.0.get_mut(building) {
            if *n == 0 {
                *first = vec![a, b];
            }
            *n += 1;
        }
    }
}

/// [`WarningKind::ObjectsOverlap`]: the windows, chimneys, openings, tower
/// shafts and dormers of `project` that claim one place (`INP-005`; two
/// dormers by their front walls, `OPEN-009`), as `(part, warning)` on the
/// building nearest to the first of each pair, one warning per building,
/// naming its first pair. Windows count with the outline they have on the
/// calculated roofs `geos` (same order as `project.parts`); a window on no
/// face has none, and an object on a dormer's roof is not paired with the
/// dormers.
pub fn overlapping_objects(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    if geos.iter().all(|g| g.error.is_some() || g.faces.is_empty()) {
        return Vec::new();
    }
    let objects = objects_of(project, geos);
    let fronts = fronts_of(project, geos);
    let mut told = Told(vec![(0, Vec::new()); project.parts.len().min(geos.len())]);
    // Two dormers are told by their front walls, all else and a dormer below.
    for shapes in [&objects, &fronts] {
        for (i, a) in shapes.iter().enumerate() {
            crate::work::tick(shapes.len() - i);
            // The building this object's pairs are told on, once it has one.
            let mut near = None;
            for b in shapes[i + 1..].iter().filter(|b| a.near(b) && a.meets(b)) {
                if let Some(k) = *near.get_or_insert_with(|| nearest_part(project, geos, a.at)) {
                    told.add(k, a.of, b.of);
                }
            }
        }
    }
    on_dormers(project, geos, &objects, &mut told);
    told.0
        .into_iter()
        .enumerate()
        .filter(|(_, (n, _))| *n > 0)
        .map(|(k, (n, objects))| {
            let w = RoofWarning::new(WarningKind::ObjectsOverlap, n as f64);
            (k, RoofWarning { objects, ..w })
        })
        .collect()
}

/// The plans of the windows, chimneys, openings and shafts, in this order.
fn objects_of(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<PlanShape> {
    let mut out = Vec::new();
    let mut add = |kind, index, s: &[Point2]| {
        out.extend(PlanShape::new(ItemRef { kind, index }, s));
    };
    for (i, w) in project.windows.iter().enumerate() {
        let outline = crate::planar::window_outline(geos, w);
        add(ItemKind::Window, i, &outline);
    }
    for (i, c) in project.chimneys.iter().enumerate() {
        add(ItemKind::Chimney, i, &c.corners);
    }
    for (i, c) in project.roof_openings.iter().enumerate() {
        add(ItemKind::RoofOpening, i, &c.corners);
    }
    // A tower's shaft is cut out like a chimney (audit MATH-005).
    for (i, t) in project.towers.iter().enumerate() {
        if t.problems().is_empty() {
            add(ItemKind::Tower, i, &t.drawn_plan());
        }
    }
    out
}

/// The dormers without a place: left out of the result, or by the own core
/// without a roof of their own (they lie below the roof). Neither is deducted,
/// so neither overlaps anything.
fn without_roof(geos: &[RoofGeometry]) -> Vec<usize> {
    let none = [
        WarningKind::DormerNotCalculated,
        WarningKind::DormerWithoutRoof,
    ];
    (geos.iter().flat_map(|g| &g.warnings))
        .filter(|w| none.contains(&w.kind))
        .filter_map(|w| w.dormer)
        .collect()
}

/// The dormers as they are stored, by their front walls, to be told from each
/// other: a strip [`DORMER_STRIP`] deep behind the first wall with a length.
fn fronts_of(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<PlanShape> {
    let no_roof = without_roof(geos);
    let mut out = Vec::new();
    for (index, d) in project.dormers.iter().enumerate() {
        if no_roof.contains(&index) {
            continue;
        }
        let strip = d.edges.iter().enumerate().find_map(|(i, e)| {
            let (a, b) = (e.start, d.edges.get(i + 1).map_or(d.end, |n| n.start));
            let len = a.distance(b);
            (len > 1e-6 && len.is_finite()).then(|| {
                // To the left of the wall: the dormer's own side.
                let (nx, ny) = (-(b.y - a.y) / len, (b.x - a.x) / len);
                let back =
                    |p: Point2| Point2::new(p.x + nx * DORMER_STRIP, p.y + ny * DORMER_STRIP);
                [a, b, back(b), back(a)]
            })
        });
        let kind = ItemKind::Dormer;
        out.extend(strip.and_then(|s| PlanShape::new(ItemRef { kind, index }, &s)));
    }
    out
}

/// Tells the pairs of an object and a dormer, on the building the dormer is
/// cut into. A shaft that a dormer's roof meets anywhere in plan, by more than
/// the strip an edit lets pass, is a pair
/// (audit r22 UX-2102; a warning for a stored job, owner decision
/// 2026-11-30), once per shaft and building; so is one the edit rule finds in a
/// dormer that runs into another. A chimney, window or opening is
/// one exactly where the edit rule says so ([`Places::shared`]). That is a
/// calculation for each dormer asked, counted like every other (`INP-004`),
/// so only those whose roof the object meets and does not lie on are asked:
/// by the calculated roof, or where that does not tell ([`run_into`]) every
/// one of them whose walls the object lies between.
fn on_dormers(
    project: &crate::Project,
    geos: &[RoofGeometry],
    objects: &[PlanShape],
    told: &mut Told,
) {
    if project.dormers.is_empty() || objects.is_empty() {
        return;
    }
    let places = Places::new(project);
    let no_roof = without_roof(geos);
    // The dormers' faces, each with the building it is cut into.
    let faces: Vec<(usize, PlanShape)> = (geos.iter().enumerate())
        .flat_map(|(g, geo)| {
            let plans = super::same_place::dormer_plans(std::slice::from_ref(geo));
            plans.into_iter().map(move |s| (g, s))
        })
        .filter_map(|(g, s)| {
            let index = dormer_of(project, &s, &no_roof)?;
            let kind = ItemKind::Dormer;
            Some((g, PlanShape::new(ItemRef { kind, index }, &s)?))
        })
        .collect();
    let run_into = run_into(project, &faces);
    for a in objects {
        crate::work::tick(faces.len());
        let near: Vec<&(usize, PlanShape)> = faces.iter().filter(|(_, f)| a.near(f)).collect();
        if a.of.kind == ItemKind::Tower {
            // Each dormer by all its faces: a strip along the line between two
            // of them is narrow on both.
            let meets = |g: usize, of: ItemRef| {
                let of_it = near.iter().filter(|(b, f)| *b == g && f.of == of);
                let roof = clip::union_all(of_it.map(|(_, f)| f.plan.clone()).collect());
                wide(&clip::intersection(&a.plan, &roof)).is_some()
            };
            let mut met: Vec<(usize, ItemRef)> = Vec::new();
            let mut seen: Vec<(usize, ItemRef)> = Vec::new();
            for &&(g, ref f) in &near {
                if seen.contains(&(g, f.of)) || met.iter().any(|m| m.0 == g) {
                    continue;
                }
                seen.push((g, f.of));
                if meets(g, f.of) {
                    met.push((g, f.of));
                }
            }
            if met.is_empty() {
                // Hidden in another dormer the calculated roof does not show it.
                let index = run_into.iter().copied().find(|&k| {
                    crate::work::tick(1);
                    let of = ItemRef {
                        kind: ItemKind::Dormer,
                        index: k,
                    };
                    behind_front(&project.dormers[k], &a.plan, ASKED_ASIDE)
                        && places.shared(a.of, of).is_some()
                });
                let at = near.first().map(|(g, _)| *g);
                if let Some(index) = index
                    && let Some(g) = at.or_else(|| nearest_part(project, geos, a.at))
                {
                    let kind = ItemKind::Dormer;
                    met.push((g, ItemRef { kind, index }));
                }
            }
            for (g, of) in met {
                told.add(g, a.of, of);
            }
            continue;
        }
        let mut asked: Vec<ItemRef> = Vec::new();
        for &k in &run_into {
            crate::work::tick(1);
            let of = ItemRef {
                kind: ItemKind::Dormer,
                index: k,
            };
            asked.push(of);
            if !behind_front(&project.dormers[k], &a.plan, ASKED_ASIDE)
                || places.shared(a.of, of).is_none()
            {
                continue;
            }
            let own = near.iter().find(|(_, f)| f.of == of).or(near.first());
            let at = own.map(|(g, _)| *g);
            if let Some(g) = at.or_else(|| nearest_part(project, geos, a.at)) {
                told.add(g, a.of, of);
            }
        }
        for (g, d) in &near {
            if asked.contains(&d.of) {
                continue;
            }
            asked.push(d.of);
            let of_it = near.iter().filter(|(_, f)| f.of == d.of);
            let roof = clip::union_all(of_it.map(|(_, f)| f.plan.clone()).collect());
            if may_claim(project, a, d.of.index, &roof) && places.shared(a.of, d.of).is_some() {
                told.add(*g, a.of, d.of);
            }
        }
    }
}

/// The dormers that may run into another one: a face or the walls of the two
/// meet, by their boxes. There the calculated roof does not say what each
/// takes by itself, as the rule asks: a part of one or the whole of it lies in
/// the other, and a face may be told as the other's.
fn run_into(project: &crate::Project, faces: &[(usize, PlanShape)]) -> Vec<usize> {
    let walls = |d: &crate::model::Dormer| {
        let mut corners: Vec<Point2> = d.edges.iter().map(|e| e.start).collect();
        corners.push(d.end);
        let b = box_of(&corners);
        let by = ASKED_ASIDE;
        // A front wall alone has no width of its own.
        [b[0] - by, b[1] - by, b[2] + by, b[3] + by]
    };
    // The box of each dormer's walls and of the faces told as its own.
    let mut reach: Vec<(usize, [f64; 4])> = (project.dormers.iter().enumerate())
        .map(|(k, d)| (k, walls(d)))
        .collect();
    for (_, f) in faces {
        if let Some((_, b)) = reach.get_mut(f.of.index) {
            let o = &f.bbox;
            *b = [
                b[0].min(o[0]),
                b[1].min(o[1]),
                b[2].max(o[2]),
                b[3].max(o[3]),
            ];
        }
    }
    reach.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let mut out = Vec::new();
    for (i, (k, a)) in reach.iter().enumerate() {
        for (other, b) in &reach[i + 1..] {
            crate::work::tick(1);
            if b[0] >= a[2] {
                break;
            }
            if boxes_meet(a, b) {
                out.extend([*k, *other]);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether it is worth asking if `a` claims the place of dormer `k`, whose
/// calculated roof is `roof`: it reaches into it, within its walls, and does
/// not lie on it whole.
fn may_claim(project: &crate::Project, a: &PlanShape, k: usize, roof: &MultiPolygon<f64>) -> bool {
    let within = (project.dormers.get(k)).is_some_and(|d| behind_front(d, &a.plan, ASKED_ASIDE));
    within
        && wide(&clip::intersection(&a.plan, roof)).is_some()
        && !on_roof(&a.plan, roof, crate::own::DRAWN_EPS)
}
