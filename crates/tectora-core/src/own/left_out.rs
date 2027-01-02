//! A job the own core refuses, without what it refuses in it: the
//! buildings that get no roof carry the reason, the dormers it cannot
//! build are left out with a warning, and everything else keeps its roof
//! (`DEP-006`).

use tectora_roof::RoofError;

use crate::check::{RoofWarning, WarningKind};
use crate::geom::Point2;
use crate::model::{Dormer, Project, RoofWindow};
use crate::planar::inside;
use crate::result::{CalcError, CalcErrorKind, RoofGeometry};

use super::dormer::{host_probe, named_wall};
use super::one_plane::wings_in_the_house_plane;
use super::{OwnError, covers, generate_without_towers, nearest_building, say};

/// Buildings are apart from each other where the boxes round what each
/// covers in plan are more than this apart, m.
const APART: f64 = 0.01;

/// Every building of `project` with its roof by the own core, or with the
/// reason it has none (`DEP-006`), in the job's order. The project's towers'
/// shafts are already among its chimneys ([`crate::calc::with_tower_shafts`],
/// as the calculation pipeline hands it on), so its towers are dropped and
/// no shaft is cut twice, and its walls are on their common lines (the
/// pipeline puts them there once, before it cleans the job: `MODEL-026`,
/// [`super::straighten`]). Every run counts its steps against the one work
/// bound of the calculation (`INP-004`).
pub(crate) fn generate_or_say_why(project: &Project) -> Vec<RoofGeometry> {
    let (meant, notices) = wings_in_the_house_plane(project);
    let mut whole = meant.into_owned();
    whole.towers.clear();
    let roofs_of = |job: &Project| {
        // Buildings kilometres apart are calculated each where it stands.
        let near = |p: &Project| (!super::far::spread(p)).then(|| generate_without_towers(p));
        match covers(job).map(|()| near(job)) {
            Ok(Some(Ok(geos))) if geos.len() == job.parts.len() => geos,
            _ => Job::of(job).without_refused(),
        }
    };
    let mut geos = roofs_of(&whole);
    say(&mut geos, notices);
    // Last, on whole lines and by the walls they were made for.
    super::continues::uncount(&whole, &mut geos, roofs_of);
    geos
}

/// `[min x, min y, max x, max y]` in plan.
pub(super) type PlanBox = [f64; 4];

pub(super) const EMPTY: PlanBox = [
    f64::INFINITY,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NEG_INFINITY,
];

pub(super) fn grown(b: PlanBox, x: f64, y: f64, by: f64) -> PlanBox {
    [
        b[0].min(x - by),
        b[1].min(y - by),
        b[2].max(x + by),
        b[3].max(y + by),
    ]
}

pub(super) fn meet(a: PlanBox, b: PlanBox) -> bool {
    a[0] <= b[2] + APART && b[0] <= a[2] + APART && a[1] <= b[3] + APART && b[1] <= a[3] + APART
}

/// A building left out: why, and its walls at fault.
type LeftOut = (OwnError, Vec<usize>);

/// A job the own core refuses as a whole.
struct Job<'a> {
    project: &'a Project,
    /// The building each dormer belongs to ([`building_of`]).
    of: Vec<Option<usize>>,
    /// What each building covers in plan: its walls, its roof standing
    /// alone and its dormers. Empty for one that has no roof alone.
    boxes: Vec<PlanBox>,
}

/// What a job's buildings got.
#[derive(Default)]
struct Found {
    roofs: Vec<(usize, RoofGeometry)>,
    left_out: Vec<(usize, LeftOut)>,
    /// The dormers refused on a building that keeps its roof.
    dormers: Vec<usize>,
}

impl<'a> Job<'a> {
    fn of(project: &'a Project) -> Self {
        Job {
            project,
            of: (project.dormers.iter())
                .map(|d| building_of(project, d))
                .collect(),
            boxes: Vec::new(),
        }
    }

    fn without_refused(mut self) -> Vec<RoofGeometry> {
        let n = self.project.parts.len();
        let mut found = Found::default();
        let mut standing = Vec::new();
        for k in 0..n {
            match self.alone(k) {
                Ok(b) => {
                    self.boxes.push(b);
                    standing.push(k);
                }
                Err(e) => {
                    self.boxes.push(EMPTY);
                    found.left_out.push((k, self.blamed(e, &[k], k)));
                }
            }
        }
        let mut todo = self.groups(&standing);
        while let Some(group) = todo.pop() {
            let rest = self.solve(&group, &mut found);
            // What is left of a group a building was taken out of may be
            // apart now.
            todo.extend(self.groups(&rest));
        }
        self.answer(found)
    }

