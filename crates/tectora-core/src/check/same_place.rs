//! Two roof objects that claim the same place on the roof (`INP-005`).
//!
//! Chimneys, roof windows, openings and towers' shafts are judged by their
//! plans, a dormer by the place it takes from the host roof. The edit rule
//! (`crate::edit::overlap`) refuses what a write adds, the calculation says
//! which pairs a stored job holds (`super::overlapping_objects`). Every loop here
//! counts its steps (`INP-004`): the pairs are found by their boxes along x,
//! and only a pair whose boxes meet is worked out.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use geo::{Area, BoundingRect, MultiPolygon, Translate};
use serde::Serialize;

use super::{clip, plan, to_geo};
use crate::edit::transform::{ItemKind, ItemRef};
use crate::geom::Point2;
use crate::model::{Dormer, Project};
use crate::own::DRAWN_EPS;
use crate::result::RoofGeometry;

/// How far beside its walls a dormer is still looked for, m: its roof
/// without the overhang stays within them, up to rounding.
const DORMER_ASIDE: f64 = 0.5;

/// To what a depth is worked out, m.
const DEPTH_STEP: f64 = 1e-9;

/// Two objects that claim one place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SamePlace {
    #[serde(flatten)]
    pub item: ItemRef,
    pub over: ItemRef,
    /// The plan area both claim, m².
    pub area: f64,
    /// They were in one place before the write too, and whether they are deeper
    /// in each other now is too much work to tell (`INP-005`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub too_complex: bool,
}

/// The plan two objects both claim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shared {
    /// m².
    pub(crate) area: f64,
    /// The length of its outline, m.
    pub(crate) around: f64,
}

/// `[min x, min y, max x, max y]`.
type Extent = [f64; 4];

fn extent(pts: &[Point2]) -> Option<Extent> {
    let first = pts.first()?;
    let b = pts
        .iter()
        .fold([first.x, first.y, first.x, first.y], |b, p| {
            [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
        });
    b.iter().all(|v| v.is_finite()).then_some(b)
}

fn meet(a: &Extent, b: &Extent) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The place a dormer takes from the host roof, and all its own roof covers.
struct DormerPlace {
    /// Its walls and its roof without the overhangs.
    cut: MultiPolygon<f64>,
    /// With them: what an object on the dormer's own roof lies on.
    roof: MultiPolygon<f64>,
}

/// The objects of a job with the places they claim, each worked out when it
/// is first asked for.
pub(crate) struct Places<'a> {
    p: &'a Project,
    /// It is the job before a write: measured on steps of its own
    /// ([`crate::work::of_before`]).
    was: bool,
    /// The roof the windows sit on: the walls alone.
    bare: OnceCell<Vec<RoofGeometry>>,
    plans: RefCell<HashMap<ItemRef, Option<Rc<MultiPolygon<f64>>>>>,
    dormers: RefCell<HashMap<usize, Rc<DormerPlace>>>,
}

impl<'a> Places<'a> {
    pub(crate) fn new(p: &'a Project) -> Self {
        Places {
            p,
            was: false,
            bare: OnceCell::new(),
            plans: RefCell::default(),
            dormers: RefCell::default(),
        }
    }

    /// The places in the job before a write.
    pub(crate) fn of_before(p: &'a Project) -> Self {
        Places {
            was: true,
            ..Places::new(p)
        }
    }

    /// Runs `f` on the steps of its job.
    fn measured<T>(&self, f: impl FnOnce() -> T) -> T {
        crate::work::of_side(self.was, f)
    }

