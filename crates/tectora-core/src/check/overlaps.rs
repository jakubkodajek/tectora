//! The objects of a job that lie on top of each other, said beside the
//! calculated roof ([`WarningKind::ObjectsOverlap`]). No edit makes such a
//! pair (`INP-005`, `crate::edit::overlap`); a job saved with one is
//! calculated as it is, each object deducted, and gets this warning.

use std::cell::OnceCell;

use super::objects::nearest_part;
use super::same_place::{Places, behind_front, dormer_of, wide};
use super::*;
use crate::edit::transform::{ItemKind, ItemRef};

/// How far behind its front wall a dormer counts without its roof being
/// asked, m.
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
    /// `None` for an outline without a plan of its own.
    fn new(of: ItemRef, s: &[Point2]) -> Option<PlanShape> {
        let ok = s.len() >= 3
            && s.iter().all(|p| p.x.is_finite() && p.y.is_finite())
            && signed_area(s).abs() >= MIN_PIECE;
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

    /// Whether the two claim one place (`INP-005`); two dormers, and a dormer
    /// and a shaft, where they share more than a sliver.
    fn meets(&self, other: &PlanShape) -> bool {
        let both = clip::intersection(&self.plan, &other.plan);
        let not_judged = [ItemKind::Dormer, ItemKind::Tower].contains(&self.of.kind);
        if not_judged && other.of.kind == ItemKind::Dormer {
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
    let dormers = OnDormers::new(project, geos);
    let all = || objects.iter().chain(&fronts);
    for (i, a) in all().enumerate() {
        crate::work::tick(objects.len() + fronts.len() - i);
        // The building this object's pairs are told on, once it has one.
        let mut near = None;
        // Whether it lies on a dormer's own roof, once asked.
        let own = OnceCell::new();
        for b in all().skip(i + 1) {
            let behind = b.of.kind == ItemKind::Dormer && a.of.kind != ItemKind::Dormer;
            // A dormer and a shaft: by the dormer's whole plan below.
            if !a.near(b) || (behind && a.of.kind == ItemKind::Tower) {
                continue;
            }
            if !a.meets(b) || (behind && *own.get_or_init(|| dormers.carry(a))) {
                continue;
            }
            if let Some(k) = *near.get_or_insert_with(|| nearest_part(project, geos, a.at)) {
                told.add(k, a.of, b.of);
            }
        }
    }
    dormers.behind_the_fronts(&objects, &fronts, &mut told);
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

/// The dormers as they are stored, by their front walls (how far one runs
/// back is the calculation's result): a strip [`DORMER_STRIP`] deep behind
/// the first wall with a length. A dormer left out of the result
/// (`DormerNotCalculated`) is not deducted, so it overlaps nothing.
fn fronts_of(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<PlanShape> {
    let left_out: Vec<usize> = (geos.iter().flat_map(|g| &g.warnings))
        .filter(|w| w.kind == WarningKind::DormerNotCalculated)
        .filter_map(|w| w.dormer)
        .collect();
    let mut out = Vec::new();
    for (index, d) in project.dormers.iter().enumerate() {
        if left_out.contains(&index) {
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

/// The plans of the dormers' faces with their boxes, by where they begin
/// along x.
struct Faces {
    all: Vec<([f64; 4], MultiPolygon<f64>)>,
    /// How long the longest box is along x, m.
    longest: f64,
}

impl Faces {
    fn new(geos: &[RoofGeometry]) -> Faces {
        let mut all: Vec<_> = (super::same_place::dormer_plans(geos).iter())
            .map(|s| (box_of(s), clip::one(to_geo(s))))
            .collect();
        all.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        let longest = all.iter().map(|(b, _)| b[2] - b[0]).fold(0.0, f64::max);
        Faces { all, longest }
    }

    /// Those whose boxes meet box `b`.
    fn near(&self, b: &[f64; 4]) -> Vec<MultiPolygon<f64>> {
        let first = (self.all).partition_point(|(f, _)| f[0] < b[0] - self.longest);
        (self.all[first..].iter())
            .take_while(|(f, _)| f[0] < b[2])
            .inspect(|_| crate::work::tick(1))
            .filter(|(f, _)| boxes_meet(f, b))
            .map(|(_, plan)| plan.clone())
            .collect()
    }
}

/// The dormers as they stand on the calculated roof.
struct OnDormers<'a> {
    project: &'a crate::Project,
    geos: &'a [RoofGeometry],
    /// The plans of their faces, once asked.
    roofs: OnceCell<Faces>,
}

impl<'a> OnDormers<'a> {
    fn new(project: &'a crate::Project, geos: &'a [RoofGeometry]) -> Self {
        let roofs = OnceCell::new();
        OnDormers {
            project,
            geos,
            roofs,
        }
    }

    /// Whether `a` lies on a dormer's own roof and so is not on top of the
    /// dormer (audit-core-r1 MATH-004). Only the faces whose boxes meet its
    /// box are joined: with all of them many dormers cost more than the
    /// whole roof.
    fn carry(&self, a: &PlanShape) -> bool {
        let faces = self.roofs.get_or_init(|| Faces::new(self.geos));
        let roof = clip::union_all(faces.near(&a.bbox));
        super::same_place::on_roof(a.of.kind, &a.plan, &roof, crate::own::DRAWN_EPS)
    }

    /// The pairs the front walls do not show, on the building the dormers are
    /// cut into. A dormer runs back from its front wall into the roof: a
    /// shaft its roof meets anywhere in plan is a pair (audit r22 UX-2102; a
    /// warning for a stored job, owner decision 2026-11-30), once per shaft;
    /// so is another object there where the edit rule says so
    /// ([`Places::shared`]). That is a calculation for each dormer asked,
    /// counted like every other (`INP-004`), so only those an object stands
    /// within the walls of are asked.
    fn behind_the_fronts(&self, objects: &[PlanShape], fronts: &[PlanShape], told: &mut Told) {
        if self.project.dormers.is_empty() || objects.is_empty() {
            return;
        }
        let places = Places::new(self.project, crate::calc::current_engine());
        for (g, geo) in self.geos.iter().enumerate().take(told.0.len()) {
            let roofs: Vec<PlanShape> = super::same_place::dormer_plans(std::slice::from_ref(geo))
                .iter()
                .filter_map(|s| {
                    let index = dormer_of(self.project, s)?;
                    let kind = ItemKind::Dormer;
                    PlanShape::new(ItemRef { kind, index }, s)
                })
                .collect();
            for a in objects {
                crate::work::tick(roofs.len());
                let mut met = roofs.iter().filter(|d| a.near(d) && a.meets(d));
                if a.of.kind == ItemKind::Tower {
                    if let Some(d) = met.next() {
                        told.add(g, a.of, d.of);
                    }
                    continue;
                }
                let mut asked: Vec<ItemRef> = Vec::new();
                for d in met {
                    // A dormer has several faces, and one told by its front
                    // wall already is not told twice.
                    let front = fronts.iter().find(|f| f.of == d.of);
                    if asked.contains(&d.of) || front.is_none_or(|f| a.meets(f)) {
                        continue;
                    }
                    asked.push(d.of);
                    let within = (self.project.dormers.get(d.of.index))
                        .is_some_and(|d| behind_front(d, &a.plan, ASKED_ASIDE));
                    if within && !self.carry(a) && places.shared(a.of, d.of).is_some() {
                        told.add(g, a.of, d.of);
                    }
                }
            }
        }
    }
}