    /// What the building `k` covers in plan, from its roof standing alone
    /// without any object.
    fn alone(&self, k: usize) -> Result<PlanBox, OwnError> {
        let geos = self.run(&[k], &[], None)?;
        let faces = geos.iter().flat_map(|g| &g.faces);
        let mut b = faces
            .flat_map(|f| &f.polygon)
            .fold(EMPTY, |b, c| grown(b, c[0], c[1], 0.0));
        for e in &self.project.parts[k].edges {
            b = grown(b, e.start.x, e.start.y, 0.0);
        }
        let dormers = self.project.dormers.iter().zip(&self.of);
        for (d, _) in dormers.filter(|(_, of)| **of == Some(k)) {
            let by = d.edges.iter().map(|e| e.overhang).fold(0.0, f64::max);
            for at in d.edges.iter().map(|e| e.start).chain([d.end]) {
                b = grown(b, at.x, at.y, by);
            }
        }
        Ok(b)
    }

    /// The buildings `among` in groups that touch each other, the groups
    /// in the order of their first building.
    fn groups(&self, among: &[usize]) -> Vec<Vec<usize>> {
        let mut left = among.to_vec();
        let mut out = Vec::new();
        while !left.is_empty() {
            let mut group = vec![left.remove(0)];
            let mut at = 0;
            while at < group.len() {
                let b = self.boxes[group[at]];
                crate::work::tick(left.len());
                let (near, far) = left.iter().partition(|&&k| meet(b, self.boxes[k]));
                group.extend::<Vec<usize>>(near);
                left = far;
                at += 1;
            }
            group.sort_unstable();
            out.push(group);
        }
        out
    }

    /// The roofs of the buildings `parts` with the job's dormers `ids`, and
    /// with the chimneys, openings and windows that reach into the box
    /// `objects` (none of them for `None`), under the job's numbers of its
    /// dormers, windows and buildings.
    fn run(
        &self,
        parts: &[usize],
        ids: &[usize],
        objects: Option<PlanBox>,
    ) -> Result<Vec<RoofGeometry>, OwnError> {
        let p = self.project;
        let mut some = crate::calc::without_objects(p);
        some.towers.clear();
        some.parts = parts.iter().map(|&k| p.parts[k].clone()).collect();
        some.dormers = ids.iter().map(|&i| p.dormers[i].clone()).collect();
        let mut windows = Vec::new();
        if let Some(b) = objects {
            let over = |c: &&crate::model::Chimney| {
                let around = |b, c: &Point2| grown(b, c.x, c.y, 0.0);
                meet(b, c.corners.iter().fold(EMPTY, around))
            };
            some.chimneys = p.chimneys.iter().filter(over).cloned().collect();
            some.roof_openings = p.roof_openings.iter().filter(over).cloned().collect();
            // A window turns with the face it lies on about its corner.
            let near = |w: &RoofWindow| meet(b, grown(EMPTY, w.x, w.y, w.width + w.height));
            windows = (0..p.windows.len())
                .filter(|&i| near(&p.windows[i]))
                .collect();
            some.windows = windows.iter().map(|&i| p.windows[i].clone()).collect();
        }
        covers(&some)?;
        let mut geos = generate_without_towers(&some)?;
        if geos.len() != parts.len() {
            let what = "not one roof for each building";
            return Err(OwnError::Roof(RoofError::Internal(what)));
        }
        for g in &mut geos {
            g.renumber_windows(|i| windows.get(i).copied().unwrap_or(i));
            for j in &mut g.joined_with {
                *j = parts.get(*j).copied().unwrap_or(*j);
            }
            for w in &mut g.warnings {
                w.dormer = w.dormer.map(|d| ids.get(d).copied().unwrap_or(d));
            }
        }
        Ok(geos)
    }

    /// The roofs of the buildings `group`, which touch each other, without
    /// the dormers the own core refuses there. The buildings left to be
    /// calculated without those it leaves out.
    fn solve(&self, group: &[usize], found: &mut Found) -> Vec<usize> {
        let around = (group.iter()).fold(EMPTY, |b, &k| {
            let c = self.boxes[k];
            grown(grown(b, c[0], c[1], 0.0), c[2], c[3], 0.0)
        });
        let of = |parts: &[usize]| -> Vec<usize> {
            (0..self.of.len())
                .filter(|&i| self.of[i].is_some_and(|k| parts.contains(&k)))
                .collect()
        };
        let run = |parts: &[usize], ids: &[usize]| self.run(parts, ids, Some(around));
        let ids = of(group);
        let mut kept = ids.clone();
        let mut roofs = run(group, &ids);
        if roofs.is_err() && !ids.is_empty() {
            roofs = run(group, &[]);
            if let Ok(bare) = roofs {
                // Each building's dormers on it alone first: most of the
                // tries are then made on one building, not on the group.
                if group.len() > 1 {
                    kept = (group.iter())
                        .flat_map(|&k| {
                            let own = of(&[k]);
                            let ok = |ids: &[usize]| run(&[k], ids).is_ok();
                            if own.is_empty() || !ok(&[]) {
                                own
                            } else {
                                addable(&own, &ok)
                            }
                        })
                        .collect();
                    kept.sort_unstable();
                }
                kept = addable(&kept, &|ids: &[usize]| run(group, ids).is_ok());
                roofs = if kept.is_empty() {
                    Ok(bare)
                } else {
                    run(group, &kept)
                };
            }
        }
        match roofs {
            Ok(geos) => {
                found.roofs.extend(group.iter().copied().zip(geos));
                found
                    .dormers
                    .extend(ids.into_iter().filter(|i| !kept.contains(i)));
                Vec::new()
            }
            Err(e) => {
                let parts: Vec<_> = group
                    .iter()
                    .map(|&k| self.project.parts[k].clone())
                    .collect();
                let mut out: Vec<usize> = (e.at_fault(&parts).iter())
                    .filter_map(|(j, _)| group.get(*j).copied())
                    .collect();
                if out.is_empty() {
                    out = group.to_vec();
                }
                for &k in &out {
                    found.left_out.push((k, self.blamed(e.clone(), group, k)));
                }
                group.iter().copied().filter(|k| !out.contains(k)).collect()
            }
        }
    }