    /// Every object with a box it surely lies in; `dormers` too, or not.
    /// In the order they are named by: chimneys, windows, openings, towers,
    /// dormers.
    fn extents(&self, dormers: bool) -> Vec<(ItemRef, Extent)> {
        let p = self.p;
        let mut out = Vec::new();
        let mut add = |kind, index, e: Option<Extent>| {
            out.extend(e.map(|e| (ItemRef { kind, index }, e)));
        };
        for (i, c) in p.chimneys.iter().enumerate() {
            add(ItemKind::Chimney, i, extent(&c.corners));
        }
        for (i, w) in p.windows.iter().enumerate() {
            // Whichever way its face looks, the window is no farther from
            // its corner than its diagonal.
            let r = w.width.hypot(w.height);
            let at = |s: f64| Point2::new(w.x + s * r, w.y + s * r);
            add(ItemKind::Window, i, extent(&[at(-1.0), at(1.0)]));
        }
        for (i, c) in p.roof_openings.iter().enumerate() {
            add(ItemKind::RoofOpening, i, extent(&c.corners));
        }
        for (i, t) in p.towers.iter().enumerate() {
            add(ItemKind::Tower, i, extent(&t.drawn_plan()));
        }
        if dormers {
            let eaves = crate::edit::onroof::eave_boxes(p);
            for (i, d) in p.dormers.iter().enumerate() {
                // The eaves of all it may stand on and its own walls hold it.
                let host = crate::edit::onroof::host_box(p, &eaves, d);
                add(ItemKind::Dormer, i, extent(&host));
            }
        }
        out
    }

    /// The first pair that claims one place, is not `known` (asked before the
    /// two are worked out) and that `refused` does not let pass: `of_dormers`
    /// the pairs with a dormer (never two of them, `OPEN-009`), else those
    /// without.
    pub(crate) fn first(
        &self,
        of_dormers: bool,
        known: &dyn Fn(ItemRef, ItemRef) -> bool,
        refused: &dyn Fn(ItemRef, ItemRef, Shared) -> bool,
    ) -> Option<SamePlace> {
        if of_dormers && self.p.dormers.is_empty() {
            return None;
        }
        let mut all: Vec<(usize, (ItemRef, Extent))> =
            self.extents(of_dormers).into_iter().enumerate().collect();
        all.sort_by(|a, b| a.1.1[0].total_cmp(&b.1.1[0]));
        let is_dormer = |it: &ItemRef| it.kind == ItemKind::Dormer;
        for (i, (na, (a, ea))) in all.iter().enumerate() {
            for (nb, (b, eb)) in &all[i + 1..] {
                if eb[0] >= ea[2] {
                    break;
                }
                crate::work::tick(1);
                if (is_dormer(a) != is_dormer(b)) != of_dormers || !meet(ea, eb) {
                    continue;
                }
                let (item, over) = if na < nb { (*a, *b) } else { (*b, *a) };
                if !known(item, over)
                    && let Some(both) = self.shared(item, over)
                    && refused(item, over, both)
                {
                    let area = both.area;
                    return Some(SamePlace {
                        item,
                        over,
                        area,
                        too_complex: false,
                    });
                }
            }
        }
        None
    }

    /// The plan `a` and `b` both claim; `None` when they only touch
    /// or overlap by no more than `DRAWN_EPS`, or one of them has no plan.
    pub(crate) fn shared(&self, a: ItemRef, b: ItemRef) -> Option<Shared> {
        self.shared_over(a, b, DRAWN_EPS)
    }

    /// [`Places::shared`] with a strip up to `eps` m wide let pass.
    pub(crate) fn shared_over(&self, a: ItemRef, b: ItemRef, eps: f64) -> Option<Shared> {
        #[cfg(any(test, feature = "test-hooks"))]
        crate::edit::judging::fail_if(crate::edit::judging::Fault::Shared);
        self.measured(|| match (a.kind, b.kind) {
            (ItemKind::Dormer, ItemKind::Dormer) => None,
            (ItemKind::Dormer, _) => self.in_dormer(b, a.index, eps),
            (_, ItemKind::Dormer) => self.in_dormer(a, b.index, eps),
            _ => wider(&clip::intersection(&*self.plan(a)?, &*self.plan(b)?), eps),
        })
    }

    /// Whether the calculation gives `it` a place: a dormer it leaves out has
    /// none.
    pub(crate) fn stands(&self, it: ItemRef) -> bool {
        it.kind != ItemKind::Dormer || !self.dormer(it.index).cut.0.is_empty()
    }