    /// `e`, which the buildings `group` are refused with, with the walls of
    /// the building `k` at fault.
    fn blamed(&self, e: OwnError, group: &[usize], k: usize) -> LeftOut {
        let parts: Vec<_> = group
            .iter()
            .map(|&k| self.project.parts[k].clone())
            .collect();
        let walls = (e.at_fault(&parts).into_iter())
            .find(|(j, _)| group.get(*j) == Some(&k))
            .map_or_else(Vec::new, |(_, walls)| walls);
        (e, walls)
    }

    /// One geometry for each building of the job.
    fn answer(&self, mut found: Found) -> Vec<RoofGeometry> {
        let n = self.project.parts.len();
        let mut out = vec![RoofGeometry::default(); n];
        for (k, g) in found.roofs {
            out[k] = g;
        }
        found.left_out.sort_by_key(|(k, _)| *k);
        for (k, (e, walls)) in &found.left_out {
            // With one building there is no other to tell it from.
            let same = |(j, (other, _)): &(usize, LeftOut)| {
                (n > 1 && other.reason() == e.reason()).then_some(*j)
            };
            out[*k].error = Some(CalcError {
                kind: CalcErrorKind::NotCovered,
                code: None,
                message_id: None,
                message: e.to_string(),
                parts: found.left_out.iter().filter_map(same).collect(),
                edges: walls.clone(),
                towers: Vec::new(),
                reason: Some(e.reason()),
            });
        }
        found.dormers.sort_unstable();
        for d in found.dormers {
            if let Some(k) = self.of[d] {
                out[k].warnings.push(RoofWarning {
                    dormer: Some(d),
                    ..RoofWarning::new(WarningKind::DormerNotCalculated, 0.0)
                });
            }
        }
        out
    }
}

/// Those of `ids` that can be added one after another, in their order,
/// with `ok` still true of all kept: `ok(&[])` holds and `ok(ids)` need not.
/// Halved, not one by one: a few refused ones among many take about
/// `2·log2(n)` tries each.
fn addable(ids: &[usize], ok: &dyn Fn(&[usize]) -> bool) -> Vec<usize> {
    fn add(kept: &mut Vec<usize>, more: &[usize], ok: &dyn Fn(&[usize]) -> bool) {
        if more.is_empty() {
            return;
        }
        let mut with = kept.clone();
        with.extend_from_slice(more);
        if ok(&with) {
            *kept = with;
        } else if more.len() > 1 {
            let (a, b) = more.split_at(more.len() / 2);
            add(kept, a, ok);
            add(kept, b, ok);
        }
    }
    let mut kept = Vec::new();
    add(&mut kept, ids, ok);
    kept
}

/// The dormers of `project` that belong to a building `roofless` names: they
/// are left out with it and have no finding of their own (`DEP-006`). Counted in
/// the work bound of a running calculation (`INP-004`).
pub(crate) fn dormers_of(project: &Project, roofless: &dyn Fn(usize) -> bool) -> Vec<usize> {
    tectora_roof::work::metered(crate::work::charge, || {
        (project.dormers.iter().enumerate())
            .filter(|(_, d)| building_of(project, d).is_some_and(roofless))
            .map(|(i, _)| i)
            .collect()
    })
}

/// The building the dormer `d` belongs to (`DEP-006`): the one whose wall it
/// names, else the one whose wall outline has the point its host is looked
/// for at, just behind the middle of its front (`MODEL-020`); of several, or
/// of all where none has it, the one nearest to the start of its first wall.
fn building_of(project: &Project, d: &Dormer) -> Option<usize> {
    if let Some((k, _)) = named_wall(&project.parts, d) {
        return Some(k);
    }
    let all = 0..project.parts.len();
    let over: Vec<usize> = host_probe(d).map_or_else(Vec::new, |at| {
        crate::work::tick(project.parts.iter().map(|p| p.edges.len()).sum());
        (all.clone())
            .filter(|&k| inside(&project.parts[k].outline(), at))
            .collect()
    });
    if over.is_empty() {
        nearest_building(project, d, all)
    } else {
        nearest_building(project, d, over)
    }
}