    /// How deep `a` and `b` lie in each other, m: the circle that fits into
    /// the plan both claim. 0 for two that share nothing. Found on the steps of
    /// the comparison, not of the job ([`crate::work::compare`]).
    pub(crate) fn depth(&self, a: ItemRef, b: ItemRef) -> Result<f64, crate::work::TooComplex> {
        let plan = |it: ItemRef| match it.kind {
            ItemKind::Dormer => Some(self.dormer(it.index).cut.clone()),
            _ => self.plan(it).map(|m| (*m).clone()),
        };
        let (Some(a), Some(b)) = (plan(a), plan(b)) else {
            return Ok(0.0);
        };
        crate::work::compare(|| depth(&clip::intersection(&a, &b)))
    }

    /// The part of `item` in the place dormer `k` takes from the host roof,
    /// unless it lies on the dormer's own roof.
    fn in_dormer(&self, item: ItemRef, k: usize, eps: f64) -> Option<Shared> {
        let own = self.plan(item)?;
        if !behind_front(self.p.dormers.get(k)?, &own, DORMER_ASIDE) {
            return None;
        }
        let d = self.dormer(k);
        let both = wider(&clip::intersection(&own, &d.cut), eps)?;
        if item.kind == ItemKind::Tower {
            return Some(both);
        }
        (!on_roof(&own, &d.roof, eps)).then_some(both)
    }

    /// The plan of `item` (no dormer); `None` for one the calculation does
    /// not take: no area, an outline that crosses itself, a window on no face.
    fn plan(&self, item: ItemRef) -> Option<Rc<MultiPolygon<f64>>> {
        if let Some(known) = self.plans.borrow().get(&item) {
            return known.clone();
        }
        let found = self.outline(item).filter(|pts| {
            // `outline_crosses` compares every two sides.
            crate::work::tick(pts.len() * pts.len() / 2);
            pts.len() >= 3
                && pts.iter().all(|q| q.x.is_finite() && q.y.is_finite())
                && !crate::model::outline_crosses(pts)
        });
        let found = found.map(|pts| Rc::new(clip::one(to_geo(&pts))));
        self.plans.borrow_mut().insert(item, found.clone());
        found
    }

    pub(crate) fn project(&self) -> &Project {
        self.p
    }

    pub(crate) fn outline(&self, item: ItemRef) -> Option<Vec<Point2>> {
        let p = self.p;
        match item.kind {
            ItemKind::Chimney => p.chimneys.get(item.index).map(|c| c.corners.clone()),
            ItemKind::RoofOpening => p.roof_openings.get(item.index).map(|c| c.corners.clone()),
            ItemKind::Tower => p.towers.get(item.index).map(|t| t.drawn_plan()),
            ItemKind::Window => {
                let w = p.windows.get(item.index)?;
                if !(w.width > 0.0 && w.height > 0.0) {
                    return None;
                }
                let bare = self.bare.get_or_init(|| self.roof_of(Vec::new()));
                crate::planar::window_face(bare, w)?;
                Some(crate::planar::window_outline(bare, w))
            }
            ItemKind::Dormer | ItemKind::ManualLine | ItemKind::ManualFace => None,
        }
    }

    /// The roof of the walls with `dormers` and nothing else on it.
    fn roof_of(&self, dormers: Vec<Dormer>) -> Vec<RoofGeometry> {
        let mut only = self.p.clone();
        only.dormers = dormers;
        only.towers.clear();
        only.windows.clear();
        only.chimneys.clear();
        only.roof_openings.clear();
        only.manual_lines.clear();
        only.manual_faces.clear();
        self.measured(|| crate::edit::judging::roof_or_none(&only))
    }

    /// All the roof of dormer `k` with its overhangs, on the walls and nothing
    /// else; empty when it does not exist or is not calculated.
    pub(crate) fn dormer_roof(&self, k: usize) -> MultiPolygon<f64> {
        dormer_union(&self.roof_of(self.p.dormers.get(k).cloned().into_iter().collect()))
    }

    /// The chimneys, windows and openings that lie on the own roof of dormer
    /// `k` and so belong to it (`INP-005`).
    pub(crate) fn on_dormer(&self, k: usize) -> Vec<ItemRef> {
        let Some(d) = self.p.dormers.get(k) else {
            return Vec::new();
        };
        let roof = OnceCell::new();
        (self.extents(false).into_iter())
            .map(|(it, _)| it)
            .filter(|it| it.kind != ItemKind::Tower)
            .filter(|it| {
                crate::work::tick(1);
                self.plan(*it).is_some_and(|own| {
                    behind_front(d, &own, DORMER_ASIDE)
                        && on_roof(&own, roof.get_or_init(|| self.dormer_roof(k)), DRAWN_EPS)
                })
            })
            .collect()
    }

    fn dormer(&self, k: usize) -> Rc<DormerPlace> {
        if let Some(known) = self.dormers.borrow().get(&k) {
            return known.clone();
        }
        let roof = self.dormer_roof(k);
        let bare = self
            .p
            .dormers
            .get(k)
            .cloned()
            .filter(|d| d.edges.iter().any(|e| e.overhang != 0.0));
        let cut = bare.map_or_else(
            || roof.clone(),
            |mut d| {
                for e in &mut d.edges {
                    e.overhang = 0.0;
                }
                dormer_union(&self.roof_of(vec![d]))
            },
        );
        let place = Rc::new(DormerPlace { cut, roof });
        self.dormers.borrow_mut().insert(k, place.clone());
        place
    }
}

fn is_dormer_face(f: &crate::result::RoofFace) -> bool {
    f.edge == usize::MAX && f.pitch_deg < 89.9 && f.polygon.len() >= 3
}

/// The plans of the dormers' faces in `geos`, and of the dormers themselves
/// where the producer keeps them.
pub(super) fn dormer_plans(geos: &[RoofGeometry]) -> Vec<Vec<Point2>> {
    geos.iter()
        .flat_map(|g| {
            (g.faces.iter())
                .filter(|f| is_dormer_face(f))
                .map(plan)
                .chain(g.footprints.iter().cloned())
        })
        .filter(|s| s.len() >= 3 && s.iter().all(|q| q.x.is_finite() && q.y.is_finite()))
        .collect()
}

fn dormer_union(geos: &[RoofGeometry]) -> MultiPolygon<f64> {
    union_of(&dormer_plans(geos))
}

fn union_of(plans: &[Vec<Point2>]) -> MultiPolygon<f64> {
    clip::union_all(plans.iter().map(|s| clip::one(to_geo(s))).collect())
}

/// [`on_roof`] of the outline `own` and the roof whose faces have `plans`, up
/// to the strip an edit lets pass: whether the calculation takes a window for
/// the dormer's, by the one rule that makes it so for an edit.
pub(crate) fn on_plans(own: &[Point2], plans: Vec<Vec<Point2>>) -> bool {
    on_roof(&clip::one(to_geo(own)), &union_of(&plans), DRAWN_EPS)
}

/// Whether an object with the plan `own` belongs to the dormers whose roofs
/// are `roof`: it lies there whole, up to a strip `eps` m wide.
pub(super) fn on_roof(own: &MultiPolygon<f64>, roof: &MultiPolygon<f64>, eps: f64) -> bool {
    wider(&clip::difference(own, roof), eps).is_none()
}

/// `m` where a circle `DRAWN_EPS` across fits into it, else `None`.
pub(super) fn wide(m: &MultiPolygon<f64>) -> Option<Shared> {
    wider(m, DRAWN_EPS)
}

/// `m` where a circle `eps` m across fits into it, else `None`.
fn wider(m: &MultiPolygon<f64>, eps: f64) -> Option<Shared> {
    if m.0.is_empty() {
        return None;
    }
    let sides = (m.0.iter())
        .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
        .flat_map(|r| r.lines());
    let both = Shared {
        area: m.unsigned_area(),
        around: sides
            .map(|l| (l.end.x - l.start.x).hypot(l.end.y - l.start.y))
            .sum(),
    };
    // Every point of `m` lies within half that of its outline where no such
    // circle fits, so its area is about half of this at most: no need to
    // narrow it, which costs more than all the rest.
    let surely = both.area > both.around * eps;
    (surely || !clip::narrowed(m, eps / 2.0).0.is_empty()).then_some(both)
}

/// The largest circle that fits into `m`, by its width, m.
fn depth(m: &MultiPolygon<f64>) -> f64 {
    let Some(b) = m.bounding_rect() else {
        return 0.0;
    };
    // From its own corner: far from it the clipping would lose the last digits.
    let m = m.translate(-b.min().x, -b.min().y);
    let (mut lo, mut hi) = (0.0, b.width().min(b.height()));
    while hi - lo > DEPTH_STEP {
        let mid = (lo + hi) / 2.0;
        if clip::narrowed(&m, mid / 2.0).0.is_empty() {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lo
}

/// Whether `m` can meet dormer `d`, up to `aside` m beside it: a dormer whose
/// walls all run one way is as wide as they are, however far it runs back. Asked before its roof is
/// worked out, which is a calculation.
pub(super) fn behind_front(d: &Dormer, m: &MultiPolygon<f64>, aside: f64) -> bool {
    let mut walls: Vec<Point2> = d.edges.iter().map(|e| e.start).collect();
    walls.push(d.end);
    let runs: Vec<(Point2, f64)> = (walls.windows(2))
        .map(|w| {
            (
                Point2::new(w[1].x - w[0].x, w[1].y - w[0].y),
                w[0].distance(w[1]),
            )
        })
        .filter(|r| r.1 > DRAWN_EPS)
        .collect();
    let Some(&(run, len)) = runs.first() else {
        return true;
    };
    let across = |r: &(Point2, f64)| (run.x * r.0.y - run.y * r.0.x).abs() / len;
    if runs.iter().any(|r| across(r) > DRAWN_EPS) {
        return true;
    }
    let along = |x: f64, y: f64| (x * run.x + y * run.y) / len;
    let span = |at: &mut dyn Iterator<Item = f64>| {
        at.fold((f64::INFINITY, f64::NEG_INFINITY), |s, v| {
            (s.0.min(v), s.1.max(v))
        })
    };
    let wall = span(&mut walls.iter().map(|q| along(q.x, q.y)));
    let corners = (m.0.iter()).flat_map(|p| p.exterior().0.iter());
    let item = span(&mut corners.map(|c| along(c.x, c.y)));
    item.0 < wall.1 + aside && wall.0 - aside < item.1
}

/// The dormer of `p` whose roof has the face or outline `s`: the nearest one
/// whose front wall it lies behind, but none of `without_roof`.
pub(super) fn dormer_of(p: &Project, s: &[Point2], without_roof: &[usize]) -> Option<usize> {
    crate::work::tick(p.dormers.len());
    let n = s.len().max(1) as f64;
    let mid = s
        .iter()
        .fold((0.0, 0.0), |m, q| (m.0 + q.x / n, m.1 + q.y / n));
    let away = |d: &Dormer| {
        let start = d.edges.first()?.start;
        let (run, len) = (
            Point2::new(d.end.x - start.x, d.end.y - start.y),
            start.distance(d.end),
        );
        let (x, y) = (mid.0 - start.x, mid.1 - start.y);
        let along = (x * run.x + y * run.y) / len;
        let back = (run.x * y - run.y * x) / len;
        let beside = (-along).max(along - len).max(0.0);
        let off = beside + (-back).max(0.0);
        (len > 0.0 && off.is_finite()).then_some((off > DORMER_ASIDE, back.abs() + off))
    };
    (p.dormers.iter().enumerate())
        .filter(|(k, _)| !without_roof.contains(k))
        .filter_map(|(k, d)| Some((k, away(d)?)))
        .min_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)))
        .map(|(k, _)| k)
}
